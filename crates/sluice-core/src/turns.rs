//! A turn of a branch's queue: the branch is read, [`Machine`] decides on
//! what was read, and the event that it answers is read into the branch and
//! waits there for the commit that writes it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use sluice_seams::{Brought, Written};
use weir_decide::{Act, Decide, Message};

use crate::line::Line;
use crate::machine::log::read_own;
use crate::machine::runs::Look;
use crate::machine::{
    kept_here, on_host, Branch, BranchKey, Change, Job, Machine, Refusal, Request, Turn,
};
use crate::Sluice;

/// A new id for an event that `host` makes of `branch`. The store numbers its
/// events again when it orders them, so an event is named by an id that no
/// other has: this process, the time and a count of this process make it one.
pub fn new_id(host: &str, branch: &str) -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    crate::machine::event_id(&[
        host.as_bytes(),
        branch.as_bytes(),
        &std::process::id().to_be_bytes(),
        &since.unwrap_or_default().as_nanos().to_be_bytes(),
        &MADE.fetch_add(1, Ordering::Relaxed).to_be_bytes(),
    ])
}

/// What a turn decided, and the branch with it.
pub(crate) struct Turned {
    /// Each change that it made, in order; none where nothing changed.
    pub changes: Vec<Change>,
    /// The branch as the turn leaves it.
    pub line: Line,
}

/// What the function answers to one message.
pub(crate) struct Answer {
    /// Each change, in order, which the branch holds by now.
    pub changes: Vec<Change>,
    /// Each act that it asks for.
    pub acts: Vec<Act<Job>>,
}

impl Sluice<'_> {
    /// The client id of this host's copy of the store, by which each event
    /// that it writes and the lead refs that it takes name it.
    pub(crate) fn client(&self) -> String {
        self.seams.state.client()
    }

    /// `request` of `branch` under an id of its own, which its event gets.
    pub(crate) fn asked(&self, branch: &str, request: Request) -> Message<Machine> {
        Message::Request {
            id: new_id(&self.peer.name, branch),
            request,
        }
    }

    /// Decide `request` over `line`, as `branch` was read, and write each
    /// change that it makes into `line`.
    fn decide_on(
        &self,
        branch: &str,
        line: &mut Line,
        request: Request,
    ) -> Result<std::result::Result<Vec<Change>, Refusal>> {
        debug_assert_eq!(branch, line.branch);
        let asked = self.asked(branch, request);
        let decided = self.decide_at(line, &self.now(), &asked);
        Ok(decided.map(|answer| answer.changes))
    }

    /// Decide `message` over `line` at the time `now`, and write each change
    /// that it makes into `line`.
    pub(crate) fn decide_at(
        &self,
        line: &mut Line,
        now: &str,
        message: &Message<Machine>,
    ) -> std::result::Result<Answer, Refusal> {
        let mut before = line.clone();
        // Nothing that is not written yet has a place in the order.
        before.own.waiting.extend(line.pending.iter().cloned());
        let state = Branch {
            turn: Turn {
                at: now.into(),
                id: new_id(&self.peer.name, &line.branch),
                host: self.peer.name.clone(),
                client: self.client(),
                repository: self.peer.repository.clone(),
                outputs: self.seams.state.outputs(),
            },
            line: before,
            passed_over: Vec::new(),
        };
        let name = match line.own.on_remote {
            true => BranchKey::with_remote(&self.peer.repository, &line.branch),
            false => {
                let client = &state.turn.client;
                BranchKey::with_no_remote(&self.peer.repository, client, &line.branch)
            }
        };
        if let Some(changes) = on_host(&name, &state, message) {
            for change in &changes {
                line.notes(&state.turn, change);
            }
            let acts = Vec::new();
            return Ok(Answer { changes, acts });
        }
        let decision = Machine.decide(&name, &state, message)?;
        let (mut events, mut changes) = (Vec::new(), Vec::new());
        let mut files = Brought::default();
        for decided in decision.events() {
            events.push(decided.event.clone());
            changes.extend(decided.changes.iter().cloned());
            let Brought {
                small,
                outputs,
                folder,
            } = decided.brought.clone();
            if !small.is_empty() || !outputs.is_empty() {
                files.folder = folder;
                files.small.extend(small);
                files.outputs.extend(outputs);
            }
        }
        let first = changes.iter().find_map(|change| match change {
            Change::Submitted(new) => Some(new.submission),
            _ => None,
        });
        read_own(line, &events, &state.turn.client, &files, first);
        for change in &changes {
            kept_here(line, change);
            line.notes(&state.turn, change);
        }
        for event in &events {
            line.own.says(event);
        }
        line.pending.extend(events);
        if !files.small.is_empty() || !files.outputs.is_empty() {
            line.brought.folder = files.folder;
        }
        line.brought.small.extend(files.small);
        line.brought.outputs.extend(files.outputs);
        Ok(Answer {
            changes,
            acts: decision.acts().cloned().collect(),
        })
    }

    /// Decide `request`, which this sluice makes itself from `line`: each
    /// change that it made ([`Sluice::decided`]).
    pub(crate) fn settle(
        &self,
        line: &mut Line,
        now: &str,
        request: Request,
    ) -> Result<Vec<Change>> {
        if let Request::Look(look) = &request {
            self.note_unplaceable(line, look)?;
        }
        let asked = self.asked(&line.branch, request);
        Ok(self.decided(line, now, &asked)?.changes)
    }

    /// Notes which open runs no live executor may take. No event says it: it
    /// is so for the lead's look, and changes with who is connected.
    fn note_unplaceable(&self, line: &mut Line, look: &Look) -> Result<()> {
        let mut none = line.own.unplaceable.clone();
        none.retain(|(owner, _)| *owner != look.owner && line.owner(owner).is_some());
        let found = look.takeable.iter().filter(|(_, takeable)| !**takeable);
        none.extend(found.map(|(run, _)| (look.owner.clone(), *run)));
        if none != line.own.unplaceable {
            line.own.unplaceable = none.clone();
            line.mark_unplaceable();
            let state = self.seams.state;
            state.change_own(&line.branch, &mut |own| own.unplaceable.clone_from(&none))?;
        }
        Ok(())
    }

    /// Decide `message`, which this sluice gives itself, over `line` at the
    /// time `now`. A decision that rests on an event with no place in the
    /// store's order yet has every event decided so far committed first, and
    /// is made again from the branch as the store then has it. One that says
    /// again what the store refused is an error, so that nobody takes it for
    /// done; who can go on without it says so ([`OrWaits`]).
    pub(crate) fn decided(
        &self,
        line: &mut Line,
        now: &str,
        message: &Message<Machine>,
    ) -> Result<Answer> {
        loop {
            match self.decide_at(line, now, message) {
                Ok(answer) => return Ok(answer),
                Err(Refusal::Unordered) if !line.pending.is_empty() => self.stands(line)?,
                Err(Refusal::Unordered) => return Err(Unsettled::Waits.into()),
                Err(refusal) => {
                    return not_its_own(&line.branch, &refusal);
                }
            }
        }
    }

    /// Commit what was decided over `line`, and read it again.
    fn stands(&self, line: &mut Line) -> Result<()> {
        match self.write(line)? {
            Written::Written(_) => {
                *line = self.read_line(&line.branch)?;
                Ok(())
            }
            Written::Refused => Err(Unsettled::Moved.into()),
        }
    }

    /// What `request` comes to on `branch` as it reads now, with nothing
    /// written and no lock taken: one that is refused, or that changes
    /// nothing, is answered from this alone.
    pub(crate) fn weigh(
        &self,
        branch: &str,
        request: Request,
    ) -> Result<std::result::Result<Turned, Refusal>> {
        let mut line = self.read_line(branch)?;
        let decided = self.decide_on(branch, &mut line, request)?;
        Ok(decided.map(|changes| Turned { changes, line }))
    }

    /// One turn of `branch`, whose lock the caller holds: `request` is made
    /// from the branch as it is read, decided on that read, and written in
    /// one commit. A commit that the records refuse, since another write
    /// came first, is made again from a new read.
    pub(crate) fn turn(
        &self,
        branch: &str,
        mut request: impl FnMut(&Line) -> Result<Request>,
    ) -> Result<std::result::Result<Turned, Refusal>> {
        self.update(branch, |line| {
            let request = request(line)?;
            let decided = self.decide_on(branch, line, request)?;
            Ok(decided.map(|changes| Turned {
                changes,
                line: line.clone(),
            }))
        })
    }
}

