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
mod form;
pub mod forming;
pub mod holds;
pub mod landing;
pub mod lead;
pub mod log;
pub mod queue;
pub mod reading;
mod record;
pub mod report;
pub mod runs;
pub(crate) mod signed;
pub mod takes;
#[cfg(test)]
mod tests;
pub mod things;
mod wire;

use std::fmt;

use sluice_events::Event;
use sluice_seams::ReleaseFailure;
use weir_decide::{Act, Decide, Decision, End, Message};

pub use crate::turns::new_id;
pub use act::{Job, Merge, Outcome};
pub use change::{
    Change, CheckRead, Detail, Discard, GateOf, Gates, GatesChanged, Judged, Landed, NewSubmission,
    RunRead, RunRef, Taken, WhyDropped,
};
pub(crate) use record::kept_here;
pub use record::{with_kept, Files};
pub use sluice_seams::{ActCame, ActKind, ActResult, OpenAct};
pub use sluice_seams::{Brought, Printed};
pub use sluice_seams::{Own, Pushing, StoreRefused, Tries};
pub use things::BranchKey;
pub use wire::output_digest;
pub(crate) use wire::{event_id, pool_claim, run_ref as run_of_id, PREVIEW};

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
    /// The repository, by the name that its drive registers.
    pub repository: String,
    /// The folder where that host keeps what a failed run printed.
    pub outputs: String,
}

/// A branch as its events give it, read for one turn.
#[derive(Clone, Debug)]
pub struct Branch {
    /// The branch's records, with what this process knows of its own lead.
    pub line: Line,
    /// The turn it was read for.
    pub turn: Turn,
    /// The branch's last events of this computer that changed nothing, by
    /// their ids.
    pub passed_over: Vec<String>,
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
    /// To ask for the branch's own list of checks at its newest merge.
    AskList(asks::AskList),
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
    /// To let the branch stand at a revision that lacks its last landing.
    Accept(facts::Accept),
    /// To say that sluice made the branch.
    Made(facts::Made),
    /// To say that sluice removed the branch, which was at this commit.
    Removed(Option<sluice_seams::Rev>),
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
                | Request::AskList(_)
                | Request::OpenAsked(_)
                | Request::AsksStepped(_)
                | Request::FollowAsked
                | Request::DropTakes(_)
                | Request::Begin(_)
                | Request::Made(_)
                | Request::Removed(_)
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
    /// The events, in order.
    pub events: Vec<Event>,
    /// The files that they name.
    pub brought: Brought,
    /// They were decided while a push of the open landing was out.
    pub push_out: bool,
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
    /// It changes the submission of this number, of which no event says an
    /// id, so no event can say it.
    Unnamed(u64),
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
            Refusal::Unnamed(number) => {
                write!(
                    f,
                    "no event names #{number}, so none can say what happens to it"
                )
            }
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

/// One event of a decision, all of whose events are written, or none.
#[derive(Clone, Debug)]
pub struct Decided {
    /// The event.
    pub event: Event,
    /// The id of the store's copy that it is written to.
    pub client: String,
    /// What the whole decision changes, in the words of the branch's facts,
    /// with its first event.
    pub changes: Vec<Change>,
    /// The files that the decision's events name, with its first event.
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
        thing: &BranchKey,
        branch: &Branch,
        message: &Message<Machine>,
    ) -> Result<Decision<Machine>, Refusal> {
        let mut draft = Draft::of(thing, branch);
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
                    Request::Listing(_) => {}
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
                    Request::AskList(ask) => asks::ask_list(&mut draft, ask)?,
                    Request::OpenAsked(open) => asks::open_asked(&mut draft, open)?,
                    Request::AsksStepped(stepped) => {
                        asks::asks_stepped(&mut draft, stepped);
                    }
                    Request::Take(take) => takes::take(&mut draft, take),
                    Request::DropTakes(base) => takes::drop_takes(&mut draft, base),
                    Request::NotDelivered(outcome) => {
                        facts::not_delivered(&mut draft, outcome);
                    }
                    // What is so on this computer alone is no event of the
                    // branch ([`on_host`]).
                    Request::ReadRefused(_) | Request::ReadAgain(_) => {}
                    Request::Commit(_) => {}
                    Request::Begin(begin) => act::begin(&mut draft, begin),
                    Request::TakeLead { above } => {
                        facts::take_lead(&mut draft, *above);
                    }
                    Request::Accept(accept) => facts::accept(&mut draft, accept)?,
                    Request::Made(made) => facts::made(&mut draft, made),
                    Request::Removed(at) => facts::removed(&mut draft, at),
                    Request::Copied(_)
                    | Request::Protected(_)
                    | Request::Released(_)
                    | Request::ReleaseKept(..) => {}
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
            // Whoever waits for a place in the order is woken by it. The lead
            // reads nothing of the remote again for it.
            Message::Unfinished(_) | Message::Stored(_) | Message::EventsConfirmed => {}
        }
        draft.decision()
    }

    fn unfinished(&self, branch: &Branch) -> Vec<Act<Job>> {
        let open = &branch.line.doc.open_acts;
        open.iter().map(act::act_of).collect()
    }

    fn still_wait(&self, branch: &mut Branch, waiting: Vec<Decided>) {
        branch.line.own.waiting = waiting.into_iter().map(|decided| decided.event).collect();
    }
}

