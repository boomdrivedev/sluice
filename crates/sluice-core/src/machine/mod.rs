//! The one function that decides each change of a branch
//! (`each-branchs-queue-is-a-state-machine-built-from-its-events@5dd71e94416f`).
//!
//! [`Machine`] takes a branch's state and one message, and answers the one
//! event that changes the branch with the acts that the event begins, or a
//! refusal with its reason. It calls no seam, no clock and no process: what
//! it needs of Git, a runner or a forge is read before the turn, and comes
//! with the message and the revision it was read at. The fence `root:fence`
//! holds the module to that (.config/ast-grep/rules/machine-calls.yml).
//!
//! One module holds each family of messages: [`queue`] the submissions.
//! [`reading`] says when what a message brings is too old to decide on. The
//! changes that an event can hold are the closed list [`Change`], and the
//! acts are the closed list [`Job`].

mod act;
mod change;
pub mod queue;
pub mod reading;
mod record;
#[cfg(test)]
mod tests;

use std::fmt;

use weir_decide::{Act, Decide, Decision, Message};

pub use act::{Job, Outcome};
pub use change::{Change, Judged, Landed, NewSubmission, RunRef, WhyDropped};

use crate::line::Line;
use crate::ops::{AmendRefusal, SubmitRefusal, WithdrawRefusal};

/// A branch that sluice lands on, by its name in Git.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BranchName(pub String);

impl fmt::Display for BranchName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The turn that a state is read for: its time, the id that its event takes
/// and the host that decides. The function reads no clock and makes no id,
/// so what reads the state gives them with it, for a message that nobody
/// asked as for a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// The time of the turn, RFC 3339.
    pub at: String,
    /// The id of the event that the turn writes. An act that the event
    /// begins takes this id with its own number after it.
    pub id: String,
    /// The host that decides.
    pub host: String,
}

/// A branch as its events give it, read for one turn.
#[derive(Clone, Debug)]
pub struct Branch {
    /// The branch's records.
    pub line: Line,
    /// The turn it was read for.
    pub turn: Turn,
}

/// What a caller asks of a branch.
#[derive(Clone, Debug)]
pub enum Request {
    /// To take one or several heads into the queue, all or none.
    Submit(queue::Submit),
    /// To change what a submission waits for or its priority.
    Amend(queue::Amend),
    /// To take a submission out of the queue.
    Withdraw(queue::Withdraw),
}

/// Why the function refuses a message. A refusal changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The branch moved from the revision that the message's readings were
    /// made at: they are made again, and the message comes with new ones.
    ReadAgain,
    /// The branch, named here, moved during each of the readings that a
    /// message may have.
    KeptMoving(String),
    /// Each head that a submit named and that is refused, with why, as the
    /// submit named it.
    Submit(Vec<(String, SubmitRefusal)>),
    /// An amendment of the submission, with why.
    Amend(u64, AmendRefusal),
    /// A withdrawal of the submission, with why.
    Withdraw(u64, WithdrawRefusal),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::ReadAgain => f.write_str("the branch moved since it was read: read it again"),
            Refusal::KeptMoving(branch) => write!(
                f,
                "{branch} moved during each of {} readings",
                reading::READINGS
            ),
            Refusal::Submit(refused) => {
                f.write_str("the submit was refused")?;
                for (name, why) in refused {
                    write!(f, "; {name}: {why:?}")?;
                }
                Ok(())
            }
            Refusal::Amend(id, why) => write!(f, "the amendment of #{id} was refused: {why:?}"),
            Refusal::Withdraw(id, why) => {
                write!(f, "the withdrawal of #{id} was refused: {why:?}")
            }
        }
    }
}

/// One decision: when, by which host, and each change that it makes, in
/// order. It is written whole or not at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decided {
    /// The event's own id.
    pub id: String,
    /// The time of the turn that decided it.
    pub at: String,
    /// The host that decided it.
    pub host: String,
    /// What it changes.
    pub changes: Vec<Change>,
}

/// The one function that decides each change of a branch.
#[derive(Clone, Copy, Debug, Default)]
pub struct Machine;

impl Decide for Machine {
    type Thing = BranchName;
    type State = Branch;
    type Request = Request;
    type Refusal = Refusal;
    type Event = Decided;
    type Job = Job;
    type Outcome = Outcome;

    fn decide(
        &self,
        _: &BranchName,
        branch: &Branch,
        message: &Message<Machine>,
    ) -> Result<Decision<Machine>, Refusal> {
        let mut draft = Draft::of(branch);
        match message {
            Message::Request(Request::Submit(submit)) => queue::submit(&mut draft, submit)?,
            Message::Request(Request::Amend(amend)) => queue::amend(&mut draft, amend)?,
            Message::Request(Request::Withdraw(withdraw)) => queue::withdraw(&mut draft, withdraw)?,
            Message::Ended { .. } | Message::Unfinished(_) | Message::Stored(_) | Message::News => {
            }
        }
        Ok(draft.decision())
    }

    fn unfinished(&self, _: &Branch) -> Vec<Act<Job>> {
        Vec::new()
    }
}

/// A decision while it is made: the branch with each change so far in it,
/// so that a later part of one decision reads what an earlier part changed.
struct Draft {
    line: Line,
    turn: Turn,
    changes: Vec<Change>,
}

impl Draft {
    fn of(branch: &Branch) -> Draft {
        Draft {
            line: branch.line.clone(),
            turn: branch.turn.clone(),
            changes: Vec::new(),
        }
    }

    /// Makes `change`.
    fn change(&mut self, change: Change) {
        let by = record::Writer {
            at: &self.turn.at,
            host: &self.turn.host,
        };
        record::apply(&mut self.line, by, &change);
        self.changes.push(change);
    }

    /// The decision: one event with every change, or nothing where nothing
    /// changed.
    fn decision(self) -> Decision<Machine> {
        if self.changes.is_empty() {
            return Decision::new();
        }
        Decision::new().write(Decided {
            id: self.turn.id,
            at: self.turn.at,
            host: self.turn.host,
            changes: self.changes,
        })
    }
}

impl Decided {
    /// Write the event into today's records, `line`.
    pub fn apply(&self, line: &mut Line) {
        let by = record::Writer {
            at: &self.at,
            host: &self.host,
        };
        for change in &self.changes {
            record::apply(line, by, change);
        }
    }
}
