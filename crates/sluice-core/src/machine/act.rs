//! The acts that a decision begins: each call to the outside that can wait.
//! weir runs them beside the queue, and their ends come back to the function
//! as messages (`a-call-that-can-wait-never-holds-a-queue@86cf773b3995`).
//!
//! An act says what it does and what it acts on, whole, so that a lead that
//! finds one with no recorded end can look at it from the record alone. What
//! an act means for the branch, such as that a landing landed, is a later
//! decision, on what the outside holds.

use std::time::Duration;

use sluice_seams::{ActCame, ActKind, ActResult, Contested, OpenAct, Rev};
use weir_decide::{Act, End};

use sluice_events::Event;

use super::landing::BranchRead;
use super::{Branch, BranchKey, Change, Draft};

/// What an act is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// Merge a submission's head onto what stands before it, in the clone
    /// alone.
    Merge(Merge),
    /// Read the branch where this computer holds it, and whether it holds
    /// the landing that it must contain, where one is named.
    Read(Option<Rev>),
    /// Push a landing: the branch and its lead ref together, or neither.
    Push(LandingPush),
    /// Change something outside, which the record holds as begun.
    Outside(OpenAct),
}

/// The push of a landing. It moves the branch from the revision that the
/// landing began on, and the lead ref from the value that the lead last read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandingPush {
    /// The landing.
    pub landing: String,
    /// The revision that the branch is moved from.
    pub from: Rev,
    /// The revision that it is moved to.
    pub to: Rev,
    /// The term of the lead that pushes it.
    pub term: u64,
}

/// The merge that forms the next combination of a branch's queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merge {
    /// The branch's revision that the combination stands on.
    pub on: Rev,
    /// Each submission before it in the combination, in order, with the
    /// revision that holds the work up to it.
    pub ahead: Vec<(u64, Rev)>,
    /// The submission.
    pub submission: u64,
    /// Its head.
    pub head: Rev,
}

impl Merge {
    /// The revision that the head is merged onto.
    pub fn onto(&self) -> &Rev {
        self.ahead.last().map_or(&self.on, |(_, rev)| rev)
    }

    /// The submissions of the combination, in order.
    pub fn submissions(&self) -> Vec<u64> {
        let ahead = self.ahead.iter().map(|(id, _)| *id);
        ahead.chain([self.submission]).collect()
    }
}

/// What an act came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A merge made this revision.
    Merged(Rev),
    /// A merge met a conflict.
    Conflict {
        /// The files that both sides changed.
        paths: Vec<String>,
        /// The submissions that it meets.
        with: Vec<Contested>,
    },
    /// The push of a landing was answered.
    Pushed(super::landing::Came),
    /// The branch was read; none where nothing here can read it.
    Read(Option<BranchRead>),
    /// An act that changes something outside came to this.
    Came(ActCame),
}

/// How long an act of `kind` may take, past which it ends as timed out and
/// is looked at.
pub fn within(kind: ActKind) -> Duration {
    Duration::from_secs(match kind {
        // A push of a landing can carry a combination's whole work.
        ActKind::PushRef => 15 * 60,
        ActKind::Dispatch => 5 * 60,
        ActKind::CheckRun | ActKind::Comment | ActKind::Report => 2 * 60,
    })
}

/// `open` as weir runs it.
pub fn act_of(open: &OpenAct) -> Act<Job> {
    Act::new(&open.id, within(open.kind), Job::Outside(open.clone()))
}

/// How long a read of the branch on this computer may take.
const READ_WITHIN: Duration = Duration::from_secs(60);

/// Something outside may have changed: the lead reads the branch again,
/// unless a landing says already where it goes
/// (`news-from-outside-wakes-a-tool-and-decides-nothing`).
pub(super) fn news(draft: &mut Draft) {
    let doc = &draft.line.doc;
    let settled = doc.landing.is_none() && doc.open_acts.is_empty();
    if draft.decides().is_ok() && doc.base.is_some() && settled {
        let job = Job::Read(doc.landed.clone());
        draft.reads.push(Act::new(draft.act_id(), READ_WITHIN, job));
    }
}

/// The branch was read after news. A landing that began meanwhile moves it,
/// so what was read before says nothing.
pub(super) fn branch_read(draft: &mut Draft, read: &BranchRead) {
    let doc = &draft.line.doc;
    if draft.decides().is_ok() && doc.landing.is_none() && doc.open_acts.is_empty() {
        super::landing::branch_read(draft, read);
    }
}

/// An act to begin.
#[derive(Clone, Debug)]
pub struct Begin {
    /// What it does.
    pub kind: ActKind,
    /// What it acts on.
    pub target: String,
}

/// An act begins, unless one of its kind on its target is open.
pub(super) fn begin(draft: &mut Draft, begin: &Begin) {
    let open = &draft.line.doc.open_acts;
    if open
        .iter()
        .any(|act| act.kind == begin.kind && act.target == begin.target)
    {
        return;
    }
    draft.change(Change::ActStarted(OpenAct {
        id: super::event_id(&[draft.turn.id.as_bytes(), b"act"]),
        kind: begin.kind,
        target: begin.target.clone(),
    }));
}

/// An act ended. The end of one that the record holds no longer says nothing.
/// Only the lead's word of it counts, so without the lead it stays open, and
/// the next lead looks whether it happened.
pub(super) fn ended(draft: &mut Draft, act: &OpenAct, end: &End<Outcome>) {
    let mut open = draft.line.doc.open_acts.iter();
    if !open.any(|open| open.id == act.id) || !draft.leads() {
        return;
    }
    let aside = set_aside_to(act);
    let known = |came: &ActCame| !matches!(came.result, ActResult::Unknown | ActResult::TimedOut);
    // A push that moves the branch aside and has no known end can still
    // arrive. The lead takes a new term, in which it can change nothing, and
    // the act stays open until the branch is read in that term.
    if aside.is_some() && !matches!(end, End::Done(Outcome::Came(came)) if known(came)) {
        super::facts::take_lead(draft, draft.line.doc.take);
        return;
    }
    let came = match end {
        End::Done(Outcome::Came(came)) => came.clone(),
        End::Done(_) => return,
        End::TimedOut { after, .. } => ActCame {
            result: ActResult::TimedOut,
            why: Some(format!("it took more than {after:?}")),
            forge_id: None,
        },
        End::Panicked(words) => ActCame::failed(words.clone()),
        End::Unknown(words) => ActCame::unknown(words.clone()),
    };
    let done = came.result == ActResult::Done;
    draft.change(Change::ActEnded {
        act: act.id.clone(),
        came,
    });
    if let Some(to) = aside.filter(|_| done) {
        draft.change(Change::BranchSetAside { to });
    }
}

/// The ref that `act` moves its branch aside to; none for any other act.
pub fn set_aside_to(act: &OpenAct) -> Option<String> {
    let mut parts = act.target.split(' ').skip(1);
    let to = parts.next().filter(|to| to.starts_with("refs/heads/"))?;
    let moves = parts.next().is_some() && act.kind == ActKind::PushRef;
    moves.then(|| to.to_string())
}

/// The events by which `act` of `branch` ends as it `came`.
pub fn end_of(thing: &BranchKey, branch: &Branch, act: &OpenAct, came: ActCame) -> Vec<Event> {
    let mut draft = Draft::of(thing, branch);
    ended(&mut draft, act, &End::Done(Outcome::Came(came)));
    let decision = draft.decision().into_iter();
    let events = decision.flat_map(|decision| {
        let events = decision.events().map(|event| event.event.clone());
        events.collect::<Vec<_>>()
    });
    events.collect()
}
