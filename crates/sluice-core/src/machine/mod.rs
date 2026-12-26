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

pub mod act;
pub mod alive;
pub mod asks;
mod change;
pub(crate) mod checks;
pub mod facts;
pub mod forming;
pub mod holds;
pub mod landing;
pub mod lead;
pub mod log;
pub mod queue;
pub mod reading;
mod record;
pub mod report;
pub mod results;
pub mod runs;
pub(crate) mod signed;
pub mod takes;
#[cfg(test)]
mod tests;
pub mod things;
mod wire;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use sluice_events::{v8, Event};
use sluice_seams::{Changes, ReleaseFailure, Snapshot};
use weir_decide::{Act, Decide, Decision, End, Message};

pub use crate::turns::new_id;
pub use act::{Job, Merge, Outcome};
pub use change::{
    Change, CheckRead, Detail, Discard, Judged, Landed, NewSubmission, RunRead, RunRef, Taken,
    WhyDropped,
};
pub use record::{with_kept, Files};
pub use sluice_seams::{ActCame, ActKind, ActResult, OpenAct};
pub use sluice_seams::{Brought, Printed};
pub use things::BranchKey;
pub use wire::output_digest;
pub(crate) use wire::{event_id, pool_claim};

use crate::line::Line;
use crate::ops::{AmendRefusal, SubmitRefusal, WithdrawRefusal};
use crate::records::SystemRun;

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
    /// The term that this process leads the branch in, from its own take of
    /// the lead; none where it took none. A computer that starts again takes
    /// a new one.
    pub term: Option<u64>,
    /// The repository, by the name that its drive registers.
    pub repository: String,
    /// The folder where that host keeps what a failed run printed.
    pub outputs: String,
}

/// A branch as its events give it, read for one turn.
#[derive(Clone, Debug)]
pub struct Branch {
    /// The branch's records.
    pub line: Line,
    /// The turn it was read for.
    pub turn: Turn,
    /// What the store holds beside the records.
    pub stood: Stood,
}

/// What the queue of a branch reads of its store beside the records, for the
/// events that it writes itself and for those that it is asked to write.
/// Whoever decides beside the queue has none of it.
#[derive(Clone, Debug, Default)]
pub struct Stood {
    /// The store's copy that alone keeps the branch, where it has no remote.
    pub owner: Option<String>,
    /// The last event of each open act.
    pub last: BTreeMap<things::Thing, String>,
    /// The last number of a submission in the count that the branch is in.
    pub last_number: Option<i64>,
    /// The last decisions of the branch that were passed over, by their ids.
    pub passed_over: Vec<String>,
    /// The branch's own events that wait for their place in the store's
    /// order, for a branch whose events are named; none for one whose
    /// decisions are one event each.
    pub waiting: Option<Vec<Event>>,
    /// The branch's lead ref names the term of this process, or the branch has
    /// no remote. Until then the lead decides nothing: a push of the lead
    /// before it can still move the branch.
    pub moved: bool,
    /// What this process knows of the pushes of the open landing.
    pub push: Pushing,
    /// Its last pushes of landings, where none of them had an end that is
    /// known.
    pub unanswered: Option<Tries>,
    /// The store refused an event of the lead, each time that it tried since.
    pub refused: Option<Refused>,
}

/// How often something went wrong in a row. No event says it, and what comes
/// after waits longer each time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tries {
    /// How many times.
    pub times: u32,
    /// When it was so first, and last.
    pub since: String,
    pub last: String,
}

impl Tries {
    /// It went wrong at `now`, once more after `before`.
    pub fn again(before: Option<Tries>, now: &str) -> Tries {
        let before = before.map(|b| (b.times, b.since));
        let (times, since) = before.unwrap_or_else(|| (0, now.into()));
        let last = now.into();
        Tries {
            times: times + 1,
            since,
            last,
        }
    }

    /// Whether the wait after the last time goes on at `now`; the first
    /// `free` times have none.
    pub fn waits(&self, free: u32, now: &str) -> bool {
        self.times > free && log::waits(self.times - free, &self.last, now)
    }
}

/// The store refused an event of the lead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The store's words.
    pub words: String,
    /// Each time that it did.
    pub tries: Tries,
}

