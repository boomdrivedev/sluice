//! The forms of a decision that the function keeps in memory: each change with
//! the plain values that it names. No store and no file holds one. The events
//! of the store are apart from them, in [`super::log`].

/// A plain value under a name of its own, so that no two kinds are mistaken
/// for each other.
macro_rules! plain {
    ($($(#[$doc:meta])* $name:ident($inner:ty);)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug)]
        pub struct $name(pub $inner);

        impl std::ops::Deref for $name {
            type Target = $inner;

            fn deref(&self) -> &$inner {
                &self.0
            }
        }
    )*};
}

plain! {
    /// The address of a page, which begins with https://, or null.
    AddressOrNone(Option<String>);
    /// An agent, by its own name or by the name of its branch.
    Agent(String);
    /// A base branch at a commit, which a take merges into a branch that follows it, or null.
    BaseCommitOrNone(Option<BaseCommitOrNoneInner>);
    /// True or false.
    Bool(bool);
    /// A branch, by its name in git.
    Branch(String);
    /// A branch, by its name in git, or null.
    BranchOrNone(Option<String>);
    /// A check or a task, by the name that the branch's gate gives it.
    Check(String);
    /// A check or a task, by the name that the branch's gate gives it, or null.
    CheckOrNone(Option<String>);
    /// A whole number from 0.
    Count(i64);
    /// A whole number from 0, or null.
    CountOrNone(Option<i64>);
    /// The verdict that covers the revision that work lands on beside the queue, or null.
    CoveringOrNone(Option<CoveringOrNoneInner>);
    /// What the runner said of the whole run, or null.
    DetailOrNone(Option<DetailOrNoneInner>);
    /// The SHA-256 of a file, as 64 hexadecimal digits.
    Digest(String);
    /// A file by its digest. It is on the disk of the host that it names, or null.
    FileOrNone(Option<FileOrNoneInner>);
    /// A key that holds a pass and a fail, or null.
    FlakyOrNone(Option<FlakyOrNoneInner>);
    /// An id that sluice makes: of a combination, a run, an act, an ask or a store's client.
    Id(String);
    /// An id that sluice makes: of a combination, a run, an act, an ask or a store's client, or null.
    IdOrNone(Option<String>);
    /// A check's key: the task runner's hash of its inputs.
    Key(String);
    /// A check's key: the task runner's hash of its inputs, or null.
    KeyOrNone(Option<String>);
    /// A name on one line that does not begin with /, so no absolute path is one.
    Name(String);
    /// A name on one line that does not begin with /, so no absolute path is one, or null.
    NameOrNone(Option<String>);
    /// A path in the repository, relative to its top.
    Path(String);
    /// A priority: a higher number lands sooner.
    Priority(i64);
    /// A ref, by its full name in git.
    Ref(String);
    /// A ref, by its full name in git, or null.
    RefOrNone(Option<String>);
    /// A commit, by its full id.
    Revision(String);
    /// A commit, by its full id, or null.
    RevisionOrNone(Option<String>);
    /// Words that a person reads of one check. Longer words are cut, and end with the count of the characters left out.
    ShortWords(String);
    /// Words that a person reads of one check. Longer words are cut, and end with the count of the characters left out, or null.
    ShortWordsOrNone(Option<String>);
    /// A submission, by its number.
    Submission(i64);
    /// What an act acts on, whole, on one line. A longer one is refused, and never cut.
    Target(String);
    /// A time, by RFC 3339 with its offset, as the writer's clock read it.
    Time(String);
    /// A time, by RFC 3339 with its offset, as the writer's clock read it, or null.
    TimeOrNone(Option<String>);
    /// Words that name what lands, on one line. Longer words are cut, and end with the count of the characters left out, or null.
    TitleOrNone(Option<String>);
    /// Words that a person reads. Longer words are cut, and end with the count of the characters left out.
    Words(String);
    /// Words that a person reads. Longer words are cut, and end with the count of the characters left out, or null.
    WordsOrNone(Option<String>);
    /// The work submitted, as its driver names it: a branch, or pull/<n>.
    Work(String);
    /// The work submitted, as its driver names it: a branch, or pull/<n>, or null.
    WorkOrNone(Option<String>);
}

/// What an act outside the queue does.
#[derive(Clone, Debug)]
pub enum ActKind {
    PushRef,
    Dispatch,
    CheckRun,
    Comment,
    Report,
}

/// A check that was asked for.
#[derive(Clone, Debug)]
pub struct AskedCheck {
    /// The computer that asked.
    pub by: Name,
    /// The check, as it was asked for.
    pub check: Check,
    /// The branch's own list of checks after a merge asks for it.
    pub listed: Bool,
    /// Somebody else does.
    pub others: Bool,
    /// The tasks that the check means at the commit.
    pub tasks: Vec<Check>,
    /// A run is to be opened for it: no run holds it, and none answered it.
    pub wanted: Bool,
}

/// A base branch at a commit, which a take merges into a branch that follows it, or null.
#[derive(Clone, Debug)]
pub struct BaseCommitOrNoneInner {
    /// The base branch, which the branch follows.
    pub branch: Branch,
}

/// One named change.
#[derive(Clone, Debug)]
pub enum Change {
    /// Work was submitted to the branch.
    Submitted {
        /// The submissions that it lands after.
        after: Vec<Submission>,
        /// The agent that submitted it.
        agent: Agent,
        /// How many times its work was submitted to the branch, this time counted.
        attempt: Count,
        /// The drive that its work belongs to, as its submit named it, or null.
        drive: IdOrNone,
        /// The branch that a pull request was opened from, or null for work that no pull request holds.
        from_head: BranchOrNone,
        /// The group of submissions that it was submitted in, or null.
        group: IdOrNone,
        /// The commit that was submitted.
        head: Revision,
        /// The computer, by the name that its peers know it by.
        host: NameOrNone,
        /// Its priority.
        priority: Priority,
        /// The submitter's words for what lands, or null.
        subject: TitleOrNone,
        /// The submission, by its number.
        submission: Submission,
        /// When it was submitted.
        submitted_at: Time,
        /// The base branch and its commit, where sluice itself submitted the merge of a landing on the base into this branch, or null for every other work.
        takes: BaseCommitOrNone,
        /// The work, as its driver names it.
        work: Work,
    },
    /// A submission was withdrawn. A resubmission holds this change and Submitted in one event.
    Withdrawn {
        /// Who did it.
        by: Agent,
        /// The computer that the branch's intake was handed to, or null.
        handed_over_to: NameOrNone,
        /// The submission, by its number.
        submission: Submission,
    },
    /// The order of a submission was changed.
    Amended {
        /// The submissions that it lands after.
        after: Vec<Submission>,
        /// Its priority.
        priority: Priority,
        /// The submission, by its number.
        submission: Submission,
    },
    /// A submission does not merge onto the branch.
    Conflicted {
        /// The first paths that conflict.
        paths: Vec<Path>,
        /// The submission, by its number.
        submission: Submission,
        /// The submissions that it conflicts with.
        with: Vec<Submission>,
    },
    /// Submissions were combined for a test. The runs of one combination hold 200 checks together at most.
    Combined {
        /// The combination, by its id.
        combination: Id,
        /// No verdict covers the commit that it was formed on, so every required check has to run.
        every_check: Bool,
        /// The commit of the branch that it was formed on.
        on: Revision,
        /// The commit of the combination.
        revision: Revision,
        /// The submissions, in order.
        submissions: Vec<Submission>,
    },
    /// A combination is tested no more, and lands nothing.
    CombinationDropped {
        /// The combination, by its id.
        combination: Id,
    },
    /// One more run of a combination, or of an ask for checks, is to be done.
    RunOpened {
        /// The checks.
        checks: Vec<Check>,
        /// The run that this one follows, or null.
        follows: IdOrNone,
        /// The checks run again, and no result is replayed.
        no_replay: Bool,
        /// The run, by its id.
        run: Id,
        /// The system, by the name that the policy gives it, or null for any system.
        system: NameOrNone,
    },
    /// A computer or a pool's job took a run.
    RunClaimed {
        /// The computer, or the job of a pool as pool/<pool>/<n>.
        by: Name,
        /// The place that the run has, by its name, or null for a pool's job.
        place: RefOrNone,
        /// The run, by its id.
        run: Id,
    },
    /// The job of a pool was asked for a run.
    RunDispatched {
        /// When the job was asked for.
        dispatched_at: Time,
        /// The run, by its id.
        run: Id,
        /// The forge's words, where its answer to the dispatch could not be read, or null.
        unanswered: WordsOrNone,
    },
    /// The checks of a run started.
    RunStarted {
        /// The name of the checks that were started.
        handle: Ref,
        /// The run, by its id.
        run: Id,
        /// When the checks began, as the pool's job says it, else when it was decided.
        started_at: Time,
    },
    /// A run ended. The event holds the results of the run and its signed result too, and reads the run's claim alone, so only a lapse or another claim passes it over. A combination's checks that end with no run opened end under the id of the combination with `/dropped` or `/settings` behind it. The output is one JSON object: what the run printed, and what each failed check printed, by its name.
    RunEnded {
        /// What the runner said of the whole run, which no verdict reads, or null.
        detail: DetailOrNone,
        /// The required checks that the runner leaves out.
        kept_out: Vec<Check>,
        /// The checks whose results the runner never keeps.
        never_cached: Vec<Check>,
        /// Each check that the run was given, with its outcome. A tag stands as one of them, and beside it each of its tasks that failed or has no result.
        outcomes: Vec<CheckEnd>,
        /// What a failed run printed, or null.
        output: FileOrNone,
        /// The page of the pool's job, or null.
        page: AddressOrNone,
        /// Whether the run pushed its files, or null where it says nothing of it.
        pushed: Option<bool>,
        /// The run, by its id.
        run: Id,
        /// Its time limit ended it.
        timed_out: Bool,
        /// No computer that can take it was there before the time limit.
        untaken: Bool,
        /// Why it ended with checks undecided, or null.
        why: WordsOrNone,
    },
    /// A run ended with checks not run, and judged nothing.
    RunLost {
        /// It counts toward the runs in a row with no outcome. False only where the run never began.
        counts: Bool,
        /// The computer that lost it.
        host: Name,
        /// Each check that it left not run.
        not_run: Vec<NotRun>,
        /// The run, by its id.
        run: Id,
        /// The system that it ran on, or null where the policy names none.
        system: NameOrNone,
    },
    /// A claim of a run lapsed, since its holder showed no sign of life.
    ClaimLapsed {
        /// The computer whose claim lapsed.
        host: Name,
        /// The run, by its id.
        run: Id,
    },
    /// Nothing of a run is left to do.
    RunClosed {
        /// The run, by its id.
        run: Id,
    },
    /// No computer and no pool can take a run.
    RunUnplaceable {
        /// The run, by its id.
        run: Id,
    },
    /// A computer turned a run down for what the computer lacks.
    RunDeclined {
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// The run, by its id.
        run: Id,
        /// What it lacks.
        why: Words,
    },
    /// A check has a result. It stands in the event that ends the run, or, where the run has more than 200 results, in one before it.
    ResultRecorded {
        /// The check.
        check: Check,
        /// The computer that ran the check, or null for a replay.
        host: NameOrNone,
        /// The check's key.
        key: Key,
        /// Whether it ran or was replayed.
        kind: ResultKind,
        /// The check's result.
        outcome: Outcome,
        /// The system that it ran on, or null where the policy names none.
        system: NameOrNone,
        /// The report of its tests, or null where it has none.
        tests: FileOrNone,
    },
    /// A combination has its result. A required check stands in one of failed, unproven, uncounted and quarantined at most.
    Judged {
        /// The combination, by its id.
        combination: Id,
        /// The required checks that failed, or that have no result.
        failed: Vec<FailedCheck>,
        /// The result.
        result: CombinationResult,
        /// How many combinations the branch may test at once.
        window: Count,
    },
    /// A submission is the cause of a combination's failure, and goes back to its submitter.
    Blamed {
        /// The combination, by its id.
        combination: Id,
        /// The submission, by its number.
        submission: Submission,
    },
    /// A landing was decided, before the branch moves.
    LandingStarted {
        /// It lands beside the queue, with no check run.
        beside: Bool,
        /// The landing commits, in order.
        commits: Vec<Commit>,
        /// The verdict that covers the commit that it lands on, for a landing beside the queue, or null.
        covering: CoveringOrNone,
        /// The commit that it moves from.
        from: Revision,
        /// The commit that it moves to.
        to: Revision,
    },
    /// The remote refused the push of a landing.
    LandingRefused {
        /// What was said.
        words: Words,
    },
    /// A landing that was decided is not made.
    LandingDropped {
        /// The commit that the branch was found at, or null.
        found: RevisionOrNone,
    },
    /// Work is on the branch, as the branch in Git holds it.
    Landed {
        /// The landing commits, in order.
        commits: Vec<Commit>,
        /// How it landed.
        how: LandedHow,
    },
    /// The branch moved by a push that sluice did not make.
    BranchMoved {
        /// The commit that it moves from.
        from: Revision,
        /// The commit that it moves to.
        to: Revision,
    },
    /// The branch was made from another.
    BranchCreated {
        /// The branch that it was made from.
        made_from: Branch,
    },
    /// The branch of an ended group was moved aside in Git with each commit on it, so that a new branch can take its name. It ends the queue that the branch had.
    BranchSetAside {},
    /// The branch was read at a commit that lacks a landing that it must hold, so nothing lands on it.
    BranchHeld {
        /// The commit of the landing that is missing.
        lacks: Revision,
        /// The commit that the branch was read at.
        read: Revision,
    },
    /// A person accepted the branch at a commit that lacks a landing.
    BranchAccepted {
        /// The commit of the landing that it lacks.
        lacked: Revision,
        /// The commit that was accepted.
        revision: Revision,
    },
    /// The branch waits on a check, since its key or the branch's own settings name a file that is not there.
    KeyHeld {
        /// The check.
        check: Check,
        /// The combination that was refused, by its id, or null where none was formed.
        combination: IdOrNone,
        /// The file that is not there.
        file: Path,
        /// What lacks the file: the check's key, or the branch's own settings.
        of: HoldOf,
        /// The commit of the branch that the combination was formed on.
        revision: Revision,
        /// The submissions that wait.
        submissions: Vec<Submission>,
        /// Why.
        why: Words,
    },
    /// The branch waits no more on the file that a check's key or the branch's own settings lacked.
    KeyHoldEnded {
        /// The check.
        check: Check,
        /// What lacked the file: the check's key, or the branch's own settings.
        of: HoldOf,
        /// The commit of the branch at which it ended.
        revision: Revision,
    },
    /// A computer took the lead of the branch.
    LeadTaken {
        /// The client id of the computer's copy of the store.
        client: Id,
        /// The computer that took the lead.
        host: Name,
        /// How many times the lead of the branch was taken, this time counted.
        take: Count,
    },
    /// Places are to be released.
    ReleaseDecided {
        /// The places, by their names.
        places: Vec<Ref>,
    },
    /// A place was released.
    PlaceReleased {
        /// How the release failed, or null.
        failed: WordsOrNone,
        /// What failed last, where a person had the place freed in spite of it, or null.
        forced: WordsOrNone,
        /// The folder of the working copy was already gone when its release ran.
        gone: Bool,
        /// The place that sluice made, by its name.
        place: Ref,
        /// A release command was run.
        ran: Bool,
        /// The work that the place was made for, or null.
        worktree: WorkOrNone,
    },
    /// The release of a place failed.
    ReleaseFailed {
        /// What failed.
        failed: Words,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// The place that sluice made, by its name.
        place: Ref,
        /// It is tried no more.
        stopped: Bool,
        /// How many times it was tried.
        tries: Count,
    },
    /// A computer's copy of the branch was left behind a landing.
    CopyBehind {
        /// The commit that the copy holds, or null.
        holds: RevisionOrNone,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// The commit of the landing that is missing.
        lacks: Revision,
        /// Why the copy could not be moved.
        why: Words,
    },
    /// A computer's copy of the branch is level again.
    CopyLevelled {
        /// The commit that the copy holds, or null.
        holds: RevisionOrNone,
        /// The computer, by the name that its peers know it by.
        host: Name,
    },
    /// The protection of a branch refused a write.
    WriteRefused {
        /// The command that tried it.
        command: Words,
        /// When the first one was refused.
        first_at: Time,
        /// The commit that the ref held.
        from: Revision,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// When the last one was refused.
        last_at: Time,
        /// The ref.
        ref_: Ref,
        /// How many writes were refused.
        times: Count,
        /// The commit that the write would have set, or null for a deletion.
        to: RevisionOrNone,
    },
    /// The protection of a branch refuses a write no more.
    WriteRefusalEnded {
        /// The command that tried it.
        command: Words,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// The ref.
        ref_: Ref,
    },
    /// The runs of a computer kept no proof of their passes.
    ProofMissing {
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// How many of its runs it touched.
        runs: Count,
        /// Since when.
        since_at: Time,
        /// Why.
        why: Words,
    },
    /// The runs of a computer keep proof of their passes again.
    ProofKept {
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// How many of its runs it touched.
        runs: Count,
        /// Since when.
        since_at: Time,
        /// Why.
        why: Words,
    },
    /// The runs of a computer could not start.
    StartFailed {
        /// They were runs of an ask for checks.
        asked: Bool,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// The step that failed.
        step: Name,
        /// The system whose runs could not start, or null where the policy names none.
        system: NameOrNone,
        /// What was said.
        words: Words,
    },
    /// The runs of a computer start again.
    StartedAgain {
        /// They were runs of an ask for checks.
        asked: Bool,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// The system whose runs could not start, or null where the policy names none.
        system: NameOrNone,
    },
    /// A remote refused a read.
    ReadRefused {
        /// What was asked.
        asked: Words,
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// What could not be read.
        of: ReadOf,
        /// The remote or the pool that was asked.
        remote: Name,
        /// What the remote said.
        said: Words,
    },
    /// A remote answers a read again.
    ReadAgain {
        /// The computer, by the name that its peers know it by.
        host: Name,
        /// What could not be read.
        of: ReadOf,
        /// The remote or the pool that was asked.
        remote: Name,
        /// How many rounds it was refused.
        rounds: Count,
        /// Since when.
        since_at: Time,
    },
    /// Checks were asked for at a commit that is on the branch. The runs of one ask hold 200 checks together at most.
    ChecksAsked {
        /// It was asked for with `--again`.
        again: Bool,
        /// The ask, by its id.
        ask: Id,
        /// What was asked for.
        checks: Vec<AskedCheck>,
        /// The commit that the checks are asked at.
        revision: Revision,
    },
    /// An ask for checks cannot be run.
    AskFailed {
        /// The ask, by its id.
        ask: Id,
        /// Why.
        error: Words,
    },
    /// An act outside the queue is to begin.
    ActStarted {
        /// The act, by its id. An act that is tried again has a new id.
        act: Id,
        /// What the act does.
        kind: ActKind,
        /// What it acts on: a ref, a pull request or a run. It is whole, since the lead looks at it before it repeats an act that has no recorded end.
        target: Target,
    },
    /// An act outside the queue ended.
    ActEnded {
        /// The act, by its id. An act that is tried again has a new id.
        act: Id,
    },
    /// An outcome of a submission could not be delivered.
    OutcomeNotDelivered {
        /// The notification of the outcome, as <n>:<outcome>.
        key: Id,
        /// The submission, by its number.
        submission: Submission,
        /// Why.
        why: Words,
    },
}

/// One check's outcome at a run's end.
#[derive(Clone, Debug)]
pub struct CheckEnd {
    /// The check.
    pub check: Check,
    /// The first task that it depends on and that failed, or null.
    pub failed_by: CheckOrNone,
    /// How many more of the tasks that it depends on failed.
    pub failed_by_left_out: Count,
    /// The outcome.
    pub outcome: EndOutcome,
    /// Why, where the check has no result, or null.
    pub why: ShortWordsOrNone,
}

/// A combination's result.
#[derive(Clone, Debug)]
pub enum CombinationResult {
    Passed,
    Failed,
    TimedOut,
    NotPassed,
}

/// One landing commit.
#[derive(Clone, Debug)]
pub struct Commit {
    /// The landing commit.
    pub commit: Revision,
    /// The submission that it lands.
    pub submission: Submission,
    /// The combination whose verdict it landed on, or null.
    pub tested: IdOrNone,
}

/// The verdict that covers the revision that work lands on beside the queue, or null.
#[derive(Clone, Debug)]
pub struct CoveringOrNoneInner {
    /// How many checks ran.
    pub ran: Count,
    /// How many checks were replayed.
    pub replayed: Count,
    /// The commit of the branch whose landing named it.
    pub revision: Revision,
}

/// What the runner said of the whole run, or null.
#[derive(Clone, Debug)]
pub struct DetailOrNoneInner {
    /// The first files that the runner took as changed.
    pub changed: Vec<Path>,
    /// How long the runner estimates for the run with nothing replayed, in milliseconds, or null.
    pub estimate_ms: CountOrNone,
    /// How long it took, in milliseconds, or null.
    pub took_ms: CountOrNone,
}

/// A check's outcome at a run's end.
#[derive(Clone, Debug)]
pub enum EndOutcome {
    Passed,
    Failed,
    Unproven,
    None,
}

/// A required check that failed, or that has no result.
#[derive(Clone, Debug)]
pub struct FailedCheck {
    /// The first tasks that it depends on and that failed. Each is in the list of failed checks too.
    pub failed_by: Vec<Check>,
    /// How many more of the tasks that it depends on failed.
    pub failed_by_left_out: Count,
    /// What its key holds, where that is a pass and a fail, or null.
    pub flaky: FlakyOrNone,
    /// The check's key, or null where no run gave it one.
    pub hash: KeyOrNone,
    /// Why it could not run, or null.
    pub not_run: ShortWordsOrNone,
    /// The system that it failed on, or null.
    pub system: NameOrNone,
    /// The check.
    pub task: Check,
    /// Why the combination does not bear its key out, or null.
    pub unsigned: ShortWordsOrNone,
    /// Why no signed result bears out its pass, or null.
    pub unsigned_pass: ShortWordsOrNone,
}

/// A file by its digest. It is on the disk of the host that it names.
#[derive(Clone, Debug)]
pub struct File {
    /// The file's digest.
    pub digest: Digest,
    /// The computer whose disk holds it, or null where the drive's registry holds it.
    pub host: NameOrNone,
}

/// A file by its digest. It is on the disk of the host that it names, or null.
#[derive(Clone, Debug)]
pub struct FileOrNoneInner {
    /// The file's digest.
    pub digest: Digest,
    /// The computer whose disk holds it, or null where the drive's registry holds it.
    pub host: NameOrNone,
}

/// A key that holds a pass and a fail, or null.
#[derive(Clone, Debug)]
pub struct FlakyOrNoneInner {
    /// When this run's result was recorded, or null.
    pub at: TimeOrNone,
    /// What this run observed.
    pub here: Outcome,
    /// The computer that ran it, or null for a replay.
    pub host: NameOrNone,
    /// The newest result at the key that says otherwise.
    pub other: OtherResult,
}

/// What lacks a file that a branch waits on: a check's key, or the branch's own settings.
#[derive(Clone, Debug)]
pub enum HoldOf {
    Key,
    Settings,
}

/// How work landed: tested, beside the queue, or by a landing that this queue did not make.
#[derive(Clone, Debug)]
pub enum LandedHow {
    Tested,
    Beside,
    Elsewhere,
}

/// A check that a run left with no result.
#[derive(Clone, Debug)]
pub struct NotRun {
    /// The key of the record that is missing, or null.
    pub key: KeyOrNone,
    /// Why.
    pub reason: ShortWords,
    /// The check.
    pub task: Check,
}

/// The result at the key that says otherwise.
#[derive(Clone, Debug)]
pub struct OtherResult {
    /// When it was recorded.
    pub at: Time,
    /// The branch.
    pub branch: Branch,
    /// The computer that ran it, or null.
    pub host: NameOrNone,
    /// The outcome.
    pub outcome: Outcome,
    /// The commit that it was recorded for.
    pub revision: Revision,
}

/// A check's result.
#[derive(Clone, Debug)]
pub enum Outcome {
    Pass,
    Fail,
}

/// What could not be read: the branch at its remote, its intake, or a pool.
#[derive(Clone, Debug)]
pub enum ReadOf {
    Remote,
    Intake,
    Pool,
}

/// Whether the check ran, or its result was replayed.
#[derive(Clone, Debug)]
pub enum ResultKind {
    Ran,
    Replayed,
}

impl From<sluice_seams::ActKind> for ActKind {
    fn from(kind: sluice_seams::ActKind) -> ActKind {
        match kind {
            sluice_seams::ActKind::PushRef => ActKind::PushRef,
            sluice_seams::ActKind::Dispatch => ActKind::Dispatch,
            sluice_seams::ActKind::CheckRun => ActKind::CheckRun,
            sluice_seams::ActKind::Comment => ActKind::Comment,
            sluice_seams::ActKind::Report => ActKind::Report,
        }
    }
}

impl From<&ActKind> for sluice_seams::ActKind {
    fn from(kind: &ActKind) -> sluice_seams::ActKind {
        match kind {
            ActKind::PushRef => sluice_seams::ActKind::PushRef,
            ActKind::Dispatch => sluice_seams::ActKind::Dispatch,
            ActKind::CheckRun => sluice_seams::ActKind::CheckRun,
            ActKind::Comment => sluice_seams::ActKind::Comment,
            ActKind::Report => sluice_seams::ActKind::Report,
        }
    }
}
