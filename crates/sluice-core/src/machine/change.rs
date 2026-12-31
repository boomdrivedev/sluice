//! The closed list of what an event of a branch can change. A decision is
//! one event with a list of these, each in the words of the branch's facts,
//! and [`super::record::apply`] is the one place that says what each does.

use std::collections::BTreeMap;

use sluice_seams::{
    ActCame, Contested, CoveringVerdict, Enforced, NotRun, OpenAct, Rev, RunDetail, RunHandle,
    SignedRun, StartFailed, Submitter, TaskResult,
};

use super::facts::ReadFact;
use crate::policy::{Policy, Promotion};
use crate::records::{
    AskedCheck, CandidateState, Ended, FailedTask, HeldEntry, LandingCommitRecord, LandingIntent,
    LostRun, RefusedWrite, SystemRun, UnprovenKey,
};
use crate::told::Words;

/// A run of a combination, or of the checks asked for at a landed revision:
/// what owns it, by its id, and the run's place in the owner's list.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunRef {
    /// The combination's id, or the ask's.
    pub owner: String,
    /// The run's place among the owner's runs, from 0.
    pub run: usize,
}

/// A submission as its submit makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSubmission {
    /// Its number.
    pub submission: u64,
    /// Its id, which no other submission in the world has.
    pub id: String,
    /// The launch that its work belongs to; none for work without one.
    pub launch: Option<String>,
    /// The number of the launch's lease that it was submitted under.
    pub lease: Option<u64>,
    /// The number of that launch's first event in Flume's log, the same under each of its leases.
    pub launch_event: Option<u64>,
    /// The head it submits.
    pub head: Rev,
    /// Its work, its agent and where it was submitted.
    pub from: Submitter,
    /// How many times its work was submitted, this one with them.
    pub attempt: u32,
    /// The submissions that it lands after.
    pub after: Vec<u64>,
    /// Its priority, higher first.
    pub priority: i64,
    /// Its submitter's words for what lands.
    pub subject: Option<String>,
    /// The first number of the submit's heads, where it named several.
    pub group: Option<u64>,
    /// The trace context that its submit was started under.
    pub trace: Option<String>,
    /// The trace context of its own span.
    pub span: Option<String>,
    /// The drive that its work belongs to, where its submit named one.
    pub drive: Option<String>,
    /// The branch whose landing it takes in; none where it brings work.
    pub takes: Option<String>,
}

/// The hold of a run that is taken, and by whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// The run's place among its owner's runs.
    pub run: usize,
    /// The host.
    pub by: String,
}

/// What the reading of a run's report said beside the outcome of each check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunRead {
    /// The run passed.
    pub passed: bool,
    /// How many tasks it ran.
    pub ran: usize,
    /// How many tasks it replayed.
    pub replayed: usize,
    /// What its replays saved, in milliseconds.
    pub saved_ms: u64,
    /// What ran it, where that is known.
    pub executor: Option<Box<Enforced>>,
    /// What its runner said of it.
    pub detail: Option<Box<Detail>>,
    /// Each check that passed by passing over quarantined tests, with them.
    pub quarantined: Vec<(String, Vec<String>)>,
    /// Why the list of quarantined tests could not be read.
    pub quarantine_unread: Option<String>,
    /// Each replay that no counted pass proves.
    pub unproven: Vec<UnprovenKey>,
    /// Each check whose result the gate does not count.
    pub uncounted: Vec<String>,
    /// What was read of single checks beside their outcomes.
    pub checks: BTreeMap<String, CheckRead>,
}

/// What was read of one check of a run beside its outcome.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckRead {
    /// Its quarantined tests that passed on their first try.
    pub quarantined_passed: Vec<String>,
    /// Its quarantined tests that failed, whether or not a retry passed.
    pub quarantined_failed: Vec<String>,
    /// The file that its key names and that the tree does not hold.
    pub lacks: Option<String>,
    /// Its host kept no proof of its pass: the key of the record that is
    /// missing, or nothing where none is named.
    pub unkept: Option<String>,
}

/// What a runner said of a run, and what its executor refused it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    /// The system that it ran on.
    pub system: Option<String>,
    /// The runner's own words and figures.
    pub said: RunDetail,
    /// The checks that the runner keeps out of its CI mode.
    pub kept_out: Vec<String>,
    /// Why what the executor refused could not be read.
    pub refusals_unread: Option<String>,
    /// What the executor refused the run.
    pub refused: Option<String>,
}

impl Detail {
    /// Whether it says anything beside the system.
    pub fn says(&self) -> bool {
        !self.said.is_empty()
            || !self.kept_out.is_empty()
            || self.refusals_unread.is_some()
            || self.refused.is_some()
    }
}