/// What a process knows of the pushes of the branch's open landing, in its own
/// term. No event says it: a push that another process began can change
/// nothing once the lead ref names a later term.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pushing {
    /// It did not read the branch since it took its term, so an earlier push
    /// can have landed.
    #[default]
    Unread,
    /// Its own push is on its way, from its ask to its end.
    Out,
    /// No push is on its way, and the branch does not hold the landing.
    Free,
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
    /// To push the open landing.
    Push,
    /// To say what the push of a landing came to.
    Pushed(landing::Pushed),
    /// To answer what the lead still owes: each request, each submission
    /// that newer work replaces and each that failed.
    Answer,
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
    /// To say that this host could not read something of the branch.
    ReadRefused(facts::ReadFact),
    /// To say that this host reads it again.
    ReadAgain(facts::ReadFact),
    /// To say that no carrier took an outcome.
    NotDelivered(facts::NotDelivered),
    /// To write what the function decided on the branch as it stood at a
    /// version, all or none.
    Commit(Commit),
    /// To begin an act outside the queue.
    Begin(act::Begin),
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
    /// To say that sluice removed the branch, which was at this commit.
    Removed(Option<sluice_seams::Rev>),
    /// To say that sluice moved the branch aside, to the ref of this full
    /// name.
    SetAside(String),
    /// To say what the host's own copy of the branch came to.
    Copied(facts::Copied),
    /// To say that the protection refused a write.
    Protected(facts::Protected),
    /// To say what the releases of places came to.
    Released(facts::Released),
    /// To say what the profile kept of a preview's release that failed.
    ReleaseKept(String, ReleaseFailure),
}

impl Request {
    /// Whether only the branch's lead may decide it.
    fn is_the_leads(&self) -> bool {
        matches!(
            self,
            Request::Arrange(_)
                | Request::Open(_)
                | Request::OpenLacking(_)
                | Request::Spare(_)
                | Request::Look(_)
                | Request::Judge(_)
                | Request::TreeRead(_)
                | Request::Lacks(_)
                | Request::Weigh(_)
                | Request::Clear(_)
                | Request::BranchRead(_)
                | Request::FoundLanded(_)
                | Request::Beside(_)
                | Request::Prove(_)
                | Request::Land(_)
                | Request::Push
                | Request::Pushed(_)
                | Request::Answer
                | Request::OpenAsked(_)
                | Request::AsksStepped(_)
                | Request::FollowAsked
                | Request::DropTakes(_)
                | Request::Begin(_)
                | Request::Made(_)
                | Request::Removed(_)
                | Request::SetAside(_)
        )
    }
}

/// What the function decided on a branch as it stood at a version. A round
/// reads and decides beside the queue, since what it reads can wait, and the
/// queue takes its events where the branch still stands there. So each is what
/// the function gives in the turn that writes it.
#[derive(Clone, Debug)]
pub struct Commit {
    /// The version, or none for facts, which rest on nothing.
    pub read_at: Option<u64>,
    /// The events, in order. Each names an act that it begins.
    pub decided: Vec<v8::Decided>,
    /// The files that they name.
    pub brought: Brought,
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
    /// Another host leads the branch, or this process never took the lead.
    NotLead,
    /// The branch's lead ref does not name the term of this process yet.
    NotMoved,
    /// An event that the decision rests on waits for its place in the
    /// store's order. The branch has news once it has it.
    Unordered,
    /// The store refused an event of the lead, with these words. The lead
    /// tries again after a wait.
    Refused(String),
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
            Refusal::Refused(words) => write!(f, "the store refused an event of it: {words}"),
            Refusal::NotLead => f.write_str("this process does not lead the branch"),
            Refusal::NotMoved => {
                f.write_str("the branch's lead ref does not name this process's term yet")
            }
            Refusal::Unordered => {
                f.write_str("an event that this rests on waits for its place in the store's order")
            }
            Refusal::NotOpen(run) => {
                write!(f, "run {} of {} is not open to it", run.run, run.owner)
            }
        }
    }
}

/// One decision, which is written whole or not at all.
#[derive(Clone, Debug)]
pub struct Decided {
    /// It as the store's event. The event that was the last of each thing
    /// that it read is the store's to say, and so is the owner of a branch
    /// with no remote.
    pub event: v8::Decided,
    /// The id of the store's copy that it is written to.
    pub client: String,
    /// What it changes, in the words of the branch's facts.
    pub changes: Vec<Change>,
    /// The files that the event names.
    pub brought: Brought,
    /// The id of the request that it is of, which every event of one answer
    /// has; none for an event of no request.
    pub cause: Option<String>,
}

