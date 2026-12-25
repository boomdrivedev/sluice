//! The one function that decides each change of a branch
//! (`each-branchs-queue-is-a-state-machine-built-from-its-events@5dd71e94416f`).
//!
//! [`Machine`] takes a branch's state and one message, and answers the one
//! event that changes the branch with the acts that the event begins, or a
//! refusal with its reason. What a decision changes is said once, as the
//! named changes of the store's event ([`wire`]), and the branch's state is
//! read from those alone ([`record`]). It calls no seam, no clock and no process: what
//! it needs of Git, a runner or a forge is read before the turn, and comes
//! with the message and the revision it was read at. The fence `root:fence`
//! holds the module to that (.config/ast-grep/rules/machine-calls.yml).
//!
//! One module holds each family of messages: [`queue`] the submissions,
//! [`forming`] the combinations, [`runs`] their runs and verdicts,
//! [`report`] what a run's end is read as, [`landing`] the landings,
//! [`holds`] what waits with nobody blamed, [`asks`] the checks asked for at
//! landed revisions, [`takes`] the landings of the branch's base, and
//! [`facts`] what a host or a person says of the branch itself.
//! [`reading`] says when what a message brings is too old to decide on. The
//! changes that an event can hold are the closed list [`Change`], and the
//! acts are the closed list [`Job`].

mod act;
pub mod asks;
mod change;
pub(crate) mod checks;
pub mod facts;
pub mod forming;
pub mod holds;
pub mod landing;
pub mod queue;
pub mod reading;
mod record;
pub mod report;
pub mod runs;
pub(crate) mod signed;
pub mod takes;
#[cfg(test)]
mod tests;
mod wire;

use std::fmt;

use sluice_events::v8;
use sluice_seams::ReleaseFailure;
use weir_decide::{Act, Decide, Decision, End, Message};

pub use act::{Job, Merge, Outcome};
pub use change::{
    Change, Detail, Judged, Landed, NewSubmission, Output, RunRead, RunRef, Taken, WhyDropped,
};
pub use record::{Brought, Files, Printed};
pub(crate) use wire::digest;

use crate::line::Line;
use crate::ops::{AmendRefusal, SubmitRefusal, WithdrawRefusal};
use crate::records::{OwedTake, SystemRun};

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
    /// The id of that host's copy of the store.
    pub client: String,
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
    /// To say what the settings check read in a combination's tree.
    TreeRead(holds::Read),
    /// To say what this host reads in a tree that a pool's job refused.
    Confirm(holds::Confirm),
    /// To say whether this host could list a tree's tasks.
    Listing(holds::Listing),
    /// To hold the branch on the files that checks of a combination lack.
    Lacks(holds::Lacks),
    /// To weigh the branch's holds against its revision.
    Weigh(holds::Weigh),
    /// To tell the submissions that wait for the hold on a key.
    Tell,
    /// To drop what a submission that left the queue stood in.
    Clear(landing::Clear),
    /// To say what the branch holds.
    BranchRead(landing::BranchRead),
    /// To say which work the branch holds already.
    FoundLanded(landing::FoundLanded),
    /// To land the work that no check reads.
    Beside(landing::BesideRead),
    /// To read the verdicts that are to land again from the signed results.
    Prove(landing::Prove),
    /// To land the combinations that may.
    Land(landing::Land),
    /// To say what the push of a landing came to.
    Pushed(landing::Pushed),
    /// To ask for checks at a landed revision.
    Ask(asks::Ask),
    /// To open the runs that an ask wants.
    OpenAsked(asks::OpenAsked),
    /// To say how the last step for the asks went.
    AsksStepped(asks::AsksStepped),
    /// To take a landing of the branch's base in.
    Take(takes::Take),
    /// To drop the waiting takes of the base named, which holds the branch's
    /// work.
    DropTakes(String),
    /// To say which takes of a landing here are owed no more.
    TakesGiven(Vec<OwedTake>),
    /// To lead the branch from here on.
    TakeLead {
        /// What the branch's lead ref counts already, 0 where it names no
        /// lead: the take counts above it.
        above: u64,
    },
    /// To say that the lead still leads.
    KeepLead,
    /// To let the branch stand at a revision that lacks its last landing.
    Accept(facts::Accept),
    /// To say that sluice made the branch.
    Made(facts::Made),
    /// To say that sluice removed the branch.
    Removed,
    /// To say what the host's own copy of the branch came to.
    Copied(facts::Copied),
    /// To say that the protection refused a write.
    Protected(facts::Protected),
    /// To say what the releases of places came to.
    Released(facts::Released),
    /// To say what the profile kept of a preview's release that failed.
    ReleaseKept(String, ReleaseFailure),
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
#[derive(Clone, Debug)]
pub struct Decided {
    /// The event's own id.
    pub id: String,
    /// The time of the turn that decided it.
    pub at: String,
    /// The host that decided it.
    pub host: String,
    /// The id of that host's copy of the store.
    pub client: String,
    /// What it changes, in the words of the branch's facts.
    pub changes: Vec<Change>,
    /// What it changes, as the store's event holds it.
    pub said: Vec<v8::Change>,
    /// The files that those changes name.
    pub brought: Brought,
}

