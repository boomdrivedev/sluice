// Written by `weir schema gen` from version 6 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///A line the write appends, by its log: the branch's log with the line's time, or its finished index.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(tag = "log", deny_unknown_fields)]
pub enum Appended {
    ///log.jsonl.
    #[serde(rename = "log")]
    Log {
        ///When the line was written.
        at: Time,
        line: Line,
    },
    ///finished.jsonl.
    #[serde(rename = "finished")]
    Finished { line: FinishedLine },
}
///Work no required check reads at the branch's revision: landed beside the chain where it names nothing, or waiting behind the entry it names, for why: read, where a formed combination's checks would read it, or conflict, where it does not merge cleanly with the work of that entry.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Beside {
    ///The entry it waits behind.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub behind: ::std::option::Option<SubmissionNumber>,
    ///Why it waits.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub why: ::std::option::Option<BesideWhy>,
}
///Why it waits.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum BesideWhy {
    #[serde(rename = "read")]
    Read,
    #[serde(rename = "conflict")]
    Conflict,
}
///A branch, by its name in git.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Branch(pub ::std::string::String);
impl ::std::ops::Deref for Branch {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Branch> for ::std::string::String {
    fn from(value: Branch) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Branch {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///The branch's document, branch.json, in sluice's form sluice/branch@1: the queue's own state.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BranchDoc {
    ///The branch's revision the combinations are formed on, or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub base: ::std::option::Option<::std::string::String>,
    pub branch: Branch,
    ///The combinations formed.
    pub candidates: ::std::vec::Vec<Candidate>,
    ///Each instance whose copy of the branch was left behind its landing, by its name.
    #[serde(
        default,
        skip_serializing_if = "::std::collections::BTreeMap::is_empty"
    )]
    pub copies: ::std::collections::BTreeMap<::std::string::String, CopyBehind>,
    ///The verdict that covers the base.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub covered_by: ::std::option::Option<CoveringVerdict>,
    ///Each place whose release failed, still tried or held.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub failed_releases: ::std::vec::Vec<FailedRelease>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub held: ::std::option::Option<BranchHold>,
    ///The lead's own time of its last write of the branch.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub kept: ::std::option::Option<Time>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub key_held: ::std::option::Option<KeyHold>,
    ///The revision every read of the branch must contain.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub landed: ::std::option::Option<Revision>,
    ///A landing decided and written before the branch moves, or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub landing: ::std::option::Option<BranchDocLanding>,
    ///The instance that keeps the branch.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub lead: ::std::option::Option<Host>,
    ///The form of the branch's log.
    pub log: BranchDocLog,
    ///The number of the next combination.
    pub next_candidate: Count,
    ///The number of the next place.
    pub next_place: Count,
    ///Each outcome decided and not yet delivered.
    pub outbox: ::std::vec::Vec<OutboxItem>,
    ///Each cause of passes kept with no proof that stands.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub proof_missing: ::std::vec::Vec<ProofMissing>,
    ///Each cause of refused writes that stands.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub refused_writes: ::std::vec::Vec<RefusedWrite>,
    ///Places decided released and not yet confirmed.
    pub release: ::std::vec::Vec<Place>,
    ///The document's form.
    pub schema: BranchDocSchema,
    ///Each instance whose runs of the branch could not start.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub start_failures: ::std::vec::Vec<StartFailure>,
    ///The base is covered by a verdict: sluice landed it.
    pub verified: bool,
    ///How many combinations are under test at once.
    pub window: Count,
}
///A landing decided and written before the branch moves, or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BranchDocLanding {
    ///A landing beside the chain, with nothing run.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub beside: ::std::option::Option<bool>,
    ///Each landing commit.
    pub commits: ::std::vec::Vec<LandingCommit>,
    ///The verdict that covers the revision it moves to.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub covering: ::std::option::Option<CoveringVerdict>,
    ///The branch's revision it moves from.
    pub from: Revision,
    ///The submissions it lands.
    pub ids: ::std::vec::Vec<SubmissionNumber>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub refused: ::std::option::Option<BranchDocLandingRefused>,
    ///The revision it moves the branch to.
    pub to: Revision,
}
///The forge refused it: its words and when.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BranchDocLandingRefused {
    pub at: Time,
    ///The forge's words, whole.
    pub words: ::std::string::String,
}
///The form of the branch's log.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum BranchDocLog {
    #[serde(rename = "sluice/log@1")]
    SluiceLog1,
}
///The document's form.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum BranchDocSchema {
    #[serde(rename = "sluice/branch@1")]
    SluiceBranch1,
}
///A branch read at a revision that lacks the landing its records say it must contain, and since when.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BranchHold {
    pub lacks: Revision,
    pub read: Revision,
    pub since: Time,
}
///A combination: the branch's revision it was formed on, extended in order by its submissions. Where its runs' output is kept is the host's own, and is not here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    ///The heads of the work landed beside the chain since it was formed, in order.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub carries: ::std::vec::Vec<Revision>,
    ///Started on a revision covered by no verdict, so every required check had to run.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub every_check: ::std::option::Option<bool>,
    ///The checks it failed.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub failed: ::std::vec::Vec<FailedTask>,
    ///The combination's id, as the branch's records give it.
    pub id: ::std::string::String,
    ///Its runs in a row that left a check not run and failed none.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub not_run_runs: ::std::option::Option<Count>,
    ///The branch's revision it was formed on.
    pub on: Revision,
    ///When it was chosen for testing.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub opened: ::std::option::Option<Time>,
    ///When its verdict read passed.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub passed_at: ::std::option::Option<Time>,
    ///How many checks it ran.
    pub ran: Count,
    ///How many checks it replayed.
    pub replayed: Count,
    ///Its commit.
    pub revision: Revision,
    ///Its runs, one for each system its checks need.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub runs: ::std::vec::Vec<SystemRun>,
    pub state: CandidateState,
    ///Its submissions, in order.
    pub submissions: ::std::vec::Vec<SubmissionNumber>,
}
///A combination's state: formed, testing, passed, failed, timed out, or not passed where a run no host took ended at its time limit.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CandidateState {
    #[serde(rename = "formed")]
    Formed,
    #[serde(rename = "testing")]
    Testing,
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "timed-out")]
    TimedOut,
    #[serde(rename = "not-passed")]
    NotPassed,
}
///A check or a task, by the name the branch's gate gives it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Check(pub ::std::string::String);
impl ::std::ops::Deref for Check {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Check> for ::std::string::String {
    fn from(value: Check) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Check {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///One check's outcome at a run's end: passed, failed, unproven where a replay no counted pass proved, or none, with why.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CheckOutcome {
    ///The outcome.
    pub outcome: CheckOutcomeOutcome,
    ///For none, why.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub why: ::std::option::Option<::std::string::String>,
}
///The outcome.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CheckOutcomeOutcome {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "unproven")]
    Unproven,
    #[serde(rename = "none")]
    None,
}
///Who holds a run, an instance or a pool's job pool/<pool>/<n>, and when it claimed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub at: Time,
    ///The instance, or the pool's job, that holds it.
    pub by: ::std::string::String,
    ///For a pool's claim, when its job was dispatched.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub dispatched: ::std::option::Option<Time>,
}
///A conflict: the paths it is on, and each submission contested.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct ConflictRecord {
    ///The paths in conflict.
    pub paths: ::std::vec::Vec<RepositoryPath>,
    ///Each submission contested.
    pub with: ::std::vec::Vec<Contested>,
}
///A submission contested in a conflict, with who submitted it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Contested {
    pub from: Submitter,
    pub id: SubmissionNumber,
}
///An instance's copy of the branch left behind its landing: the value it holds, or null where it has none, the landing it lacks, why, and since when.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CopyBehind {
    ///The value the copy holds, or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub at: ::std::option::Option<::std::string::String>,
    pub lacks: Revision,
    pub since: Time,
    ///Why the levelling failed.
    pub why: ::std::string::String,
}
///A count, a whole number from 0.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Count(pub i64);
impl ::std::ops::Deref for Count {
    type Target = i64;
    fn deref(&self) -> &i64 {
        &self.0
    }
}
impl ::std::convert::From<Count> for i64 {
    fn from(value: Count) -> Self {
        value.0
    }
}
impl ::std::convert::From<i64> for Count {
    fn from(value: i64) -> Self {
        Self(value)
    }
}
///The verdict that covers a branch's revision: the revision of the branch whose landing named it, its result, and how many checks it ran and replayed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct CoveringVerdict {
    ///The branch's revision that landed on it.
    pub at: Revision,
    ///How many checks it ran.
    pub ran: Count,
    ///How many checks it replayed.
    pub replayed: Count,
    ///Its result, in words: passed.
    pub result: ::std::string::String,
}
///An outcome decided for a submission: landed, failed, conflict, or refused by the forge. Where what a failed check printed is kept is the host's own, and is not here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(tag = "outcome", deny_unknown_fields)]
pub enum DecidedRecord {
    #[serde(rename = "landed")]
    Landed {
        ///Landed beside the chain, with no check run.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        beside: ::std::option::Option<bool>,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        covered_by: ::std::option::Option<CoveringVerdict>,
        landed_as: Revision,
    },
    #[serde(rename = "failed")]
    Failed {
        combination: Revision,
        ///The checks that failed.
        failed: ::std::vec::Vec<Check>,
        ///The combination's submissions.
        submissions: ::std::vec::Vec<SubmissionNumber>,
        ///Its time limit ended it.
        timed_out: bool,
    },
    #[serde(rename = "conflict")]
    Conflict {
        ///The paths in conflict.
        paths: ::std::vec::Vec<RepositoryPath>,
        ///Each submission contested.
        with: ::std::vec::Vec<Contested>,
    },
    #[serde(rename = "refused")]
    Refused {
        ///The forge's words.
        words: ::std::string::String,
    },
}
///A run's end: when, each check it was given with its outcome, whether its time limit ended it, why it ended with nothing run, and whether no host took it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Ended {
    pub at: Time,
    ///Each check it was given, by its name, with its outcome.
    #[serde(
        default,
        skip_serializing_if = "::std::collections::BTreeMap::is_empty"
    )]
    pub outcomes: ::std::collections::BTreeMap<::std::string::String, CheckOutcome>,
    ///Its time limit ended it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub timed_out: ::std::option::Option<bool>,
    ///It ended at the time limit with no live executor that may take it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub untaken: ::std::option::Option<bool>,
    ///Why it ended with checks undecided or nothing run.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub why: ::std::option::Option<::std::string::String>,
}
///A DSSE envelope of an in-toto statement: the statement's bytes as base64, its type, and one or more signatures over both.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    ///The statement's bytes, as base64.
    pub payload: ::std::string::String,
    ///The payload's type, an in-toto statement.
    #[serde(rename = "payloadType")]
    pub payload_type: EnvelopePayloadType,
    ///The signatures, one or more.
    pub signatures: ::std::vec::Vec<Signature>,
}
///The payload's type, an in-toto statement.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum EnvelopePayloadType {
    #[serde(rename = "application/vnd.in-toto+json")]
    ApplicationVndInTotoJson,
}
///A place whose release failed: what failed, how many times it was tried, when it last failed, whether it is tried no more, and the instance that made it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct FailedRelease {
    pub at: Time,
    ///What failed.
    pub failed: ::std::string::String,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub host: ::std::option::Option<Host>,
    pub place: Place,
    ///It is tried no more.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub stopped: ::std::option::Option<bool>,
    ///How many times its release was tried.
    pub tries: i64,
}
///A required check that failed, or was left with no result. Where what it printed is kept is the host's own, and is not here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct FailedTask {
    ///The tasks it depends on that ran and failed.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub failed_by: ::std::vec::Vec<Check>,
    ///Its key held a pass and a fail.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub flaky: ::std::option::Option<FlakyKey>,
    ///Its key; absent for a check no run gave a key.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub hash: ::std::option::Option<Key>,
    ///Why the check could not run, or why no host took its run.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub not_run: ::std::option::Option<::std::string::String>,
    ///The system it failed on, or was missing on.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub system: ::std::option::Option<System>,
    pub task: Check,
    ///Why the combination's tree does not bear out the check's key.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub unsigned: ::std::option::Option<::std::string::String>,
    ///Why no signed result the gate counts bears out the check's pass.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub unsigned_pass: ::std::option::Option<::std::string::String>,
}
///A line of the branch's finished index, finished.jsonl: a finished submission, its state, its work and its subject.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct FinishedLine {
    pub id: SubmissionNumber,
    pub state: SubmissionState,
    ///Its submission's subject.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub subject: ::std::option::Option<::std::string::String>,
    ///Its work, as its driver names it.
    pub worktree: ::std::string::String,
}
///A task read as failed because its key holds a pass and a fail: what this run observed, and the newest result at the key that says otherwise.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct FlakyKey {
    ///When this run's result was recorded.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub at: ::std::option::Option<Time>,
    ///What this run observed.
    pub here: Outcome,
    ///The instance that ran this run's check.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub host: ::std::option::Option<Host>,
    ///The newest result recorded at the key that says otherwise.
    pub other: Recorded,
}
///A ref, by its full name in git.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct GitRef(pub ::std::string::String);
impl ::std::ops::Deref for GitRef {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<GitRef> for ::std::string::String {
    fn from(value: GitRef) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for GitRef {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///What a passed submission waits for: the deeper combination under test, by its submissions, and when the hold runs out.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    ///The submissions of the deeper combination.
    pub by: ::std::vec::Vec<SubmissionNumber>,
    ///When the hold runs out.
    pub until: Time,
}
///A home of a branch's queue: here, for a host's own files, or a remote's name.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Home(pub ::std::string::String);
impl ::std::ops::Deref for Home {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Home> for ::std::string::String {
    fn from(value: Home) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Home {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A home's document, home.json, in sluice's form sluice/home@1: where the branch's queue lives, the revision whose policy chose it, and whether it is open, moving or closed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct HomeDoc {
    pub at: Home,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub came_from: ::std::option::Option<HomeDocCameFrom>,
    ///The branch's revision whose policy chose it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub chosen_at: ::std::option::Option<Revision>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub closed: ::std::option::Option<HomeDocClosed>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub moving: ::std::option::Option<HomeDocMoving>,
    ///The document's form.
    pub schema: HomeDocSchema,
    pub state: HomeState,
}
///The move that opened it: the home it came from, the instance whose own files that was, and each number carried, as it was there and as it is here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct HomeDocCameFrom {
    ///Each number carried, by its number there.
    pub carried: ::std::collections::BTreeMap<::std::string::String, SubmissionNumber>,
    pub home: Home,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub host: ::std::option::Option<Host>,
}
///Once closed: the home that took it, and each submission carried there by its number here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct HomeDocClosed {
    ///Each submission carried, by its number here.
    pub carried: ::std::collections::BTreeMap<::std::string::String, HomeDocClosedCarriedValue>,
    pub to: Home,
}
///Its number in the home that took it, and the instance whose own files that is.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct HomeDocClosedCarriedValue {
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub host: ::std::option::Option<Host>,
    pub number: SubmissionNumber,
}
///While moving: where to, the revision whose policy named it, and since when.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct HomeDocMoving {
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub chosen_at: ::std::option::Option<Revision>,
    pub since: Time,
    pub to: Home,
}
///The document's form.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum HomeDocSchema {
    #[serde(rename = "sluice/home@1")]
    SluiceHome1,
}
///A home's state: open, moving, or closed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum HomeState {
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "moving")]
    Moving,
    #[serde(rename = "closed")]
    Closed,
}
///An instance of sluice, by the name its peers know it by.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Host(pub ::std::string::String);
impl ::std::ops::Deref for Host {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Host> for ::std::string::String {
    fn from(value: Host) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Host {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///sluice host showed a sign of life on a repository whose branches it keeps on their remotes: its name, its signer, its system and the systems it runs, the runs it holds and its bound, as its beat gives them.
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v6.HostAlive")]
#[serde(deny_unknown_fields)]
pub struct HostAlive {
    ///When it showed it.
    pub at: Time,
    ///How many runs it may hold at once.
    pub bound: Count,
    ///How many runs it holds.
    pub held: Count,
    ///The instance, by sluice's name of it, which the cloud does not know.
    pub host: Host,
    pub repository: Repository,
    ///The signer its results are signed by, where it has one.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub signer: ::std::option::Option<Signer>,
    ///The system its executor is, by the branch's policy, where the policy names one.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub system: ::std::option::Option<System>,
    ///The systems it runs, by the policy's names, where it names them.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub systems: ::std::vec::Vec<System>,
}
///The step a submission stands in, since when, and each way back that left it there.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct InStep {
    pub name: QueueStep,
    pub since: Time,
    ///Each way back that left it there.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub ways_back: ::std::vec::Vec<KeptWayBack>,
}
///A way back that left a submission in its step, with its first time and how many times it came.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct KeptWayBack {
    pub first: Time,
    pub name: WayBack,
    ///How many times it came.
    pub times: i64,
}
///A check's key: the task runner's hash of its inputs.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Key(pub ::std::string::String);
impl ::std::ops::Deref for Key {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Key> for ::std::string::String {
    fn from(value: Key) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Key {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///The branch held on a check whose key names a file the combination's tree does not hold.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct KeyHold {
    ///The branch's revision the refused combination was formed on.
    pub at: Revision,
    pub check: Check,
    ///The file its key names.
    pub file: RepositoryPath,
    ///The entries it holds.
    pub ids: ::std::vec::Vec<SubmissionNumber>,
    pub since: Time,
    ///The check profile's words for it.
    pub why: ::std::string::String,
}
///One landing commit of a landing, for the submission it lands, and the combination whose verdict it landed on.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct LandingCommit {
    pub commit: Revision,
    pub id: SubmissionNumber,
    pub tested: Revision,
}
///A line of the branch's log, log.jsonl, by its kind, as sluice writes it less its time and its form: each of the forty-nine kinds sluice writes.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(tag = "event", deny_unknown_fields)]
pub enum Line {
    ///A submission was made.
    #[serde(rename = "submitted")]
    Submitted {
        ///The commit submitted.
        head: Revision,
        id: SubmissionNumber,
    },
    ///A submission was withdrawn.
    #[serde(rename = "withdrawn")]
    Withdrawn {
        ///Who withdrew it.
        by: ::std::string::String,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        handed_over_to: ::std::option::Option<Host>,
        id: SubmissionNumber,
    },
    ///A submission's order was amended.
    #[serde(rename = "amended")]
    Amended {
        ///The submissions it lands after.
        after: ::std::vec::Vec<SubmissionNumber>,
        id: SubmissionNumber,
        ///Its priority.
        priority: i64,
    },
    ///The branch was found at a revision sluice did not move it to.
    #[serde(rename = "moved")]
    Moved { from: Revision, to: Revision },
    ///Submissions whose work the branch already held, landed by a landing this queue did not make.
    #[serde(rename = "found_landed")]
    FoundLanded {
        ///The submissions.
        ids: ::std::vec::Vec<SubmissionNumber>,
        ///The commit that landed them.
        to: Revision,
    },
    ///A submission met a conflict.
    #[serde(rename = "conflict")]
    Conflict {
        id: SubmissionNumber,
        ///The paths in conflict.
        paths: ::std::vec::Vec<RepositoryPath>,
        ///The submissions it conflicts with.
        with: ::std::vec::Vec<SubmissionNumber>,
    },
    ///A combination went under test.
    #[serde(rename = "testing")]
    Testing {
        combination: Revision,
        place: Place,
        ///Its submissions, in order.
        submissions: ::std::vec::Vec<SubmissionNumber>,
    },
    ///A check ran on a combination.
    #[serde(rename = "ran")]
    Ran {
        combination: Revision,
        hash: Key,
        host: Host,
        outcome: Outcome,
        task: Check,
    },
    ///A check's result was replayed from an earlier run.
    #[serde(rename = "replayed")]
    Replayed {
        combination: Revision,
        ///When the run it was read from ran.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        from_run_at: ::std::option::Option<Time>,
        hash: Key,
        outcome: Outcome,
        task: Check,
    },
    ///A move of the queue was written in this home.
    #[serde(rename = "moving")]
    Moving {
        ///The revision whose policy chose it.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        chosen_at: ::std::option::Option<Revision>,
        to: Home,
    },
    ///A written move ended, the policy naming this home again.
    #[serde(rename = "stayed")]
    Stayed {
        ///The revision whose policy named it.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        chosen_at: ::std::option::Option<Revision>,
    },
    ///The queue's live submissions were carried to another home.
    #[serde(rename = "carried")]
    Carried {
        ///Each submission carried, by the number it had, with the number it has there.
        numbers: ::std::collections::BTreeMap<::std::string::String, SubmissionNumber>,
        to: Home,
    },
    ///An instance took the branch.
    #[serde(rename = "took")]
    Took {
        ///The instance that took it.
        by: Host,
        ///The lead it took it from.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        from: ::std::option::Option<Host>,
    },
    ///A combination the records said passed, with no signed results to bear it out.
    #[serde(rename = "unsigned")]
    Unsigned {
        ///The checks no signed result bears out.
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        checks: ::std::vec::Vec<Check>,
        combination: Revision,
    },
    ///An instance claimed one of a combination's runs.
    #[serde(rename = "claimed")]
    Claimed {
        combination: Revision,
        host: Host,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
        ///A pool's dispatch that went unanswered: the forge's words.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        unanswered: ::std::option::Option<::std::string::String>,
    },
    ///A combination's run was opened.
    #[serde(rename = "opened")]
    Opened {
        combination: Revision,
        ///The run, by its index among the combination's runs.
        run: Count,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
    },
    ///A run was written running, from its own start.
    #[serde(rename = "running")]
    Running {
        combination: Revision,
        ///The run, by its index among the combination's runs.
        run: Count,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
    },
    ///A run was written ended.
    #[serde(rename = "ended")]
    Ended {
        combination: Revision,
        ///The run, by its index among the combination's runs.
        run: Count,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
        ///Why it ended with checks undecided or nothing run.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        why: ::std::option::Option<::std::string::String>,
    },
    ///A run was written closed.
    #[serde(rename = "closed")]
    Closed {
        combination: Revision,
        ///The run, by its index among the combination's runs.
        run: Count,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
    },
    ///The forge refused a landing, with the branch where it expected it.
    #[serde(rename = "forge_refused")]
    ForgeRefused {
        ///The submissions it would have landed.
        ids: ::std::vec::Vec<SubmissionNumber>,
        ///The forge's words.
        words: ::std::string::String,
    },
    ///A claim whose instance showed no sign of life for the bound lapsed.
    #[serde(rename = "lapsed")]
    Lapsed { combination: Revision, host: Host },
    ///An instance turned a run down for what it lacks.
    #[serde(rename = "declined")]
    Declined {
        combination: Revision,
        host: Host,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
        ///Why.
        why: ::std::string::String,
    },
    ///A run had no outcome, and the combination runs again.
    #[serde(rename = "lost")]
    Lost {
        combination: Revision,
        ///Each check it left not run.
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        not_run: ::std::vec::Vec<NotRun>,
    },
    ///Replays no trusted pass proved, so the checks run again with no replay.
    #[serde(rename = "unproven")]
    Unproven {
        combination: Revision,
        ///Each replay's key, and why no counted pass proves it.
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        keys: ::std::vec::Vec<UnprovenKey>,
        ///The checks.
        tasks: ::std::vec::Vec<Check>,
    },
    ///Checks an instance ran whose results the gate does not count.
    #[serde(rename = "uncounted")]
    Uncounted {
        combination: Revision,
        host: Host,
        ///The checks.
        tasks: ::std::vec::Vec<Check>,
    },
    ///What a run's runner said of it beyond its results.
    #[serde(rename = "detail")]
    Detail {
        combination: Revision,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        detail: ::std::option::Option<RunDetail>,
        ///The required checks the runner keeps out of its CI mode.
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        kept_out: ::std::vec::Vec<Check>,
        ///Why the run's executor could not read what it refused the run.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        refusals_unread: ::std::option::Option<::std::string::String>,
        ///What the run's executor reports it refused the run.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        refused: ::std::option::Option<::std::string::String>,
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        system: ::std::option::Option<System>,
    },
    ///A combination had its result.
    #[serde(rename = "result")]
    Result {
        combination: Revision,
        ///The checks that failed.
        #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
        failed: ::std::vec::Vec<Check>,
        ///The result, in words.
        result: ::std::string::String,
    },
    ///A submission was blamed for a combination's failure.
    #[serde(rename = "blamed")]
    Blamed {
        combination: Revision,
        id: SubmissionNumber,
    },
    ///A landing was written before the branch moves.
    #[serde(rename = "landing")]
    Landing {
        from: Revision,
        ///The submissions it lands.
        ids: ::std::vec::Vec<SubmissionNumber>,
        to: Revision,
    },
    ///Submissions landed.
    #[serde(rename = "landed")]
    Landed {
        ///Landed beside the chain, with no check run.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        beside: ::std::option::Option<bool>,
        ///The submissions landed.
        ids: ::std::vec::Vec<SubmissionNumber>,
        to: Revision,
    },
    ///The branch was read at a revision lacking the landing it must contain.
    #[serde(rename = "held")]
    Held { lacks: Revision, read: Revision },
    ///The branch was held on a check whose key names a file the tree does not hold.
    #[serde(rename = "key_held")]
    KeyHeld {
        check: Check,
        combination: Revision,
        file: RepositoryPath,
        ///The entries it holds.
        ids: ::std::vec::Vec<SubmissionNumber>,
    },
    ///The hold on a key ended.
    #[serde(rename = "key_hold_ended")]
    KeyHoldEnded {
        check: Check,
        ///The revision of the branch that changes the check's inputs.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        revision: ::std::option::Option<Revision>,
    },
    ///The operator accepted the revision a held branch was read at.
    #[serde(rename = "accepted")]
    Accepted {
        lacked: Revision,
        revision: Revision,
    },
    ///An instance's copy of the branch could not be levelled to the landing.
    #[serde(rename = "copy-behind")]
    CopyBehind {
        ///The value the copy holds, or null.
        #[serde(deserialize_with = "::std::option::Option::deserialize")]
        copy: ::std::option::Option<::std::string::String>,
        host: Host,
        lacks: Revision,
        ///Why.
        why: ::std::string::String,
    },
    ///An instance's copy that was behind holds the landing again.
    #[serde(rename = "copy-levelled")]
    CopyLevelled {
        ///The value the copy holds.
        copy: Revision,
        host: Host,
    },
    ///A read of the branch's remote, its intake or a pool's jobs that a round could not make.
    #[serde(rename = "read-refused")]
    ReadRefused {
        ///What was asked.
        asked: ::std::string::String,
        host: Host,
        ///A read of the branch's intake.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        intake: ::std::option::Option<bool>,
        ///A read of a pool's jobs.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        pool: ::std::option::Option<bool>,
        ///The remote, or the pool.
        remote: ::std::string::String,
        ///What was said.
        said: ::std::string::String,
    },
    ///The first round that read the remote again after a refusal.
    #[serde(rename = "read-again")]
    ReadAgain {
        host: Host,
        ///The end of a refusal of the branch's intake.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        intake: ::std::option::Option<bool>,
        ///The end of a refusal of a pool's reads.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        pool: ::std::option::Option<bool>,
        ///The remote, or the pool.
        remote: ::std::string::String,
        ///How many rounds it refused.
        rounds: Count,
        since: Time,
        ///How many seconds the refusal stood.
        stood: Count,
    },
    ///A run kept no proof of a pass.
    #[serde(rename = "proof-missing")]
    ProofMissing {
        host: Host,
        ///Why.
        why: ::std::string::String,
    },
    ///The first run that proved its passes after a cause of missing proof.
    #[serde(rename = "proof-kept")]
    ProofKept {
        host: Host,
        ///How many runs it touched.
        runs: Count,
        since: Time,
        ///How many seconds it stood.
        stood: Count,
        ///The cause it ended.
        why: ::std::string::String,
    },
    ///A run could not start.
    #[serde(rename = "start-failed")]
    StartFailed {
        host: Host,
        ///The step that failed.
        step: ::std::string::String,
        ///Its words.
        words: ::std::string::String,
    },
    ///The first run that started after runs that could not.
    #[serde(rename = "started-again")]
    StartedAgain {
        host: Host,
        ///How many runs could not start.
        runs: Count,
        since: Time,
        ///The step that failed last.
        step: ::std::string::String,
        ///How many seconds it stood.
        stood: Count,
    },
    ///A landing found the branch elsewhere than it expected, and did not move it.
    #[serde(rename = "refused")]
    Refused {
        expected: Revision,
        ///Where it found the branch, or null.
        #[serde(deserialize_with = "::std::option::Option::deserialize")]
        found: ::std::option::Option<::std::string::String>,
        ///The submissions.
        ids: ::std::vec::Vec<SubmissionNumber>,
    },
    ///A place was released. The worktree of a session's place is the host's own, and is not here.
    #[serde(rename = "released")]
    Released {
        ///Freed at the operator's accepting that its release failed: what failed last.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        accepted: ::std::option::Option<::std::string::String>,
        place: Place,
    },
    ///A place's release failed.
    #[serde(rename = "release_failed")]
    ReleaseFailed {
        ///What failed.
        failed: ::std::string::String,
        ///The try spent its retries.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        held: ::std::option::Option<bool>,
        place: Place,
        ///How many times it was tried.
        tries: i64,
    },
    ///A place whose working copy was gone was released. The worktree of a session's place is the host's own, and is not here.
    #[serde(rename = "gone")]
    Gone {
        ///How the release failed.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        failed: ::std::option::Option<::std::string::String>,
        place: Place,
        ///A release command its runs stored was run.
        ran: bool,
    },
    ///An update to the branch made by anything but sluice was refused.
    #[serde(rename = "protected")]
    Protected {
        ///The command that tried it.
        by: ::std::string::String,
        from: Revision,
        ///The instance whose ref was tried.
        #[serde(skip_serializing_if = "::std::option::Option::is_none")]
        host: ::std::option::Option<Host>,
        #[serde(rename = "ref")]
        ref_: GitRef,
        ///The value it would have set, or null for a deletion.
        #[serde(deserialize_with = "::std::option::Option::deserialize")]
        to: ::std::option::Option<::std::string::String>,
    },
    ///A cause of refused writes ended.
    #[serde(rename = "protected-ended")]
    ProtectedEnded {
        ///The command.
        command: ::std::string::String,
        first: Time,
        host: Host,
        last: Time,
        #[serde(rename = "ref")]
        ref_: GitRef,
        ///How many writes it refused.
        times: Count,
    },
    ///An outcome its driver did not deliver; it stays owed.
    #[serde(rename = "pending")]
    Pending {
        id: SubmissionNumber,
        ///The notification, <n>:<outcome>.
        notification: ::std::string::String,
        ///Why, in the carrier's words.
        why: ::std::string::String,
    },
}
///A run that left checks not run and judged nothing: the instance it was read on, its system, and each check it left not run.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct LostRun {
    pub host: Host,
    ///Each check it left not run, in the run's order.
    pub not_run: ::std::vec::Vec<NotRun>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub system: ::std::option::Option<System>,
}
///A check a run did not judge, with why, and the key of the record that is missing where the check profile names one.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct NotRun {
    ///The key of the task runner's record that is missing.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub key: ::std::option::Option<Key>,
    ///Why, for the person told of it.
    pub reason: ::std::string::String,
    pub task: Check,
}
///An outcome decided and not yet delivered: its notification, its submission, and the outcome.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct OutboxItem {
    ///The notification it is delivered under, <n>:<outcome>.
    pub id: ::std::string::String,
    pub submission: SubmissionNumber,
    pub told: DecidedRecord,
}
///A check's result: pass or fail.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum Outcome {
    #[serde(rename = "pass")]
    Pass,
    #[serde(rename = "fail")]
    Fail,
}
///A place sluice made, by its name: segments joined by /, none empty, with no leading /, as sluice/try/<branch>/<n>. A place named by a path on the host is the host's own, and is no place here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Place(pub ::std::string::String);
impl ::std::ops::Deref for Place {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Place> for ::std::string::String {
    fn from(value: Place) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Place {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A cause of passes an instance's runs kept no proof of, since when, and how many of its runs it touched.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct ProofMissing {
    pub host: Host,
    pub runs: Count,
    pub since: Time,
    ///The check profile's words.
    pub why: ::std::string::String,
}
///A document the write puts, by its kind: the branch's, its home, a live submission, or a finished one. Its name follows from its kind and its number.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Put {
    ///branch.json.
    #[serde(rename = "branch")]
    Branch { branch: BranchDoc },
    ///home.json.
    #[serde(rename = "home")]
    Home { home: HomeDoc },
    ///submissions/<n>.json.
    #[serde(rename = "submission")]
    Submission { submission: Submission },
    ///.finished/<n>.json.
    #[serde(rename = "finished")]
    Finished { submission: Submission },
}
///A step of the queue: intake, combine, gate or land.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum QueueStep {
    #[serde(rename = "intake")]
    Intake,
    #[serde(rename = "combine")]
    Combine,
    #[serde(rename = "gate")]
    Gate,
    #[serde(rename = "land")]
    Land,
}
///A result recorded under a key, as a submitter is pointed at it. Where its output is kept, and a session's worktree, are the host's own, and are not here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Recorded {
    ///When it was recorded.
    pub at: Time,
    ///The branch whose run recorded it.
    pub branch: Branch,
    ///The combination it was recorded for.
    pub combination: Revision,
    ///The instance that ran it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub host: ::std::option::Option<Host>,
    pub outcome: Outcome,
}
///sluice host wrote a shared branch's records: one write, all or nothing, as the store's order takes it. It puts each document it puts, appends each line it appends and removes each document it removes, each in a closed form of its kind, and takes a number from the repository's count or raises the count. No document and no line holds a part of the host's own.
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v6.RecordsWritten")]
#[serde(deny_unknown_fields)]
pub struct RecordsWritten {
    ///Each line the write appends, in order.
    pub append: ::std::vec::Vec<Appended>,
    ///The branch whose records it writes.
    pub branch: Branch,
    ///Each document the write puts, whole.
    pub put: ::std::vec::Vec<Put>,
    ///A number the write raises the repository's count past, for a submission a carry kept.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub raises: ::std::option::Option<SubmissionNumber>,
    ///The version of the branch's records the write read; absent for a write that leases no version.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub read: ::std::option::Option<Count>,
    ///Each document the write removes.
    pub remove: ::std::vec::Vec<Removed>,
    pub repository: Repository,
    ///A number the write takes from the repository's count, for a submission it makes.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub takes: ::std::option::Option<SubmissionNumber>,
    ///The write's id: a UUID of version 7, hyphenated and in lower case.
    pub write: ::std::string::String,
    ///When sluice host wrote it.
    pub written_at: ::std::string::String,
}
///A cause of writes the branch's protection refused, standing until a day passes with none refused.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct RefusedWrite {
    ///The command, each full object name in it as <revision>.
    pub command: ::std::string::String,
    pub first: Time,
    ///The value the ref held.
    pub from: Revision,
    ///The instance whose ref was tried.
    pub host: Host,
    pub last: Time,
    #[serde(rename = "ref")]
    pub ref_: GitRef,
    ///How many of its writes were refused while it stood.
    pub times: Count,
    ///The value it would have set, or null for a deletion.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub to: ::std::option::Option<::std::string::String>,
}
///A document the write removes, by its kind: a live submission's, submissions/<n>.json, as the same write puts it among the finished.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Removed {
    pub id: SubmissionNumber,
    ///The document's kind: submission, the one kind a write removes.
    pub kind: RemovedKind,
}
///The document's kind: submission, the one kind a write removes.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum RemovedKind {
    #[serde(rename = "submission")]
    Submission,
}
///The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Repository(pub ::std::string::String);
impl ::std::ops::Deref for Repository {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Repository> for ::std::string::String {
    fn from(value: Repository) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Repository {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A path in the repository, relative to its top, with no leading /.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct RepositoryPath(pub ::std::string::String);
impl ::std::ops::Deref for RepositoryPath {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<RepositoryPath> for ::std::string::String {
    fn from(value: RepositoryPath) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for RepositoryPath {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A commit, by its full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Revision(pub ::std::string::String);
impl ::std::ops::Deref for Revision {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Revision> for ::std::string::String {
    fn from(value: Revision) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Revision {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///What a runner said of a whole run beyond its results, which is shown and never read for a verdict.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct RunDetail {
    ///The files the runner took as changed.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub changed: ::std::vec::Vec<RepositoryPath>,
    ///How long the runner estimates it would have taken with nothing replayed, in milliseconds.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub estimate_ms: ::std::option::Option<Count>,
    ///How long the run took, in milliseconds.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub took_ms: ::std::option::Option<Count>,
}
///A run's state, moving only forward: open, claimed, running, ended or closed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum RunState {
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "claimed")]
    Claimed,
    #[serde(rename = "running")]
    Running,
    #[serde(rename = "ended")]
    Ended,
    #[serde(rename = "closed")]
    Closed,
}
///sluice host signed the results of its runs: one or more records, each a DSSE envelope of an in-toto statement of sluice's run predicate, the statement kept in its bytes so that every host verifies its signature from the records alone.
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v6.RunsSigned")]
#[serde(deny_unknown_fields)]
pub struct RunsSigned {
    ///The signed records, one or more, grouped as the host groups its results.
    pub records: ::std::vec::Vec<SignedRecord>,
    pub repository: Repository,
    ///When sluice host signed them.
    pub signed_at: Time,
    ///The signer that signed each record.
    pub signer: Signer,
}
///The way back that sent a submission's work back, and when.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SentBack {
    pub at: Time,
    pub name: WayBack,
}
///A signature over the envelope's pre-authentication encoding of its type and its payload, as DSSE gives it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Signature {
    ///Which key signed it, as the signer names it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub keyid: ::std::option::Option<::std::string::String>,
    ///The signature's bytes, as base64.
    pub sig: ::std::string::String,
}
///One signed record of a run's results: the combination it ran, the system it ran on, and its envelope.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SignedRecord {
    ///The combination the run tested.
    pub combination: Revision,
    pub envelope: Envelope,
    ///The system it ran on.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub system: ::std::option::Option<System>,
}
///A signer, by the name the branch's policy gives it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Signer(pub ::std::string::String);
impl ::std::ops::Deref for Signer {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Signer> for ::std::string::String {
    fn from(value: Signer) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Signer {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///An instance whose runs of the branch could not start: the step that failed last, its words, since when, and over how many runs.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct StartFailure {
    pub host: Host,
    pub runs: Count,
    pub since: Time,
    ///The step of the start that failed.
    pub step: ::std::string::String,
    ///Its words.
    pub words: ::std::string::String,
}
///A submission's document, submissions/<n>.json while it lives and .finished/<n>.json once it is finished, in sluice's form sluice/submission@1. Its trace context, its span, and where its runs' output is kept are the host's own, and are not here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    ///The first head of the act it was submitted in, where the act gave several.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub act: ::std::option::Option<SubmissionNumber>,
    ///The submissions it lands after.
    pub after: ::std::vec::Vec<SubmissionNumber>,
    ///How many times its work has been submitted to the branch, this time counted.
    pub attempt: i64,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub beside: ::std::option::Option<Beside>,
    ///The branch it was submitted to.
    pub branch: Branch,
    ///The home it was carried from, beside was.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub carried_from: ::std::option::Option<Home>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub conflict: ::std::option::Option<ConflictRecord>,
    ///For work landed beside the chain, the verdict that covered the revision it landed on.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub covered_by: ::std::option::Option<CoveringVerdict>,
    ///The drive its work belongs to, as its submit named it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub drive: ::std::option::Option<::std::string::String>,
    ///The checks its combination failed.
    #[serde(default, skip_serializing_if = "::std::vec::Vec::is_empty")]
    pub failed: ::std::vec::Vec<FailedTask>,
    pub from: Submitter,
    ///The commit submitted.
    pub head: Revision,
    ///Passed and waiting to land with a deeper combination.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub held: ::std::option::Option<Hold>,
    pub id: SubmissionNumber,
    ///The commit that landed it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub landed_as: ::std::option::Option<Revision>,
    ///Landed by a landing this queue did not make, found when the branch already held its work.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub landed_elsewhere: ::std::option::Option<bool>,
    ///Its priority: a higher number lands sooner.
    pub priority: i64,
    ///Its combination's result, in words.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub result: ::std::option::Option<::std::string::String>,
    ///The runs of its combinations that decided nothing.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub runs_with_no_outcome: ::std::option::Option<Count>,
    ///The document's form.
    pub schema: SubmissionSchema,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub sent_back: ::std::option::Option<SentBack>,
    pub state: SubmissionState,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub step: ::std::option::Option<InStep>,
    ///The submitter's words for what lands.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub subject: ::std::option::Option<::std::string::String>,
    ///When it was submitted.
    pub submitted: Time,
    ///The combination it was last tested in.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub tested: ::std::option::Option<Tested>,
    ///The milliseconds a combination holding it was under test.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub under_test_ms: ::std::option::Option<Count>,
    ///Since when a combination holding it is under test.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub under_test_since: ::std::option::Option<Time>,
    ///Its number in the home it was carried from.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub was: ::std::option::Option<SubmissionNumber>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub withdrawn: ::std::option::Option<Withdrawal>,
}
///A submission, by the number that the branch's records give it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct SubmissionNumber(pub i64);
impl ::std::ops::Deref for SubmissionNumber {
    type Target = i64;
    fn deref(&self) -> &i64 {
        &self.0
    }
}
impl ::std::convert::From<SubmissionNumber> for i64 {
    fn from(value: SubmissionNumber) -> Self {
        value.0
    }
}
impl ::std::convert::From<i64> for SubmissionNumber {
    fn from(value: i64) -> Self {
        Self(value)
    }
}
///The document's form.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum SubmissionSchema {
    #[serde(rename = "sluice/submission@1")]
    SluiceSubmission1,
}
///A submission's state: queued; waiting on a submission it lands after; testing; passed; landing; refused, its landing refused by the forge; landed; failed, blamed for a failure; conflict; or withdrawn.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum SubmissionState {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "waiting")]
    Waiting,
    #[serde(rename = "testing")]
    Testing,
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "landing")]
    Landing,
    #[serde(rename = "refused")]
    Refused,
    #[serde(rename = "landed")]
    Landed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "conflict")]
    Conflict,
    #[serde(rename = "withdrawn")]
    Withdrawn,
}
///Who submitted: the agent and the work, by the driver's names. A path on the host and a session are the host's own, and are not here.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Submitter {
    ///The agent that submitted.
    pub agent: ::std::string::String,
    ///The branch a pull request was opened from; absent for a worktree's own submission.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub head: ::std::option::Option<Branch>,
    ///The instance the submit ran on.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub host: ::std::option::Option<Host>,
    ///The work submitted, as its driver names it: a checkout's branch, or a pull request's pull/<n>.
    pub worktree: ::std::string::String,
}
///A system, by the name the branch's policy gives it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct System(pub ::std::string::String);
impl ::std::ops::Deref for System {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<System> for ::std::string::String {
    fn from(value: System) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for System {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///One run of a combination: the required checks that need one system, or any one system.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SystemRun {
    ///The checks it runs.
    pub checks: ::std::vec::Vec<Check>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub claim: ::std::option::Option<Claim>,
    ///When nothing of it was left to do.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub closed: ::std::option::Option<Time>,
    ///Each instance that turned the run down for what it lacks, by its name, with why.
    #[serde(
        default,
        skip_serializing_if = "::std::collections::BTreeMap::is_empty"
    )]
    pub declined: ::std::collections::BTreeMap<::std::string::String, ::std::string::String>,
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub ended: ::std::option::Option<Ended>,
    ///The run of the same combination it follows up, by its index.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub follows: ::std::option::Option<Count>,
    ///Why its last run had no outcome.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub lost: ::std::option::Option<LostRun>,
    ///The lead's last reading found no live executor that may take it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub no_executor: ::std::option::Option<bool>,
    ///Started again with no replay.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub no_replay: ::std::option::Option<bool>,
    ///When it was opened.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub opened: ::std::option::Option<Time>,
    ///The place its claim named.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub place: ::std::option::Option<Place>,
    ///The handle of its started checks, the run's name.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub run: ::std::option::Option<Place>,
    ///The run's own start.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub running: ::std::option::Option<Time>,
    pub state: RunState,
    ///The system its checks must pass on; absent for any one system.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub system: ::std::option::Option<System>,
}
///The combination a submission was tested in: its commit, the branch's revision it was formed on, and its submissions in order.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Tested {
    pub combination: Revision,
    ///The branch's revision it was formed on.
    pub on: Revision,
    ///Its submissions, in order.
    pub submissions: ::std::vec::Vec<SubmissionNumber>,
}
///A time, by RFC 3339 with its offset, as sluice host's clock read it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Time(pub ::std::string::String);
impl ::std::ops::Deref for Time {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Time> for ::std::string::String {
    fn from(value: Time) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Time {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A replay that no counted pass proves, with its key and why none does.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct UnprovenKey {
    pub key: Key,
    pub task: Check,
    ///Why no counted pass proves it.
    pub why: ::std::string::String,
}
///A way back: blamed or conflicting, which sends work back to its submitter, or a refused push or a check with no outcome, which leaves it in its step.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum WayBack {
    #[serde(rename = "blamed")]
    Blamed,
    #[serde(rename = "conflicting")]
    Conflicting,
    #[serde(rename = "a refused push")]
    ARefusedPush,
    #[serde(rename = "a check with no outcome")]
    ACheckWithNoOutcome,
}
///A withdrawal: by whom, when, and the instance a hand-over of the branch's intake went to where it withdrew the submission.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Withdrawal {
    pub at: Time,
    ///Who withdrew it.
    pub by: ::std::string::String,
    ///The instance that takes the branch's pull requests in, where a hand-over of its intake withdrew it.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub handed_over_to: ::std::option::Option<Host>,
}
impl ::livestore_schema::SchemaType for Appended {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::union([
            ::livestore_schema::value_schema::struct_([
                ("log", ::livestore_schema::value_schema::literal("log")),
                ("at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("line", <Line as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("log", ::livestore_schema::value_schema::literal("finished")),
                (
                    "line",
                    <FinishedLine as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
        ])
    }
}
impl ::livestore_schema::SchemaType for Beside {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "behind",
                <::std::option::Option<SubmissionNumber> as ::livestore_schema::SchemaType>::schema(
                ),
            ),
            (
                "why",
                <::std::option::Option<BesideWhy> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for BesideWhy {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["read", "conflict"])
    }
}
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for BranchDoc {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "base",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("branch", <Branch as ::livestore_schema::SchemaType>::schema()),
            (
                "candidates",
                <::std::vec::Vec<Candidate> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "copies",
                <::std::collections::BTreeMap<
                    ::std::string::String,
                    CopyBehind,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "covered_by",
                <::std::option::Option<
                    CoveringVerdict,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_releases",
                <::std::vec::Vec<
                    FailedRelease,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "held",
                <::std::option::Option<
                    BranchHold,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "kept",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "key_held",
                <::std::option::Option<
                    KeyHold,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "landed",
                <::std::option::Option<
                    Revision,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "landing",
                <::std::option::Option<
                    BranchDocLanding,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "lead",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("log", <BranchDocLog as ::livestore_schema::SchemaType>::schema()),
            ("next_candidate", <Count as ::livestore_schema::SchemaType>::schema()),
            ("next_place", <Count as ::livestore_schema::SchemaType>::schema()),
            (
                "outbox",
                <::std::vec::Vec<OutboxItem> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "proof_missing",
                <::std::vec::Vec<
                    ProofMissing,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "refused_writes",
                <::std::vec::Vec<
                    RefusedWrite,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "release",
                <::std::vec::Vec<Place> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("schema", <BranchDocSchema as ::livestore_schema::SchemaType>::schema()),
            (
                "start_failures",
                <::std::vec::Vec<
                    StartFailure,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("verified", <bool as ::livestore_schema::SchemaType>::schema()),
            ("window", <Count as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for BranchDocLanding {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "beside",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "commits",
                <::std::vec::Vec<
                    LandingCommit,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "covering",
                <::std::option::Option<
                    CoveringVerdict,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
            (
                "ids",
                <::std::vec::Vec<
                    SubmissionNumber,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "refused",
                <::std::option::Option<
                    BranchDocLandingRefused,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for BranchDocLandingRefused {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "words",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for BranchDocLog {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["sluice/log@1"])
    }
}
impl ::livestore_schema::SchemaType for BranchDocSchema {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["sluice/branch@1"])
    }
}
impl ::livestore_schema::SchemaType for BranchHold {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "lacks",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "read",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Candidate {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "carries",
                <::std::vec::Vec<Revision> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "every_check",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed",
                <::std::vec::Vec<FailedTask> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "id",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "not_run_runs",
                <::std::option::Option<Count> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("on", <Revision as ::livestore_schema::SchemaType>::schema()),
            (
                "opened",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "passed_at",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("ran", <Count as ::livestore_schema::SchemaType>::schema()),
            (
                "replayed",
                <Count as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "revision",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "runs",
                <::std::vec::Vec<SystemRun> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "state",
                <CandidateState as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "submissions",
                <::std::vec::Vec<SubmissionNumber> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for CandidateState {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "formed",
            "testing",
            "passed",
            "failed",
            "timed-out",
            "not-passed",
        ])
    }
}
impl ::livestore_schema::SchemaType for Check {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for CheckOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "outcome",
                <CheckOutcomeOutcome as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "why",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for CheckOutcomeOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "unproven", "none"])
    }
}
impl ::livestore_schema::SchemaType for Claim {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "by",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "dispatched",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for ConflictRecord {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "paths",
                <::std::vec::Vec<RepositoryPath> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "with",
                <::std::vec::Vec<Contested> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Contested {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "from",
                <Submitter as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "id",
                <SubmissionNumber as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for CopyBehind {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "at",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("lacks", <Revision as ::livestore_schema::SchemaType>::schema()),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
            ("why", <::std::string::String as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Count {
    fn schema() -> ::livestore_schema::ValueSchema {
        <i64 as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for CoveringVerdict {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Revision as ::livestore_schema::SchemaType>::schema()),
            ("ran", <Count as ::livestore_schema::SchemaType>::schema()),
            (
                "replayed",
                <Count as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "result",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for DecidedRecord {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::union([
            ::livestore_schema::value_schema::struct_([
                ("outcome", ::livestore_schema::value_schema::literal("landed")),
                (
                    "beside",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "covered_by",
                    <::std::option::Option<
                        CoveringVerdict,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("landed_as", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("outcome", ::livestore_schema::value_schema::literal("failed")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "failed",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "submissions",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("timed_out", <bool as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("outcome", ::livestore_schema::value_schema::literal("conflict")),
                (
                    "paths",
                    <::std::vec::Vec<
                        RepositoryPath,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "with",
                    <::std::vec::Vec<
                        Contested,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("outcome", ::livestore_schema::value_schema::literal("refused")),
                (
                    "words",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
        ])
    }
}
impl ::livestore_schema::SchemaType for Ended {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "outcomes",
                <::std::collections::BTreeMap<
                    ::std::string::String,
                    CheckOutcome,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "timed_out",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "untaken",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "why",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Envelope {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "payload",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "payloadType",
                <EnvelopePayloadType as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "signatures",
                <::std::vec::Vec<Signature> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for EnvelopePayloadType {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["application/vnd.in-toto+json"])
    }
}
impl ::livestore_schema::SchemaType for FailedRelease {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "failed",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "host",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("place", <Place as ::livestore_schema::SchemaType>::schema()),
            (
                "stopped",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("tries", <i64 as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for FailedTask {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "failed_by",
                <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "flaky",
                <::std::option::Option<
                    FlakyKey,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "hash",
                <::std::option::Option<Key> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "not_run",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "system",
                <::std::option::Option<
                    System,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("task", <Check as ::livestore_schema::SchemaType>::schema()),
            (
                "unsigned",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "unsigned_pass",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for FinishedLine {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
            ("state", <SubmissionState as ::livestore_schema::SchemaType>::schema()),
            (
                "subject",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "worktree",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for FlakyKey {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "at",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "here",
                <Outcome as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "host",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "other",
                <Recorded as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for GitRef {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Hold {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "by",
                <::std::vec::Vec<SubmissionNumber> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("until", <Time as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Home {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for HomeDoc {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Home as ::livestore_schema::SchemaType>::schema()),
            (
                "came_from",
                <::std::option::Option<HomeDocCameFrom> as ::livestore_schema::SchemaType>::schema(
                ),
            ),
            (
                "chosen_at",
                <::std::option::Option<Revision> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "closed",
                <::std::option::Option<HomeDocClosed> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "moving",
                <::std::option::Option<HomeDocMoving> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "schema",
                <HomeDocSchema as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "state",
                <HomeState as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for HomeDocCameFrom {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "carried",
                <::std::collections::BTreeMap<
                    ::std::string::String,
                    SubmissionNumber,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("home", <Home as ::livestore_schema::SchemaType>::schema()),
            (
                "host",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for HomeDocClosed {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "carried",
                <::std::collections::BTreeMap<
                    ::std::string::String,
                    HomeDocClosedCarriedValue,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("to", <Home as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for HomeDocClosedCarriedValue {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "host",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "number",
                <SubmissionNumber as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for HomeDocMoving {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "chosen_at",
                <::std::option::Option<Revision> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
            ("to", <Home as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for HomeDocSchema {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["sluice/home@1"])
    }
}
impl ::livestore_schema::SchemaType for HomeState {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["open", "moving", "closed"])
    }
}
impl ::livestore_schema::SchemaType for Host {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for InStep {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "name",
                <QueueStep as ::livestore_schema::SchemaType>::schema(),
            ),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "ways_back",
                <::std::vec::Vec<KeptWayBack> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for KeptWayBack {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("first", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "name",
                <WayBack as ::livestore_schema::SchemaType>::schema(),
            ),
            ("times", <i64 as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Key {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for KeyHold {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Revision as ::livestore_schema::SchemaType>::schema()),
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            (
                "file",
                <RepositoryPath as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "ids",
                <::std::vec::Vec<SubmissionNumber> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "why",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for LandingCommit {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "commit",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "id",
                <SubmissionNumber as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "tested",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Line {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::union([
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("submitted")),
                ("head", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("withdrawn")),
                (
                    "by",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "handed_over_to",
                    <::std::option::Option<
                        Host,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("amended")),
                (
                    "after",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
                ("priority", <i64 as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("moved")),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("found_landed")),
                (
                    "ids",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("conflict")),
                ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
                (
                    "paths",
                    <::std::vec::Vec<
                        RepositoryPath,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "with",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("testing")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("place", <Place as ::livestore_schema::SchemaType>::schema()),
                (
                    "submissions",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("ran")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("hash", <Key as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                ("outcome", <Outcome as ::livestore_schema::SchemaType>::schema()),
                ("task", <Check as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("replayed")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "from_run_at",
                    <::std::option::Option<
                        Time,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("hash", <Key as ::livestore_schema::SchemaType>::schema()),
                ("outcome", <Outcome as ::livestore_schema::SchemaType>::schema()),
                ("task", <Check as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("moving")),
                (
                    "chosen_at",
                    <::std::option::Option<
                        Revision,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("to", <Home as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("stayed")),
                (
                    "chosen_at",
                    <::std::option::Option<
                        Revision,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("carried")),
                (
                    "numbers",
                    <::std::collections::BTreeMap<
                        ::std::string::String,
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("to", <Home as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("took")),
                ("by", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "from",
                    <::std::option::Option<
                        Host,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("unsigned")),
                (
                    "checks",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("claimed")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "unanswered",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("opened")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("run", <Count as ::livestore_schema::SchemaType>::schema()),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("running")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("run", <Count as ::livestore_schema::SchemaType>::schema()),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("ended")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("run", <Count as ::livestore_schema::SchemaType>::schema()),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "why",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("closed")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("run", <Count as ::livestore_schema::SchemaType>::schema()),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("forge_refused")),
                (
                    "ids",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "words",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("lapsed")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("declined")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "why",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("lost")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "not_run",
                    <::std::vec::Vec<NotRun> as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("unproven")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "keys",
                    <::std::vec::Vec<
                        UnprovenKey,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "tasks",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("uncounted")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "tasks",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("detail")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "detail",
                    <::std::option::Option<
                        RunDetail,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "kept_out",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "refusals_unread",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "refused",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "system",
                    <::std::option::Option<
                        System,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("result")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "failed",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "result",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("blamed")),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("landing")),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "ids",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("landed")),
                (
                    "beside",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "ids",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("held")),
                ("lacks", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("read", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("key_held")),
                ("check", <Check as ::livestore_schema::SchemaType>::schema()),
                ("combination", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("file", <RepositoryPath as ::livestore_schema::SchemaType>::schema()),
                (
                    "ids",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("key_hold_ended")),
                ("check", <Check as ::livestore_schema::SchemaType>::schema()),
                (
                    "revision",
                    <::std::option::Option<
                        Revision,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("accepted")),
                ("lacked", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("copy-behind")),
                (
                    "copy",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                ("lacks", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "why",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("copy-levelled")),
                ("copy", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("read-refused")),
                (
                    "asked",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "intake",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "pool",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "remote",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "said",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("read-again")),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "intake",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "pool",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "remote",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                ("rounds", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since", <Time as ::livestore_schema::SchemaType>::schema()),
                ("stood", <Count as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("proof-missing")),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "why",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("proof-kept")),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since", <Time as ::livestore_schema::SchemaType>::schema()),
                ("stood", <Count as ::livestore_schema::SchemaType>::schema()),
                (
                    "why",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("start-failed")),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                (
                    "step",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "words",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("started-again")),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since", <Time as ::livestore_schema::SchemaType>::schema()),
                (
                    "step",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                ("stood", <Count as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("refused")),
                ("expected", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "found",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "ids",
                    <::std::vec::Vec<
                        SubmissionNumber,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("released")),
                (
                    "accepted",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("place", <Place as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("release_failed")),
                (
                    "failed",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "held",
                    <::std::option::Option<
                        bool,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("place", <Place as ::livestore_schema::SchemaType>::schema()),
                ("tries", <i64 as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("gone")),
                (
                    "failed",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("place", <Place as ::livestore_schema::SchemaType>::schema()),
                ("ran", <bool as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("protected")),
                (
                    "by",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "host",
                    <::std::option::Option<
                        Host,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("ref", <GitRef as ::livestore_schema::SchemaType>::schema()),
                (
                    "to",
                    <::std::option::Option<
                        ::std::string::String,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("protected-ended")),
                (
                    "command",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                ("first", <Time as ::livestore_schema::SchemaType>::schema()),
                ("host", <Host as ::livestore_schema::SchemaType>::schema()),
                ("last", <Time as ::livestore_schema::SchemaType>::schema()),
                ("ref", <GitRef as ::livestore_schema::SchemaType>::schema()),
                ("times", <Count as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("event", ::livestore_schema::value_schema::literal("pending")),
                ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
                (
                    "notification",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "why",
                    <::std::string::String as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
        ])
    }
}
impl ::livestore_schema::SchemaType for LostRun {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("host", <Host as ::livestore_schema::SchemaType>::schema()),
            (
                "not_run",
                <::std::vec::Vec<NotRun> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "system",
                <::std::option::Option<System> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for NotRun {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "key",
                <::std::option::Option<Key> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "reason",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            ("task", <Check as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for OutboxItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "id",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "submission",
                <SubmissionNumber as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "told",
                <DecidedRecord as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Outcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["pass", "fail"])
    }
}
impl ::livestore_schema::SchemaType for Place {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for ProofMissing {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("host", <Host as ::livestore_schema::SchemaType>::schema()),
            ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "why",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Put {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::union([
            ::livestore_schema::value_schema::struct_([
                ("kind", ::livestore_schema::value_schema::literal("branch")),
                (
                    "branch",
                    <BranchDoc as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("kind", ::livestore_schema::value_schema::literal("home")),
                (
                    "home",
                    <HomeDoc as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                (
                    "kind",
                    ::livestore_schema::value_schema::literal("submission"),
                ),
                (
                    "submission",
                    <Submission as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                (
                    "kind",
                    ::livestore_schema::value_schema::literal("finished"),
                ),
                (
                    "submission",
                    <Submission as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
        ])
    }
}
impl ::livestore_schema::SchemaType for QueueStep {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["intake", "combine", "gate", "land"])
    }
}
impl ::livestore_schema::SchemaType for Recorded {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "branch",
                <Branch as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "combination",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "host",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome",
                <Outcome as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for RefusedWrite {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "command",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            ("first", <Time as ::livestore_schema::SchemaType>::schema()),
            ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
            ("host", <Host as ::livestore_schema::SchemaType>::schema()),
            ("last", <Time as ::livestore_schema::SchemaType>::schema()),
            ("ref", <GitRef as ::livestore_schema::SchemaType>::schema()),
            ("times", <Count as ::livestore_schema::SchemaType>::schema()),
            (
                "to",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Removed {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "id",
                <SubmissionNumber as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "kind",
                <RemovedKind as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for RemovedKind {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["submission"])
    }
}
impl ::livestore_schema::SchemaType for Repository {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for RepositoryPath {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Revision {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for RunDetail {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "changed",
                <::std::vec::Vec<RepositoryPath> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "estimate_ms",
                <::std::option::Option<Count> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "took_ms",
                <::std::option::Option<Count> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for RunState {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "open", "claimed", "running", "ended", "closed",
        ])
    }
}
impl ::livestore_schema::SchemaType for SentBack {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "name",
                <WayBack as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Signature {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "keyid",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("sig", <::std::string::String as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for SignedRecord {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "combination",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "envelope",
                <Envelope as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "system",
                <::std::option::Option<System> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Signer {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for StartFailure {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("host", <Host as ::livestore_schema::SchemaType>::schema()),
            ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
            ("since", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "step",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "words",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Submission {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "act",
                <::std::option::Option<
                    SubmissionNumber,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "after",
                <::std::vec::Vec<
                    SubmissionNumber,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("attempt", <i64 as ::livestore_schema::SchemaType>::schema()),
            (
                "beside",
                <::std::option::Option<
                    Beside,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("branch", <Branch as ::livestore_schema::SchemaType>::schema()),
            (
                "carried_from",
                <::std::option::Option<Home> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "conflict",
                <::std::option::Option<
                    ConflictRecord,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "covered_by",
                <::std::option::Option<
                    CoveringVerdict,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "drive",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed",
                <::std::vec::Vec<FailedTask> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("from", <Submitter as ::livestore_schema::SchemaType>::schema()),
            ("head", <Revision as ::livestore_schema::SchemaType>::schema()),
            (
                "held",
                <::std::option::Option<Hold> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("id", <SubmissionNumber as ::livestore_schema::SchemaType>::schema()),
            (
                "landed_as",
                <::std::option::Option<
                    Revision,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "landed_elsewhere",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("priority", <i64 as ::livestore_schema::SchemaType>::schema()),
            (
                "result",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "runs_with_no_outcome",
                <::std::option::Option<
                    Count,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("schema", <SubmissionSchema as ::livestore_schema::SchemaType>::schema()),
            (
                "sent_back",
                <::std::option::Option<
                    SentBack,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("state", <SubmissionState as ::livestore_schema::SchemaType>::schema()),
            (
                "step",
                <::std::option::Option<
                    InStep,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "subject",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("submitted", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "tested",
                <::std::option::Option<
                    Tested,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "under_test_ms",
                <::std::option::Option<
                    Count,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "under_test_since",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "was",
                <::std::option::Option<
                    SubmissionNumber,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "withdrawn",
                <::std::option::Option<
                    Withdrawal,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for SubmissionNumber {
    fn schema() -> ::livestore_schema::ValueSchema {
        <i64 as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for SubmissionSchema {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["sluice/submission@1"])
    }
}
impl ::livestore_schema::SchemaType for SubmissionState {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "queued",
            "waiting",
            "testing",
            "passed",
            "landing",
            "refused",
            "landed",
            "failed",
            "conflict",
            "withdrawn",
        ])
    }
}
impl ::livestore_schema::SchemaType for Submitter {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "agent",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "head",
                <::std::option::Option<Branch> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "host",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "worktree",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for System {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for SystemRun {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "checks",
                <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "claim",
                <::std::option::Option<
                    Claim,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "closed",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "declined",
                <::std::collections::BTreeMap<
                    ::std::string::String,
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "ended",
                <::std::option::Option<
                    Ended,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "follows",
                <::std::option::Option<
                    Count,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "lost",
                <::std::option::Option<
                    LostRun,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "no_executor",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "no_replay",
                <::std::option::Option<bool> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "opened",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "place",
                <::std::option::Option<
                    Place,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "run",
                <::std::option::Option<
                    Place,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "running",
                <::std::option::Option<Time> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("state", <RunState as ::livestore_schema::SchemaType>::schema()),
            (
                "system",
                <::std::option::Option<
                    System,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Tested {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "combination",
                <Revision as ::livestore_schema::SchemaType>::schema(),
            ),
            ("on", <Revision as ::livestore_schema::SchemaType>::schema()),
            (
                "submissions",
                <::std::vec::Vec<SubmissionNumber> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Time {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for UnprovenKey {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("key", <Key as ::livestore_schema::SchemaType>::schema()),
            ("task", <Check as ::livestore_schema::SchemaType>::schema()),
            (
                "why",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for WayBack {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "blamed",
            "conflicting",
            "a refused push",
            "a check with no outcome",
        ])
    }
}
impl ::livestore_schema::SchemaType for Withdrawal {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "by",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "handed_over_to",
                <::std::option::Option<Host> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 6,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 6's events share: the names and values of a branch's records, each document and each line of its logs as sluice writes them less the host's own parts, a write's put, appended line and removal, and a signed run's envelope.\",\n  \"$defs\": {\n    \"repository\": {\n      \"description\": \"The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"branch\": { \"description\": \"A branch, by its name in git.\", \"type\": \"string\", \"minLength\": 1 },\n    \"revision\": {\n      \"description\": \"A commit, by its full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"submission_number\": {\n      \"description\": \"A submission, by the number that the branch's records give it.\",\n      \"type\": \"integer\",\n      \"minimum\": 1,\n      \"maximum\": 9007199254740991\n    },\n    \"count\": {\n      \"description\": \"A count, a whole number from 0.\",\n      \"type\": \"integer\",\n      \"minimum\": 0,\n      \"maximum\": 9007199254740991\n    },\n    \"time\": {\n      \"description\": \"A time, by RFC 3339 with its offset, as sluice host's clock read it.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"place\": {\n      \"description\": \"A place sluice made, by its name: segments joined by /, none empty, with no leading /, as sluice/try/<branch>/<n>. A place named by a path on the host is the host's own, and is no place here.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)*$\"\n    },\n    \"repository_path\": {\n      \"description\": \"A path in the repository, relative to its top, with no leading /.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]\"\n    },\n    \"host\": {\n      \"description\": \"An instance of sluice, by the name its peers know it by.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"home\": {\n      \"description\": \"A home of a branch's queue: here, for a host's own files, or a remote's name.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"check\": {\n      \"description\": \"A check or a task, by the name the branch's gate gives it.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"system\": {\n      \"description\": \"A system, by the name the branch's policy gives it.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"key\": {\n      \"description\": \"A check's key: the task runner's hash of its inputs.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"git_ref\": {\n      \"description\": \"A ref, by its full name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"outcome\": {\n      \"description\": \"A check's result: pass or fail.\",\n      \"type\": \"string\",\n      \"enum\": [\"pass\", \"fail\"]\n    },\n    \"submission_state\": {\n      \"description\": \"A submission's state: queued; waiting on a submission it lands after; testing; passed; landing; refused, its landing refused by the forge; landed; failed, blamed for a failure; conflict; or withdrawn.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"queued\",\n        \"waiting\",\n        \"testing\",\n        \"passed\",\n        \"landing\",\n        \"refused\",\n        \"landed\",\n        \"failed\",\n        \"conflict\",\n        \"withdrawn\"\n      ]\n    },\n    \"queue_step\": {\n      \"description\": \"A step of the queue: intake, combine, gate or land.\",\n      \"type\": \"string\",\n      \"enum\": [\"intake\", \"combine\", \"gate\", \"land\"]\n    },\n    \"way_back\": {\n      \"description\": \"A way back: blamed or conflicting, which sends work back to its submitter, or a refused push or a check with no outcome, which leaves it in its step.\",\n      \"type\": \"string\",\n      \"enum\": [\"blamed\", \"conflicting\", \"a refused push\", \"a check with no outcome\"]\n    },\n    \"candidate_state\": {\n      \"description\": \"A combination's state: formed, testing, passed, failed, timed out, or not passed where a run no host took ended at its time limit.\",\n      \"type\": \"string\",\n      \"enum\": [\"formed\", \"testing\", \"passed\", \"failed\", \"timed-out\", \"not-passed\"]\n    },\n    \"run_state\": {\n      \"description\": \"A run's state, moving only forward: open, claimed, running, ended or closed.\",\n      \"type\": \"string\",\n      \"enum\": [\"open\", \"claimed\", \"running\", \"ended\", \"closed\"]\n    },\n    \"home_state\": {\n      \"description\": \"A home's state: open, moving, or closed.\",\n      \"type\": \"string\",\n      \"enum\": [\"open\", \"moving\", \"closed\"]\n    },\n    \"submitter\": {\n      \"description\": \"Who submitted: the agent and the work, by the driver's names. A path on the host and a session are the host's own, and are not here.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"agent\", \"worktree\"],\n      \"properties\": {\n        \"agent\": { \"description\": \"The agent that submitted.\", \"type\": \"string\", \"minLength\": 1 },\n        \"worktree\": {\n          \"description\": \"The work submitted, as its driver names it: a checkout's branch, or a pull request's pull/<n>.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"head\": {\n          \"description\": \"The branch a pull request was opened from; absent for a worktree's own submission.\",\n          \"$ref\": \"#/$defs/branch\"\n        },\n        \"host\": { \"description\": \"The instance the submit ran on.\", \"$ref\": \"#/$defs/host\" }\n      }\n    },\n    \"contested\": {\n      \"description\": \"A submission contested in a conflict, with who submitted it.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"id\", \"from\"],\n      \"properties\": {\n        \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n        \"from\": { \"$ref\": \"#/$defs/submitter\" }\n      }\n    },\n    \"covering_verdict\": {\n      \"description\": \"The verdict that covers a branch's revision: the revision of the branch whose landing named it, its result, and how many checks it ran and replayed.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"at\", \"result\", \"ran\", \"replayed\"],\n      \"properties\": {\n        \"at\": {\n          \"description\": \"The branch's revision that landed on it.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"result\": {\n          \"description\": \"Its result, in words: passed.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"ran\": { \"description\": \"How many checks it ran.\", \"$ref\": \"#/$defs/count\" },\n        \"replayed\": { \"description\": \"How many checks it replayed.\", \"$ref\": \"#/$defs/count\" }\n      }\n    },\n    \"not_run\": {\n      \"description\": \"A check a run did not judge, with why, and the key of the record that is missing where the check profile names one.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"task\", \"reason\"],\n      \"properties\": {\n        \"task\": { \"$ref\": \"#/$defs/check\" },\n        \"reason\": { \"description\": \"Why, for the person told of it.\", \"type\": \"string\" },\n        \"key\": {\n          \"description\": \"The key of the task runner's record that is missing.\",\n          \"$ref\": \"#/$defs/key\"\n        }\n      }\n    },\n    \"run_detail\": {\n      \"description\": \"What a runner said of a whole run beyond its results, which is shown and never read for a verdict.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [],\n      \"properties\": {\n        \"took_ms\": {\n          \"description\": \"How long the run took, in milliseconds.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"estimate_ms\": {\n          \"description\": \"How long the runner estimates it would have taken with nothing replayed, in milliseconds.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"changed\": {\n          \"description\": \"The files the runner took as changed.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/repository_path\" }\n        }\n      }\n    },\n    \"unproven_key\": {\n      \"description\": \"A replay that no counted pass proves, with its key and why none does.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"task\", \"key\", \"why\"],\n      \"properties\": {\n        \"task\": { \"$ref\": \"#/$defs/check\" },\n        \"key\": { \"$ref\": \"#/$defs/key\" },\n        \"why\": { \"description\": \"Why no counted pass proves it.\", \"type\": \"string\" }\n      }\n    },\n    \"recorded\": {\n      \"description\": \"A result recorded under a key, as a submitter is pointed at it. Where its output is kept, and a session's worktree, are the host's own, and are not here.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"outcome\", \"at\", \"branch\", \"combination\"],\n      \"properties\": {\n        \"outcome\": { \"$ref\": \"#/$defs/outcome\" },\n        \"at\": { \"description\": \"When it was recorded.\", \"$ref\": \"#/$defs/time\" },\n        \"branch\": { \"description\": \"The branch whose run recorded it.\", \"$ref\": \"#/$defs/branch\" },\n        \"combination\": {\n          \"description\": \"The combination it was recorded for.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"host\": { \"description\": \"The instance that ran it.\", \"$ref\": \"#/$defs/host\" }\n      }\n    },\n    \"flaky_key\": {\n      \"description\": \"A task read as failed because its key holds a pass and a fail: what this run observed, and the newest result at the key that says otherwise.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"here\", \"other\"],\n      \"properties\": {\n        \"here\": { \"description\": \"What this run observed.\", \"$ref\": \"#/$defs/outcome\" },\n        \"at\": { \"description\": \"When this run's result was recorded.\", \"$ref\": \"#/$defs/time\" },\n        \"host\": {\n          \"description\": \"The instance that ran this run's check.\",\n          \"$ref\": \"#/$defs/host\"\n        },\n        \"other\": {\n          \"description\": \"The newest result recorded at the key that says otherwise.\",\n          \"$ref\": \"#/$defs/recorded\"\n        }\n      }\n    },\n    \"failed_task\": {\n      \"description\": \"A required check that failed, or was left with no result. Where what it printed is kept is the host's own, and is not here.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"task\"],\n      \"properties\": {\n        \"task\": { \"$ref\": \"#/$defs/check\" },\n        \"hash\": {\n          \"description\": \"Its key; absent for a check no run gave a key.\",\n          \"$ref\": \"#/$defs/key\"\n        },\n        \"flaky\": { \"description\": \"Its key held a pass and a fail.\", \"$ref\": \"#/$defs/flaky_key\" },\n        \"system\": {\n          \"description\": \"The system it failed on, or was missing on.\",\n          \"$ref\": \"#/$defs/system\"\n        },\n        \"not_run\": {\n          \"description\": \"Why the check could not run, or why no host took its run.\",\n          \"type\": \"string\"\n        },\n        \"failed_by\": {\n          \"description\": \"The tasks it depends on that ran and failed.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/check\" }\n        },\n        \"unsigned\": {\n          \"description\": \"Why the combination's tree does not bear out the check's key.\",\n          \"type\": \"string\"\n        },\n        \"unsigned_pass\": {\n          \"description\": \"Why no signed result the gate counts bears out the check's pass.\",\n          \"type\": \"string\"\n        }\n      }\n    },\n    \"tested\": {\n      \"description\": \"The combination a submission was tested in: its commit, the branch's revision it was formed on, and its submissions in order.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"combination\", \"on\", \"submissions\"],\n      \"properties\": {\n        \"combination\": { \"$ref\": \"#/$defs/revision\" },\n        \"on\": {\n          \"description\": \"The branch's revision it was formed on.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"submissions\": {\n          \"description\": \"Its submissions, in order.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n        }\n      }\n    },\n    \"conflict_record\": {\n      \"description\": \"A conflict: the paths it is on, and each submission contested.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"paths\", \"with\"],\n      \"properties\": {\n        \"paths\": {\n          \"description\": \"The paths in conflict.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/repository_path\" }\n        },\n        \"with\": {\n          \"description\": \"Each submission contested.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/contested\" }\n        }\n      }\n    },\n    \"withdrawal\": {\n      \"description\": \"A withdrawal: by whom, when, and the instance a hand-over of the branch's intake went to where it withdrew the submission.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"by\", \"at\"],\n      \"properties\": {\n        \"by\": { \"description\": \"Who withdrew it.\", \"type\": \"string\", \"minLength\": 1 },\n        \"at\": { \"$ref\": \"#/$defs/time\" },\n        \"handed_over_to\": {\n          \"description\": \"The instance that takes the branch's pull requests in, where a hand-over of its intake withdrew it.\",\n          \"$ref\": \"#/$defs/host\"\n        }\n      }\n    },\n    \"hold\": {\n      \"description\": \"What a passed submission waits for: the deeper combination under test, by its submissions, and when the hold runs out.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"by\", \"until\"],\n      \"properties\": {\n        \"by\": {\n          \"description\": \"The submissions of the deeper combination.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n        },\n        \"until\": { \"description\": \"When the hold runs out.\", \"$ref\": \"#/$defs/time\" }\n      }\n    },\n    \"beside\": {\n      \"description\": \"Work no required check reads at the branch's revision: landed beside the chain where it names nothing, or waiting behind the entry it names, for why: read, where a formed combination's checks would read it, or conflict, where it does not merge cleanly with the work of that entry.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [],\n      \"properties\": {\n        \"behind\": {\n          \"description\": \"The entry it waits behind.\",\n          \"$ref\": \"#/$defs/submission_number\"\n        },\n        \"why\": { \"description\": \"Why it waits.\", \"type\": \"string\", \"enum\": [\"read\", \"conflict\"] }\n      }\n    },\n    \"kept_way_back\": {\n      \"description\": \"A way back that left a submission in its step, with its first time and how many times it came.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"name\", \"first\", \"times\"],\n      \"properties\": {\n        \"name\": { \"$ref\": \"#/$defs/way_back\" },\n        \"first\": { \"$ref\": \"#/$defs/time\" },\n        \"times\": {\n          \"description\": \"How many times it came.\",\n          \"type\": \"integer\",\n          \"minimum\": 1,\n          \"maximum\": 9007199254740991\n        }\n      }\n    },\n    \"in_step\": {\n      \"description\": \"The step a submission stands in, since when, and each way back that left it there.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"name\", \"since\"],\n      \"properties\": {\n        \"name\": { \"$ref\": \"#/$defs/queue_step\" },\n        \"since\": { \"$ref\": \"#/$defs/time\" },\n        \"ways_back\": {\n          \"description\": \"Each way back that left it there.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/kept_way_back\" }\n        }\n      }\n    },\n    \"sent_back\": {\n      \"description\": \"The way back that sent a submission's work back, and when.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"name\", \"at\"],\n      \"properties\": { \"name\": { \"$ref\": \"#/$defs/way_back\" }, \"at\": { \"$ref\": \"#/$defs/time\" } }\n    },\n    \"submission\": {\n      \"description\": \"A submission's document, submissions/<n>.json while it lives and .finished/<n>.json once it is finished, in sluice's form sluice/submission@1. Its trace context, its span, and where its runs' output is kept are the host's own, and are not here.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"schema\",\n        \"id\",\n        \"branch\",\n        \"head\",\n        \"from\",\n        \"submitted\",\n        \"after\",\n        \"priority\",\n        \"attempt\",\n        \"state\"\n      ],\n      \"properties\": {\n        \"schema\": { \"description\": \"The document's form.\", \"const\": \"sluice/submission@1\" },\n        \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n        \"branch\": { \"description\": \"The branch it was submitted to.\", \"$ref\": \"#/$defs/branch\" },\n        \"head\": { \"description\": \"The commit submitted.\", \"$ref\": \"#/$defs/revision\" },\n        \"from\": { \"$ref\": \"#/$defs/submitter\" },\n        \"submitted\": { \"description\": \"When it was submitted.\", \"$ref\": \"#/$defs/time\" },\n        \"after\": {\n          \"description\": \"The submissions it lands after.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n        },\n        \"priority\": {\n          \"description\": \"Its priority: a higher number lands sooner.\",\n          \"type\": \"integer\",\n          \"minimum\": -9007199254740991,\n          \"maximum\": 9007199254740991\n        },\n        \"attempt\": {\n          \"description\": \"How many times its work has been submitted to the branch, this time counted.\",\n          \"type\": \"integer\",\n          \"minimum\": 1,\n          \"maximum\": 9007199254740991\n        },\n        \"state\": { \"$ref\": \"#/$defs/submission_state\" },\n        \"tested\": {\n          \"description\": \"The combination it was last tested in.\",\n          \"$ref\": \"#/$defs/tested\"\n        },\n        \"result\": {\n          \"description\": \"Its combination's result, in words.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"failed\": {\n          \"description\": \"The checks its combination failed.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/failed_task\" }\n        },\n        \"conflict\": { \"$ref\": \"#/$defs/conflict_record\" },\n        \"withdrawn\": { \"$ref\": \"#/$defs/withdrawal\" },\n        \"landed_as\": { \"description\": \"The commit that landed it.\", \"$ref\": \"#/$defs/revision\" },\n        \"landed_elsewhere\": {\n          \"description\": \"Landed by a landing this queue did not make, found when the branch already held its work.\",\n          \"type\": \"boolean\"\n        },\n        \"was\": {\n          \"description\": \"Its number in the home it was carried from.\",\n          \"$ref\": \"#/$defs/submission_number\"\n        },\n        \"carried_from\": {\n          \"description\": \"The home it was carried from, beside was.\",\n          \"$ref\": \"#/$defs/home\"\n        },\n        \"held\": {\n          \"description\": \"Passed and waiting to land with a deeper combination.\",\n          \"$ref\": \"#/$defs/hold\"\n        },\n        \"subject\": {\n          \"description\": \"The submitter's words for what lands.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"beside\": { \"$ref\": \"#/$defs/beside\" },\n        \"covered_by\": {\n          \"description\": \"For work landed beside the chain, the verdict that covered the revision it landed on.\",\n          \"$ref\": \"#/$defs/covering_verdict\"\n        },\n        \"act\": {\n          \"description\": \"The first head of the act it was submitted in, where the act gave several.\",\n          \"$ref\": \"#/$defs/submission_number\"\n        },\n        \"drive\": {\n          \"description\": \"The drive its work belongs to, as its submit named it.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"under_test_ms\": {\n          \"description\": \"The milliseconds a combination holding it was under test.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"under_test_since\": {\n          \"description\": \"Since when a combination holding it is under test.\",\n          \"$ref\": \"#/$defs/time\"\n        },\n        \"runs_with_no_outcome\": {\n          \"description\": \"The runs of its combinations that decided nothing.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"step\": { \"$ref\": \"#/$defs/in_step\" },\n        \"sent_back\": { \"$ref\": \"#/$defs/sent_back\" }\n      }\n    },\n    \"finished_line\": {\n      \"description\": \"A line of the branch's finished index, finished.jsonl: a finished submission, its state, its work and its subject.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"id\", \"state\", \"worktree\"],\n      \"properties\": {\n        \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n        \"state\": { \"$ref\": \"#/$defs/submission_state\" },\n        \"worktree\": {\n          \"description\": \"Its work, as its driver names it.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"subject\": { \"description\": \"Its submission's subject.\", \"type\": \"string\", \"minLength\": 1 }\n      }\n    },\n    \"home_doc\": {\n      \"description\": \"A home's document, home.json, in sluice's form sluice/home@1: where the branch's queue lives, the revision whose policy chose it, and whether it is open, moving or closed.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"schema\", \"at\", \"state\"],\n      \"properties\": {\n        \"schema\": { \"description\": \"The document's form.\", \"const\": \"sluice/home@1\" },\n        \"at\": { \"$ref\": \"#/$defs/home\" },\n        \"chosen_at\": {\n          \"description\": \"The branch's revision whose policy chose it.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"state\": { \"$ref\": \"#/$defs/home_state\" },\n        \"moving\": {\n          \"description\": \"While moving: where to, the revision whose policy named it, and since when.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"to\", \"since\"],\n          \"properties\": {\n            \"to\": { \"$ref\": \"#/$defs/home\" },\n            \"chosen_at\": { \"$ref\": \"#/$defs/revision\" },\n            \"since\": { \"$ref\": \"#/$defs/time\" }\n          }\n        },\n        \"came_from\": {\n          \"description\": \"The move that opened it: the home it came from, the instance whose own files that was, and each number carried, as it was there and as it is here.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"home\", \"carried\"],\n          \"properties\": {\n            \"home\": { \"$ref\": \"#/$defs/home\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"carried\": {\n              \"description\": \"Each number carried, by its number there.\",\n              \"type\": \"object\",\n              \"additionalProperties\": {\n                \"description\": \"Its number here.\",\n                \"$ref\": \"#/$defs/submission_number\"\n              }\n            }\n          }\n        },\n        \"closed\": {\n          \"description\": \"Once closed: the home that took it, and each submission carried there by its number here.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"to\", \"carried\"],\n          \"properties\": {\n            \"to\": { \"$ref\": \"#/$defs/home\" },\n            \"carried\": {\n              \"description\": \"Each submission carried, by its number here.\",\n              \"type\": \"object\",\n              \"additionalProperties\": {\n                \"description\": \"Its number in the home that took it, and the instance whose own files that is.\",\n                \"type\": \"object\",\n                \"additionalProperties\": false,\n                \"required\": [\"number\"],\n                \"properties\": {\n                  \"number\": { \"$ref\": \"#/$defs/submission_number\" },\n                  \"host\": { \"$ref\": \"#/$defs/host\" }\n                }\n              }\n            }\n          }\n        }\n      }\n    },\n    \"claim\": {\n      \"description\": \"Who holds a run, an instance or a pool's job pool/<pool>/<n>, and when it claimed.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"by\", \"at\"],\n      \"properties\": {\n        \"by\": {\n          \"description\": \"The instance, or the pool's job, that holds it.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"at\": { \"$ref\": \"#/$defs/time\" },\n        \"dispatched\": {\n          \"description\": \"For a pool's claim, when its job was dispatched.\",\n          \"$ref\": \"#/$defs/time\"\n        }\n      }\n    },\n    \"check_outcome\": {\n      \"description\": \"One check's outcome at a run's end: passed, failed, unproven where a replay no counted pass proved, or none, with why.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"outcome\"],\n      \"properties\": {\n        \"outcome\": {\n          \"description\": \"The outcome.\",\n          \"type\": \"string\",\n          \"enum\": [\"passed\", \"failed\", \"unproven\", \"none\"]\n        },\n        \"why\": { \"description\": \"For none, why.\", \"type\": \"string\" }\n      }\n    },\n    \"ended\": {\n      \"description\": \"A run's end: when, each check it was given with its outcome, whether its time limit ended it, why it ended with nothing run, and whether no host took it.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"at\"],\n      \"properties\": {\n        \"at\": { \"$ref\": \"#/$defs/time\" },\n        \"outcomes\": {\n          \"description\": \"Each check it was given, by its name, with its outcome.\",\n          \"type\": \"object\",\n          \"additionalProperties\": { \"$ref\": \"#/$defs/check_outcome\" }\n        },\n        \"timed_out\": { \"description\": \"Its time limit ended it.\", \"type\": \"boolean\" },\n        \"why\": {\n          \"description\": \"Why it ended with checks undecided or nothing run.\",\n          \"type\": \"string\"\n        },\n        \"untaken\": {\n          \"description\": \"It ended at the time limit with no live executor that may take it.\",\n          \"type\": \"boolean\"\n        }\n      }\n    },\n    \"lost_run\": {\n      \"description\": \"A run that left checks not run and judged nothing: the instance it was read on, its system, and each check it left not run.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"host\", \"not_run\"],\n      \"properties\": {\n        \"host\": { \"$ref\": \"#/$defs/host\" },\n        \"system\": { \"$ref\": \"#/$defs/system\" },\n        \"not_run\": {\n          \"description\": \"Each check it left not run, in the run's order.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/not_run\" }\n        }\n      }\n    },\n    \"system_run\": {\n      \"description\": \"One run of a combination: the required checks that need one system, or any one system.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"checks\", \"state\"],\n      \"properties\": {\n        \"system\": {\n          \"description\": \"The system its checks must pass on; absent for any one system.\",\n          \"$ref\": \"#/$defs/system\"\n        },\n        \"checks\": {\n          \"description\": \"The checks it runs.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/check\" }\n        },\n        \"state\": { \"$ref\": \"#/$defs/run_state\" },\n        \"place\": { \"description\": \"The place its claim named.\", \"$ref\": \"#/$defs/place\" },\n        \"run\": {\n          \"description\": \"The handle of its started checks, the run's name.\",\n          \"$ref\": \"#/$defs/place\"\n        },\n        \"no_replay\": { \"description\": \"Started again with no replay.\", \"type\": \"boolean\" },\n        \"declined\": {\n          \"description\": \"Each instance that turned the run down for what it lacks, by its name, with why.\",\n          \"type\": \"object\",\n          \"additionalProperties\": { \"description\": \"Why it turned the run down.\", \"type\": \"string\" }\n        },\n        \"lost\": { \"description\": \"Why its last run had no outcome.\", \"$ref\": \"#/$defs/lost_run\" },\n        \"opened\": { \"description\": \"When it was opened.\", \"$ref\": \"#/$defs/time\" },\n        \"claim\": { \"$ref\": \"#/$defs/claim\" },\n        \"running\": { \"description\": \"The run's own start.\", \"$ref\": \"#/$defs/time\" },\n        \"ended\": { \"$ref\": \"#/$defs/ended\" },\n        \"closed\": { \"description\": \"When nothing of it was left to do.\", \"$ref\": \"#/$defs/time\" },\n        \"follows\": {\n          \"description\": \"The run of the same combination it follows up, by its index.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"no_executor\": {\n          \"description\": \"The lead's last reading found no live executor that may take it.\",\n          \"type\": \"boolean\"\n        }\n      }\n    },\n    \"candidate\": {\n      \"description\": \"A combination: the branch's revision it was formed on, extended in order by its submissions. Where its runs' output is kept is the host's own, and is not here.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"id\", \"on\", \"submissions\", \"revision\", \"state\", \"ran\", \"replayed\"],\n      \"properties\": {\n        \"id\": {\n          \"description\": \"The combination's id, as the branch's records give it.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"on\": {\n          \"description\": \"The branch's revision it was formed on.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"submissions\": {\n          \"description\": \"Its submissions, in order.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n        },\n        \"revision\": { \"description\": \"Its commit.\", \"$ref\": \"#/$defs/revision\" },\n        \"state\": { \"$ref\": \"#/$defs/candidate_state\" },\n        \"runs\": {\n          \"description\": \"Its runs, one for each system its checks need.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/system_run\" }\n        },\n        \"opened\": { \"description\": \"When it was chosen for testing.\", \"$ref\": \"#/$defs/time\" },\n        \"failed\": {\n          \"description\": \"The checks it failed.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/failed_task\" }\n        },\n        \"every_check\": {\n          \"description\": \"Started on a revision covered by no verdict, so every required check had to run.\",\n          \"type\": \"boolean\"\n        },\n        \"ran\": { \"description\": \"How many checks it ran.\", \"$ref\": \"#/$defs/count\" },\n        \"replayed\": { \"description\": \"How many checks it replayed.\", \"$ref\": \"#/$defs/count\" },\n        \"not_run_runs\": {\n          \"description\": \"Its runs in a row that left a check not run and failed none.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"passed_at\": { \"description\": \"When its verdict read passed.\", \"$ref\": \"#/$defs/time\" },\n        \"carries\": {\n          \"description\": \"The heads of the work landed beside the chain since it was formed, in order.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/revision\" }\n        }\n      }\n    },\n    \"landing_commit\": {\n      \"description\": \"One landing commit of a landing, for the submission it lands, and the combination whose verdict it landed on.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"id\", \"commit\", \"tested\"],\n      \"properties\": {\n        \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n        \"commit\": { \"$ref\": \"#/$defs/revision\" },\n        \"tested\": { \"$ref\": \"#/$defs/revision\" }\n      }\n    },\n    \"decided_record\": {\n      \"description\": \"An outcome decided for a submission: landed, failed, conflict, or refused by the forge. Where what a failed check printed is kept is the host's own, and is not here.\",\n      \"oneOf\": [\n        {\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"outcome\", \"landed_as\"],\n          \"properties\": {\n            \"outcome\": { \"const\": \"landed\" },\n            \"landed_as\": { \"$ref\": \"#/$defs/revision\" },\n            \"beside\": {\n              \"description\": \"Landed beside the chain, with no check run.\",\n              \"type\": \"boolean\"\n            },\n            \"covered_by\": { \"$ref\": \"#/$defs/covering_verdict\" }\n          }\n        },\n        {\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"outcome\", \"failed\", \"combination\", \"submissions\", \"timed_out\"],\n          \"properties\": {\n            \"outcome\": { \"const\": \"failed\" },\n            \"failed\": {\n              \"description\": \"The checks that failed.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/check\" }\n            },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"submissions\": {\n              \"description\": \"The combination's submissions.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"timed_out\": { \"description\": \"Its time limit ended it.\", \"type\": \"boolean\" }\n          }\n        },\n        {\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"outcome\", \"paths\", \"with\"],\n          \"properties\": {\n            \"outcome\": { \"const\": \"conflict\" },\n            \"paths\": {\n              \"description\": \"The paths in conflict.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/repository_path\" }\n            },\n            \"with\": {\n              \"description\": \"Each submission contested.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/contested\" }\n            }\n          }\n        },\n        {\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"outcome\", \"words\"],\n          \"properties\": {\n            \"outcome\": { \"const\": \"refused\" },\n            \"words\": { \"description\": \"The forge's words.\", \"type\": \"string\" }\n          }\n        }\n      ]\n    },\n    \"outbox_item\": {\n      \"description\": \"An outcome decided and not yet delivered: its notification, its submission, and the outcome.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"id\", \"submission\", \"told\"],\n      \"properties\": {\n        \"id\": {\n          \"description\": \"The notification it is delivered under, <n>:<outcome>.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"submission\": { \"$ref\": \"#/$defs/submission_number\" },\n        \"told\": { \"$ref\": \"#/$defs/decided_record\" }\n      }\n    },\n    \"failed_release\": {\n      \"description\": \"A place whose release failed: what failed, how many times it was tried, when it last failed, whether it is tried no more, and the instance that made it.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"place\", \"failed\", \"tries\", \"at\"],\n      \"properties\": {\n        \"place\": { \"$ref\": \"#/$defs/place\" },\n        \"failed\": { \"description\": \"What failed.\", \"type\": \"string\" },\n        \"tries\": {\n          \"description\": \"How many times its release was tried.\",\n          \"type\": \"integer\",\n          \"minimum\": 1,\n          \"maximum\": 9007199254740991\n        },\n        \"at\": { \"$ref\": \"#/$defs/time\" },\n        \"stopped\": { \"description\": \"It is tried no more.\", \"type\": \"boolean\" },\n        \"host\": { \"$ref\": \"#/$defs/host\" }\n      }\n    },\n    \"branch_hold\": {\n      \"description\": \"A branch read at a revision that lacks the landing its records say it must contain, and since when.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"read\", \"lacks\", \"since\"],\n      \"properties\": {\n        \"read\": { \"$ref\": \"#/$defs/revision\" },\n        \"lacks\": { \"$ref\": \"#/$defs/revision\" },\n        \"since\": { \"$ref\": \"#/$defs/time\" }\n      }\n    },\n    \"key_hold\": {\n      \"description\": \"The branch held on a check whose key names a file the combination's tree does not hold.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"check\", \"file\", \"why\", \"at\", \"ids\", \"since\"],\n      \"properties\": {\n        \"check\": { \"$ref\": \"#/$defs/check\" },\n        \"file\": { \"description\": \"The file its key names.\", \"$ref\": \"#/$defs/repository_path\" },\n        \"why\": { \"description\": \"The check profile's words for it.\", \"type\": \"string\" },\n        \"at\": {\n          \"description\": \"The branch's revision the refused combination was formed on.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"ids\": {\n          \"description\": \"The entries it holds.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n        },\n        \"since\": { \"$ref\": \"#/$defs/time\" }\n      }\n    },\n    \"copy_behind\": {\n      \"description\": \"An instance's copy of the branch left behind its landing: the value it holds, or null where it has none, the landing it lacks, why, and since when.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"at\", \"lacks\", \"why\", \"since\"],\n      \"properties\": {\n        \"at\": {\n          \"description\": \"The value the copy holds, or null.\",\n          \"type\": [\"string\", \"null\"],\n          \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n        },\n        \"lacks\": { \"$ref\": \"#/$defs/revision\" },\n        \"why\": { \"description\": \"Why the levelling failed.\", \"type\": \"string\" },\n        \"since\": { \"$ref\": \"#/$defs/time\" }\n      }\n    },\n    \"refused_write\": {\n      \"description\": \"A cause of writes the branch's protection refused, standing until a day passes with none refused.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"host\", \"ref\", \"command\", \"times\", \"first\", \"last\", \"from\", \"to\"],\n      \"properties\": {\n        \"host\": { \"description\": \"The instance whose ref was tried.\", \"$ref\": \"#/$defs/host\" },\n        \"ref\": { \"$ref\": \"#/$defs/git_ref\" },\n        \"command\": {\n          \"description\": \"The command, each full object name in it as <revision>.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"times\": {\n          \"description\": \"How many of its writes were refused while it stood.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"first\": { \"$ref\": \"#/$defs/time\" },\n        \"last\": { \"$ref\": \"#/$defs/time\" },\n        \"from\": { \"description\": \"The value the ref held.\", \"$ref\": \"#/$defs/revision\" },\n        \"to\": {\n          \"description\": \"The value it would have set, or null for a deletion.\",\n          \"type\": [\"string\", \"null\"],\n          \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n        }\n      }\n    },\n    \"proof_missing\": {\n      \"description\": \"A cause of passes an instance's runs kept no proof of, since when, and how many of its runs it touched.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"host\", \"why\", \"since\", \"runs\"],\n      \"properties\": {\n        \"host\": { \"$ref\": \"#/$defs/host\" },\n        \"why\": { \"description\": \"The check profile's words.\", \"type\": \"string\" },\n        \"since\": { \"$ref\": \"#/$defs/time\" },\n        \"runs\": { \"$ref\": \"#/$defs/count\" }\n      }\n    },\n    \"start_failure\": {\n      \"description\": \"An instance whose runs of the branch could not start: the step that failed last, its words, since when, and over how many runs.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"host\", \"step\", \"words\", \"since\", \"runs\"],\n      \"properties\": {\n        \"host\": { \"$ref\": \"#/$defs/host\" },\n        \"step\": {\n          \"description\": \"The step of the start that failed.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"words\": { \"description\": \"Its words.\", \"type\": \"string\" },\n        \"since\": { \"$ref\": \"#/$defs/time\" },\n        \"runs\": { \"$ref\": \"#/$defs/count\" }\n      }\n    },\n    \"branch_doc\": {\n      \"description\": \"The branch's document, branch.json, in sluice's form sluice/branch@1: the queue's own state.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"schema\",\n        \"branch\",\n        \"log\",\n        \"base\",\n        \"verified\",\n        \"window\",\n        \"next_place\",\n        \"next_candidate\",\n        \"candidates\",\n        \"landing\",\n        \"release\",\n        \"outbox\"\n      ],\n      \"properties\": {\n        \"schema\": { \"description\": \"The document's form.\", \"const\": \"sluice/branch@1\" },\n        \"branch\": { \"$ref\": \"#/$defs/branch\" },\n        \"log\": { \"description\": \"The form of the branch's log.\", \"const\": \"sluice/log@1\" },\n        \"base\": {\n          \"description\": \"The branch's revision the combinations are formed on, or null.\",\n          \"type\": [\"string\", \"null\"],\n          \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n        },\n        \"verified\": {\n          \"description\": \"The base is covered by a verdict: sluice landed it.\",\n          \"type\": \"boolean\"\n        },\n        \"covered_by\": {\n          \"description\": \"The verdict that covers the base.\",\n          \"$ref\": \"#/$defs/covering_verdict\"\n        },\n        \"window\": {\n          \"description\": \"How many combinations are under test at once.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"next_place\": { \"description\": \"The number of the next place.\", \"$ref\": \"#/$defs/count\" },\n        \"next_candidate\": {\n          \"description\": \"The number of the next combination.\",\n          \"$ref\": \"#/$defs/count\"\n        },\n        \"candidates\": {\n          \"description\": \"The combinations formed.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/candidate\" }\n        },\n        \"landing\": {\n          \"description\": \"A landing decided and written before the branch moves, or null.\",\n          \"type\": [\"object\", \"null\"],\n          \"additionalProperties\": false,\n          \"required\": [\"ids\", \"from\", \"to\", \"commits\"],\n          \"properties\": {\n            \"ids\": {\n              \"description\": \"The submissions it lands.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"from\": {\n              \"description\": \"The branch's revision it moves from.\",\n              \"$ref\": \"#/$defs/revision\"\n            },\n            \"to\": {\n              \"description\": \"The revision it moves the branch to.\",\n              \"$ref\": \"#/$defs/revision\"\n            },\n            \"commits\": {\n              \"description\": \"Each landing commit.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/landing_commit\" }\n            },\n            \"beside\": {\n              \"description\": \"A landing beside the chain, with nothing run.\",\n              \"type\": \"boolean\"\n            },\n            \"covering\": {\n              \"description\": \"The verdict that covers the revision it moves to.\",\n              \"$ref\": \"#/$defs/covering_verdict\"\n            },\n            \"refused\": {\n              \"description\": \"The forge refused it: its words and when.\",\n              \"type\": \"object\",\n              \"additionalProperties\": false,\n              \"required\": [\"words\", \"at\"],\n              \"properties\": {\n                \"words\": { \"description\": \"The forge's words, whole.\", \"type\": \"string\" },\n                \"at\": { \"$ref\": \"#/$defs/time\" }\n              }\n            }\n          }\n        },\n        \"release\": {\n          \"description\": \"Places decided released and not yet confirmed.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/place\" }\n        },\n        \"failed_releases\": {\n          \"description\": \"Each place whose release failed, still tried or held.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/failed_release\" }\n        },\n        \"outbox\": {\n          \"description\": \"Each outcome decided and not yet delivered.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/outbox_item\" }\n        },\n        \"lead\": { \"description\": \"The instance that keeps the branch.\", \"$ref\": \"#/$defs/host\" },\n        \"landed\": {\n          \"description\": \"The revision every read of the branch must contain.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"held\": { \"$ref\": \"#/$defs/branch_hold\" },\n        \"key_held\": { \"$ref\": \"#/$defs/key_hold\" },\n        \"copies\": {\n          \"description\": \"Each instance whose copy of the branch was left behind its landing, by its name.\",\n          \"type\": \"object\",\n          \"additionalProperties\": { \"$ref\": \"#/$defs/copy_behind\" }\n        },\n        \"refused_writes\": {\n          \"description\": \"Each cause of refused writes that stands.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/refused_write\" }\n        },\n        \"proof_missing\": {\n          \"description\": \"Each cause of passes kept with no proof that stands.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/proof_missing\" }\n        },\n        \"start_failures\": {\n          \"description\": \"Each instance whose runs of the branch could not start.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/start_failure\" }\n        },\n        \"kept\": {\n          \"description\": \"The lead's own time of its last write of the branch.\",\n          \"$ref\": \"#/$defs/time\"\n        }\n      }\n    },\n    \"line\": {\n      \"description\": \"A line of the branch's log, log.jsonl, by its kind, as sluice writes it less its time and its form: each of the forty-nine kinds sluice writes.\",\n      \"oneOf\": [\n        {\n          \"description\": \"A submission was made.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"id\", \"head\"],\n          \"properties\": {\n            \"event\": { \"const\": \"submitted\" },\n            \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n            \"head\": { \"description\": \"The commit submitted.\", \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"A submission was withdrawn.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"id\", \"by\"],\n          \"properties\": {\n            \"event\": { \"const\": \"withdrawn\" },\n            \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n            \"by\": { \"description\": \"Who withdrew it.\", \"type\": \"string\", \"minLength\": 1 },\n            \"handed_over_to\": { \"$ref\": \"#/$defs/host\" }\n          }\n        },\n        {\n          \"description\": \"A submission's order was amended.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"id\", \"after\", \"priority\"],\n          \"properties\": {\n            \"event\": { \"const\": \"amended\" },\n            \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n            \"after\": {\n              \"description\": \"The submissions it lands after.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"priority\": {\n              \"description\": \"Its priority.\",\n              \"type\": \"integer\",\n              \"minimum\": -9007199254740991,\n              \"maximum\": 9007199254740991\n            }\n          }\n        },\n        {\n          \"description\": \"The branch was found at a revision sluice did not move it to.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"from\", \"to\"],\n          \"properties\": {\n            \"event\": { \"const\": \"moved\" },\n            \"from\": { \"$ref\": \"#/$defs/revision\" },\n            \"to\": { \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"Submissions whose work the branch already held, landed by a landing this queue did not make.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"ids\", \"to\"],\n          \"properties\": {\n            \"event\": { \"const\": \"found_landed\" },\n            \"ids\": {\n              \"description\": \"The submissions.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"to\": { \"description\": \"The commit that landed them.\", \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"A submission met a conflict.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"id\", \"paths\", \"with\"],\n          \"properties\": {\n            \"event\": { \"const\": \"conflict\" },\n            \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n            \"paths\": {\n              \"description\": \"The paths in conflict.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/repository_path\" }\n            },\n            \"with\": {\n              \"description\": \"The submissions it conflicts with.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            }\n          }\n        },\n        {\n          \"description\": \"A combination went under test.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"submissions\", \"place\"],\n          \"properties\": {\n            \"event\": { \"const\": \"testing\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"submissions\": {\n              \"description\": \"Its submissions, in order.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"place\": { \"$ref\": \"#/$defs/place\" }\n          }\n        },\n        {\n          \"description\": \"A check ran on a combination.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"task\", \"hash\", \"outcome\", \"host\"],\n          \"properties\": {\n            \"event\": { \"const\": \"ran\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"task\": { \"$ref\": \"#/$defs/check\" },\n            \"hash\": { \"$ref\": \"#/$defs/key\" },\n            \"outcome\": { \"$ref\": \"#/$defs/outcome\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" }\n          }\n        },\n        {\n          \"description\": \"A check's result was replayed from an earlier run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"task\", \"hash\", \"outcome\"],\n          \"properties\": {\n            \"event\": { \"const\": \"replayed\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"task\": { \"$ref\": \"#/$defs/check\" },\n            \"hash\": { \"$ref\": \"#/$defs/key\" },\n            \"outcome\": { \"$ref\": \"#/$defs/outcome\" },\n            \"from_run_at\": {\n              \"description\": \"When the run it was read from ran.\",\n              \"$ref\": \"#/$defs/time\"\n            }\n          }\n        },\n        {\n          \"description\": \"A move of the queue was written in this home.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"to\"],\n          \"properties\": {\n            \"event\": { \"const\": \"moving\" },\n            \"to\": { \"$ref\": \"#/$defs/home\" },\n            \"chosen_at\": {\n              \"description\": \"The revision whose policy chose it.\",\n              \"$ref\": \"#/$defs/revision\"\n            }\n          }\n        },\n        {\n          \"description\": \"A written move ended, the policy naming this home again.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\"],\n          \"properties\": {\n            \"event\": { \"const\": \"stayed\" },\n            \"chosen_at\": {\n              \"description\": \"The revision whose policy named it.\",\n              \"$ref\": \"#/$defs/revision\"\n            }\n          }\n        },\n        {\n          \"description\": \"The queue's live submissions were carried to another home.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"to\", \"numbers\"],\n          \"properties\": {\n            \"event\": { \"const\": \"carried\" },\n            \"to\": { \"$ref\": \"#/$defs/home\" },\n            \"numbers\": {\n              \"description\": \"Each submission carried, by the number it had, with the number it has there.\",\n              \"type\": \"object\",\n              \"additionalProperties\": { \"$ref\": \"#/$defs/submission_number\" }\n            }\n          }\n        },\n        {\n          \"description\": \"An instance took the branch.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"by\"],\n          \"properties\": {\n            \"event\": { \"const\": \"took\" },\n            \"by\": { \"description\": \"The instance that took it.\", \"$ref\": \"#/$defs/host\" },\n            \"from\": { \"description\": \"The lead it took it from.\", \"$ref\": \"#/$defs/host\" }\n          }\n        },\n        {\n          \"description\": \"A combination the records said passed, with no signed results to bear it out.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\"],\n          \"properties\": {\n            \"event\": { \"const\": \"unsigned\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"checks\": {\n              \"description\": \"The checks no signed result bears out.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/check\" }\n            }\n          }\n        },\n        {\n          \"description\": \"An instance claimed one of a combination's runs.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"host\"],\n          \"properties\": {\n            \"event\": { \"const\": \"claimed\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"unanswered\": {\n              \"description\": \"A pool's dispatch that went unanswered: the forge's words.\",\n              \"type\": \"string\"\n            }\n          }\n        },\n        {\n          \"description\": \"A combination's run was opened.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"run\"],\n          \"properties\": {\n            \"event\": { \"const\": \"opened\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"run\": {\n              \"description\": \"The run, by its index among the combination's runs.\",\n              \"$ref\": \"#/$defs/count\"\n            }\n          }\n        },\n        {\n          \"description\": \"A run was written running, from its own start.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"run\"],\n          \"properties\": {\n            \"event\": { \"const\": \"running\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"run\": {\n              \"description\": \"The run, by its index among the combination's runs.\",\n              \"$ref\": \"#/$defs/count\"\n            }\n          }\n        },\n        {\n          \"description\": \"A run was written ended.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"run\"],\n          \"properties\": {\n            \"event\": { \"const\": \"ended\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"run\": {\n              \"description\": \"The run, by its index among the combination's runs.\",\n              \"$ref\": \"#/$defs/count\"\n            },\n            \"why\": {\n              \"description\": \"Why it ended with checks undecided or nothing run.\",\n              \"type\": \"string\"\n            }\n          }\n        },\n        {\n          \"description\": \"A run was written closed.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"run\"],\n          \"properties\": {\n            \"event\": { \"const\": \"closed\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"run\": {\n              \"description\": \"The run, by its index among the combination's runs.\",\n              \"$ref\": \"#/$defs/count\"\n            }\n          }\n        },\n        {\n          \"description\": \"The forge refused a landing, with the branch where it expected it.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"ids\", \"words\"],\n          \"properties\": {\n            \"event\": { \"const\": \"forge_refused\" },\n            \"ids\": {\n              \"description\": \"The submissions it would have landed.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"words\": { \"description\": \"The forge's words.\", \"type\": \"string\" }\n          }\n        },\n        {\n          \"description\": \"A claim whose instance showed no sign of life for the bound lapsed.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"host\"],\n          \"properties\": {\n            \"event\": { \"const\": \"lapsed\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" }\n          }\n        },\n        {\n          \"description\": \"An instance turned a run down for what it lacks.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"host\", \"why\"],\n          \"properties\": {\n            \"event\": { \"const\": \"declined\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"why\": { \"description\": \"Why.\", \"type\": \"string\" }\n          }\n        },\n        {\n          \"description\": \"A run had no outcome, and the combination runs again.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\"],\n          \"properties\": {\n            \"event\": { \"const\": \"lost\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"not_run\": {\n              \"description\": \"Each check it left not run.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/not_run\" }\n            }\n          }\n        },\n        {\n          \"description\": \"Replays no trusted pass proved, so the checks run again with no replay.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"tasks\"],\n          \"properties\": {\n            \"event\": { \"const\": \"unproven\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"tasks\": {\n              \"description\": \"The checks.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/check\" }\n            },\n            \"keys\": {\n              \"description\": \"Each replay's key, and why no counted pass proves it.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/unproven_key\" }\n            }\n          }\n        },\n        {\n          \"description\": \"Checks an instance ran whose results the gate does not count.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"tasks\", \"host\"],\n          \"properties\": {\n            \"event\": { \"const\": \"uncounted\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"tasks\": {\n              \"description\": \"The checks.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/check\" }\n            },\n            \"host\": { \"$ref\": \"#/$defs/host\" }\n          }\n        },\n        {\n          \"description\": \"What a run's runner said of it beyond its results.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\"],\n          \"properties\": {\n            \"event\": { \"const\": \"detail\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"system\": { \"$ref\": \"#/$defs/system\" },\n            \"detail\": { \"$ref\": \"#/$defs/run_detail\" },\n            \"kept_out\": {\n              \"description\": \"The required checks the runner keeps out of its CI mode.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/check\" }\n            },\n            \"refusals_unread\": {\n              \"description\": \"Why the run's executor could not read what it refused the run.\",\n              \"type\": \"string\"\n            },\n            \"refused\": {\n              \"description\": \"What the run's executor reports it refused the run.\",\n              \"type\": \"string\"\n            }\n          }\n        },\n        {\n          \"description\": \"A combination had its result.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"combination\", \"result\"],\n          \"properties\": {\n            \"event\": { \"const\": \"result\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"result\": { \"description\": \"The result, in words.\", \"type\": \"string\", \"minLength\": 1 },\n            \"failed\": {\n              \"description\": \"The checks that failed.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/check\" }\n            }\n          }\n        },\n        {\n          \"description\": \"A submission was blamed for a combination's failure.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"id\", \"combination\"],\n          \"properties\": {\n            \"event\": { \"const\": \"blamed\" },\n            \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"A landing was written before the branch moves.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"ids\", \"from\", \"to\"],\n          \"properties\": {\n            \"event\": { \"const\": \"landing\" },\n            \"ids\": {\n              \"description\": \"The submissions it lands.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"from\": { \"$ref\": \"#/$defs/revision\" },\n            \"to\": { \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"Submissions landed.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"ids\", \"to\"],\n          \"properties\": {\n            \"event\": { \"const\": \"landed\" },\n            \"ids\": {\n              \"description\": \"The submissions landed.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"to\": { \"$ref\": \"#/$defs/revision\" },\n            \"beside\": {\n              \"description\": \"Landed beside the chain, with no check run.\",\n              \"type\": \"boolean\"\n            }\n          }\n        },\n        {\n          \"description\": \"The branch was read at a revision lacking the landing it must contain.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"read\", \"lacks\"],\n          \"properties\": {\n            \"event\": { \"const\": \"held\" },\n            \"read\": { \"$ref\": \"#/$defs/revision\" },\n            \"lacks\": { \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"The branch was held on a check whose key names a file the tree does not hold.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"check\", \"file\", \"combination\", \"ids\"],\n          \"properties\": {\n            \"event\": { \"const\": \"key_held\" },\n            \"check\": { \"$ref\": \"#/$defs/check\" },\n            \"file\": { \"$ref\": \"#/$defs/repository_path\" },\n            \"combination\": { \"$ref\": \"#/$defs/revision\" },\n            \"ids\": {\n              \"description\": \"The entries it holds.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            }\n          }\n        },\n        {\n          \"description\": \"The hold on a key ended.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"check\"],\n          \"properties\": {\n            \"event\": { \"const\": \"key_hold_ended\" },\n            \"check\": { \"$ref\": \"#/$defs/check\" },\n            \"revision\": {\n              \"description\": \"The revision of the branch that changes the check's inputs.\",\n              \"$ref\": \"#/$defs/revision\"\n            }\n          }\n        },\n        {\n          \"description\": \"The operator accepted the revision a held branch was read at.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"revision\", \"lacked\"],\n          \"properties\": {\n            \"event\": { \"const\": \"accepted\" },\n            \"revision\": { \"$ref\": \"#/$defs/revision\" },\n            \"lacked\": { \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"An instance's copy of the branch could not be levelled to the landing.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"copy\", \"lacks\", \"why\"],\n          \"properties\": {\n            \"event\": { \"const\": \"copy-behind\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"copy\": {\n              \"description\": \"The value the copy holds, or null.\",\n              \"type\": [\"string\", \"null\"],\n              \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n            },\n            \"lacks\": { \"$ref\": \"#/$defs/revision\" },\n            \"why\": { \"description\": \"Why.\", \"type\": \"string\" }\n          }\n        },\n        {\n          \"description\": \"An instance's copy that was behind holds the landing again.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"copy\"],\n          \"properties\": {\n            \"event\": { \"const\": \"copy-levelled\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"copy\": { \"description\": \"The value the copy holds.\", \"$ref\": \"#/$defs/revision\" }\n          }\n        },\n        {\n          \"description\": \"A read of the branch's remote, its intake or a pool's jobs that a round could not make.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"remote\", \"asked\", \"said\"],\n          \"properties\": {\n            \"event\": { \"const\": \"read-refused\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"remote\": {\n              \"description\": \"The remote, or the pool.\",\n              \"type\": \"string\",\n              \"minLength\": 1\n            },\n            \"asked\": { \"description\": \"What was asked.\", \"type\": \"string\" },\n            \"said\": { \"description\": \"What was said.\", \"type\": \"string\" },\n            \"intake\": { \"description\": \"A read of the branch's intake.\", \"type\": \"boolean\" },\n            \"pool\": { \"description\": \"A read of a pool's jobs.\", \"type\": \"boolean\" }\n          }\n        },\n        {\n          \"description\": \"The first round that read the remote again after a refusal.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"remote\", \"since\", \"stood\", \"rounds\"],\n          \"properties\": {\n            \"event\": { \"const\": \"read-again\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"remote\": {\n              \"description\": \"The remote, or the pool.\",\n              \"type\": \"string\",\n              \"minLength\": 1\n            },\n            \"since\": { \"$ref\": \"#/$defs/time\" },\n            \"stood\": {\n              \"description\": \"How many seconds the refusal stood.\",\n              \"$ref\": \"#/$defs/count\"\n            },\n            \"rounds\": { \"description\": \"How many rounds it refused.\", \"$ref\": \"#/$defs/count\" },\n            \"intake\": {\n              \"description\": \"The end of a refusal of the branch's intake.\",\n              \"type\": \"boolean\"\n            },\n            \"pool\": { \"description\": \"The end of a refusal of a pool's reads.\", \"type\": \"boolean\" }\n          }\n        },\n        {\n          \"description\": \"A run kept no proof of a pass.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"why\"],\n          \"properties\": {\n            \"event\": { \"const\": \"proof-missing\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"why\": { \"description\": \"Why.\", \"type\": \"string\" }\n          }\n        },\n        {\n          \"description\": \"The first run that proved its passes after a cause of missing proof.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"why\", \"since\", \"stood\", \"runs\"],\n          \"properties\": {\n            \"event\": { \"const\": \"proof-kept\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"why\": { \"description\": \"The cause it ended.\", \"type\": \"string\" },\n            \"since\": { \"$ref\": \"#/$defs/time\" },\n            \"stood\": { \"description\": \"How many seconds it stood.\", \"$ref\": \"#/$defs/count\" },\n            \"runs\": { \"description\": \"How many runs it touched.\", \"$ref\": \"#/$defs/count\" }\n          }\n        },\n        {\n          \"description\": \"A run could not start.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"step\", \"words\"],\n          \"properties\": {\n            \"event\": { \"const\": \"start-failed\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"step\": { \"description\": \"The step that failed.\", \"type\": \"string\", \"minLength\": 1 },\n            \"words\": { \"description\": \"Its words.\", \"type\": \"string\" }\n          }\n        },\n        {\n          \"description\": \"The first run that started after runs that could not.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"step\", \"since\", \"stood\", \"runs\"],\n          \"properties\": {\n            \"event\": { \"const\": \"started-again\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"step\": {\n              \"description\": \"The step that failed last.\",\n              \"type\": \"string\",\n              \"minLength\": 1\n            },\n            \"since\": { \"$ref\": \"#/$defs/time\" },\n            \"stood\": { \"description\": \"How many seconds it stood.\", \"$ref\": \"#/$defs/count\" },\n            \"runs\": { \"description\": \"How many runs could not start.\", \"$ref\": \"#/$defs/count\" }\n          }\n        },\n        {\n          \"description\": \"A landing found the branch elsewhere than it expected, and did not move it.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"ids\", \"expected\", \"found\"],\n          \"properties\": {\n            \"event\": { \"const\": \"refused\" },\n            \"ids\": {\n              \"description\": \"The submissions.\",\n              \"type\": \"array\",\n              \"items\": { \"$ref\": \"#/$defs/submission_number\" }\n            },\n            \"expected\": { \"$ref\": \"#/$defs/revision\" },\n            \"found\": {\n              \"description\": \"Where it found the branch, or null.\",\n              \"type\": [\"string\", \"null\"],\n              \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n            }\n          }\n        },\n        {\n          \"description\": \"A place was released. The worktree of a session's place is the host's own, and is not here.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"place\"],\n          \"properties\": {\n            \"event\": { \"const\": \"released\" },\n            \"place\": { \"$ref\": \"#/$defs/place\" },\n            \"accepted\": {\n              \"description\": \"Freed at the operator's accepting that its release failed: what failed last.\",\n              \"type\": \"string\"\n            }\n          }\n        },\n        {\n          \"description\": \"A place's release failed.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"place\", \"failed\", \"tries\"],\n          \"properties\": {\n            \"event\": { \"const\": \"release_failed\" },\n            \"place\": { \"$ref\": \"#/$defs/place\" },\n            \"failed\": { \"description\": \"What failed.\", \"type\": \"string\" },\n            \"tries\": {\n              \"description\": \"How many times it was tried.\",\n              \"type\": \"integer\",\n              \"minimum\": 1,\n              \"maximum\": 9007199254740991\n            },\n            \"held\": { \"description\": \"The try spent its retries.\", \"type\": \"boolean\" }\n          }\n        },\n        {\n          \"description\": \"A place whose working copy was gone was released. The worktree of a session's place is the host's own, and is not here.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"place\", \"ran\"],\n          \"properties\": {\n            \"event\": { \"const\": \"gone\" },\n            \"place\": { \"$ref\": \"#/$defs/place\" },\n            \"ran\": {\n              \"description\": \"A release command its runs stored was run.\",\n              \"type\": \"boolean\"\n            },\n            \"failed\": { \"description\": \"How the release failed.\", \"type\": \"string\" }\n          }\n        },\n        {\n          \"description\": \"An update to the branch made by anything but sluice was refused.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"ref\", \"from\", \"to\", \"by\"],\n          \"properties\": {\n            \"event\": { \"const\": \"protected\" },\n            \"ref\": { \"$ref\": \"#/$defs/git_ref\" },\n            \"from\": { \"$ref\": \"#/$defs/revision\" },\n            \"to\": {\n              \"description\": \"The value it would have set, or null for a deletion.\",\n              \"type\": [\"string\", \"null\"],\n              \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n            },\n            \"by\": { \"description\": \"The command that tried it.\", \"type\": \"string\", \"minLength\": 1 },\n            \"host\": { \"description\": \"The instance whose ref was tried.\", \"$ref\": \"#/$defs/host\" }\n          }\n        },\n        {\n          \"description\": \"A cause of refused writes ended.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"host\", \"ref\", \"command\", \"times\", \"first\", \"last\"],\n          \"properties\": {\n            \"event\": { \"const\": \"protected-ended\" },\n            \"host\": { \"$ref\": \"#/$defs/host\" },\n            \"ref\": { \"$ref\": \"#/$defs/git_ref\" },\n            \"command\": { \"description\": \"The command.\", \"type\": \"string\", \"minLength\": 1 },\n            \"times\": { \"description\": \"How many writes it refused.\", \"$ref\": \"#/$defs/count\" },\n            \"first\": { \"$ref\": \"#/$defs/time\" },\n            \"last\": { \"$ref\": \"#/$defs/time\" }\n          }\n        },\n        {\n          \"description\": \"An outcome its driver did not deliver; it stays owed.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"event\", \"id\", \"notification\", \"why\"],\n          \"properties\": {\n            \"event\": { \"const\": \"pending\" },\n            \"id\": { \"$ref\": \"#/$defs/submission_number\" },\n            \"notification\": {\n              \"description\": \"The notification, <n>:<outcome>.\",\n              \"type\": \"string\",\n              \"minLength\": 1\n            },\n            \"why\": { \"description\": \"Why, in the carrier's words.\", \"type\": \"string\" }\n          }\n        }\n      ]\n    },\n    \"put\": {\n      \"description\": \"A document the write puts, by its kind: the branch's, its home, a live submission, or a finished one. Its name follows from its kind and its number.\",\n      \"oneOf\": [\n        {\n          \"description\": \"branch.json.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"kind\", \"branch\"],\n          \"properties\": {\n            \"kind\": { \"const\": \"branch\" },\n            \"branch\": { \"$ref\": \"#/$defs/branch_doc\" }\n          }\n        },\n        {\n          \"description\": \"home.json.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"kind\", \"home\"],\n          \"properties\": { \"kind\": { \"const\": \"home\" }, \"home\": { \"$ref\": \"#/$defs/home_doc\" } }\n        },\n        {\n          \"description\": \"submissions/<n>.json.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"kind\", \"submission\"],\n          \"properties\": {\n            \"kind\": { \"const\": \"submission\" },\n            \"submission\": { \"$ref\": \"#/$defs/submission\" }\n          }\n        },\n        {\n          \"description\": \".finished/<n>.json.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"kind\", \"submission\"],\n          \"properties\": {\n            \"kind\": { \"const\": \"finished\" },\n            \"submission\": { \"$ref\": \"#/$defs/submission\" }\n          }\n        }\n      ]\n    },\n    \"appended\": {\n      \"description\": \"A line the write appends, by its log: the branch's log with the line's time, or its finished index.\",\n      \"oneOf\": [\n        {\n          \"description\": \"log.jsonl.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"log\", \"at\", \"line\"],\n          \"properties\": {\n            \"log\": { \"const\": \"log\" },\n            \"at\": { \"description\": \"When the line was written.\", \"$ref\": \"#/$defs/time\" },\n            \"line\": { \"$ref\": \"#/$defs/line\" }\n          }\n        },\n        {\n          \"description\": \"finished.jsonl.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\"log\", \"line\"],\n          \"properties\": {\n            \"log\": { \"const\": \"finished\" },\n            \"line\": { \"$ref\": \"#/$defs/finished_line\" }\n          }\n        }\n      ]\n    },\n    \"removed\": {\n      \"description\": \"A document the write removes, by its kind: a live submission's, submissions/<n>.json, as the same write puts it among the finished.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"kind\", \"id\"],\n      \"properties\": {\n        \"kind\": {\n          \"const\": \"submission\",\n          \"description\": \"The document's kind: submission, the one kind a write removes.\"\n        },\n        \"id\": { \"$ref\": \"#/$defs/submission_number\" }\n      }\n    },\n    \"signer\": {\n      \"description\": \"A signer, by the name the branch's policy gives it.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"signature\": {\n      \"description\": \"A signature over the envelope's pre-authentication encoding of its type and its payload, as DSSE gives it.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"sig\"],\n      \"properties\": {\n        \"keyid\": {\n          \"description\": \"Which key signed it, as the signer names it.\",\n          \"type\": \"string\",\n          \"minLength\": 1\n        },\n        \"sig\": {\n          \"description\": \"The signature's bytes, as base64.\",\n          \"type\": \"string\",\n          \"minLength\": 4,\n          \"pattern\": \"^([A-Za-z0-9+/]{4})*([A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$\"\n        }\n      }\n    },\n    \"envelope\": {\n      \"description\": \"A DSSE envelope of an in-toto statement: the statement's bytes as base64, its type, and one or more signatures over both.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"payload\", \"payloadType\", \"signatures\"],\n      \"properties\": {\n        \"payload\": {\n          \"description\": \"The statement's bytes, as base64.\",\n          \"type\": \"string\",\n          \"minLength\": 4,\n          \"pattern\": \"^([A-Za-z0-9+/]{4})*([A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$\"\n        },\n        \"payloadType\": {\n          \"description\": \"The payload's type, an in-toto statement.\",\n          \"const\": \"application/vnd.in-toto+json\"\n        },\n        \"signatures\": {\n          \"description\": \"The signatures, one or more.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/signature\" },\n          \"minItems\": 1\n        }\n      }\n    },\n    \"signed_record\": {\n      \"description\": \"One signed record of a run's results: the combination it ran, the system it ran on, and its envelope.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"combination\", \"envelope\"],\n      \"properties\": {\n        \"combination\": {\n          \"description\": \"The combination the run tested.\",\n          \"$ref\": \"#/$defs/revision\"\n        },\n        \"system\": { \"description\": \"The system it ran on.\", \"$ref\": \"#/$defs/system\" },\n        \"envelope\": { \"$ref\": \"#/$defs/envelope\" }\n      }\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "HostAlive",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A host's sign of life\",\n  \"description\": \"sluice host showed a sign of life on a repository whose branches it keeps on their remotes: its name, its signer, its system and the systems it runs, the runs it holds and its bound, as its beat gives them.\",\n  \"x-permission\": \"sluice.alive\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"host\", \"held\", \"bound\", \"at\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"host\": {\n      \"description\": \"The instance, by sluice's name of it, which the cloud does not know.\",\n      \"$ref\": \"shared.schema.json#/$defs/host\"\n    },\n    \"signer\": {\n      \"description\": \"The signer its results are signed by, where it has one.\",\n      \"$ref\": \"shared.schema.json#/$defs/signer\"\n    },\n    \"system\": {\n      \"description\": \"The system its executor is, by the branch's policy, where the policy names one.\",\n      \"$ref\": \"shared.schema.json#/$defs/system\"\n    },\n    \"systems\": {\n      \"description\": \"The systems it runs, by the policy's names, where it names them.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/system\" }\n    },\n    \"held\": { \"description\": \"How many runs it holds.\", \"$ref\": \"shared.schema.json#/$defs/count\" },\n    \"bound\": {\n      \"description\": \"How many runs it may hold at once.\",\n      \"$ref\": \"shared.schema.json#/$defs/count\"\n    },\n    \"at\": { \"description\": \"When it showed it.\", \"$ref\": \"shared.schema.json#/$defs/time\" }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"host\": \"deneb\",\n      \"signer\": \"deneb\",\n      \"system\": \"aarch64-darwin\",\n      \"systems\": [\"aarch64-darwin\"],\n      \"held\": 1,\n      \"bound\": 4,\n      \"at\": \"2026-12-12T09:40:05Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"host\": \"vega\",\n      \"held\": 0,\n      \"bound\": 2,\n      \"at\": \"2026-12-12T09:40:07+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "RecordsWritten",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A branch's records written\",\n  \"description\": \"sluice host wrote a shared branch's records: one write, all or nothing, as the store's order takes it. It puts each document it puts, appends each line it appends and removes each document it removes, each in a closed form of its kind, and takes a number from the repository's count or raises the count. No document and no line holds a part of the host's own.\",\n  \"x-permission\": \"sluice.record\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"branch\", \"write\", \"put\", \"append\", \"remove\", \"written_at\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"branch\": {\n      \"description\": \"The branch whose records it writes.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"write\": {\n      \"description\": \"The write's id: a UUID of version 7, hyphenated and in lower case.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$\"\n    },\n    \"read\": {\n      \"description\": \"The version of the branch's records the write read; absent for a write that leases no version.\",\n      \"$ref\": \"shared.schema.json#/$defs/count\"\n    },\n    \"takes\": {\n      \"description\": \"A number the write takes from the repository's count, for a submission it makes.\",\n      \"$ref\": \"shared.schema.json#/$defs/submission_number\"\n    },\n    \"raises\": {\n      \"description\": \"A number the write raises the repository's count past, for a submission a carry kept.\",\n      \"$ref\": \"shared.schema.json#/$defs/submission_number\"\n    },\n    \"put\": {\n      \"description\": \"Each document the write puts, whole.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/put\" }\n    },\n    \"append\": {\n      \"description\": \"Each line the write appends, in order.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/appended\" }\n    },\n    \"remove\": {\n      \"description\": \"Each document the write removes.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/removed\" }\n    },\n    \"written_at\": {\n      \"description\": \"When sluice host wrote it.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7a4-5c2e-7d41-9a3b-6f1e2d3c4b5a\",\n      \"read\": 57,\n      \"put\": [\n        {\n          \"kind\": \"branch\",\n          \"branch\": {\n            \"schema\": \"sluice/branch@1\",\n            \"branch\": \"main\",\n            \"log\": \"sluice/log@1\",\n            \"base\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"verified\": true,\n            \"window\": 2,\n            \"next_place\": 5,\n            \"next_candidate\": 5,\n            \"candidates\": [\n              {\n                \"id\": \"c4\",\n                \"on\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n                \"submissions\": [7, 8],\n                \"revision\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n                \"state\": \"failed\",\n                \"runs\": [\n                  {\n                    \"system\": \"aarch64-darwin\",\n                    \"checks\": [\"control-plane:test\", \"ui:build\"],\n                    \"state\": \"closed\",\n                    \"place\": \"sluice/try/main/4\",\n                    \"run\": \"sluice/try/main/4\",\n                    \"opened\": \"2026-12-12T09:20:00Z\",\n                    \"claim\": { \"by\": \"deneb\", \"at\": \"2026-12-12T09:20:03Z\" },\n                    \"running\": \"2026-12-12T09:20:05Z\",\n                    \"ended\": {\n                      \"at\": \"2026-12-12T09:26:52Z\",\n                      \"outcomes\": {\n                        \"control-plane:test\": { \"outcome\": \"failed\" },\n                        \"ui:build\": { \"outcome\": \"passed\" }\n                      }\n                    },\n                    \"closed\": \"2026-12-12T09:26:53Z\"\n                  }\n                ],\n                \"opened\": \"2026-12-12T09:20:00Z\",\n                \"failed\": [\n                  {\n                    \"task\": \"control-plane:test\",\n                    \"hash\": \"6de6b709f3a1c2d4\",\n                    \"system\": \"aarch64-darwin\"\n                  }\n                ],\n                \"ran\": 1,\n                \"replayed\": 1\n              }\n            ],\n            \"landing\": null,\n            \"release\": [],\n            \"outbox\": [\n              {\n                \"id\": \"8:failed\",\n                \"submission\": 8,\n                \"told\": {\n                  \"outcome\": \"failed\",\n                  \"failed\": [\"control-plane:test\"],\n                  \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n                  \"submissions\": [7, 8],\n                  \"timed_out\": false\n                }\n              }\n            ],\n            \"covered_by\": {\n              \"at\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"result\": \"passed\",\n              \"ran\": 41,\n              \"replayed\": 112\n            },\n            \"lead\": \"deneb\",\n            \"landed\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"kept\": \"2026-12-12T09:26:53Z\"\n          }\n        },\n        {\n          \"kind\": \"submission\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 8,\n            \"branch\": \"main\",\n            \"head\": \"037546b5369c7d4c7df15be057fc7f799a7a65d2\",\n            \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-8\", \"host\": \"deneb\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [7],\n            \"priority\": 0,\n            \"attempt\": 1,\n            \"state\": \"failed\",\n            \"tested\": {\n              \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n              \"on\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"submissions\": [7, 8]\n            },\n            \"result\": \"failed\",\n            \"failed\": [\n              {\n                \"task\": \"control-plane:test\",\n                \"hash\": \"6de6b709f3a1c2d4\",\n                \"system\": \"aarch64-darwin\"\n              },\n              {\n                \"task\": \"ui:test\",\n                \"hash\": \"91ab03c7e5d2f468\",\n                \"flaky\": {\n                  \"here\": \"pass\",\n                  \"at\": \"2026-12-12T09:25:10Z\",\n                  \"host\": \"deneb\",\n                  \"other\": {\n                    \"outcome\": \"fail\",\n                    \"at\": \"2026-12-11T17:02:44Z\",\n                    \"branch\": \"main\",\n                    \"combination\": \"a625406f6977d45c1391b078f4d3656e0b75bfcb\",\n                    \"host\": \"vega\"\n                  }\n                },\n                \"system\": \"aarch64-darwin\"\n              }\n            ],\n            \"subject\": \"feat(store): sluice's version 6\",\n            \"drive\": \"acme\",\n            \"under_test_ms\": 412000,\n            \"sent_back\": { \"name\": \"blamed\", \"at\": \"2026-12-12T09:26:53Z\" }\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:52Z\",\n          \"line\": {\n            \"event\": \"ran\",\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n            \"task\": \"control-plane:test\",\n            \"hash\": \"6de6b709f3a1c2d4\",\n            \"outcome\": \"fail\",\n            \"host\": \"deneb\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:52Z\",\n          \"line\": {\n            \"event\": \"replayed\",\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n            \"task\": \"ui:build\",\n            \"hash\": \"4c7e19a2b8d05f63\",\n            \"outcome\": \"pass\",\n            \"from_run_at\": \"2026-12-11T17:01:02Z\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:52Z\",\n          \"line\": {\n            \"event\": \"detail\",\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n            \"system\": \"aarch64-darwin\",\n            \"detail\": {\n              \"took_ms\": 407000,\n              \"estimate_ms\": 455000,\n              \"changed\": [\"workers/control-plane/src/store/stores.ts\"]\n            },\n            \"kept_out\": [\"ui:paint\"]\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:52Z\",\n          \"line\": {\n            \"event\": \"ended\",\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n            \"system\": \"aarch64-darwin\",\n            \"run\": 0\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:53Z\",\n          \"line\": {\n            \"event\": \"closed\",\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n            \"system\": \"aarch64-darwin\",\n            \"run\": 0\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:53Z\",\n          \"line\": {\n            \"event\": \"result\",\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n            \"result\": \"failed\",\n            \"failed\": [\"control-plane:test\"]\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:53Z\",\n          \"line\": {\n            \"event\": \"blamed\",\n            \"id\": 8,\n            \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:53Z\",\n          \"line\": { \"event\": \"released\", \"place\": \"sluice/try/main/4\" }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:26:54Z\",\n          \"line\": {\n            \"event\": \"pending\",\n            \"id\": 8,\n            \"notification\": \"8:failed\",\n            \"why\": \"the session's pane is closed\"\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T09:26:54Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7a5-0a11-7c02-8e44-2b9d7f61a0c3\",\n      \"read\": 58,\n      \"takes\": 9,\n      \"put\": [\n        {\n          \"kind\": \"submission\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 9,\n            \"branch\": \"main\",\n            \"head\": \"e8eb24662a582a023488c78cdff31c5e9214ef56\",\n            \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-9\", \"host\": \"deneb\" },\n            \"submitted\": \"2026-12-12T09:30:00Z\",\n            \"after\": [],\n            \"priority\": 0,\n            \"attempt\": 1,\n            \"state\": \"queued\",\n            \"subject\": \"fix(store): name the event a push refused\",\n            \"drive\": \"acme\",\n            \"step\": { \"name\": \"intake\", \"since\": \"2026-12-12T09:30:00Z\" }\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:30:00Z\",\n          \"line\": {\n            \"event\": \"submitted\",\n            \"id\": 9,\n            \"head\": \"e8eb24662a582a023488c78cdff31c5e9214ef56\"\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T09:30:00Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"branch\": \"bolt/checkout\",\n      \"write\": \"0193b6f0-11d2-7a3e-b5c6-0d4e8f2a6b19\",\n      \"put\": [\n        {\n          \"kind\": \"branch\",\n          \"branch\": {\n            \"schema\": \"sluice/branch@1\",\n            \"branch\": \"bolt/checkout\",\n            \"log\": \"sluice/log@1\",\n            \"base\": null,\n            \"verified\": false,\n            \"window\": 0,\n            \"next_place\": 1,\n            \"next_candidate\": 1,\n            \"candidates\": [],\n            \"landing\": null,\n            \"release\": [],\n            \"outbox\": [],\n            \"lead\": \"vega\",\n            \"kept\": \"2026-12-12T08:00:00Z\"\n          }\n        },\n        {\n          \"kind\": \"home\",\n          \"home\": {\n            \"schema\": \"sluice/home@1\",\n            \"at\": \"origin\",\n            \"chosen_at\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"state\": \"open\"\n          }\n        }\n      ],\n      \"append\": [\n        { \"log\": \"log\", \"at\": \"2026-12-12T08:00:00Z\", \"line\": { \"event\": \"took\", \"by\": \"vega\" } }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T08:00:00Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7a6-3f40-7b15-a0d8-5c6e7f8091a2\",\n      \"read\": 60,\n      \"put\": [\n        {\n          \"kind\": \"branch\",\n          \"branch\": {\n            \"schema\": \"sluice/branch@1\",\n            \"branch\": \"main\",\n            \"log\": \"sluice/log@1\",\n            \"base\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n            \"verified\": false,\n            \"window\": 2,\n            \"next_place\": 6,\n            \"next_candidate\": 6,\n            \"candidates\": [\n              {\n                \"id\": \"c5\",\n                \"on\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n                \"submissions\": [9, 10],\n                \"revision\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n                \"state\": \"testing\",\n                \"runs\": [\n                  {\n                    \"system\": \"aarch64-darwin\",\n                    \"checks\": [\"control-plane:test\"],\n                    \"state\": \"running\",\n                    \"place\": \"sluice/try/main/5\",\n                    \"run\": \"sluice/try/main/5\",\n                    \"opened\": \"2026-12-12T09:40:00Z\",\n                    \"claim\": { \"by\": \"deneb\", \"at\": \"2026-12-12T09:40:01Z\" },\n                    \"running\": \"2026-12-12T09:40:02Z\"\n                  },\n                  {\n                    \"system\": \"x86_64-linux\",\n                    \"checks\": [\"ui:test\"],\n                    \"state\": \"open\",\n                    \"declined\": { \"vega\": \"no container engine answers\" },\n                    \"opened\": \"2026-12-12T09:40:00Z\"\n                  }\n                ],\n                \"opened\": \"2026-12-12T09:40:00Z\",\n                \"every_check\": true,\n                \"ran\": 0,\n                \"replayed\": 0\n              }\n            ],\n            \"landing\": null,\n            \"release\": [],\n            \"outbox\": [],\n            \"lead\": \"deneb\",\n            \"landed\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"copies\": {\n              \"vega\": {\n                \"at\": null,\n                \"lacks\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n                \"why\": \"the host has no copy\",\n                \"since\": \"2026-12-12T09:40:00Z\"\n              }\n            },\n            \"refused_writes\": [\n              {\n                \"host\": \"deneb\",\n                \"ref\": \"refs/heads/main\",\n                \"command\": \"git push origin <revision>:refs/heads/main\",\n                \"times\": 1,\n                \"first\": \"2026-12-12T09:39:58Z\",\n                \"last\": \"2026-12-12T09:39:58Z\",\n                \"from\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n                \"to\": null\n              }\n            ],\n            \"proof_missing\": [\n              {\n                \"host\": \"vega\",\n                \"why\": \"no record of the task\",\n                \"since\": \"2026-12-12T09:39:59Z\",\n                \"runs\": 1\n              }\n            ],\n            \"start_failures\": [\n              {\n                \"host\": \"rigel\",\n                \"step\": \"executor\",\n                \"words\": \"the supervisor could not start\",\n                \"since\": \"2026-12-12T09:39:59Z\",\n                \"runs\": 1\n              }\n            ],\n            \"kept\": \"2026-12-12T09:40:02Z\"\n          }\n        },\n        {\n          \"kind\": \"submission\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 11,\n            \"branch\": \"main\",\n            \"head\": \"f0d03c8247b2dacdf0377079474f0679361027bf\",\n            \"from\": { \"agent\": \"ada\", \"worktree\": \"pull/41\", \"head\": \"fix/totals\", \"host\": \"vega\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [],\n            \"priority\": 1,\n            \"attempt\": 2,\n            \"state\": \"conflict\",\n            \"conflict\": {\n              \"paths\": [\"packages/ui/src/board.ts\"],\n              \"with\": [\n                {\n                  \"id\": 9,\n                  \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-9\", \"host\": \"deneb\" }\n                }\n              ]\n            },\n            \"sent_back\": { \"name\": \"conflicting\", \"at\": \"2026-12-12T09:40:00Z\" }\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:39:58Z\",\n          \"line\": {\n            \"event\": \"moved\",\n            \"from\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"to\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:39:58Z\",\n          \"line\": {\n            \"event\": \"found_landed\",\n            \"ids\": [6],\n            \"to\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:39:58Z\",\n          \"line\": {\n            \"event\": \"protected\",\n            \"ref\": \"refs/heads/main\",\n            \"from\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n            \"to\": null,\n            \"by\": \"git push origin <revision>:refs/heads/main\",\n            \"host\": \"deneb\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:39:59Z\",\n          \"line\": {\n            \"event\": \"read-refused\",\n            \"host\": \"deneb\",\n            \"remote\": \"origin\",\n            \"asked\": \"refs/pull/*\",\n            \"said\": \"403 rate limited\",\n            \"intake\": true\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:39:59Z\",\n          \"line\": { \"event\": \"proof-missing\", \"host\": \"vega\", \"why\": \"no record of the task\" }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:39:59Z\",\n          \"line\": {\n            \"event\": \"start-failed\",\n            \"host\": \"rigel\",\n            \"step\": \"executor\",\n            \"words\": \"the supervisor could not start\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:00Z\",\n          \"line\": {\n            \"event\": \"copy-behind\",\n            \"host\": \"vega\",\n            \"copy\": null,\n            \"lacks\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"why\": \"the host has no copy\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:00Z\",\n          \"line\": {\n            \"event\": \"conflict\",\n            \"id\": 11,\n            \"paths\": [\"packages/ui/src/board.ts\"],\n            \"with\": [9]\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:00Z\",\n          \"line\": {\n            \"event\": \"testing\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"submissions\": [9, 10],\n            \"place\": \"sluice/try/main/5\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:00Z\",\n          \"line\": {\n            \"event\": \"opened\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"system\": \"aarch64-darwin\",\n            \"run\": 0\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:00Z\",\n          \"line\": {\n            \"event\": \"declined\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"system\": \"x86_64-linux\",\n            \"host\": \"vega\",\n            \"why\": \"no container engine answers\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:01Z\",\n          \"line\": {\n            \"event\": \"claimed\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"system\": \"aarch64-darwin\",\n            \"host\": \"deneb\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:40:02Z\",\n          \"line\": {\n            \"event\": \"running\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"system\": \"aarch64-darwin\",\n            \"run\": 0\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T09:40:02Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7a7-7e21-7f03-9c1d-a2b3c4d5e6f7\",\n      \"read\": 61,\n      \"put\": [],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:00Z\",\n          \"line\": {\n            \"event\": \"read-again\",\n            \"host\": \"deneb\",\n            \"remote\": \"origin\",\n            \"since\": \"2026-12-12T09:39:59Z\",\n            \"stood\": 601,\n            \"rounds\": 7,\n            \"intake\": true\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:00Z\",\n          \"line\": {\n            \"event\": \"proof-kept\",\n            \"host\": \"vega\",\n            \"why\": \"no record of the task\",\n            \"since\": \"2026-12-12T09:39:59Z\",\n            \"stood\": 601,\n            \"runs\": 3\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:00Z\",\n          \"line\": {\n            \"event\": \"started-again\",\n            \"host\": \"rigel\",\n            \"step\": \"executor\",\n            \"since\": \"2026-12-12T09:39:59Z\",\n            \"stood\": 601,\n            \"runs\": 2\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:00Z\",\n          \"line\": {\n            \"event\": \"copy-levelled\",\n            \"host\": \"vega\",\n            \"copy\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:00Z\",\n          \"line\": {\n            \"event\": \"protected-ended\",\n            \"host\": \"deneb\",\n            \"ref\": \"refs/heads/main\",\n            \"command\": \"git push origin <revision>:refs/heads/main\",\n            \"times\": 3,\n            \"first\": \"2026-12-11T09:39:58Z\",\n            \"last\": \"2026-12-11T10:02:13Z\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:01Z\",\n          \"line\": {\n            \"event\": \"lapsed\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"host\": \"rigel\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:01Z\",\n          \"line\": {\n            \"event\": \"lost\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"not_run\": [{ \"task\": \"ui:test\", \"reason\": \"its program could not be started\" }]\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:01Z\",\n          \"line\": {\n            \"event\": \"unproven\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"tasks\": [\"ui:build\"],\n            \"keys\": [\n              {\n                \"task\": \"ui:build\",\n                \"key\": \"4c7e19a2b8d05f63\",\n                \"why\": \"no run of its key on the run's system\"\n              }\n            ]\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:01Z\",\n          \"line\": {\n            \"event\": \"uncounted\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"tasks\": [\"control-plane:test\"],\n            \"host\": \"rigel\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T09:50:01Z\",\n          \"line\": {\n            \"event\": \"unsigned\",\n            \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n            \"checks\": [\"control-plane:test\"]\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T09:50:01Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7a8-0b0c-7d0e-8f10-111213141516\",\n      \"read\": 63,\n      \"put\": [\n        {\n          \"kind\": \"branch\",\n          \"branch\": {\n            \"schema\": \"sluice/branch@1\",\n            \"branch\": \"main\",\n            \"log\": \"sluice/log@1\",\n            \"base\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"verified\": true,\n            \"window\": 2,\n            \"next_place\": 6,\n            \"next_candidate\": 6,\n            \"candidates\": [],\n            \"landing\": {\n              \"ids\": [9, 10],\n              \"from\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"to\": \"4d0c5f267c6b99b61ad11f78d2ed553c35ba714d\",\n              \"commits\": [\n                {\n                  \"id\": 9,\n                  \"commit\": \"36c8e4a5ed1aee23d274d9bd3c804c8440df04c1\",\n                  \"tested\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\"\n                },\n                {\n                  \"id\": 10,\n                  \"commit\": \"4d0c5f267c6b99b61ad11f78d2ed553c35ba714d\",\n                  \"tested\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\"\n                }\n              ],\n              \"covering\": {\n                \"at\": \"4d0c5f267c6b99b61ad11f78d2ed553c35ba714d\",\n                \"result\": \"passed\",\n                \"ran\": 2,\n                \"replayed\": 39\n              }\n            },\n            \"release\": [],\n            \"outbox\": [],\n            \"covered_by\": {\n              \"at\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"result\": \"passed\",\n              \"ran\": 41,\n              \"replayed\": 112\n            },\n            \"lead\": \"deneb\",\n            \"landed\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\"\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T10:00:00Z\",\n          \"line\": {\n            \"event\": \"landing\",\n            \"ids\": [9, 10],\n            \"from\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"to\": \"4d0c5f267c6b99b61ad11f78d2ed553c35ba714d\"\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T10:00:00Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7a8-2c2d-7e2f-a031-323334353637\",\n      \"read\": 64,\n      \"put\": [\n        {\n          \"kind\": \"finished\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 9,\n            \"branch\": \"main\",\n            \"head\": \"e8eb24662a582a023488c78cdff31c5e9214ef56\",\n            \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-9\", \"host\": \"deneb\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [],\n            \"priority\": 0,\n            \"attempt\": 1,\n            \"state\": \"landed\",\n            \"tested\": {\n              \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n              \"on\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"submissions\": [9, 10]\n            },\n            \"result\": \"passed\",\n            \"landed_as\": \"36c8e4a5ed1aee23d274d9bd3c804c8440df04c1\",\n            \"subject\": \"fix(store): name the event a push refused\",\n            \"drive\": \"acme\",\n            \"under_test_ms\": 388000\n          }\n        },\n        {\n          \"kind\": \"finished\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 10,\n            \"branch\": \"main\",\n            \"head\": \"9b556ba2d383eddfc97c009c8553b53c1fa85858\",\n            \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-10\", \"host\": \"deneb\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [9],\n            \"priority\": 0,\n            \"attempt\": 1,\n            \"state\": \"landed\",\n            \"tested\": {\n              \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n              \"on\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"submissions\": [9, 10]\n            },\n            \"result\": \"passed\",\n            \"landed_as\": \"4d0c5f267c6b99b61ad11f78d2ed553c35ba714d\",\n            \"drive\": \"acme\",\n            \"under_test_ms\": 388000\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T10:00:04Z\",\n          \"line\": {\n            \"event\": \"landed\",\n            \"ids\": [9, 10],\n            \"to\": \"4d0c5f267c6b99b61ad11f78d2ed553c35ba714d\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T10:00:05Z\",\n          \"line\": {\n            \"event\": \"release_failed\",\n            \"place\": \"sluice/try/main/5\",\n            \"failed\": \"the checkout is busy\",\n            \"tries\": 1\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T10:00:05Z\",\n          \"line\": { \"event\": \"gone\", \"place\": \"sluice/try/main/3\", \"ran\": true }\n        },\n        {\n          \"log\": \"finished\",\n          \"line\": {\n            \"id\": 9,\n            \"state\": \"landed\",\n            \"worktree\": \"change/unit-9\",\n            \"subject\": \"fix(store): name the event a push refused\"\n          }\n        },\n        { \"log\": \"finished\", \"line\": { \"id\": 10, \"state\": \"landed\", \"worktree\": \"change/unit-10\" } }\n      ],\n      \"remove\": [{ \"kind\": \"submission\", \"id\": 9 }, { \"kind\": \"submission\", \"id\": 10 }],\n      \"written_at\": \"2026-12-12T10:00:05Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"branch\": \"bolt/checkout\",\n      \"write\": \"0193b7b0-4041-7243-8445-464748494a4b\",\n      \"read\": 12,\n      \"put\": [\n        {\n          \"kind\": \"branch\",\n          \"branch\": {\n            \"schema\": \"sluice/branch@1\",\n            \"branch\": \"bolt/checkout\",\n            \"log\": \"sluice/log@1\",\n            \"base\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"verified\": true,\n            \"window\": 2,\n            \"next_place\": 4,\n            \"next_candidate\": 4,\n            \"candidates\": [],\n            \"landing\": {\n              \"ids\": [3],\n              \"from\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"to\": \"555c3f9218ba41a596519c8f01708a0ec9ef821b\",\n              \"commits\": [\n                {\n                  \"id\": 3,\n                  \"commit\": \"555c3f9218ba41a596519c8f01708a0ec9ef821b\",\n                  \"tested\": \"555c3f9218ba41a596519c8f01708a0ec9ef821b\"\n                }\n              ],\n              \"beside\": true,\n              \"refused\": { \"words\": \"protected branch hook declined\", \"at\": \"2026-12-12T11:00:00Z\" }\n            },\n            \"release\": [],\n            \"outbox\": [],\n            \"failed_releases\": [\n              {\n                \"place\": \"sluice/try/bolt/checkout/2\",\n                \"failed\": \"the checkout is busy\",\n                \"tries\": 3,\n                \"at\": \"2026-12-12T10:59:00Z\",\n                \"stopped\": true,\n                \"host\": \"vega\"\n              }\n            ],\n            \"lead\": \"vega\",\n            \"landed\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"held\": {\n              \"read\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n              \"lacks\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"since\": \"2026-12-12T11:00:01Z\"\n            },\n            \"key_held\": {\n              \"check\": \"ui:test\",\n              \"file\": \"packages/ui/fixtures/board.json\",\n              \"why\": \"the key names a file the tree does not hold\",\n              \"at\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n              \"ids\": [4],\n              \"since\": \"2026-12-12T11:00:01Z\"\n            }\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:00:00Z\",\n          \"line\": {\n            \"event\": \"forge_refused\",\n            \"ids\": [3],\n            \"words\": \"protected branch hook declined\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:00:01Z\",\n          \"line\": {\n            \"event\": \"refused\",\n            \"ids\": [3],\n            \"expected\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"found\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:00:01Z\",\n          \"line\": {\n            \"event\": \"held\",\n            \"read\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n            \"lacks\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:00:01Z\",\n          \"line\": {\n            \"event\": \"key_held\",\n            \"check\": \"ui:test\",\n            \"file\": \"packages/ui/fixtures/board.json\",\n            \"combination\": \"555c3f9218ba41a596519c8f01708a0ec9ef821b\",\n            \"ids\": [4]\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T11:00:01Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7b1-5051-7253-9455-565758595a5b\",\n      \"read\": 65,\n      \"put\": [\n        {\n          \"kind\": \"finished\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 11,\n            \"branch\": \"main\",\n            \"head\": \"f0d03c8247b2dacdf0377079474f0679361027bf\",\n            \"from\": { \"agent\": \"ada\", \"worktree\": \"pull/41\", \"head\": \"fix/totals\", \"host\": \"vega\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [],\n            \"priority\": 0,\n            \"attempt\": 2,\n            \"state\": \"withdrawn\",\n            \"withdrawn\": { \"by\": \"ada\", \"at\": \"2026-12-12T11:10:00Z\" }\n          }\n        },\n        {\n          \"kind\": \"submission\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 12,\n            \"branch\": \"main\",\n            \"head\": \"f6332115f437cf1bbb28b5bdadfd85d69a66bd6f\",\n            \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-12\", \"host\": \"deneb\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [7],\n            \"priority\": 2,\n            \"attempt\": 1,\n            \"state\": \"waiting\",\n            \"step\": {\n              \"name\": \"combine\",\n              \"since\": \"2026-12-12T11:05:00Z\",\n              \"ways_back\": [\n                { \"name\": \"a refused push\", \"first\": \"2026-12-12T11:06:00Z\", \"times\": 2 }\n              ]\n            },\n            \"beside\": { \"behind\": 7, \"why\": \"read\" }\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:10:00Z\",\n          \"line\": { \"event\": \"withdrawn\", \"id\": 11, \"by\": \"ada\" }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:10:00Z\",\n          \"line\": { \"event\": \"amended\", \"id\": 12, \"after\": [7], \"priority\": 2 }\n        },\n        { \"log\": \"finished\", \"line\": { \"id\": 11, \"state\": \"withdrawn\", \"worktree\": \"pull/41\" } }\n      ],\n      \"remove\": [{ \"kind\": \"submission\", \"id\": 11 }],\n      \"written_at\": \"2026-12-12T11:10:00Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"branch\": \"bolt/checkout\",\n      \"write\": \"0193b7b2-6061-7263-a465-666768696a6b\",\n      \"read\": 13,\n      \"put\": [],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:20:00Z\",\n          \"line\": {\n            \"event\": \"accepted\",\n            \"revision\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n            \"lacked\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\"\n          }\n        },\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:20:00Z\",\n          \"line\": {\n            \"event\": \"key_hold_ended\",\n            \"check\": \"ui:test\",\n            \"revision\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\"\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T11:20:00Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7b3-7071-7273-b475-767778797a7b\",\n      \"read\": 66,\n      \"put\": [\n        {\n          \"kind\": \"home\",\n          \"home\": {\n            \"schema\": \"sluice/home@1\",\n            \"at\": \"here\",\n            \"state\": \"moving\",\n            \"moving\": {\n              \"to\": \"origin\",\n              \"chosen_at\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n              \"since\": \"2026-12-12T11:30:00Z\"\n            }\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:30:00Z\",\n          \"line\": {\n            \"event\": \"moving\",\n            \"to\": \"origin\",\n            \"chosen_at\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\"\n          }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T11:30:00Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7b3-8081-7283-8485-868788898a8b\",\n      \"read\": 67,\n      \"put\": [\n        {\n          \"kind\": \"home\",\n          \"home\": {\n            \"schema\": \"sluice/home@1\",\n            \"at\": \"here\",\n            \"chosen_at\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"state\": \"open\"\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:31:00Z\",\n          \"line\": { \"event\": \"stayed\", \"chosen_at\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\" }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T11:31:00Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"write\": \"0193b7b4-9091-7293-9495-969798999a9b\",\n      \"read\": 0,\n      \"raises\": 12,\n      \"put\": [\n        {\n          \"kind\": \"branch\",\n          \"branch\": {\n            \"schema\": \"sluice/branch@1\",\n            \"branch\": \"main\",\n            \"log\": \"sluice/log@1\",\n            \"base\": \"1405df66cbe219b0bf6355bc3d60361a8376b6b4\",\n            \"verified\": false,\n            \"window\": 0,\n            \"next_place\": 1,\n            \"next_candidate\": 1,\n            \"candidates\": [],\n            \"landing\": null,\n            \"release\": [],\n            \"outbox\": []\n          }\n        },\n        {\n          \"kind\": \"home\",\n          \"home\": {\n            \"schema\": \"sluice/home@1\",\n            \"at\": \"origin\",\n            \"chosen_at\": \"5e142a4b65ebbac7b40a627cac14f4f7f049340c\",\n            \"state\": \"open\",\n            \"came_from\": { \"home\": \"here\", \"host\": \"deneb\", \"carried\": { \"12\": 12 } }\n          }\n        },\n        {\n          \"kind\": \"submission\",\n          \"submission\": {\n            \"schema\": \"sluice/submission@1\",\n            \"id\": 12,\n            \"branch\": \"main\",\n            \"head\": \"f6332115f437cf1bbb28b5bdadfd85d69a66bd6f\",\n            \"from\": { \"agent\": \"claude\", \"worktree\": \"change/unit-12\", \"host\": \"deneb\" },\n            \"submitted\": \"2026-12-12T09:00:00Z\",\n            \"after\": [],\n            \"priority\": 2,\n            \"attempt\": 1,\n            \"state\": \"queued\",\n            \"was\": 12,\n            \"carried_from\": \"here\"\n          }\n        }\n      ],\n      \"append\": [\n        {\n          \"log\": \"log\",\n          \"at\": \"2026-12-12T11:40:00Z\",\n          \"line\": { \"event\": \"carried\", \"to\": \"origin\", \"numbers\": { \"12\": 12 } }\n        }\n      ],\n      \"remove\": [],\n      \"written_at\": \"2026-12-12T11:40:00Z\"\n    }\n  ]\n}\n",
        ),
        (
            "RunsSigned",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"Runs signed\",\n  \"description\": \"sluice host signed the results of its runs: one or more records, each a DSSE envelope of an in-toto statement of sluice's run predicate, the statement kept in its bytes so that every host verifies its signature from the records alone.\",\n  \"x-permission\": \"sluice.sign\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"signer\", \"signed_at\", \"records\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"signer\": {\n      \"description\": \"The signer that signed each record.\",\n      \"$ref\": \"shared.schema.json#/$defs/signer\"\n    },\n    \"signed_at\": {\n      \"description\": \"When sluice host signed them.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    },\n    \"records\": {\n      \"description\": \"The signed records, one or more, grouped as the host groups its results.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/signed_record\" },\n      \"minItems\": 1\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"signer\": \"deneb\",\n      \"signed_at\": \"2026-12-12T09:26:52Z\",\n      \"records\": [\n        {\n          \"combination\": \"e4666a670f042877c67a84473a71675ee0950a08\",\n          \"system\": \"aarch64-darwin\",\n          \"envelope\": {\n            \"payload\": \"eyJfdHlwZSI6Imh0dHBzOi8vaW4tdG90by5pby9TdGF0ZW1lbnQvdjEiLCJzdWJqZWN0IjpbeyJuYW1lIjoiY29udHJvbC1wbGFuZTp0ZXN0QGFhcmNoNjQtZGFyd2luIiwiZGlnZXN0Ijp7InNoYTI1NiI6IjZkZTZiNzA5ZjNhMWMyZDQifX0seyJuYW1lIjoidWk6YnVpbGRAYWFyY2g2NC1kYXJ3aW4iLCJkaWdlc3QiOnsic2hhMjU2IjoiNGM3ZTE5YTJiOGQwNWY2MyJ9fV0sInByZWRpY2F0ZVR5cGUiOiJodHRwczovL2FnZW50cGxvdC5naXRodWIuaW8vc2x1aWNlL3J1bi92MSIsInByZWRpY2F0ZSI6eyJyZXN1bHRzIjpbeyJjaGVjayI6ImNvbnRyb2wtcGxhbmU6dGVzdCIsImtleSI6IjZkZTZiNzA5ZjNhMWMyZDQiLCJvdXRjb21lIjoiZmFpbCIsInRvb2tfbXMiOjQwMTAwMCwiYXR0ZW1wdHMiOjF9LHsiY2hlY2siOiJ1aTpidWlsZCIsImtleSI6IjRjN2UxOWEyYjhkMDVmNjMiLCJvdXRjb21lIjoicGFzcyIsInJlcGxheWVkIjp0cnVlfV0sImNsYWltcyI6eyJleGVjdXRvciI6InByb2Nlc3MiLCJjb25maW5lZCI6ZmFsc2UsInN5c3RlbSI6ImFhcmNoNjQtZGFyd2luIn0sImJyYW5jaCI6Im1haW4iLCJjb21iaW5hdGlvbiI6ImU0NjY2YTY3MGYwNDI4NzdjNjdhODQ0NzNhNzE2NzVlZTA5NTBhMDgiLCJjbGFpbSI6ImRlbmViIiwiYXQiOiIyMDI2LTEyLTEyVDA5OjI2OjUxWiJ9fQ==\",\n            \"payloadType\": \"application/vnd.in-toto+json\",\n            \"signatures\": [\n              {\n                \"keyid\": \"SHA256:FLERNAwV33Oo5uEsZVW5xjK2hOWcWg0ZAiBHpvY7/XM\",\n                \"sig\": \"LS0tLS1CRUdJTiBTU0ggU0lHTkFUVVJFLS0tLS0KVTFOSVUwbEhBQUFBQVFBQUFETUFBQUFMYzNOb0xXVmtNalUxTVRrQUFBQWdPRGFBSXhnRER5L2pqeUZwVStrOVpnSTBzZgovaGpwUmI1WkdGbWp6Z08yNEFBQUFLYzJ4MWFXTmxMWEoxYmdBQUFBQUFBQUFHYzJoaE5URXlBQUFBVXdBQUFBdHpjMmd0ClpXUXlOVFV4T1FBQUFFREJjOWpSeFVrcFN2bm1kL0xHdHNBTEJKaDA5am85ZVVpbTVBSGdpbFUvS1JPeUpoNkdnTFdEdUsKQ0xaYzVnbk9jRFcxYnEwd1M1ODZhM1d2N04ydVFFCi0tLS0tRU5EIFNTSCBTSUdOQVRVUkUtLS0tLQo=\"\n              }\n            ]\n          }\n        }\n      ]\n    },\n    {\n      \"repository\": \"o/r\",\n      \"signer\": \"rigel\",\n      \"signed_at\": \"2026-12-12T09:47:41Z\",\n      \"records\": [\n        {\n          \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n          \"system\": \"x86_64-linux\",\n          \"envelope\": {\n            \"payload\": \"eyJfdHlwZSI6Imh0dHBzOi8vaW4tdG90by5pby9TdGF0ZW1lbnQvdjEiLCJzdWJqZWN0IjpbeyJuYW1lIjoidWk6dGVzdEB4ODZfNjQtbGludXgiLCJkaWdlc3QiOnsic2hhMjU2IjoiOTFhYjAzYzdlNWQyZjQ2OCJ9fV0sInByZWRpY2F0ZVR5cGUiOiJodHRwczovL2FnZW50cGxvdC5naXRodWIuaW8vc2x1aWNlL3J1bi92MSIsInByZWRpY2F0ZSI6eyJyZXN1bHRzIjpbeyJjaGVjayI6InVpOnRlc3QiLCJrZXkiOiI5MWFiMDNjN2U1ZDJmNDY4Iiwib3V0Y29tZSI6InBhc3MiLCJ0b29rX21zIjo1MjAwMH1dLCJjbGFpbXMiOnsiZXhlY3V0b3IiOiJjb250YWluZXIiLCJjb25maW5lZCI6dHJ1ZSwic3lzdGVtIjoieDg2XzY0LWxpbnV4In0sImJyYW5jaCI6Im1haW4iLCJjb21iaW5hdGlvbiI6IjhkYzI5ZmM1OGMwYmQ5OTA2OGMyZTVjNzUyYWE2MTUyMWQ0ZjExY2UiLCJjbGFpbSI6InJpZ2VsIiwiYXQiOiIyMDI2LTEyLTEyVDA5OjQ3OjEyWiJ9fQ==\",\n            \"payloadType\": \"application/vnd.in-toto+json\",\n            \"signatures\": [\n              {\n                \"keyid\": \"SHA256:FLERNAwV33Oo5uEsZVW5xjK2hOWcWg0ZAiBHpvY7/XM\",\n                \"sig\": \"LS0tLS1CRUdJTiBTU0ggU0lHTkFUVVJFLS0tLS0KVTFOSVUwbEhBQUFBQVFBQUFETUFBQUFMYzNOb0xXVmtNalUxTVRrQUFBQWdPRGFBSXhnRER5L2pqeUZwVStrOVpnSTBzZgovaGpwUmI1WkdGbWp6Z08yNEFBQUFLYzJ4MWFXTmxMWEoxYmdBQUFBQUFBQUFHYzJoaE5URXlBQUFBVXdBQUFBdHpjMmd0ClpXUXlOVFV4T1FBQUFFQnRSNVNSeVQzblRHdFA2SzNXZHR3N1NQS1ZFVE53STF5TFcxN2xEUDhvTXg2dWZ1ME8rdm96dmEKYldIWjNDOVArZzgvTWFNNE1NVnBGd1VjWUh1bXNDCi0tLS0tRU5EIFNTSCBTSUdOQVRVUkUtLS0tLQo=\"\n              }\n            ]\n          }\n        },\n        {\n          \"combination\": \"8dc29fc58c0bd99068c2e5c752aa61521d4f11ce\",\n          \"envelope\": {\n            \"payload\": \"eyJfdHlwZSI6Imh0dHBzOi8vaW4tdG90by5pby9TdGF0ZW1lbnQvdjEiLCJzdWJqZWN0IjpbeyJuYW1lIjoiY29udHJvbC1wbGFuZTp0ZXN0QGFhcmNoNjQtZGFyd2luIiwiZGlnZXN0Ijp7InNoYTI1NiI6IjBhOWI4YzdkNmU1ZjRhM2IifX1dLCJwcmVkaWNhdGVUeXBlIjoiaHR0cHM6Ly9hZ2VudHBsb3QuZ2l0aHViLmlvL3NsdWljZS9ydW4vdjEiLCJwcmVkaWNhdGUiOnsicmVzdWx0cyI6W3siY2hlY2siOiJjb250cm9sLXBsYW5lOnRlc3QiLCJrZXkiOiIwYTliOGM3ZDZlNWY0YTNiIiwib3V0Y29tZSI6InBhc3MiLCJ0b29rX21zIjozOTgwMDB9XSwiY2xhaW1zIjp7ImV4ZWN1dG9yIjoicHJvY2VzcyIsImNvbmZpbmVkIjpmYWxzZSwic3lzdGVtIjoiYWFyY2g2NC1kYXJ3aW4ifSwiYnJhbmNoIjoibWFpbiIsImNvbWJpbmF0aW9uIjoiOGRjMjlmYzU4YzBiZDk5MDY4YzJlNWM3NTJhYTYxNTIxZDRmMTFjZSIsImNsYWltIjoicmlnZWwiLCJhdCI6IjIwMjYtMTItMTJUMDk6NDc6NDBaIn19\",\n            \"payloadType\": \"application/vnd.in-toto+json\",\n            \"signatures\": [\n              {\n                \"sig\": \"LS0tLS1CRUdJTiBTU0ggU0lHTkFUVVJFLS0tLS0KVTFOSVUwbEhBQUFBQVFBQUFETUFBQUFMYzNOb0xXVmtNalUxTVRrQUFBQWdPRGFBSXhnRER5L2pqeUZwVStrOVpnSTBzZgovaGpwUmI1WkdGbWp6Z08yNEFBQUFLYzJ4MWFXTmxMWEoxYmdBQUFBQUFBQUFHYzJoaE5URXlBQUFBVXdBQUFBdHpjMmd0ClpXUXlOVFV4T1FBQUFFQ3F2ei9WSUZKWXh6dTdzMGllZnJ2VEFCNjUwOUxhbFdKMnRKSzF5TWsrMFg1OUp1Z202MmFUcmUKVWQvVFpJU2JtSENJb0ZFUFNuV3E0d1o3ajdBTzhECi0tLS0tRU5EIFNTSCBTSUdOQVRVUkUtLS0tLQo=\"\n              }\n            ]\n          }\n        }\n      ]\n    }\n  ]\n}\n",
        ),
    ],
};
