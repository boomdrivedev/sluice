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
//! One module holds each family of messages: [`queue`] the submissions,
//! [`forming`] the combinations, [`runs`] their runs and verdicts, and
//! [`report`] what a run's end is read as.
//! [`reading`] says when what a message brings is too old to decide on. The
//! changes that an event can hold are the closed list [`Change`], and the
//! acts are the closed list [`Job`].

mod act;
mod change;
pub(crate) mod checks;
pub mod forming;
pub mod queue;
pub mod reading;
mod record;
pub mod report;
pub mod runs;
pub(crate) mod signed;
#[cfg(test)]
mod tests;

use std::fmt;

use weir_decide::{Act, Decide, Decision, End, Message};

pub use act::{Job, Merge, Outcome};
pub use change::{
    Change, Detail, Judged, Landed, NewSubmission, RunRead, RunRef, Taken, WhyDropped,
};

use crate::line::Line;
use crate::ops::{AmendRefusal, SubmitRefusal, WithdrawRefusal};
use crate::records::SystemRun;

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
    /// To put the queue in order and form its next combination.
    Arrange(forming::Arrange),
    /// To open the runs of the combinations that are tested now.
    Open(forming::Open),
    /// To open the runs that a combination lacks under a changed gate.
    OpenLacking(forming::OpenLacking),
    /// To take an open run.
    Claim(runs::Claim),
    /// To end the checks of an open run that its combination cannot change.
    Spare(runs::Spare),
    /// To say which open runs no live executor may take, and end those that
    /// waited for their time limit.
    Look(runs::Look),
    /// To turn down the open runs that a host lacks something for.
    Decline(runs::Decline),
    /// To say that a pool's job was asked for.
    Dispatched(runs::Dispatched),
    /// To say that the checks of a run began.
    Started(runs::Started),
    /// To end a run.
    End(Box<runs::End>),
    /// To say that nothing of an ended run is left.
    Close(runs::Close),
    /// To read a combination's verdict from the ends of its runs.
    Judge(runs::Judge),
    /// To run again what the runs of each ask left with no result.
    FollowAsked,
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
    /// The run is not open to whoever asks for it.
    NotOpen(RunRef),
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
            Refusal::NotOpen(run) => {
                write!(f, "run {} of {} is not open to it", run.run, run.owner)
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
            Message::Request(Request::Arrange(read)) => forming::arrange(&mut draft, read)?,
            Message::Request(Request::Open(open)) => forming::open(&mut draft, open)?,
            Message::Request(Request::OpenLacking(open)) => {
                forming::open_lacking(&mut draft, open)?;
            }
            Message::Request(Request::Claim(claim)) => runs::claim(&mut draft, claim)?,
            Message::Request(Request::Spare(spare)) => runs::spare(&mut draft, spare),
            Message::Request(Request::Look(look)) => runs::look(&mut draft, look)?,
            Message::Request(Request::Decline(decline)) => runs::decline(&mut draft, decline),
            Message::Request(Request::Dispatched(sent)) => runs::dispatched(&mut draft, sent),
            Message::Request(Request::Started(started)) => runs::started(&mut draft, started),
            Message::Request(Request::End(end)) => runs::end(&mut draft, end),
            Message::Request(Request::Close(close)) => runs::close(&mut draft, close),
            Message::Request(Request::Judge(judge)) => runs::judge(&mut draft, judge)?,
            Message::Request(Request::FollowAsked) => runs::follow_asked(&mut draft),
            Message::Ended {
                act,
                end: End::Done(outcome),
            } => {
                if let Job::Merge(merge) = act.job() {
                    forming::merged(&mut draft, merge, outcome);
                }
            }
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
    /// The acts that change nothing outside, and that no event begins.
    reads: Vec<Act<Job>>,
}

impl Draft {
    fn of(branch: &Branch) -> Draft {
        Draft {
            line: branch.line.clone(),
            turn: branch.turn.clone(),
            changes: Vec::new(),
            reads: Vec::new(),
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

    /// The id of the next act that this decision asks for: the event's own,
    /// with the act's number after it.
    fn act_id(&self) -> String {
        format!("{}/{}", self.turn.id, self.reads.len() + 1)
    }

    /// `runs`, opened now.
    fn opened(&self, runs: Vec<SystemRun>) -> Vec<SystemRun> {
        let opened = Some(self.turn.at.clone());
        runs.into_iter()
            .map(|r| SystemRun {
                opened: opened.clone(),
                ..r
            })
            .collect()
    }

    /// The decision: one event with every change, or none where nothing
    /// changed, and the acts it asks for.
    fn decision(self) -> Decision<Machine> {
        let mut decision = Decision::new();
        if !self.changes.is_empty() {
            decision = decision.write(Decided {
                id: self.turn.id,
                at: self.turn.at,
                host: self.turn.host,
                changes: self.changes,
            });
        }
        self.reads.into_iter().fold(decision, Decision::read)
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