/// Two events are the same where the store would hold the same of them. The
/// generated forms compare by what they are written as.
impl PartialEq for Decided {
    fn eq(&self, other: &Decided) -> bool {
        let written = |d: &Decided| serde_json::to_value(&d.said).ok();
        self.id == other.id
            && self.at == other.at
            && self.host == other.host
            && self.client == other.client
            && self.changes == other.changes
            && self.brought == other.brought
            && written(self) == written(other)
    }
}

impl Eq for Decided {}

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
            Message::Request(Request::TreeRead(read)) => holds::read(&mut draft, read)?,
            Message::Request(Request::Confirm(confirm)) => holds::confirm(&mut draft, confirm),
            Message::Request(Request::Listing(listing)) => holds::listing(&mut draft, listing),
            Message::Request(Request::Lacks(lacks)) => holds::lacks(&mut draft, lacks),
            Message::Request(Request::Weigh(weigh)) => holds::weigh(&mut draft, weigh)?,
            Message::Request(Request::Tell) => holds::tell(&mut draft),
            Message::Request(Request::Clear(clear)) => landing::clear(&mut draft, clear),
            Message::Request(Request::BranchRead(read)) => landing::branch_read(&mut draft, read),
            Message::Request(Request::FoundLanded(found)) => {
                landing::found_landed(&mut draft, found)?;
            }
            Message::Request(Request::Beside(read)) => landing::beside(&mut draft, read)?,
            Message::Request(Request::Prove(prove)) => landing::prove(&mut draft, prove)?,
            Message::Request(Request::Land(land)) => landing::land(&mut draft, land)?,
            Message::Request(Request::Pushed(pushed)) => landing::pushed(&mut draft, pushed),
            Message::Request(Request::Ask(ask)) => asks::ask(&mut draft, ask)?,
            Message::Request(Request::OpenAsked(open)) => asks::open_asked(&mut draft, open)?,
            Message::Request(Request::AsksStepped(stepped)) => {
                asks::asks_stepped(&mut draft, stepped);
            }
            Message::Request(Request::Take(take)) => takes::take(&mut draft, take),
            Message::Request(Request::DropTakes(base)) => takes::drop_takes(&mut draft, base),
            Message::Request(Request::TakesGiven(given)) => facts::takes_given(&mut draft, given),
            Message::Request(Request::TakeLead { above }) => {
                facts::take_lead(&mut draft, *above);
            }
            Message::Request(Request::KeepLead) => facts::keep_lead(&mut draft),
            Message::Request(Request::Accept(accept)) => facts::accept(&mut draft, accept)?,
            Message::Request(Request::Made(made)) => facts::made(&mut draft, made),
            Message::Request(Request::Removed) => facts::removed(&mut draft),
            Message::Request(Request::Copied(copied)) => facts::copied(&mut draft, copied),
            Message::Request(Request::Protected(write)) => facts::protected(&mut draft, write),
            Message::Request(Request::Released(released)) => facts::released(&mut draft, released),
            Message::Request(Request::ReleaseKept(place, kept)) => {
                facts::release_kept(&mut draft, place, kept);
            }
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
    /// The same changes as the store's event holds them, read into the
    /// line one by one.
    said: wire::Said,
    reading: record::Reading,
    /// The acts that change nothing outside, and that no event begins.
    reads: Vec<Act<Job>>,
}

impl Draft {
    fn of(branch: &Branch) -> Draft {
        Draft {
            line: branch.line.clone(),
            turn: branch.turn.clone(),
            changes: Vec::new(),
            said: wire::Said::default(),
            reading: record::Reading::default(),
            reads: Vec::new(),
        }
    }

    /// Makes `change`.
    fn change(&mut self, change: Change) {
        let by = record::Writer {
            at: &self.turn.at,
            host: &self.turn.host,
            client: &self.turn.client,
        };
        let from = self.said.changes.len();
        self.said.say(&self.line, by, &change);
        for said in &self.said.changes[from..] {
            self.reading
                .apply(&mut self.line, by, &self.said.files, said);
        }
        record::note(&mut self.line, &change);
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
    fn decision(mut self) -> Decision<Machine> {
        // What ended by the clock ends with the next change of the branch.
        if !self.changes.is_empty() {
            self.end_refused_writes();
        }
        let mut decision = Decision::new();
        if !self.changes.is_empty() {
            decision = decision.write(Decided {
                id: self.turn.id,
                at: self.turn.at,
                host: self.turn.host,
                client: self.turn.client,
                changes: self.changes,
                said: self.said.changes,
                brought: self.said.files,
            });
        }
        self.reads.into_iter().fold(decision, Decision::read)
    }
}

impl Decided {
    /// Read the event into `line`, with what this host alone keeps of it.
    pub fn apply(&self, line: &mut Line) {
        let by = record::Writer {
            at: &self.at,
            host: &self.host,
            client: &self.client,
        };
        let mut reading = record::Reading::default();
        for said in &self.said {
            reading.apply(line, by, &self.brought, said);
        }
        reading.finish(line, by.at);
        for change in &self.changes {
            record::note(line, change);
        }
    }
}