/// Why a landing that was begun does not go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhyDropped {
    /// It was not pushed, or the forge refused it, and one of its submissions
    /// has left the queue or may not land any more.
    Left,
    /// The branch was found at another revision than the landing was decided
    /// on, or gone.
    Moved {
        /// What the branch held.
        found: Option<Rev>,
    },
    /// The branch stands where the landing was formed, and its commit is on
    /// a computer that does not lead any more, which stopped before it pushed
    /// it.
    Lost,
}

/// Why a combination is given up, with nobody blamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discard {
    /// One of its submissions left the queue.
    Left,
    /// One of its submissions waits for an approval.
    Approval,
    /// The queue holds its submissions in another order.
    Order,
    /// It does not merge with work that landed beside it.
    Unfit,
    /// The branch moved, and sluice did not move it.
    Moved,
    /// The branch asks for fewer checks than when its runs were planned, and
    /// not all of those were.
    Checks,
}

/// What must pass before work lands on each of a repository's branches, as a
/// revision of its default branch says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatesChanged {
    /// The revision.
    pub revision: Rev,
    pub gates: Gates,
}

/// The gates of a policy, as they are told.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gates {
    /// Each pattern of branch names, in the order that they are matched.
    pub patterns: Vec<GateOf>,
    /// Each platform that a required check of a pattern must pass on: the
    /// pattern, the check and the platform.
    pub platforms: Vec<(String, String, String)>,
}

/// The gate of the branches of one pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateOf {
    pub pattern: String,
    pub checks: Vec<String>,
    pub policy: Promotion,
    /// How many approvals a manual gate counts.
    pub approvals: usize,
    pub approvers: Vec<String>,
}

impl Gates {
    pub fn of(policy: &Policy) -> Gates {
        let patterns = policy.branches.iter().map(|(pattern, rules)| GateOf {
            pattern: pattern.clone(),
            checks: rules.require.clone(),
            policy: rules.policy,
            approvals: rules.approvals,
            approvers: rules.approvers.clone(),
        });
        let platforms = policy.branches.iter().flat_map(|(pattern, rules)| {
            rules.require.iter().flat_map(move |check| {
                let on = rules.systems_of(check).iter();
                on.map(move |system| (pattern.clone(), check.clone(), system.clone()))
            })
        });
        Gates {
            patterns: patterns.collect(),
            platforms: platforms.collect(),
        }
    }
}

