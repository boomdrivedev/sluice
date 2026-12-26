//! A turn of a branch's queue: the branch is read, [`Machine`] decides on
//! what was read, and the event that it answers is read into the branch and
//! waits there for the commit that writes it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Result};
use sluice_events::v8;
use sluice_seams::Brought;
use weir_decide::{Act, Decide, Message};

use crate::line::Line;
use crate::machine::{Branch, BranchKey, Change, Job, Machine, Refusal, Request, Stood, Turn};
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

    /// `changes`, facts that this host notes now and that rest on nothing, of
    /// `branch` or, for none, of the host itself.
    pub(crate) fn fact(&self, branch: Option<&str>, changes: Vec<v8::Change>) -> v8::Decided {
        v8::Decided {
            at: v8::Time(self.now()),
            branch: v8::BranchOrNone(branch.map(str::to_string)),
            changes,
            computer: v8::Name(self.peer.name.clone()),
            id: v8::EventId(new_id(&self.peer.name, branch.unwrap_or_default())),
            owner: v8::IdOrNone(None),
            read: Vec::new(),
            repository: v8::Repository(self.peer.repository.clone()),
        }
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
        let state = Branch {
            turn: Turn {
                at: now.into(),
                id: new_id(&self.peer.name, &line.branch),
                host: self.peer.name.clone(),
                client: self.client(),
                term: None,
                repository: self.peer.repository.clone(),
                outputs: self.seams.state.outputs(),
            },
            line: line.clone(),
            stood: Stood::default(),
        };
        let name = BranchKey::with_remote(&self.peer.repository, &line.branch);
        let decision = Machine.decide(&name, &state, message)?;
        let mut changes = Vec::new();
        for event in decision.events() {
            event.apply(line);
            if !event.event.changes.is_empty() {
                line.pending.push(event.event.clone());
                let Brought {
                    small,
                    outputs,
                    folder,
                } = event.brought.clone();
                line.brought.folder = folder;
                line.brought.small.extend(small);
                line.brought.outputs.extend(outputs);
            }
            changes.extend(event.changes.iter().cloned());
        }
        Ok(Answer {
            changes,
            acts: decision.acts().cloned().collect(),
        })
    }

    /// Decide `request`, which this sluice makes itself from `line` as it
    /// stands, so that nothing refuses it: each change that it made.
    pub(crate) fn settle(
        &self,
        line: &mut Line,
        now: &str,
        request: Request,
    ) -> Result<Vec<Change>> {
        let asked = self.asked(&line.branch, request);
        match self.decide_at(line, now, &asked) {
            Ok(answer) => Ok(answer.changes),
            Err(refusal) => not_its_own(&line.branch, &refusal),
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

/// A request was refused for what another kind of request is refused for,
/// which the function never does.
pub(crate) fn not_its_own<T>(branch: &str, refusal: &Refusal) -> Result<T> {
    bail!(anyhow!("{refusal}").context(format!("deciding a request of {branch}")))
}