/// Two events are the same where the store would hold the same of them. The
/// generated forms compare by what they are written as.
impl PartialEq for Decided {
    fn eq(&self, other: &Decided) -> bool {
        let written = |d: &Decided| serde_json::to_value(&d.event).ok();
        self.client == other.client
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
    type Thing = BranchKey;
    type State = Branch;
    type Request = Request;
    type Refusal = Refusal;
    type Event = Decided;
    type Job = Job;
    type Outcome = Outcome;

    fn decide(
        &self,
        _: &BranchKey,
        branch: &Branch,
        message: &Message<Machine>,
    ) -> Result<Decision<Machine>, Refusal> {
        let mut draft = Draft::of(branch);
        match message {
            Message::Request {
                id,
                request: Request::Commit(commit),
            } => return committed(branch, id, commit),
            Message::Request { id, request } => {
                // A repeat of the request is known by the event's own id.
                draft.turn.id.clone_from(id);
                draft.cause = Some(id.clone());
                if draft.named() && request.is_the_leads() {
                    draft.decides()?;
                }
                match request {
                    Request::Submit(submit) => queue::submit(&mut draft, submit)?,
                    Request::Amend(amend) => queue::amend(&mut draft, amend)?,
                    Request::Withdraw(withdraw) => queue::withdraw(&mut draft, withdraw)?,
                    Request::Arrange(read) => forming::arrange(&mut draft, read)?,
                    Request::Open(open) => forming::open(&mut draft, open)?,
                    Request::OpenLacking(open) => {
                        forming::open_lacking(&mut draft, open)?;
                    }
                    Request::Claim(claim) => runs::claim(&mut draft, claim)?,
                    Request::Spare(spare) => runs::spare(&mut draft, spare),
                    Request::Look(look) => runs::look(&mut draft, look)?,
                    Request::Decline(decline) => runs::decline(&mut draft, decline),
                    Request::Dispatched(sent) => runs::dispatched(&mut draft, sent),
                    Request::Started(started) => runs::started(&mut draft, started),
                    Request::End(end) => runs::end(&mut draft, end),
                    Request::Close(close) => runs::close(&mut draft, close),
                    Request::Judge(judge) => runs::judge(&mut draft, judge)?,
                    Request::FollowAsked => runs::follow_asked(&mut draft),
                    Request::TreeRead(read) => holds::read(&mut draft, read)?,
                    Request::Confirm(confirm) => holds::confirm(&mut draft, confirm),
                    Request::Listing(listing) => holds::listing(&mut draft, listing),
                    Request::Lacks(lacks) => holds::lacks(&mut draft, lacks),
                    Request::Weigh(weigh) => holds::weigh(&mut draft, weigh)?,
                    Request::Clear(clear) => landing::clear(&mut draft, clear),
                    Request::BranchRead(read) => landing::branch_read(&mut draft, read),
                    Request::FoundLanded(found) => {
                        landing::found_landed(&mut draft, found)?;
                    }
                    Request::Beside(read) => landing::beside(&mut draft, read)?,
                    Request::Prove(prove) => landing::prove(&mut draft, prove)?,
                    Request::Land(land) => landing::land(&mut draft, land)?,
                    Request::Push => landing::push(&mut draft),
                    // While its own push is out, its end alone says what
                    // became of the landing.
                    Request::Pushed(_) if draft.pushes() => {}
                    Request::Pushed(pushed) => landing::pushed(&mut draft, pushed),
                    Request::Answer => landing::answer(&mut draft),
                    Request::Ask(ask) => asks::ask(&mut draft, ask)?,
                    Request::OpenAsked(open) => asks::open_asked(&mut draft, open)?,
                    Request::AsksStepped(stepped) => {
                        asks::asks_stepped(&mut draft, stepped);
                    }
                    Request::Take(take) => takes::take(&mut draft, take),
                    Request::DropTakes(base) => takes::drop_takes(&mut draft, base),
                    Request::NotDelivered(outcome) => {
                        facts::not_delivered(&mut draft, outcome);
                    }
                    Request::ReadRefused(read) => {
                        draft.change(Change::ReadRefused(read.clone()));
                    }
                    Request::ReadAgain(read) => {
                        draft.change(Change::ReadAgain(read.clone()));
                    }
                    Request::Commit(_) => {}
                    Request::Begin(begin) => act::begin(&mut draft, begin),
                    Request::TakeLead { above } => {
                        draft.not_refused()?;
                        facts::take_lead(&mut draft, *above);
                    }
                    Request::KeepLead => facts::keep_lead(&mut draft),
                    Request::Accept(accept) => facts::accept(&mut draft, accept)?,
                    Request::Made(made) => facts::made(&mut draft, made),
                    Request::Removed(at) => facts::removed(&mut draft, at),
                    Request::SetAside(to) => facts::set_aside(&mut draft, to),
                    Request::Copied(copied) => facts::copied(&mut draft, copied),
                    Request::Protected(write) => facts::protected(&mut draft, write),
                    Request::Released(released) => facts::released(&mut draft, released),
                    Request::ReleaseKept(place, kept) => {
                        facts::release_kept(&mut draft, place, kept);
                    }
                }
            }
            Message::Ended { act, end } => match (act.job(), end) {
                (Job::Merge(merge), End::Done(outcome)) => {
                    forming::merged(&mut draft, merge, outcome);
                }
                (Job::Read(_), End::Done(Outcome::Read(Some(read)))) => {
                    act::branch_read(&mut draft, read);
                }
                (Job::Merge(_) | Job::Read(_), _) => {}
                (Job::Push(push), end) => landing::push_ended(&mut draft, push, end),
                (Job::Outside(open), end) => act::ended(&mut draft, open, end),
            },
            // Only the lead goes on with an act, whoever began it.
            Message::Unfinished(act) if draft.leads() => {
                return Ok(Decision::new().retry(act.clone()));
            }
            Message::News => act::news(&mut draft),
            Message::Unfinished(_) | Message::Stored(_) => {}
        }
        Ok(draft.decision())
    }

    fn unfinished(&self, branch: &Branch) -> Vec<Act<Job>> {
        let open = &branch.line.doc.open_acts;
        open.iter().map(act::act_of).collect()
    }
}

/// The decision that writes `commit`, the request `id`.
fn committed(branch: &Branch, id: &str, commit: &Commit) -> Result<Decision<Machine>, Refusal> {
    let stood = &branch.stood;
    let numbers = commit.decided.iter().flat_map(|event| &event.changes);
    let numbers = numbers.filter_map(|change| match change {
        v8::Change::Submitted { submission, .. } => Some(submission.0),
        _ => None,
    });
    let follow = |last: i64| {
        (last + 1..)
            .zip(numbers)
            .all(|(next, number)| next == number)
    };
    let passed = |event: &v8::Decided| stood.passed_over.contains(&event.id.0);
    if commit.read_at.is_some_and(|at| at != branch.line.version)
        || !stood.last_number.is_none_or(follow)
        || commit.decided.iter().any(passed)
    {
        return Err(Refusal::ReadAgain);
    }
    let mut brought = Some(commit.brought.clone());
    let mut decision = Decision::new();
    for event in &commit.decided {
        decision = with(
            decision,
            Decided {
                event: event.clone(),
                client: branch.turn.client.clone(),
                changes: Vec::new(),
                brought: brought.take().unwrap_or_default(),
                cause: Some(id.into()),
            },
        );
    }
    Ok(decision)
}

/// `decision` with `event`, and the act that it begins.
fn with(decision: Decision<Machine>, event: Decided) -> Decision<Machine> {
    let begun = event.event.changes.iter().find_map(|change| match change {
        v8::Change::ActStarted { act, kind, target } => Some(OpenAct {
            id: act.0.clone(),
            kind: kind.into(),
            target: target.0.clone(),
        }),
        _ => None,
    });
    match begun {
        Some(open) => decision.begin(event, act::act_of(&open)),
        None => decision.write(event),
    }
}

/// A decision while it is made: the branch with each change so far in it,
/// so that a later part of one decision reads what an earlier part changed.
struct Draft {
    line: Line,
    turn: Turn,
    stood: Stood,
    changes: Vec<Change>,
    /// The same changes as the store's event holds them, read into the
    /// line one by one.
    said: wire::Said,
    reading: record::Reading,
    /// The things that the changes rest on.
    rests_on: BTreeSet<things::Thing>,
    /// The acts that change nothing outside, and that no event begins.
    reads: Vec<Act<Job>>,
    /// The id of the request that is decided.
    cause: Option<String>,
}

impl Draft {
    fn of(branch: &Branch) -> Draft {
        Draft {
            line: branch.line.clone(),
            turn: branch.turn.clone(),
            stood: branch.stood.clone(),
            changes: Vec::new(),
            said: wire::Said::kept_in(&branch.turn.outputs),
            reading: record::Reading::default(),
            rests_on: BTreeSet::new(),
            reads: Vec::new(),
            cause: None,
        }
    }