/// One thing that an event changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The submissions of the repository are counted from this number on. The
    /// branch itself holds nothing of it.
    NumbersStarted {
        /// The number of the first one.
        first: u64,
    },
    /// A landing on the default branch changed what must pass before work
    /// lands on the repository's branches. Every decision reads the file
    /// itself, so the branch holds nothing of it.
    GatesChanged(Box<GatesChanged>),
    /// A head came into the queue.
    Submitted(Box<NewSubmission>),
    /// Somebody asked to take a submission out of the queue, which the lead
    /// answers.
    WithdrawalAsked {
        /// Its number.
        submission: u64,
        /// Who asked.
        by: String,
    },
    /// A submission left the queue unlanded.
    Withdrawn {
        /// Its number.
        submission: u64,
        /// Who withdrew it, or what did.
        by: String,
        /// The work that took it over, where a session handed it over.
        handed_over_to: Option<String>,
    },
    /// What a submission waits for, or its priority, is another.
    Amended {
        /// Its number.
        submission: u64,
        /// The submissions that it lands after.
        after: Vec<u64>,
        /// Its priority.
        priority: i64,
    },
    /// Somebody asked to change what a submission waits for, or its priority,
    /// which the lead answers.
    ReorderAsked {
        /// Its number.
        submission: u64,
        /// Who asked.
        by: String,
        /// The submissions that it is to land after, where that changes.
        after: Option<Vec<u64>>,
        /// Its priority, where that changes.
        priority: Option<i64>,
    },
    /// The first of those requests was refused.
    ReorderRefused {
        /// Its number.
        submission: u64,
        /// Why.
        why: Words,
    },
    /// A submission does not merge with what stands before it.
    Conflicted {
        /// Its number.
        submission: u64,
        /// The files that both changed.
        paths: Vec<String>,
        /// The submissions that it meets.
        with: Vec<Contested>,
    },
    /// A combination was formed.
    Combined {
        /// Its id.
        combination: String,
        /// The branch's revision that it stands on.
        on: Rev,
        /// Its own revision.
        revision: Rev,
        /// The submissions in it, in order.
        submissions: Vec<u64>,
        /// Whether its runs run every check that they hold.
        every_check: bool,
    },
    /// A combination is formed no more, and its runs with it.
    CombinationDropped {
        /// Its id.
        combination: String,
        /// Why.
        why: Discard,
    },
    /// The runs of a combination were opened, and it is under test.
    TestBegan {
        /// Its id.
        combination: String,
        /// Whether its runs run every check that they hold.
        every_check: bool,
        /// The runs, in order.
        runs: Vec<SystemRun>,
        /// The one that the deciding host takes in the same write.
        taken: Option<Taken>,
    },
    /// A combination that passed is under test again, since the gate asks
    /// for a check that its runs do not hold.
    TestedAgain {
        /// Its id.
        combination: String,
    },
    /// The checks of the gate that a combination drops with their tasks,
    /// and of which no result is asked for.
    NotAsked {
        /// Its id.
        combination: String,
        /// The checks.
        checks: Vec<String>,
    },
    /// What a combination changes could not be read, so its runs run every
    /// check that they hold.
    EveryCheck {
        /// Its id.
        combination: String,
    },
    /// A combination or an ask got one more run.
    RunOpened {
        /// What owns it.
        owner: String,
        /// The run.
        opened: Box<SystemRun>,
    },
    /// Checks of an open run pass with nothing run, since the combination
    /// changes nothing that they read. The changes after this one say it of
    /// the run.
    ChecksSkipped {
        /// The run.
        run: RunRef,
        /// The checks.
        checks: Vec<String>,
    },
    /// An open run holds fewer checks: the rest are another run's.
    RunNarrowed {
        /// The run.
        run: RunRef,
        /// The checks that it keeps.
        checks: Vec<String>,
    },
    /// A host or a pool's job took a run.
    RunClaimed {
        /// The run.
        run: RunRef,
        /// The host, or `pool/<pool>/<n>-<revision>`.
        by: String,
        /// The place that the run is made in; none for a pool's.
        place: Option<String>,
    },
    /// A pool's job was started for a run.
    RunDispatched {
        /// The run.
        run: RunRef,
        /// The forge's words, where it gave no answer that could be read.
        unanswered: Option<String>,
    },
    /// The checks of a run began.
    RunStarted {
        /// The run.
        run: RunRef,
        /// What the runner knows it by, for a run of a host.
        handle: Option<RunHandle>,
        /// When they began, by the run's own record.
        since: String,
    },
    /// A run ended.
    RunEnded {
        /// The run.
        run: RunRef,
        /// Its end.
        ended: Box<Ended>,
        /// Its checks that failed, with why.
        failed: Vec<FailedTask>,
        /// What it printed, where it failed.
        output: Option<super::Printed>,
        /// Its place is still to be let go. A run with none left closes as
        /// it ends.
        left: bool,
        /// What the reading of its report said, where it gave one.
        read: Option<Box<RunRead>>,
        /// The page of the pool's job that ran it.
        page: Option<String>,
    },
    /// The result of a task in a run was recorded.
    ResultRecorded {
        /// What owns the run.
        owner: String,
        /// The result.
        result: Box<TaskResult>,
        /// What the run's executor held it to.
        executor: Box<Enforced>,
        /// The system that it ran on.
        system: Option<String>,
        /// Who signed it, on a branch whose gate reads signed results.
        signer: Option<String>,
    },
    /// The results of a run were signed.
    ResultSigned {
        /// The run.
        run: RunRef,
        /// The signed results.
        signed: Box<SignedRun>,
    },
    /// Passes of a run have no outcome, since the host that ran it kept no
    /// proof of them.
    ProofMissing {
        /// The host.
        host: String,
        /// Each pass, with why.
        unkept: Vec<NotRun>,
    },
    /// The host kept the proof of a run again.
    ProofKept {
        /// The host.
        host: String,
    },
    /// A run could not start: the queue's own fault, and nobody's work.
    StartFailed {
        /// The run.
        run: RunRef,
        /// The host, or `pool/<pool>`.
        host: String,
        /// The step that failed, with its words.
        failed: StartFailed,
    },
    /// The host or the pool started a run again.
    StartedAgain {
        /// The host, or `pool/<pool>`.
        host: String,
        /// The run's system.
        system: Option<String>,
    },
    /// What a run gave was lost, and with which checks not run.
    RunLost {
        /// The run.
        run: RunRef,
        /// The host that held it, its system and what it did not run.
        lost: LostRun,
        /// It counts toward the runs in a row that left a check with no
        /// outcome. One that never began does not.
        counts: bool,
    },
    /// The holder of a run showed no sign of life for the bound.
    ClaimLapsed {
        /// The run.
        run: RunRef,
        /// The host or the pool's job.
        host: String,
    },
    /// Nothing of an ended run is left to do.
    RunClosed {
        /// The run.
        run: RunRef,
    },
    /// Whether a host or a pool that lives may take an open run.
    RunUnplaceable {
        /// The run.
        run: RunRef,
        /// None may.
        none: bool,
    },
    /// A host turned a run down.
    RunDeclined {
        /// The run.
        run: RunRef,
        /// The host.
        host: String,
        /// What it lacks.
        why: Words,
    },
    /// A combination has its verdict.
    Judged(Box<Judged>),
    /// No signed result bears out passes of a combination, which are read
    /// failed.
    PassUnsigned {
        /// Its id.
        combination: String,
        /// Each of those checks, with why.
        failed: Vec<FailedTask>,
        /// How many combinations were tested at once.
        window: usize,
    },
    /// The end of a run is read as another: by the host that read the tree a
    /// pool's job refused, or since the branch holds on what a check of it
    /// lacks.
    EndReadAgain {
        /// The run.
        run: RunRef,
        /// Its end.
        ended: Box<Ended>,
    },
    /// The deciding host could not read something of the branch.
    ReadRefused(ReadFact),
    /// The deciding host reads it again.
    ReadAgain(ReadFact),
    /// A host could not start the runner that lists a tree's tasks: nobody's
    /// work, and no run was tried.
    TasksUnread {
        /// The host.
        host: String,
        /// The step that failed, with its words.
        failed: StartFailed,
    },
    /// The host listed a tree's tasks again.
    TasksRead {
        /// The host.
        host: String,
    },
    /// A submission is sent back for a failed combination.
    Blamed {
        /// Its number.
        submission: u64,
        /// The combination's id.
        combination: String,
    },
    /// A landing was decided, before the branch moves.
    LandingStarted(Box<LandingIntent>),
    /// The forge refused a landing with the branch where it expected it.
    LandingRefused {
        /// The forge's words.
        words: Words,
    },
    /// A landing that was decided does not go on.
    LandingDropped(WhyDropped),
    /// The branch holds the work of submissions, by a landing of its own.
    Landed(Box<Landed>),
    /// The branch held the work of submissions already, by another queue's
    /// landing or a push by hand
    /// (`a-landing-stands-once-the-branch-holds-its-work`).
    FoundLanded {
        /// The submissions.
        submissions: Vec<u64>,
        /// The commit that landed them.
        to: Rev,
    },
    /// The branch was found at a revision that sluice did not move it to.
    BranchMoved {
        /// What it held.
        from: Option<Rev>,
        /// What it holds.
        to: Rev,
    },
    /// The branch was read at a revision that lacks its last landing.
    BranchHeld {
        /// What was read.
        read: Rev,
        /// The landing.
        lacks: Rev,
    },
    /// The branch holds its last landing again.
    BranchReleased,
    /// A person asked to go on without the last landing, which the lead
    /// answers.
    AcceptAsked {
        /// The revision.
        revision: Rev,
        /// The landing it lacks.
        lacked: Rev,
        /// Who asked.
        by: String,
    },
    /// Sluice deleted the branch.
    BranchDeleted {
        /// Its last commit; none where it was gone already.
        revision: Option<Rev>,
    },
    /// A person accepted a revision that lacks the last landing.
    BranchAccepted {
        /// The revision.
        revision: Rev,
        /// The landing it lacks.
        lacked: Rev,
    },
    /// A check's key names a file that the tree does not hold.
    KeyHeld {
        /// The check.
        check: String,
        /// The file.
        file: String,
        /// Why.
        why: Words,
        /// The combination that found it.
        combination: Rev,
        /// The branch's revision that the combination was formed on, which a
        /// mend is compared with. The branch may have moved since.
        on: Rev,
        /// The submissions that wait.
        submissions: Vec<u64>,
    },
    /// That wait ended, at a revision that changes the check's inputs or
    /// with nobody left to wait.
    KeyHoldEnded {
        /// The check.
        check: String,
        /// The revision.
        revision: Option<Rev>,
    },
    /// More submissions wait for the hold on a key.
    KeyHoldJoined {
        /// The submissions.
        submissions: Vec<u64>,
    },
    /// The branch requires checks that no task of its own tree gives.
    GateHeld {
        /// The checks and the keys.
        entries: Vec<HeldEntry>,
        /// The combination that found them.
        combination: Rev,
        /// The submissions that wait.
        submissions: Vec<u64>,
    },
    /// That wait is for other checks, or of other submissions.
    GateHoldChanged {
        /// The branch's revision that they were read at.
        at: Rev,
        /// The checks and the keys.
        entries: Vec<HeldEntry>,
        /// The submissions that wait.
        submissions: Vec<u64>,
    },
    /// That wait ended.
    GateHoldEnded {
        /// The checks and the keys.
        entries: Vec<HeldEntry>,
        /// The revision that mends them, where one does.
        revision: Option<Rev>,
    },
    /// An act outside the queue is to begin.
    ActStarted(OpenAct),
    /// It ended.
    ActEnded {
        /// Its id.
        act: String,
        /// What it came to.
        came: ActCame,
    },
    /// A host leads the branch.
    LeadTaken {
        /// The host.
        host: String,
        /// The count of the take.
        take: u64,
    },
    /// Sluice made the branch.
    BranchCreated {
        /// The branch that it was made from.
        from: String,
        /// The revision that it was made at.
        at: Rev,
    },
    /// Sluice moved the branch aside, with every commit on it.
    BranchSetAside {
        /// The ref where it stands, by its full name.
        to: String,
    },
    /// A host's own copy of the branch lacks the last landing.
    CopyBehind {
        /// The host.
        host: String,
        /// What the copy holds.
        holds: Option<Rev>,
        /// The landing.
        lacks: Rev,
        /// Why.
        why: String,
    },
    /// That copy holds the last landing again.
    CopyLevelled {
        /// The host.
        host: String,
        /// What the copy holds.
        holds: Rev,
    },
    /// The protection refused a write on a host.
    WriteRefused {
        /// Its cause, with this write counted.
        cause: RefusedWrite,
        /// The command, as Git ran it.
        by: String,
    },
    /// A cause of refused writes stands no more.
    WriteRefusalEnded {
        /// The cause.
        cause: RefusedWrite,
    },
    /// A place was let go.
    PlaceReleased {
        /// Its working copy was gone.
        gone: bool,
        /// The place.
        place: String,
        /// The worktree that it was of, for a session's.
        worktree: Option<String>,
        /// Its release ran.
        ran: bool,
        /// What failed of the release of one whose working copy was gone.
        failed: Option<String>,
        /// What the operator accepted, where a person let it go.
        forced: Option<String>,
        /// Who let it go by hand; none where sluice did it by itself.
        by: Option<String>,
    },
    /// The release of a place failed.
    ReleaseFailed {
        /// The host that holds it.
        host: String,
        /// The place.
        place: String,
        /// What failed.
        failed: String,
        /// How many tries failed so far.
        tries: u32,
        /// It is tried no more, and held.
        stopped: bool,
    },
    /// No carrier took the notice of an outcome.
    OutcomeNotDelivered {
        /// The submission.
        submission: u64,
        /// The outcome's key, `<n>:<outcome>`.
        key: String,
        /// The carrier's words.
        why: String,
    },
    /// Places are to be let go.
    ReleaseDecided {
        /// The places.
        places: Vec<String>,
    },
    /// Checks were asked for at a landed revision.
    ChecksAsked {
        /// The ask's id.
        ask: String,
        /// The revision.
        revision: Rev,
        /// Whether it was asked for with `--again`.
        again: bool,
        /// The checks asked for now, each marked with who asks: the branch's
        /// own list, or somebody else.
        checks: Vec<AskedCheck>,
    },
    /// The runs that an ask wants are opened, and it wants no more.
    AskOpened {
        /// The ask's id.
        ask: String,
    },
    /// The last step for an ask failed, or no longer does.
    AskFailed {
        /// The ask's id.
        ask: String,
        /// Why; none once a step went on.
        error: Option<Words>,
    },
}

/// A landing of the branch's own, as the branch holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    /// The landing as it was decided.
    pub commits: Vec<LandingCommitRecord>,
    /// The branch's revision that it moved from.
    pub from: Rev,
    /// The branch's revision that holds it.
    pub to: Rev,
    /// It landed beside the chain, with nothing run.
    pub beside: bool,
    /// The verdict that covers the branch from here on.
    pub covering: Option<CoveringVerdict>,
}

/// A combination's verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    /// The combination's id.
    pub combination: String,
    /// The verdict.
    pub result: CandidateState,
    /// What failed, whole: each check of the run that this verdict is of, or
    /// the settings check.
    pub failed: Vec<FailedTask>,
    /// How many combinations are tested at once from here on.
    pub window: usize,
    /// It did not pass since no host can take a run of it.
    pub no_host: bool,
}