/// The decision that writes `commit`, the request `id`.
fn committed(branch: &Branch, id: &str, commit: &Commit) -> Result<Decision<Machine>, Refusal> {
    let passed = |event: &Event| {
        let id = log::id_of(event);
        id.is_some_and(|id| branch.passed_over.iter().any(|passed| passed == id))
    };
    // A push went out since they were decided, and what cancels its landing
    // waits for its end.
    let cancels = |e: &Event| matches!(e, Event::LandingCancelled(_));
    let late = !commit.push_out && branch.line.own.push == Pushing::Out;
    if commit.read_at.is_some_and(|at| at != branch.line.version)
        || commit.events.iter().any(passed)
        || (late && commit.events.iter().any(cancels))
    {
        return Err(Refusal::ReadAgain);
    }
    let of = Of {
        client: &branch.turn.client,
        cause: Some(id),
        changes: Vec::new(),
        brought: commit.brought.clone(),
    };
    Ok(decision_of(&branch.line, of, commit.events.clone()))
}

/// What a decision's events have in common.
struct Of<'a> {
    client: &'a str,
    cause: Option<&'a str>,
    changes: Vec<Change>,
    brought: Brought,
}

/// The decision that writes `events` of the branch `line`, each with the act
/// that it begins.
fn decision_of(line: &Line, mut of: Of<'_>, events: Vec<Event>) -> Decision<Machine> {
    log::results::keep_unmeasured(&mut of.brought, line, &events, &of.changes);
    let begins = |event: &Event| matches!(event, Event::ExternalCallStarted(_));
    let after = events.iter().any(begins).then(|| {
        let mut after = line.clone();
        log::read_own(&mut after, &events, of.client, &of.brought, None);
        after
    });
    let mut first = Some((of.changes, of.brought));
    let mut decision = Decision::new();
    for event in events {
        let begun = match (&event, &after) {
            (Event::ExternalCallStarted(e), Some(after)) => {
                let mut open = after.doc.open_acts.iter();
                open.find(|act| act.id == e.call_id).map(act::act_of)
            }
            _ => None,
        };
        let (changes, brought) = first.take().unwrap_or_default();
        let decided = Decided {
            event,
            client: of.client.into(),
            changes,
            brought,
            cause: of.cause.map(Into::into),
        };
        decision = match begun {
            Some(act) => decision.begin(decided, act),
            None => decision.write(decided),
        };
    }
    decision
}

/// A decision while it is made: the branch with each change so far in it,
/// so that a later part of one decision reads what an earlier part changed.
struct Draft {
    /// The branch as it was read.
    before: Line,
    line: Line,
    turn: Turn,
    /// The branch is on a remote, and not on this computer alone.
    on_remote: bool,
    changes: Vec<Change>,
    /// The same changes, read into the line one by one.
    said: wire::Said,
    reading: record::Reading,
    /// The acts that change nothing outside, and that no event begins.
    reads: Vec<Act<Job>>,
    /// The id of the request that is decided.
    cause: Option<String>,
    /// The store's words for what was left out of the decision, since it
    /// refused an event of it ([`Draft::apart`]).
    waits: Option<String>,
}

/// What `request` changes of `branch` on this computer alone; none for a
/// request of the branch itself, which [`Machine`] decides. No event of the
/// branch says it, so a decision of the function could not give it.
pub(crate) fn on_host(
    thing: &BranchKey,
    branch: &Branch,
    message: &Message<Machine>,
) -> Option<Vec<Change>> {
    let Message::Request { request, .. } = message else {
        return None;
    };
    let mut draft = Draft::of(thing, branch);
    match request {
        Request::ReadRefused(read) => draft.change(Change::ReadRefused(read.clone())),
        Request::ReadAgain(read) => draft.change(Change::ReadAgain(read.clone())),
        Request::Listing(listing) => holds::listing(&mut draft, listing),
        Request::Copied(copied) => facts::copied(&mut draft, copied),
        Request::Protected(write) => facts::protected(&mut draft, write),
        Request::Released(released) => facts::released(&mut draft, released),
        Request::ReleaseKept(place, kept) => facts::release_kept(&mut draft, place, kept),
        _ => return None,
    }
    Some(draft.changes)
}