    /// Whether this process's own push of the open landing is on its way.
    fn pushes(&self) -> bool {
        self.named() && self.stood.push == Pushing::Out
    }

    /// Whether the branch's events are named.
    fn named(&self) -> bool {
        self.stood.waiting.is_some()
    }

    /// Only the lead decides for the branch, and only once its take of the
    /// lead has its place in the order
    /// (`only-a-branchs-lead-decides-for-the-branch@14ac211cb757`).
    fn decides(&self) -> Result<(), Refusal> {
        let named = &self.line.doc.named;
        let leads = |term: &u64| named.leads(&self.turn.client, *term);
        self.turn.term.filter(leads).ok_or(Refusal::NotLead)?;
        self.not_refused()?;
        let waiting = self.stood.waiting.iter().flatten();
        let took = |event: &Event| matches!(event, Event::LeadAcquired(_));
        match waiting.into_iter().any(took) {
            true => Err(Refusal::Unordered),
            false if !self.stood.moved => Err(Refusal::NotMoved),
            false => Ok(()),
        }
    }

    /// Refuses a decision of the lead while it waits, since the store refused
    /// an event of it.
    fn not_refused(&self) -> Result<(), Refusal> {
        let refused = self.stood.refused.as_ref();
        match refused.filter(|r| r.tries.waits(0, &self.turn.at)) {
            Some(refused) => Err(Refusal::Refused(refused.words.clone())),
            None => Ok(()),
        }
    }