/// Why a decision that this sluice makes itself is not made now. A round that
/// meets it is over, and the next goes on from what stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unsettled {
    /// The branch's records were written since they were read.
    Moved,
    /// An event that it rests on waits for its place in the store's order.
    Waits,
    /// The store refused an event of it, with these words, and it is not said
    /// again yet.
    Refused(String),
}

/// What goes on where the store refused what was decided.
pub(crate) trait OrWaits<T> {
    /// None where it is not done, since it says again what the store refused.
    fn or_waits(self) -> Result<Option<T>>;
}

impl<T> OrWaits<T> for Result<T> {
    fn or_waits(self) -> Result<Option<T>> {
        match self {
            Ok(done) => Ok(Some(done)),
            Err(e) if matches!(e.downcast_ref(), Some(Unsettled::Refused(_))) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl std::fmt::Display for Unsettled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unsettled::Moved => {
                f.write_str("the branch's records were written since they were read")
            }
            Unsettled::Waits => {
                f.write_str("an event that this rests on waits for the store's order")
            }
            Unsettled::Refused(words) => write!(f, "the store refused an event of this: {words}"),
        }
    }
}

impl std::error::Error for Unsettled {}

/// A request was refused for what another kind of request is refused for,
/// which the function never does.
pub(crate) fn not_its_own<T>(branch: &str, refusal: &Refusal) -> Result<T> {
    if let Refusal::Refused(words) = refusal {
        return Err(Unsettled::Refused(words.clone()).into());
    }
    bail!(anyhow!("{refusal}").context(format!("deciding a request of {branch}")))
}