impl Draft {
    fn of(thing: &BranchKey, branch: &Branch) -> Draft {
        Draft {
            before: branch.line.clone(),
            line: branch.line.clone(),
            turn: branch.turn.clone(),
            on_remote: thing.owner.is_none(),
            changes: Vec::new(),
            said: wire::Said::kept_in(&branch.turn.outputs),
            reading: record::Reading::default(),
            reads: Vec::new(),
            cause: None,
            waits: None,
        }
    }

    /// Whether this process's own push of the open landing is on its way.
    fn pushes(&self) -> bool {
        self.line.own.push == Pushing::Out
    }

    /// Whether the branch's events are named.
    fn named(&self) -> bool {
        true
    }

    /// Only the lead decides for the branch, and only once its take of the
    /// lead has its place in the order
    /// (`only-a-branchs-lead-decides-for-the-branch@14ac211cb757`).
    fn decides(&self) -> Result<(), Refusal> {
        if !self.leads() {
            return Err(Refusal::NotLead);
        }
        let own = &self.line.own;
        let took = |event: &Event| matches!(event, Event::LeadAcquired(_));
        match own.waiting.iter().any(took) {
            true => Err(Refusal::Unordered),
            false if !own.moved => Err(Refusal::NotMoved),
            false => Ok(()),
        }
    }

    /// Refuses a decision on one of `combinations` while what this host says
    /// of a run of it has no place in the order: another end can come first.
    fn ordered(&self, combinations: &[&str]) -> Result<(), Refusal> {
        let of = log::combinations_of(&self.line, &self.line.own.waiting);
        match combinations.iter().any(|id| of.contains(*id)) {
            true => Err(Refusal::Unordered),
            false => Ok(()),
        }
    }

    /// Whether this process leads the branch, in a term that it took itself.
    fn leads(&self) -> bool {
        let named = &self.line.doc.named;
        let term = self.line.own.term;
        term.is_some_and(|term| named.leads(&self.turn.client, term))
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

    /// The events that say each change.
    fn events(&self) -> Result<Vec<Event>, Refusal> {
        let of = log::write::Decision {
            turn: &self.turn,
            cause: self.cause.as_deref(),
            has_remote: self.on_remote,
            id_of: &|number| self.before.id_of(number),
        };
        log::write::events(&self.before, of, &self.changes)
    }

    /// The store's words where one of `events` says again what it refused, and
    /// the wait for that goes on.
    fn withheld(&self, events: &[Event]) -> Option<&str> {
        let around = log::held::Around {
            before: &self.before,
            after: &self.line,
            said: events,
        };
        let mut refused = log::held::refused_now(&self.before, &self.turn.at);
        let waits = refused.find(|r| events.iter().any(|event| around.is(r, event)))?;
        Some(&waits.words)
    }

    /// Makes the changes of one thing apart from those of the others in this
    /// decision: where the store refused an event of them and that waits, none
    /// of them is made, and the decision goes on.
    fn apart(&mut self, make: impl FnOnce(&mut Draft)) {
        if self.before.own.refused.is_empty() {
            return make(self);
        }
        let (line, said, reading) = (self.line.clone(), self.said.clone(), self.reading.clone());
        let (changes, reads) = (self.changes.len(), self.reads.len());
        make(self);
        let words = match self.events() {
            Ok(events) => self.withheld(&events).map(str::to_string),
            // The whole decision is refused for it.
            Err(_) => None,
        };
        if words.is_some() {
            (self.line, self.said, self.reading) = (line, said, reading);
            self.changes.truncate(changes);
            self.reads.truncate(reads);
            self.waits = words;
        }
    }

    /// The decision: an event for each thing that happened, or none where
    /// nothing changed, and the acts it asks for.
    /// A decision that says again what the store refused waits.
    fn decision(self) -> Result<Decision<Machine>, Refusal> {
        let mut events = self.events()?;
        let waits = self.withheld(&events).or(self.waits.as_deref());
        if let Some(words) = waits {
            // What somebody asked for stands without what the lead decides
            // beside it.
            let whole = self.withheld(&events).is_some();
            if whole {
                events.retain(log::held::is_asked);
            }
            if events.is_empty() && (whole || self.reads.is_empty()) {
                return Err(Refusal::Refused(words.into()));
            }
        }
        let of = Of {
            client: &self.turn.client,
            cause: self.cause.as_deref(),
            changes: self.changes,
            brought: self.said.files,
        };
        let decision = decision_of(&self.before, of, events);
        Ok(self.reads.into_iter().fold(decision, Decision::read))
    }
}