    /// Refuses a decision on one of `combinations` while what this host says
    /// of a run of it has no place in the order: another end can come first.
    fn ordered(&self, combinations: &[&str]) -> Result<(), Refusal> {
        let waiting = self.stood.waiting.as_deref().unwrap_or_default();
        let of = log::combinations_of(&self.line, waiting);
        match combinations.iter().any(|id| of.contains(*id)) {
            true => Err(Refusal::Unordered),
            false => Ok(()),
        }
    }

    /// Whether the host that decides leads the branch, or nobody does.
    fn leads(&self) -> bool {
        let lead = self.line.doc.lead.as_deref();
        lead.is_none_or(|lead| lead == self.turn.host)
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
            self.rests_on.extend(things::reads_of(said, &self.line));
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
            let claims = self.rests_on.iter().filter(|t| t.is_claim());
            let last = |thing: &things::Thing| thing.read(self.stood.last.get(thing).cloned());
            let claims: Vec<v8::Read> = claims.map(last).collect();
            let event = v8::Decided {
                at: v8::Time(self.turn.at),
                branch: v8::BranchOrNone(Some(self.line.branch)),
                changes: Vec::new(),
                computer: v8::Name(self.turn.host),
                id: v8::EventId(self.turn.id),
                owner: v8::IdOrNone(self.stood.owner.clone()),
                read: self.rests_on.iter().map(last).collect(),
                repository: v8::Repository(self.turn.repository),
            };
            let (before, last) = results::parted(self.said.changes);
            for (n, changes) in (1_u64..).zip(before) {
                decision = decision.write(Decided {
                    event: v8::Decided {
                        id: v8::EventId(wire::event_id(&[event.id.0.as_bytes(), &n.to_be_bytes()])),
                        read: claims.clone(),
                        changes,
                        ..event.clone()
                    },
                    client: self.turn.client.clone(),
                    changes: Vec::new(),
                    brought: Brought::default(),
                    cause: self.cause.clone(),
                });
            }
            let last = Decided {
                event: v8::Decided {
                    changes: last,
                    ..event
                },
                client: self.turn.client,
                changes: self.changes,
                brought: self.said.files,
                cause: self.cause,
            };
            decision = with(decision, last);
        }
        self.reads.into_iter().fold(decision, Decision::read)
    }
}

impl Decided {
    /// Read the event into `line`, with what this host alone keeps of it.
    pub fn apply(&self, line: &mut Line) {
        read_event(line, &self.event, &self.client, &self.brought);
        for change in &self.changes {
            record::note(line, change);
        }
    }
}

/// Reads one event of the store into `line`, its branch as the events before
/// it give it. The store's copy `client` wrote the event, and `files` holds
/// what the event names by its digest. This is the one reader of an event:
/// what a decision does to the branch that it was made on is what each copy
/// of the store makes of it
/// (`each-branchs-queue-is-a-state-machine-built-from-its-events@5dd71e94416f`).
pub fn read_event(line: &mut Line, decided: &v8::Decided, client: &str, files: &dyn Files) {
    if decided.changes.is_empty() {
        return;
    }
    let by = record::Writer {
        at: &decided.at.0,
        host: &decided.computer.0,
        client,
    };
    let mut reading = record::Reading::of_run(results::run_of(decided));
    for change in &decided.changes {
        reading.apply(line, by, files, change);
    }
    reading.finish(line, by);
}

/// What `decided`, in order, change of `branch`, whose documents are
/// `snapshot`'s: what a store writes of them.
pub fn replay(
    branch: &str,
    snapshot: Snapshot,
    decided: &[v8::Decided],
    client: &str,
    files: &dyn Files,
) -> anyhow::Result<Changes> {
    let mut line = Line::load(branch, snapshot)?;
    for event in decided {
        read_event(&mut line, event, client, files);
    }
    Ok(line.changes())
}
