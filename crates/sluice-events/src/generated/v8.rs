// Written by `weir schema gen` from version 8 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///What an act outside the queue does.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ActKind {
    #[serde(rename = "push_ref")]
    PushRef,
    #[serde(rename = "dispatch")]
    Dispatch,
    #[serde(rename = "check_run")]
    CheckRun,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "report")]
    Report,
}
///How an act ended.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ActResult {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "timed_out")]
    TimedOut,
    #[serde(rename = "unknown")]
    Unknown,
}
///The address of a page, which begins with https://.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Address(pub ::std::string::String);
impl ::std::ops::Deref for Address {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Address> for ::std::string::String {
    fn from(value: Address) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Address {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///The address of a page, which begins with https://. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct AddressOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for AddressOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<AddressOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: AddressOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for AddressOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///An agent, by its own name or by the name of its branch.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Agent(pub ::std::string::String);
impl ::std::ops::Deref for Agent {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Agent> for ::std::string::String {
    fn from(value: Agent) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Agent {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///An agent's own run of checks finished, at a clean commit.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.AgentRunFinished")]
pub struct AgentRunFinished {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///All of them, so a missing part is seen.
    pub check_result_count: i64,
    ///One plain record per check, 200 at most; a longer run is recorded as several runs, each with its own id and signature.
    pub check_results: ::std::vec::Vec<AgentRunFinishedCheckResultsItem>,
    ///What confined it.
    pub confinement: AgentRunFinishedConfinement,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cpu_limit: ::std::option::Option<i64>,
    pub docker_access: bool,
    pub event_id: ::std::string::String,
    ///What the executor let the run reach, in one short text: a digest of the sandbox's settings, or the version of the open executor. A saved pass counts only for a run with the same.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub executor_grant: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub isolated_from_agents: bool,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub memory_limit_bytes: ::std::option::Option<i64>,
    ///One of: denied, localhost, allowed; or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub network_access: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub platform: ::std::option::Option<::std::string::String>,
    pub repository: ::std::string::String,
    ///What was checked.
    pub revision: ::std::string::String,
    pub run_id: ::std::string::String,
    ///The RunResultSigned events that belong to it.
    pub signature_event_ids: ::std::vec::Vec<::std::string::String>,
}
///`AgentRunFinishedCheckResultsItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct AgentRunFinishedCheckResultsItem {
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub attempt_count: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cache_key: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cpu_ms: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub duration_ms: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    ///The first 50 tasks it needed that failed.
    pub failed_dependencies: ::std::vec::Vec<::std::string::String>,
    ///All failed tests, also those past the first 50; null when the report could not be read.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub failed_test_count: ::std::option::Option<i64>,
    ///The first 50.
    pub failed_tests: ::std::vec::Vec<::std::string::String>,
    pub from_cache: bool,
    ///A file the check reads that is not on the branch.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub missing_input_file: ::std::option::Option<::std::string::String>,
    pub never_cached: bool,
    ///Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub not_counted_reason: ::std::option::Option<::std::string::String>,
    ///What happened.
    pub outcome: AgentRunFinishedCheckResultsItemOutcome,
    ///Differs from outcome when only quarantined tests failed.
    pub outcome_for_gate: AgentRunFinishedCheckResultsItemOutcomeForGate,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub peak_memory_bytes: ::std::option::Option<i64>,
    ///The first 50; these do not fail the check.
    pub quarantined_tests_failed: ::std::vec::Vec<::std::string::String>,
    ///The first 50.
    pub quarantined_tests_passed: ::std::vec::Vec<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub test_report_sha256: ::std::option::Option<::std::string::String>,
}
///What happened.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum AgentRunFinishedCheckResultsItemOutcome {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "no_result")]
    NoResult,
}
///Differs from outcome when only quarantined tests failed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum AgentRunFinishedCheckResultsItemOutcomeForGate {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "no_result")]
    NoResult,
}
///What confined it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum AgentRunFinishedConfinement {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "sandbox")]
    Sandbox,
    #[serde(rename = "container")]
    Container,
    #[serde(rename = "virtual_machine")]
    VirtualMachine,
}
///A check that was asked for.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct AskedCheck {
    ///The computer that asked.
    pub by: Name,
    ///The check, as it was asked for.
    pub check: Check,
    ///The tasks that the check means at the commit.
    pub tasks: ::std::vec::Vec<Check>,
}
///Bytes, as base64.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Base64(pub ::std::string::String);
impl ::std::ops::Deref for Base64 {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Base64> for ::std::string::String {
    fn from(value: Base64) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Base64 {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A base branch at a commit, which a take merges into a branch that follows it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct BaseCommit {
    ///The base branch, which the branch follows.
    pub branch: Branch,
    ///The commit of the base branch that is merged into the branch.
    pub revision: Revision,
}
///A base branch at a commit, which a take merges into a branch that follows it. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct BaseCommitOrNone(pub ::std::option::Option<BaseCommitOrNoneInner>);
impl ::std::ops::Deref for BaseCommitOrNone {
    type Target = ::std::option::Option<BaseCommitOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<BaseCommitOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<BaseCommitOrNone>
for ::std::option::Option<BaseCommitOrNoneInner> {
    fn from(value: BaseCommitOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<BaseCommitOrNoneInner>>
for BaseCommitOrNone {
    fn from(value: ::std::option::Option<BaseCommitOrNoneInner>) -> Self {
        Self(value)
    }
}
///A base branch at a commit, which a take merges into a branch that follows it. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct BaseCommitOrNoneInner {
    ///The base branch, which the branch follows.
    pub branch: Branch,
    ///The commit of the base branch that is merged into the branch.
    pub revision: Revision,
}
///True or false.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Bool(pub bool);
impl ::std::ops::Deref for Bool {
    type Target = bool;
    fn deref(&self) -> &bool {
        &self.0
    }
}
impl ::std::convert::From<Bool> for bool {
    fn from(value: Bool) -> Self {
        value.0
    }
}
impl ::std::convert::From<bool> for Bool {
    fn from(value: bool) -> Self {
        Self(value)
    }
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
///The branch was moved aside with its commits, so its name is free.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchArchived")]
pub struct BranchArchived {
    pub archive_ref: ::std::string::String,
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
}
///Sluice made the branch from another one.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchCreated")]
pub struct BranchCreated {
    pub at: ::std::string::String,
    pub base_branch: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    ///Where it starts.
    pub revision: ::std::string::String,
}
///Sluice deleted the branch.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchDeleted")]
pub struct BranchDeleted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    ///The branch's last commit; null where it was gone already.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub revision: ::std::option::Option<::std::string::String>,
}
///What must pass before work lands on each branch, from the commit named here on. A landing on main wrote it, or the first landing that Sluice made. Only the Teams page reads it: every decision reads the file itself.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchGatesChanged")]
pub struct BranchGatesChanged {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///One plain record for each platform that a required check must pass on; a check with none passes on any.
    pub check_platforms: ::std::vec::Vec<BranchGatesChangedCheckPlatformsItem>,
    pub event_id: ::std::string::String,
    ///Every branch pattern, in the order that Sluice matches them.
    pub gates: ::std::vec::Vec<BranchGatesChangedGatesItem>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    ///The commit of main that changed it.
    pub revision: ::std::string::String,
}
///`BranchGatesChangedCheckPlatformsItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct BranchGatesChangedCheckPlatformsItem {
    pub branch_pattern: ::std::string::String,
    pub check: ::std::string::String,
    pub platform: ::std::string::String,
}
///`BranchGatesChangedGatesItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct BranchGatesChangedGatesItem {
    ///How many approvals a manual gate asks for.
    pub approval_count: i64,
    ///The members who may approve, by id; empty means any member of the drive.
    pub approvers: ::std::vec::Vec<::std::string::String>,
    pub branch_pattern: ::std::string::String,
    ///Manual also needs an approval.
    pub promotion_policy: BranchGatesChangedGatesItemPromotionPolicy,
    pub required_checks: ::std::vec::Vec<::std::string::String>,
}
///Manual also needs an approval.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum BranchGatesChangedGatesItemPromotionPolicy {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "manual")]
    Manual,
}
///The branch moved, and Sluice did not move it.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchMoved")]
pub struct BranchMoved {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub from_revision: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub to_revision: ::std::string::String,
}
///A branch, by its name in git. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct BranchOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for BranchOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<BranchOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: BranchOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for BranchOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///The problem is gone.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchProblemFixed")]
pub struct BranchProblemFixed {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub fixed_revision: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub problem_id: ::std::string::String,
    pub repository: ::std::string::String,
}
///The branch itself has a problem, so the submissions that it stops wait. Nobody is blamed. The same problem again replaces the list of those that wait.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.BranchProblemFound")]
pub struct BranchProblemFound {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The commit with the problem.
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub check: ::std::option::Option<::std::string::String>,
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub file: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub problem_id: ::std::string::String,
    pub reason: BranchProblemFoundReason,
    pub repository: ::std::string::String,
    ///These wait; a later one that brings the fix does not.
    pub waiting_submission_ids: ::std::vec::Vec<::std::string::String>,
}
///`BranchProblemFoundReason`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum BranchProblemFoundReason {
    #[serde(rename = "input_file_missing")]
    InputFileMissing,
    #[serde(rename = "settings_invalid")]
    SettingsInvalid,
}
///One named change.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(tag = "change")]
pub enum Change {
    ///Work was submitted to the branch. Reads: numbers, work. Becomes the last event of: numbers, work, the submission.
    Submitted {
        ///The submissions that it lands after.
        after: ::std::vec::Vec<Submission>,
        ///The agent that submitted it.
        agent: Agent,
        ///How many times its work was submitted to the branch, this time counted.
        attempt: Count,
        ///The drive that its work belongs to, as its submit named it, or null.
        drive: IdOrNone,
        ///The branch that a pull request was opened from, or null for work that no pull request holds.
        from_head: BranchOrNone,
        ///The group of submissions that it was submitted in, or null.
        group: IdOrNone,
        ///The commit that was submitted.
        head: Revision,
        ///The computer, by the name that its peers know it by.
        host: NameOrNone,
        ///Its priority.
        priority: Priority,
        ///The promotion policy that its caller named. It is no approval.
        promotion_policy: PromotionPolicy,
        ///The submitter's words for what lands, or null.
        subject: TitleOrNone,
        ///The submission, by its number.
        submission: Submission,
        ///When it was submitted.
        submitted_at: Time,
        ///The base branch and its commit, where sluice itself submitted the merge of a landing on the base into this branch, or null for every other work.
        takes: BaseCommitOrNone,
        ///The work, as its driver names it.
        work: Work,
    },
    ///A submission was withdrawn. A resubmission holds this change and Submitted in one event. Reads: the submission, work. Becomes the last event of: the submission, each work read.
    Withdrawn {
        ///Who did it.
        by: Agent,
        ///The computer that the branch's intake was handed to, or null.
        handed_over_to: NameOrNone,
        ///The submission, by its number.
        submission: Submission,
    },
    ///The order of a submission was changed. Reads: the submission. Becomes the last event of: the submission.
    Amended {
        ///The submissions that it lands after.
        after: ::std::vec::Vec<Submission>,
        ///Its priority.
        priority: Priority,
        ///The submission, by its number.
        submission: Submission,
    },
    ///A submission does not merge onto the branch. Reads: queue, the submission. Becomes the last event of: queue, the submission.
    Conflicted {
        ///The commit of the branch that it was formed on.
        on: Revision,
        ///The first paths that conflict.
        paths: ::std::vec::Vec<Path>,
        ///How many more paths conflict.
        paths_left_out: Count,
        ///The submission, by its number.
        submission: Submission,
        ///The submissions that it conflicts with.
        with: ::std::vec::Vec<Submission>,
    },
    ///Submissions were combined for a test. The runs of one combination hold 200 checks together at most. Reads: queue, each submission. Becomes the last event of: queue, each submission, the combination, each run.
    Combined {
        ///The combination, by its id.
        combination: Id,
        ///No verdict covers the commit that it was formed on, so every required check has to run.
        every_check: Bool,
        ///The commit of the branch that it was formed on.
        on: Revision,
        ///The commit of the combination.
        revision: Revision,
        ///Its runs.
        runs: ::std::vec::Vec<PlannedRun>,
        ///The submissions, in order.
        submissions: ::std::vec::Vec<Submission>,
    },
    ///A combination is tested no more, and lands nothing. Reads: queue, the combination, each run. Becomes the last event of: queue, the combination, each run read.
    CombinationDropped {
        ///The combination, by its id.
        combination: Id,
        ///Why it is dropped.
        why: Words,
    },
    ///One more run of a combination, or of an ask for checks, is to be done. Reads: the combination. Becomes the last event of: the combination, the run.
    RunOpened {
        ///The checks.
        checks: ::std::vec::Vec<Check>,
        ///The combination, by its id, or null for a run of an ask for checks.
        combination: IdOrNone,
        ///The run that this one follows, or null.
        follows: IdOrNone,
        ///The checks run again, and no result is replayed.
        no_replay: Bool,
        ///The run, by its id.
        run: Id,
        ///The system, by the name that the policy gives it, or null for any system.
        system: NameOrNone,
    },
    ///A computer or a pool's job took a run. Reads: the run, its claim. Becomes the last event of: the run, its claim.
    RunClaimed {
        ///The computer, or the job of a pool as pool/<pool>/<n>.
        by: Name,
        ///The place that the run has, by its name, or null for a pool's job.
        place: RefOrNone,
        ///The run, by its id.
        run: Id,
    },
    ///The job of a pool was asked for a run. Reads: the run. Becomes the last event of: the run.
    RunDispatched {
        ///When the job was asked for.
        dispatched_at: Time,
        ///The pool, by its name.
        pool: Name,
        ///The run, by its id.
        run: Id,
        ///The forge's words, where its answer to the dispatch could not be read, or null.
        unanswered: WordsOrNone,
    },
    ///The checks of a run started. Reads: the run. Becomes the last event of: the run.
    RunStarted {
        ///The name of the checks that were started.
        handle: Ref,
        ///The run, by its id.
        run: Id,
        ///When the checks began, as the pool's job says it, else when it was decided.
        started_at: Time,
    },
    ///A run ended. The event holds the results of the run and its signed result too, and reads the run's claim alone, so only a lapse or another claim passes it over. A combination's checks that end with no run opened end under the id of the combination with `/dropped` or `/settings` behind it. The output is one JSON object: what the run printed, and what each failed check printed, by its name. Reads: the run's claim. Becomes the last event of: the run.
    RunEnded {
        ///What the runner said of the whole run, which no verdict reads, or null.
        detail: DetailOrNone,
        ///The required checks that the runner leaves out.
        kept_out: ::std::vec::Vec<Check>,
        ///The checks whose results the runner never keeps.
        never_cached: ::std::vec::Vec<Check>,
        ///Each check that the run was given, with its outcome. A tag stands as one of them, and beside it each of its tasks that failed or has no result.
        outcomes: ::std::vec::Vec<CheckEnd>,
        ///What a failed run printed, or null.
        output: FileOrNone,
        ///The page of the pool's job, or null.
        page: AddressOrNone,
        ///The run, by its id.
        run: Id,
        ///Its time limit ended it.
        timed_out: Bool,
        ///No computer that can take it was there before the time limit.
        untaken: Bool,
        ///Why it ended with checks undecided, or null.
        why: WordsOrNone,
    },
    ///A run ended with checks not run, and judged nothing. Reads: the run. Becomes the last event of: the run.
    RunLost {
        ///It counts toward the runs in a row with no outcome. False only where the run never began.
        counts: Bool,
        ///The computer that lost it.
        host: Name,
        ///Each check that it left not run.
        not_run: ::std::vec::Vec<NotRun>,
        ///The run, by its id.
        run: Id,
        ///The system that it ran on, or null where the policy names none.
        system: NameOrNone,
    },
    ///A claim of a run lapsed, since its holder showed no sign of life. Reads: the run's claim. Becomes the last event of: the run's claim.
    ClaimLapsed {
        ///The computer whose claim lapsed.
        host: Name,
        ///The run, by its id.
        run: Id,
    },
    ///Nothing of a run is left to do. Reads: the run. Becomes the last event of: the run.
    RunClosed {
        ///The run, by its id.
        run: Id,
    },
    ///No computer and no pool can take a run. Reads: the run. Becomes the last event of: the run.
    RunUnplaceable {
        ///The run, by its id.
        run: Id,
        ///Why.
        why: Words,
    },
    ///A computer turned a run down for what the computer lacks. Reads: none. Becomes the last event of: none.
    RunDeclined {
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///The run, by its id.
        run: Id,
        ///What it lacks.
        why: Words,
    },
    ///A check has a result. It stands in the event that ends the run, or, where the run has more than 200 results, in one before it. Reads: the run's claim. Becomes the last event of: none.
    ResultRecorded {
        ///How many times the runner tried it, or null.
        attempts: CountOrNone,
        ///The check.
        check: Check,
        ///The combination, by its id, or null for a run of an ask for checks.
        combination: IdOrNone,
        ///What the executor held the run to, or null for a replay.
        executor: ExecutorOrNone,
        ///What its processes measured, or null.
        figures: FiguresOrNone,
        ///The computer that ran the check, or null for a replay.
        host: NameOrNone,
        ///The check's key.
        key: Key,
        ///Whether it ran or was replayed.
        kind: ResultKind,
        ///The check's result.
        outcome: Outcome,
        ///The signer, by the name that the policy gives it, or null where nobody signed.
        signer: NameOrNone,
        ///The system that it ran on, or null where the policy names none.
        system: NameOrNone,
        ///The report of its tests, or null where it has none.
        tests: FileOrNone,
        ///How long it took, in milliseconds, or null.
        took_ms: CountOrNone,
    },
    ///The signed result of a run, as a DSSE envelope of an in-toto statement. It stands in the event that ends the run. That of an agent's own run stands beside its SessionChecked, and reads nothing. Reads: the run's claim. Becomes the last event of: none.
    ResultSigned {
        ///The file in the registry with the whole proof of a result that a workflow signed, or null for a computer's own key.
        bundle: FileOrNone,
        ///The combination, by its id, or null for a run of an ask for checks and for an agent's own run.
        combination: IdOrNone,
        ///The bytes of the statement, as base64.
        payload: Base64,
        ///The type of the payload.
        payload_type: Name,
        ///The commit of an agent's own run, or null for every other run.
        revision: RevisionOrNone,
        ///The run, by its id, or null for an agent's own run.
        run: IdOrNone,
        ///The signatures over the payload and its type.
        signatures: ::std::vec::Vec<Signature>,
        ///The signer, by the name that the policy gives it.
        signer: Name,
        ///The system that it ran on, or null where the policy names none.
        system: NameOrNone,
    },
    ///The checks that an agent's own run ran at a commit, in a worktree that held exactly that commit. More than 200 results go into a second event. Where the branch has signers, it stands in one event with the ResultSigned of exactly its results. Reads: none. Becomes the last event of: none.
    SessionChecked {
        ///What the executor held the run to.
        executor: Executor,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///Each check that ran, with its result. A replay is never in it.
        results: ::std::vec::Vec<SessionResult>,
        ///The commit that the checks ran at.
        revision: Revision,
        ///The signer, by the name that the policy gives it, or null where nobody signed.
        signer: NameOrNone,
        ///The system that they ran on, or null where the policy names none.
        system: NameOrNone,
        ///The worktree that they ran in, by its folder's name, or null.
        worktree: WorkOrNone,
    },
    ///A combination has its result. A required check stands in one of failed, unproven, uncounted and quarantined at most. Reads: queue, the combination, each run, each submission. Becomes the last event of: queue, the combination, each run read, each submission read.
    Judged {
        ///The combination, by its id.
        combination: Id,
        ///The required checks that failed, or that have no result.
        failed: ::std::vec::Vec<FailedCheck>,
        ///Why the list of tests in quarantine could not be read, or null.
        quarantine_unread: WordsOrNone,
        ///The checks that pass because each test that failed is in quarantine.
        quarantined: ::std::vec::Vec<Quarantined>,
        ///The result.
        result: CombinationResult,
        ///The checks whose results the gate does not count.
        uncounted: ::std::vec::Vec<Uncounted>,
        ///The replays that no counted pass proves.
        unproven: ::std::vec::Vec<Unproven>,
        ///The checks that no signed result bears out.
        unsigned: ::std::vec::Vec<Check>,
        ///How many combinations the branch may test at once.
        window: Count,
    },
    ///A submission is the cause of a combination's failure, and goes back to its submitter. Reads: queue, the submission. Becomes the last event of: queue, the submission.
    Blamed {
        ///The combination, by its id.
        combination: Id,
        ///The submission, by its number.
        submission: Submission,
    },
    ///A landing was decided, before the branch moves. Reads: queue, lead, each submission. Becomes the last event of: queue, each submission.
    LandingStarted {
        ///It lands beside the queue, with no check run.
        beside: Bool,
        ///The landing commits, in order.
        commits: ::std::vec::Vec<Commit>,
        ///The verdict that covers the commit that it lands on, for a landing beside the queue, or null.
        covering: CoveringOrNone,
        ///The commit that it moves from.
        from: Revision,
        ///The commit that it moves to.
        to: Revision,
    },
    ///The remote refused the push of a landing. Reads: queue. Becomes the last event of: queue.
    LandingRefused {
        ///When.
        at: Time,
        ///What was said.
        words: Words,
    },
    ///A landing that was decided is not made. Reads: queue, each submission. Becomes the last event of: queue, each submission read.
    LandingDropped {
        ///The commit that the branch was found at, or null.
        found: RevisionOrNone,
        ///Why it is not made.
        why: Words,
    },
    ///Work is on the branch, as the branch in Git holds it. Reads: queue. Becomes the last event of: queue, each submission.
    Landed {
        ///The landing commits, in order.
        commits: ::std::vec::Vec<Commit>,
        ///How it landed.
        how: LandedHow,
    },
    ///The branch moved by a push that sluice did not make. Reads: queue. Becomes the last event of: queue.
    BranchMoved {
        ///The commit that it moves from.
        from: Revision,
        ///The commit that it moves to.
        to: Revision,
    },
    ///The branch was made from another. Reads: queue. Becomes the last event of: queue.
    BranchCreated {
        ///The branch that it was made from.
        made_from: Branch,
    },
    ///The branch of an ended group was moved aside in Git with each commit on it, so that a new branch can take its name. It ends the queue that the branch had. Reads: queue. Becomes the last event of: queue.
    BranchSetAside {
        ///The ref where the old branch now stands.
        #[serde(rename = "ref")]
        ref_: Ref,
    },
    ///The branch was read at a commit that lacks a landing that it must hold, so nothing lands on it. Reads: queue. Becomes the last event of: queue.
    BranchHeld {
        ///The commit of the landing that is missing.
        lacks: Revision,
        ///The commit that the branch was read at.
        read: Revision,
    },
    ///A person accepted the branch at a commit that lacks a landing. Reads: queue. Becomes the last event of: queue.
    BranchAccepted {
        ///The commit of the landing that it lacks.
        lacked: Revision,
        ///The commit that was accepted.
        revision: Revision,
    },
    ///The branch waits on a check, since its key or the branch's own settings name a file that is not there. Reads: queue. Becomes the last event of: queue.
    KeyHeld {
        ///The check.
        check: Check,
        ///The combination that was refused, by its id, or null where none was formed.
        combination: IdOrNone,
        ///The file that is not there.
        file: Path,
        ///What lacks the file: the check's key, or the branch's own settings.
        of: HoldOf,
        ///The commit of the branch that the combination was formed on.
        revision: Revision,
        ///The submissions that wait.
        submissions: ::std::vec::Vec<Submission>,
        ///Why.
        why: Words,
    },
    ///The branch waits no more on the file that a check's key or the branch's own settings lacked. Reads: queue. Becomes the last event of: queue.
    KeyHoldEnded {
        ///The check.
        check: Check,
        ///What lacked the file: the check's key, or the branch's own settings.
        of: HoldOf,
        ///The commit of the branch at which it ended.
        revision: Revision,
    },
    ///A computer took the lead of the branch. Reads: lead, queue. Becomes the last event of: lead, queue.
    LeadTaken {
        ///The client id of the computer's copy of the store.
        client: Id,
        ///The computer that led the branch before, or null where none did.
        from: NameOrNone,
        ///The computer that took the lead.
        host: Name,
        ///How many times the lead of the branch was taken, this time counted.
        take: Count,
    },
    ///The computer that leads the branch keeps the lead. Reads: lead. Becomes the last event of: lead.
    LeadKept {
        ///The computer, by the name that its peers know it by.
        host: Name,
    },
    ///Places are to be released. Reads: none. Becomes the last event of: none.
    ReleaseDecided {
        ///The places, by their names.
        places: ::std::vec::Vec<Ref>,
    },
    ///A place was released. Reads: none. Becomes the last event of: none.
    PlaceReleased {
        ///How the release failed, or null.
        failed: WordsOrNone,
        ///What failed last, where a person had the place freed in spite of it, or null.
        forced: WordsOrNone,
        ///The folder of the working copy was already gone when its release ran.
        gone: Bool,
        ///The place that sluice made, by its name.
        place: Ref,
        ///A release command was run.
        ran: Bool,
        ///The work that the place was made for, or null.
        worktree: WorkOrNone,
    },
    ///The release of a place failed. Reads: none. Becomes the last event of: none.
    ReleaseFailed {
        ///What failed.
        failed: Words,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///The place that sluice made, by its name.
        place: Ref,
        ///It is tried no more.
        stopped: Bool,
        ///How many times it was tried.
        tries: Count,
    },
    ///A computer's copy of the branch was left behind a landing. Reads: none. Becomes the last event of: none.
    CopyBehind {
        ///The commit that the copy holds, or null.
        holds: RevisionOrNone,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///The commit of the landing that is missing.
        lacks: Revision,
        ///Why the copy could not be moved.
        why: Words,
    },
    ///A computer's copy of the branch is level again. Reads: none. Becomes the last event of: none.
    CopyLevelled {
        ///The commit that the copy holds, or null.
        holds: RevisionOrNone,
        ///The computer, by the name that its peers know it by.
        host: Name,
    },
    ///The protection of a branch refused a write. Reads: none. Becomes the last event of: none.
    WriteRefused {
        ///The command that tried it.
        command: Words,
        ///When the first one was refused.
        first_at: Time,
        ///The commit that the ref held.
        from: Revision,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///When the last one was refused.
        last_at: Time,
        ///The ref.
        #[serde(rename = "ref")]
        ref_: Ref,
        ///How many writes were refused.
        times: Count,
        ///The commit that the write would have set, or null for a deletion.
        to: RevisionOrNone,
    },
    ///The protection of a branch refuses a write no more. Reads: none. Becomes the last event of: none.
    WriteRefusalEnded {
        ///The command that tried it.
        command: Words,
        ///When the first one was refused.
        first_at: Time,
        ///The commit that the ref held.
        from: Revision,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///When the last one was refused.
        last_at: Time,
        ///The ref.
        #[serde(rename = "ref")]
        ref_: Ref,
        ///How many writes were refused.
        times: Count,
        ///The commit that the write would have set, or null for a deletion.
        to: RevisionOrNone,
    },
    ///The runs of a computer kept no proof of their passes. Reads: none. Becomes the last event of: none.
    ProofMissing {
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///How many of its runs it touched.
        runs: Count,
        ///Since when.
        since_at: Time,
        ///Why.
        why: Words,
    },
    ///The runs of a computer keep proof of their passes again. Reads: none. Becomes the last event of: none.
    ProofKept {
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///How many of its runs it touched.
        runs: Count,
        ///Since when.
        since_at: Time,
        ///Why.
        why: Words,
    },
    ///The runs of a computer could not start. Reads: none. Becomes the last event of: none.
    StartFailed {
        ///They were runs of an ask for checks.
        asked: Bool,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///How many of its runs could not start.
        runs: Count,
        ///Since when.
        since_at: Time,
        ///The step that failed.
        step: Name,
        ///The system whose runs could not start, or null where the policy names none.
        system: NameOrNone,
        ///What was said.
        words: Words,
    },
    ///The runs of a computer start again. Reads: none. Becomes the last event of: none.
    StartedAgain {
        ///They were runs of an ask for checks.
        asked: Bool,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///How many of its runs could not start.
        runs: Count,
        ///Since when.
        since_at: Time,
        ///The step that failed.
        step: Name,
        ///The system whose runs could not start, or null where the policy names none.
        system: NameOrNone,
        ///What was said.
        words: Words,
    },
    ///A remote refused a read. Reads: none. Becomes the last event of: none.
    ReadRefused {
        ///What was asked.
        asked: Words,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///What could not be read.
        of: ReadOf,
        ///The remote or the pool that was asked.
        remote: Name,
        ///How many rounds it was refused.
        rounds: Count,
        ///What the remote said.
        said: Words,
        ///Since when.
        since_at: Time,
    },
    ///A remote answers a read again. Reads: none. Becomes the last event of: none.
    ReadAgain {
        ///What was asked.
        asked: Words,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///What could not be read.
        of: ReadOf,
        ///The remote or the pool that was asked.
        remote: Name,
        ///How many rounds it was refused.
        rounds: Count,
        ///What the remote said.
        said: Words,
        ///Since when.
        since_at: Time,
    },
    ///A sign of life of a computer: what it can run, what it holds and what room it has. Its event has no branch. Reads: none. Becomes the last event of: none.
    HostAlive {
        ///The cores and the memory that sluice may use.
        allocation: Room,
        ///How many runs it may hold at once.
        bound: Count,
        ///It takes no new run.
        drained: Bool,
        ///How many runs it holds.
        held: Count,
        ///The cores and the memory that its runs hold.
        holds: Room,
        ///The computer, by the name that its peers know it by.
        host: Name,
        ///How many cores are an even share of a run.
        share: Count,
        ///The signer that its results are signed by, or null.
        signer: NameOrNone,
        ///The system that it is, or null where the policy names none.
        system: NameOrNone,
        ///The systems that it can run.
        systems: ::std::vec::Vec<Name>,
    },
    ///Checks were asked for at a commit that is on the branch. The runs of one ask hold 200 checks together at most. Reads: queue. Becomes the last event of: queue, each run.
    ChecksAsked {
        ///The ask, by its id.
        ask: Id,
        ///What was asked for.
        checks: ::std::vec::Vec<AskedCheck>,
        ///The commit that the checks are asked at.
        revision: Revision,
        ///The runs.
        runs: ::std::vec::Vec<PlannedRun>,
    },
    ///An ask for checks cannot be run. Reads: queue. Becomes the last event of: queue.
    AskFailed {
        ///The ask, by its id.
        ask: Id,
        ///Why.
        error: Words,
    },
    ///An act outside the queue is to begin. Reads: lead. Becomes the last event of: the act.
    ActStarted {
        ///The act, by its id. An act that is tried again has a new id.
        act: Id,
        ///What the act does.
        kind: ActKind,
        ///What it acts on: a ref, a pull request or a run. It is whole, since the lead looks at it before it repeats an act that has no recorded end.
        target: Target,
    },
    ///An act outside the queue ended. Reads: the act. Becomes the last event of: the act.
    ActEnded {
        ///The act, by its id. An act that is tried again has a new id.
        act: Id,
        ///The id that the forge gave it, or null.
        forge_id: IdOrNone,
        ///How it ended. An act whose end is unknown may have happened, and nothing could tell. It is not begun again.
        outcome: ActResult,
        ///Why, where it was not done, or null.
        why: WordsOrNone,
    },
    ///An outcome of a submission could not be delivered. Reads: none. Becomes the last event of: none.
    OutcomeNotDelivered {
        ///The notification of the outcome, as <n>:<outcome>.
        key: Id,
        ///The submission, by its number.
        submission: Submission,
        ///Why.
        why: Words,
    },
}
///A check or a task, by the name that the branch's gate gives it.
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
///One check's outcome at a run's end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct CheckEnd {
    ///The check.
    pub check: Check,
    ///The first task that it depends on and that failed, or null.
    pub failed_by: CheckOrNone,
    ///How many more of the tasks that it depends on failed.
    pub failed_by_left_out: Count,
    ///The outcome.
    pub outcome: EndOutcome,
    ///Why, where the check has no result, or null.
    pub why: ShortWordsOrNone,
}
///A check or a task, by the name that the branch's gate gives it. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct CheckOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for CheckOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<CheckOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: CheckOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for CheckOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///A requested check can't be run for now. Sluice tries again.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.CheckRequestDelayed")]
pub struct CheckRequestDelayed {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub check_request_id: ::std::string::String,
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
}
///Someone asked for checks of a commit.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.CheckRequested")]
pub struct CheckRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///The name that was asked for, or null for every required check that the commit can change.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub check: ::std::option::Option<::std::string::String>,
    ///One for each commit of a branch, so a later request for that commit adds its checks.
    pub check_request_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The launch that the work belongs to, or null for work with no launch.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub launch_id: ::std::option::Option<::std::string::String>,
    ///What the name stands for at that commit; empty where no name was asked for.
    pub matching_checks: ::std::vec::Vec<::std::string::String>,
    pub repository: ::std::string::String,
    ///The program or person that asked.
    pub requested_by: ::std::string::String,
    pub revision: ::std::string::String,
    ///The branch that the commit is on; a newer request from it takes the place of one that still waits.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub source_branch: ::std::option::Option<::std::string::String>,
}
///A part of a run's results, written before the run's end where they are more than one event takes: 200 checks or 400,000 bytes.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.CheckResultsRecorded")]
pub struct CheckResultsRecorded {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///One plain record per check, 200 at most.
    pub check_results: ::std::vec::Vec<CheckResultsRecordedCheckResultsItem>,
    ///Null for an agent's own run.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub claim_event_id: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
}
///`CheckResultsRecordedCheckResultsItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct CheckResultsRecordedCheckResultsItem {
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub attempt_count: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cache_key: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cpu_ms: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub duration_ms: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    ///The first 50 tasks it needed that failed.
    pub failed_dependencies: ::std::vec::Vec<::std::string::String>,
    ///All failed tests, also those past the first 50; null when the report could not be read.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub failed_test_count: ::std::option::Option<i64>,
    ///The first 50.
    pub failed_tests: ::std::vec::Vec<::std::string::String>,
    pub from_cache: bool,
    ///A file the check reads that is not on the branch.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub missing_input_file: ::std::option::Option<::std::string::String>,
    pub never_cached: bool,
    ///Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub not_counted_reason: ::std::option::Option<::std::string::String>,
    ///What happened.
    pub outcome: CheckResultsRecordedCheckResultsItemOutcome,
    ///Differs from outcome when only quarantined tests failed.
    pub outcome_for_gate: CheckResultsRecordedCheckResultsItemOutcomeForGate,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub peak_memory_bytes: ::std::option::Option<i64>,
    ///The first 50; these do not fail the check.
    pub quarantined_tests_failed: ::std::vec::Vec<::std::string::String>,
    ///The first 50.
    pub quarantined_tests_passed: ::std::vec::Vec<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub test_report_sha256: ::std::option::Option<::std::string::String>,
}
///What happened.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CheckResultsRecordedCheckResultsItemOutcome {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "no_result")]
    NoResult,
}
///Differs from outcome when only quarantined tests failed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CheckResultsRecordedCheckResultsItemOutcomeForGate {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "no_result")]
    NoResult,
}
///Checks of a run count as passed, because nothing they read has changed. A run with every check skipped is finished.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.ChecksSkipped")]
pub struct ChecksSkipped {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
    pub skipped_checks: ::std::vec::Vec<::std::string::String>,
}
///A combination is given up, and nobody is blamed.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.CombinationDiscarded")]
pub struct CombinationDiscarded {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub combination_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///checks_changed: a landing asks for other checks while its runs were being planned; no_longer_merges: it does not merge with work that landed beside it; branch_moved: the branch moved, and Sluice did not move it.
    pub reason: CombinationDiscardedReason,
    pub repository: ::std::string::String,
}
///checks_changed: a landing asks for other checks while its runs were being planned; no_longer_merges: it does not merge with work that landed beside it; branch_moved: the branch moved, and Sluice did not move it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CombinationDiscardedReason {
    #[serde(rename = "submission_left")]
    SubmissionLeft,
    #[serde(rename = "approval_missing")]
    ApprovalMissing,
    #[serde(rename = "order_changed")]
    OrderChanged,
    #[serde(rename = "no_longer_merges")]
    NoLongerMerges,
    #[serde(rename = "branch_moved")]
    BranchMoved,
    #[serde(rename = "checks_changed")]
    ChecksChanged,
}
///A combination can't land as it is.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.CombinationFailed")]
pub struct CombinationFailed {
    pub at: ::std::string::String,
    ///False where nothing says that the work is at fault, as when no host could take its run.
    pub blames_submission: bool,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub combination_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The first 50; the runs hold them all.
    pub failed_checks: ::std::vec::Vec<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///How many may be tested at once from now on.
    pub max_parallel_combinations: i64,
    ///With no_host, no host could take its run; with branch_problem, a problem of the branch holds it; neither blames a submission.
    pub reason: CombinationFailedReason,
    pub repository: ::std::string::String,
    ///Passed, but without a valid signature; the first 50.
    pub unsigned_checks: ::std::vec::Vec<::std::string::String>,
}
///With no_host, no host could take its run; with branch_problem, a problem of the branch holds it; neither blames a submission.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CombinationFailedReason {
    #[serde(rename = "checks_failed")]
    ChecksFailed,
    #[serde(rename = "timed_out")]
    TimedOut,
    #[serde(rename = "no_result")]
    NoResult,
    #[serde(rename = "settings_invalid")]
    SettingsInvalid,
    #[serde(rename = "no_host")]
    NoHost,
    #[serde(rename = "branch_problem")]
    BranchProblem,
}
///Submissions were merged onto the branch, in order, as one commit to test.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.CombinationFormed")]
pub struct CombinationFormed {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The branch's commit it was merged onto.
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub combination_id: ::std::string::String,
    ///The commit to test.
    pub combined_revision: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    ///In order.
    pub submission_ids: ::std::vec::Vec<::std::string::String>,
}
///A combination's result.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum CombinationResult {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "timed out")]
    TimedOut,
    #[serde(rename = "not passed")]
    NotPassed,
}
///One landing commit.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Commit {
    ///The landing commit.
    pub commit: Revision,
    ///The submission that it lands.
    pub submission: Submission,
    ///The combination whose verdict it landed on, or null.
    pub tested: IdOrNone,
}
///A whole number from 0.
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
///A whole number from 0. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct CountOrNone(pub ::std::option::Option<i64>);
impl ::std::ops::Deref for CountOrNone {
    type Target = ::std::option::Option<i64>;
    fn deref(&self) -> &::std::option::Option<i64> {
        &self.0
    }
}
impl ::std::convert::From<CountOrNone> for ::std::option::Option<i64> {
    fn from(value: CountOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<i64>> for CountOrNone {
    fn from(value: ::std::option::Option<i64>) -> Self {
        Self(value)
    }
}
///The verdict that covers the revision that work lands on beside the queue.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Covering {
    ///How many checks ran.
    pub ran: Count,
    ///How many checks were replayed.
    pub replayed: Count,
    ///The result.
    pub result: CombinationResult,
    ///The commit of the branch whose landing named it.
    pub revision: Revision,
}
///The verdict that covers the revision that work lands on beside the queue. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct CoveringOrNone(pub ::std::option::Option<CoveringOrNoneInner>);
impl ::std::ops::Deref for CoveringOrNone {
    type Target = ::std::option::Option<CoveringOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<CoveringOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<CoveringOrNone>
for ::std::option::Option<CoveringOrNoneInner> {
    fn from(value: CoveringOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<CoveringOrNoneInner>>
for CoveringOrNone {
    fn from(value: ::std::option::Option<CoveringOrNoneInner>) -> Self {
        Self(value)
    }
}
///The verdict that covers the revision that work lands on beside the queue. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct CoveringOrNoneInner {
    ///How many checks ran.
    pub ran: Count,
    ///How many checks were replayed.
    pub replayed: Count,
    ///The result.
    pub result: CombinationResult,
    ///The commit of the branch whose landing named it.
    pub revision: Revision,
}
///One decision of sluice, whole: the branch, what the decision read, and what it changes. It stands only where the last event of each thing that it read is still the one that it names, or where the thing still has none, by the events of this version that stood before it. It then becomes the last event of each thing that the descriptions of its changes name. The runs, the submissions and the work that a change does not name are those that the event read. A decision that does not stand changes nothing, and each copy keeps it with why. The things of a branch with no remote are those of its owner alone. The cloud takes no event above 900,000 bytes, so a decision that would be larger is made smaller or refused before its commit.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.Decided")]
pub struct Decided {
    ///When it was decided.
    pub at: Time,
    ///The branch, or null where each change is a fact of a computer and not of a branch.
    pub branch: BranchOrNone,
    ///What the decision changes, in order.
    pub changes: ::std::vec::Vec<Change>,
    ///The computer that decided.
    pub computer: Name,
    ///The decision's own id. The store numbers its events again when it orders them, so a number cannot name one.
    pub id: EventId,
    ///The client id of the store that alone keeps the branch, for a branch with no remote, or null for every other branch.
    pub owner: IdOrNone,
    ///Each thing that the decision read. Empty for a fact, which rests on nothing.
    pub read: ::std::vec::Vec<Read>,
    ///The repository.
    pub repository: Repository,
}
///What the runner said of the whole run.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Detail {
    ///The first files that the runner took as changed.
    pub changed: ::std::vec::Vec<Path>,
    ///How many more files the runner took as changed.
    pub changed_left_out: Count,
    ///How long the runner estimates for the run with nothing replayed, in milliseconds, or null.
    pub estimate_ms: CountOrNone,
    ///How long it took, in milliseconds, or null.
    pub took_ms: CountOrNone,
}
///What the runner said of the whole run. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct DetailOrNone(pub ::std::option::Option<DetailOrNoneInner>);
impl ::std::ops::Deref for DetailOrNone {
    type Target = ::std::option::Option<DetailOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<DetailOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<DetailOrNone> for ::std::option::Option<DetailOrNoneInner> {
    fn from(value: DetailOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<DetailOrNoneInner>> for DetailOrNone {
    fn from(value: ::std::option::Option<DetailOrNoneInner>) -> Self {
        Self(value)
    }
}
///What the runner said of the whole run. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct DetailOrNoneInner {
    ///The first files that the runner took as changed.
    pub changed: ::std::vec::Vec<Path>,
    ///How many more files the runner took as changed.
    pub changed_left_out: Count,
    ///How long the runner estimates for the run with nothing replayed, in milliseconds, or null.
    pub estimate_ms: CountOrNone,
    ///How long it took, in milliseconds, or null.
    pub took_ms: CountOrNone,
}
///The SHA-256 of a file, as 64 hexadecimal digits.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Digest(pub ::std::string::String);
impl ::std::ops::Deref for Digest {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Digest> for ::std::string::String {
    fn from(value: Digest) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Digest {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A check's outcome at a run's end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum EndOutcome {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "unproven")]
    Unproven,
    #[serde(rename = "none")]
    None,
}
///An event's own id, a UUID in lower case that its writer makes.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct EventId(pub ::std::string::String);
impl ::std::ops::Deref for EventId {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<EventId> for ::std::string::String {
    fn from(value: EventId) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for EventId {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///An event's own id, a UUID in lower case that its writer makes. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct EventIdOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for EventIdOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<EventIdOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: EventIdOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for EventIdOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///What the executor held the run to.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Executor {
    ///No session could reach the run's place or what it wrote.
    pub confined: Bool,
    ///The run could reach the computer's container engine.
    pub docker: Bool,
    ///What the run could reach, as one word that results are weighed under, or null.
    pub grant: NameOrNone,
    ///The executor's profile.
    pub kind: ExecutorKind,
    ///The memory that it could use, in bytes, or null for no limit.
    pub memory_bytes: CountOrNone,
    ///The network that it could reach, or null where nothing held it.
    pub network: NetworkOrNone,
    ///The processors that it could use, or null for no limit.
    pub processors: CountOrNone,
}
///The executor's profile.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ExecutorKind {
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "sandbox")]
    Sandbox,
    #[serde(rename = "container")]
    Container,
}
///What the executor held the run to. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ExecutorOrNone(pub ::std::option::Option<ExecutorOrNoneInner>);
impl ::std::ops::Deref for ExecutorOrNone {
    type Target = ::std::option::Option<ExecutorOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<ExecutorOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<ExecutorOrNone>
for ::std::option::Option<ExecutorOrNoneInner> {
    fn from(value: ExecutorOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<ExecutorOrNoneInner>>
for ExecutorOrNone {
    fn from(value: ::std::option::Option<ExecutorOrNoneInner>) -> Self {
        Self(value)
    }
}
///What the executor held the run to. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct ExecutorOrNoneInner {
    ///No session could reach the run's place or what it wrote.
    pub confined: Bool,
    ///The run could reach the computer's container engine.
    pub docker: Bool,
    ///What the run could reach, as one word that results are weighed under, or null.
    pub grant: NameOrNone,
    ///The executor's profile.
    pub kind: ExecutorKind,
    ///The memory that it could use, in bytes, or null for no limit.
    pub memory_bytes: CountOrNone,
    ///The network that it could reach, or null where nothing held it.
    pub network: NetworkOrNone,
    ///The processors that it could use, or null for no limit.
    pub processors: CountOrNone,
}
///That call ended.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.ExternalCallFinished")]
pub struct ExternalCallFinished {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    pub call_id: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///What the forge calls the thing it made.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub created_id: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///Unknown may have happened, so it's never repeated.
    pub outcome: ExternalCallFinishedOutcome,
    pub repository: ::std::string::String,
}
///Unknown may have happened, so it's never repeated.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ExternalCallFinishedOutcome {
    #[serde(rename = "done")]
    Done,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "timed_out")]
    TimedOut,
    #[serde(rename = "unknown")]
    Unknown,
}
///Sluice is about to change something outside itself, other than the push of a landing.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.ExternalCallStarted")]
pub struct ExternalCallStarted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    pub call_id: ::std::string::String,
    pub call_type: ExternalCallStartedCallType,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///For push_ref, where the ref was; null where it was not there.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub from_revision: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///For push_ref, the ref that an old branch is moved aside to.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub moved_to_ref: ::std::option::Option<::std::string::String>,
    pub repository: ::std::string::String,
    ///The run that the workflow does; null for any other call.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub run_id: ::std::option::Option<::std::string::String>,
    ///What the call acts on: the full name of a ref, a pull request, a commit, or the pool that runs a workflow.
    pub target: ::std::string::String,
    ///For push_ref, where the ref goes; null for any other call.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub to_revision: ::std::option::Option<::std::string::String>,
}
///`ExternalCallStartedCallType`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ExternalCallStartedCallType {
    #[serde(rename = "push_ref")]
    PushRef,
    #[serde(rename = "start_workflow")]
    StartWorkflow,
    #[serde(rename = "report_check")]
    ReportCheck,
    #[serde(rename = "comment")]
    Comment,
    #[serde(rename = "send_report")]
    SendReport,
}
///A required check that failed, or that has no result.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct FailedCheck {
    ///The first tasks that it depends on and that failed. Each is in the list of failed checks too.
    pub failed_by: ::std::vec::Vec<Check>,
    ///How many more of the tasks that it depends on failed.
    pub failed_by_left_out: Count,
    ///What its key holds, where that is a pass and a fail, or null.
    pub flaky: FlakyOrNone,
    ///The check's key, or null where no run gave it one.
    pub hash: KeyOrNone,
    ///Why it could not run, or null.
    pub not_run: ShortWordsOrNone,
    ///The system that it failed on, or null.
    pub system: NameOrNone,
    ///The check.
    pub task: Check,
    ///Why the combination does not bear its key out, or null.
    pub unsigned: ShortWordsOrNone,
    ///Why no signed result bears out its pass, or null.
    pub unsigned_pass: ShortWordsOrNone,
}
///What the check's processes measured.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Figures {
    ///The CPU time of its processes, in milliseconds, or null.
    pub cpu_ms: CountOrNone,
    ///The most memory that its processes held at once, in bytes, or null.
    pub peak_memory_bytes: CountOrNone,
    ///The CPU time of the whole run, in milliseconds, where the check has none of its own, or null.
    pub run_cpu_ms: CountOrNone,
    ///The most memory of the whole run, in bytes, where the check has none of its own, or null.
    pub run_peak_memory_bytes: CountOrNone,
    ///Why nothing was measured, or null.
    pub unmeasured: ShortWordsOrNone,
}
///What the check's processes measured. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct FiguresOrNone(pub ::std::option::Option<FiguresOrNoneInner>);
impl ::std::ops::Deref for FiguresOrNone {
    type Target = ::std::option::Option<FiguresOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<FiguresOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<FiguresOrNone> for ::std::option::Option<FiguresOrNoneInner> {
    fn from(value: FiguresOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<FiguresOrNoneInner>> for FiguresOrNone {
    fn from(value: ::std::option::Option<FiguresOrNoneInner>) -> Self {
        Self(value)
    }
}
///What the check's processes measured. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct FiguresOrNoneInner {
    ///The CPU time of its processes, in milliseconds, or null.
    pub cpu_ms: CountOrNone,
    ///The most memory that its processes held at once, in bytes, or null.
    pub peak_memory_bytes: CountOrNone,
    ///The CPU time of the whole run, in milliseconds, where the check has none of its own, or null.
    pub run_cpu_ms: CountOrNone,
    ///The most memory of the whole run, in bytes, where the check has none of its own, or null.
    pub run_peak_memory_bytes: CountOrNone,
    ///Why nothing was measured, or null.
    pub unmeasured: ShortWordsOrNone,
}
///A file by its digest. It is in the drive's registry where host is null, else on that host's disk.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct File {
    ///The file's digest.
    pub digest: Digest,
    ///The computer whose disk holds it, or null where the drive's registry holds it.
    pub host: NameOrNone,
}
///A file by its digest. It is in the drive's registry where host is null, else on that host's disk. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct FileOrNone(pub ::std::option::Option<FileOrNoneInner>);
impl ::std::ops::Deref for FileOrNone {
    type Target = ::std::option::Option<FileOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<FileOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<FileOrNone> for ::std::option::Option<FileOrNoneInner> {
    fn from(value: FileOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<FileOrNoneInner>> for FileOrNone {
    fn from(value: ::std::option::Option<FileOrNoneInner>) -> Self {
        Self(value)
    }
}
///A file by its digest. It is in the drive's registry where host is null, else on that host's disk. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct FileOrNoneInner {
    ///The file's digest.
    pub digest: Digest,
    ///The computer whose disk holds it, or null where the drive's registry holds it.
    pub host: NameOrNone,
}
///A key that holds a pass and a fail.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Flaky {
    ///When this run's result was recorded, or null.
    pub at: TimeOrNone,
    ///What this run observed.
    pub here: Outcome,
    ///The computer that ran it, or null for a replay.
    pub host: NameOrNone,
    ///The newest result at the key that says otherwise.
    pub other: OtherResult,
}
///A key that holds a pass and a fail. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct FlakyOrNone(pub ::std::option::Option<FlakyOrNoneInner>);
impl ::std::ops::Deref for FlakyOrNone {
    type Target = ::std::option::Option<FlakyOrNoneInner>;
    fn deref(&self) -> &::std::option::Option<FlakyOrNoneInner> {
        &self.0
    }
}
impl ::std::convert::From<FlakyOrNone> for ::std::option::Option<FlakyOrNoneInner> {
    fn from(value: FlakyOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<FlakyOrNoneInner>> for FlakyOrNone {
    fn from(value: ::std::option::Option<FlakyOrNoneInner>) -> Self {
        Self(value)
    }
}
///A key that holds a pass and a fail. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct FlakyOrNoneInner {
    ///When this run's result was recorded, or null.
    pub at: TimeOrNone,
    ///What this run observed.
    pub here: Outcome,
    ///The computer that ran it, or null for a replay.
    pub host: NameOrNone,
    ///The newest result at the key that says otherwise.
    pub other: OtherResult,
}
///A test failed and then passed on a retry.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.FlakyTestFound")]
pub struct FlakyTestFound {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    pub combination_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub test: ::std::string::String,
}
///What lacks a file that a branch waits on: a check's key, or the branch's own settings.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum HoldOf {
    #[serde(rename = "key")]
    Key,
    #[serde(rename = "settings")]
    Settings,
}
///A path on this computer, absolute, of 1 to 4096 characters.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct HostPath(pub ::std::string::String);
impl ::std::ops::Deref for HostPath {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<HostPath> for ::std::string::String {
    fn from(value: HostPath) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for HostPath {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A path on this computer, absolute, of 1 to 4096 characters. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct HostPathOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for HostPathOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<HostPathOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: HostPathOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for HostPathOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///An id that sluice makes: of a combination, a run, an act, an ask or a store's client.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Id(pub ::std::string::String);
impl ::std::ops::Deref for Id {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Id> for ::std::string::String {
    fn from(value: Id) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Id {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///An id that sluice makes: of a combination, a run, an act, an ask or a store's client. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct IdOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for IdOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<IdOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: IdOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for IdOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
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
///A check's key: the task runner's hash of its inputs. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct KeyOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for KeyOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<KeyOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: KeyOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for KeyOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///How work landed: tested, beside the queue, or by a landing that this queue did not make.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum LandedHow {
    #[serde(rename = "tested")]
    Tested,
    #[serde(rename = "beside")]
    Beside,
    #[serde(rename = "elsewhere")]
    Elsewhere,
}
///A landing won't be made, and its submissions wait again.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.LandingCancelled")]
pub struct LandingCancelled {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///Where the branch was found, or the commit that the landing started from where it was not read.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub branch_revision: ::std::option::Option<::std::string::String>,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub landing_id: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub reason: LandingCancelledReason,
    pub repository: ::std::string::String,
}
///`LandingCancelledReason`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum LandingCancelledReason {
    #[serde(rename = "branch_moved")]
    BranchMoved,
    #[serde(rename = "commit_unavailable")]
    CommitUnavailable,
    #[serde(rename = "submission_left")]
    SubmissionLeft,
}
///The branch now has the landing, so every submission in it has landed.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.LandingCompleted")]
pub struct LandingCompleted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub landing_id: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
}
///The branch no longer has Sluice's last landing, so nothing lands.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.LandingMissing")]
pub struct LandingMissing {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///The landing it lost.
    pub missing_revision: ::std::string::String,
    pub repository: ::std::string::String,
}
///The remote refused the push. The landing is held, nobody is blamed, and Sluice tries it again.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.LandingPushRejected")]
pub struct LandingPushRejected {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub landing_id: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
}
///Sluice is about to push a landing.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.LandingStarted")]
pub struct LandingStarted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///One per submission, in order.
    pub commits: ::std::vec::Vec<LandingStartedCommitsItem>,
    pub event_id: ::std::string::String,
    ///The branch before.
    pub from_revision: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub landing_id: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    ///The branch after.
    pub to_revision: ::std::string::String,
}
///`LandingStartedCommitsItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct LandingStartedCommitsItem {
    ///The combination that tested it; null where no required check reads the work.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub combination_id: ::std::option::Option<::std::string::String>,
    ///Its commit on the branch.
    pub landed_revision: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///A host became the one that decides for the branch.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.LeadAcquired")]
pub struct LeadAcquired {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///One higher than any before; if another host took the same number first, this event is ignored.
    pub lead_term: i64,
    pub repository: ::std::string::String,
}
///A submission doesn't merge onto the branch, and went back to its submitter.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.MergeConflictFound")]
pub struct MergeConflictFound {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The branch's commit at the merge.
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///All of them.
    pub conflicting_path_count: i64,
    ///The first 50.
    pub conflicting_paths: ::std::vec::Vec<::std::string::String>,
    pub conflicting_submission_ids: ::std::vec::Vec<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///A person asked to go on without the landing that the branch lost.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.MissingLandingAcceptRequested")]
pub struct MissingLandingAcceptRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub missing_revision: ::std::string::String,
    pub repository: ::std::string::String,
    ///The person who asked.
    pub requested_by: ::std::string::String,
}
///A person accepted the branch without the landing it lost.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.MissingLandingAccepted")]
pub struct MissingLandingAccepted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub missing_revision: ::std::string::String,
    pub repository: ::std::string::String,
}
///The branch has the lost landing again.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.MissingLandingRestored")]
pub struct MissingLandingRestored {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The branch's last commit that Sluice knows, which holds the lost landing again.
    pub branch_revision: ::std::string::String,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
}
///A name on one line that does not begin with /, so no absolute path is one.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Name(pub ::std::string::String);
impl ::std::ops::Deref for Name {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Name> for ::std::string::String {
    fn from(value: Name) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Name {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A name on one line that does not begin with /, so no absolute path is one. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct NameOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for NameOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<NameOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: NameOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for NameOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///The network that the executor held the run to.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum Network {
    #[serde(rename = "denied")]
    Denied,
    #[serde(rename = "localhost")]
    Localhost,
    #[serde(rename = "allowed")]
    Allowed,
}
///The network that the executor held the run to. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct NetworkOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for NetworkOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<NetworkOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: NetworkOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for NetworkOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///A check that a run left with no result.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct NotRun {
    ///The key of the record that is missing, or null.
    pub key: KeyOrNone,
    ///Why.
    pub reason: ShortWords,
    ///The check.
    pub task: Check,
}
///The result at the key that says otherwise.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct OtherResult {
    ///When it was recorded.
    pub at: Time,
    ///The branch.
    pub branch: Branch,
    ///The computer that ran it, or null.
    pub host: NameOrNone,
    ///The outcome.
    pub outcome: Outcome,
    ///The commit that it was recorded for.
    pub revision: Revision,
}
///A check's result.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum Outcome {
    #[serde(rename = "pass")]
    Pass,
    #[serde(rename = "fail")]
    Fail,
}
///A path in the repository, relative to its top.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Path(pub ::std::string::String);
impl ::std::ops::Deref for Path {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Path> for ::std::string::String {
    fn from(value: Path) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Path {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A run that is to be done.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct PlannedRun {
    ///The checks.
    pub checks: ::std::vec::Vec<Check>,
    ///The run that this one follows, or null.
    pub follows: IdOrNone,
    ///The checks run again, and no result is replayed.
    pub no_replay: Bool,
    ///The run, by its id.
    pub run: Id,
    ///The system that its checks must pass on, or null for any system.
    pub system: NameOrNone,
}
///The host can't make the preview.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.PreviewDeclined")]
pub struct PreviewDeclined {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///The host's own words.
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub preview_id: ::std::string::String,
    pub repository: ::std::string::String,
}
///The preview is gone, and its ports are free.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.PreviewEnded")]
pub struct PreviewEnded {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///What the command said last, cleaned and cut; null where it did not fail.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub preview_id: ::std::string::String,
    ///command_failed: the command ended, was lost or did not answer in time; checkout_missing: its folder was gone; cleanup_waived: a person accepted that its cleanup failed.
    pub reason: PreviewEndedReason,
    pub repository: ::std::string::String,
}
///command_failed: the command ended, was lost or did not answer in time; checkout_missing: its folder was gone; cleanup_waived: a person accepted that its cleanup failed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum PreviewEndedReason {
    #[serde(rename = "stopped")]
    Stopped,
    #[serde(rename = "expired")]
    Expired,
    #[serde(rename = "host_restarted")]
    HostRestarted,
    #[serde(rename = "command_failed")]
    CommandFailed,
    #[serde(rename = "checkout_missing")]
    CheckoutMissing,
    #[serde(rename = "cleanup_waived")]
    CleanupWaived,
}
///The preview can be opened.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.PreviewReady")]
pub struct PreviewReady {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub preview_id: ::std::string::String,
    pub repository: ::std::string::String,
}
///A member asked a host for a preview.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.PreviewRequested")]
pub struct PreviewRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The host ends the preview then, if nothing ended it before.
    pub expires_at: ::std::string::String,
    ///The computer that wrote the event, or null where the cloud wrote it for a member.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub host: ::std::option::Option<::std::string::String>,
    pub preview_id: ::std::string::String,
    pub repository: ::std::string::String,
    pub requested_by_member_id: ::std::string::String,
    ///The host that is to make it, by the cloud's id of it.
    pub requested_host_id: ::std::string::String,
    pub revision: ::std::string::String,
}
///The preview's command started.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.PreviewStarted")]
pub struct PreviewStarted {
    ///One plain record for each address that a person opens.
    pub addresses: ::std::vec::Vec<PreviewStartedAddressesItem>,
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub preview_id: ::std::string::String,
    pub repository: ::std::string::String,
    pub revision: ::std::string::String,
}
///`PreviewStartedAddressesItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct PreviewStartedAddressesItem {
    ///The name that the branch's settings give it.
    pub label: ::std::string::String,
    pub url: ::std::string::String,
}
///A member asked for the preview to end.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.PreviewStopRequested")]
pub struct PreviewStopRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event, or null where the cloud wrote it for a member.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub host: ::std::option::Option<::std::string::String>,
    pub preview_id: ::std::string::String,
    pub repository: ::std::string::String,
    pub requested_by_member_id: ::std::string::String,
}
///A priority: a higher number lands sooner.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Priority(pub i64);
impl ::std::ops::Deref for Priority {
    type Target = i64;
    fn deref(&self) -> &i64 {
        &self.0
    }
}
impl ::std::convert::From<Priority> for i64 {
    fn from(value: Priority) -> Self {
        value.0
    }
}
impl ::std::convert::From<i64> for Priority {
    fn from(value: i64) -> Self {
        Self(value)
    }
}
///Whether work lands once its required checks pass, or also waits for an approval.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum PromotionPolicy {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "manual")]
    Manual,
}
///A check whose failed tests are all in quarantine.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Quarantined {
    ///The check.
    pub check: Check,
    ///The report of its tests: those that failed and those that are flaky.
    pub tests: File,
}
///One thing that the decision read, with the last event of it that the decision saw, or null where it saw none.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(tag = "entity")]
pub enum Read {
    ///The queue of the branch.
    #[serde(rename = "queue")]
    Queue {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
    },
    ///The lead of the branch.
    #[serde(rename = "lead")]
    Lead {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
    },
    ///The count of submission numbers of the repository, or of one computer where the event has an owner.
    #[serde(rename = "numbers")]
    Numbers {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
    },
    ///A piece of work on the branch.
    #[serde(rename = "work")]
    Work {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
        ///The work, as its driver names it.
        work: Work,
    },
    ///A submission.
    #[serde(rename = "sub")]
    Sub {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
        ///The submission, by its number.
        submission: Submission,
    },
    ///A combination.
    #[serde(rename = "comb")]
    Comb {
        ///The combination, by its id.
        combination: Id,
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
    },
    ///A run.
    #[serde(rename = "run")]
    Run {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
        ///The run, by its id.
        run: Id,
    },
    ///The claim of a run.
    #[serde(rename = "claim")]
    Claim {
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
        ///The run, by its id.
        run: Id,
    },
    ///An act outside the queue.
    #[serde(rename = "act")]
    Act {
        ///The act, by its id. An act that is tried again has a new id.
        act: Id,
        ///The id of the last event of it that the decision saw, or null where it saw none.
        event: EventIdOrNone,
    },
}
///What could not be read: the branch at its remote, its intake, or a pool.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ReadOf {
    #[serde(rename = "remote")]
    Remote,
    #[serde(rename = "intake")]
    Intake,
    #[serde(rename = "pool")]
    Pool,
}
///A ref, by its full name in git.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Ref(pub ::std::string::String);
impl ::std::ops::Deref for Ref {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Ref> for ::std::string::String {
    fn from(value: Ref) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Ref {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A ref, by its full name in git. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct RefOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for RefOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<RefOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: RefOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for RefOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///The new order isn't possible.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.ReorderRefused")]
pub struct ReorderRefused {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///Someone asked to change a submission's priority or order.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.ReorderRequested")]
pub struct ReorderRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///Null leaves the order as it is.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub land_after_submission_ids: ::std::option::Option<
        ::std::vec::Vec<::std::string::String>,
    >,
    ///Null leaves the priority as it is.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub priority: ::std::option::Option<i64>,
    pub repository: ::std::string::String,
    ///The program or person that asked.
    pub requested_by: ::std::string::String,
    pub submission_id: ::std::string::String,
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
///A combination's own changes delete required checks, so those need no result.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RequiredChecksRemoved")]
pub struct RequiredChecksRemoved {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub combination_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub removed_checks: ::std::vec::Vec<::std::string::String>,
    pub repository: ::std::string::String,
}
///Whether the check ran, or its result was replayed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ResultKind {
    #[serde(rename = "ran")]
    Ran,
    #[serde(rename = "replayed")]
    Replayed,
}
///A commit, by its full id.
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
///A commit, by its full id. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct RevisionOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for RevisionOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<RevisionOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: RevisionOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for RevisionOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///Cores and memory.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Room {
    ///How many cores.
    pub cores: Count,
    ///How much memory, in bytes.
    pub memory_bytes: Count,
}
///A host took a run, for itself or for a pool job.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunClaimed")]
pub struct RunClaimed {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub pool: ::std::option::Option<::std::string::String>,
    ///Sluice's own number of the job, counted within this branch and given before the pool starts it.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub pool_job_number: ::std::option::Option<i64>,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
    ///True where Sluice could not read what the work changes, so that every check of the run runs, also where that was found out after the run was planned.
    pub runs_every_check: bool,
}
///A host can't do a run.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunDeclined")]
pub struct RunDeclined {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
}
///A run ended and reported.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunFinished")]
pub struct RunFinished {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///All of them, so a missing part is seen.
    pub check_result_count: i64,
    ///One plain record per check, 200 at most; more go into CheckResultsRecorded first.
    pub check_results: ::std::vec::Vec<RunFinishedCheckResultsItem>,
    ///The run's first claim; an end of any other claim is ignored.
    pub claim_event_id: ::std::string::String,
    ///What confined it. One of: none, sandbox, container, virtual_machine; or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub confinement: ::std::option::Option<::std::string::String>,
    ///Some checks got no result; three such runs in a row end the retries.
    pub counts_toward_retry_limit: bool,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cpu_limit: ::std::option::Option<i64>,
    ///Null where no executor is known.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub docker_access: ::std::option::Option<bool>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub duration_ms: ::std::option::Option<i64>,
    ///With nothing cached.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub estimated_duration_ms: ::std::option::Option<i64>,
    pub event_id: ::std::string::String,
    ///What the executor let the run reach, in one short text: a digest of the sandbox's settings, or the version of the open executor. A saved pass counts only for a run with the same.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub executor_grant: ::std::option::Option<::std::string::String>,
    ///What the executor says that it refused the run, such as a name on the network or a folder; it is read after a check did not pass, and a failed check stays failed.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub executor_refusal: ::std::option::Option<::std::string::String>,
    ///Why the executor's own report of that could not be read.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub executor_report_error_message: ::std::option::Option<::std::string::String>,
    ///The host that has the files, or null when the registry does.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub file_host: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///No agent session could reach it; null where no executor is known.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub isolated_from_agents: ::std::option::Option<bool>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub memory_limit_bytes: ::std::option::Option<i64>,
    ///One of: denied, localhost, allowed; or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub network_access: ::std::option::Option<::std::string::String>,
    ///The file with what it printed.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub output_sha256: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub platform: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub pool_job_url: ::std::option::Option<::std::string::String>,
    ///Why the list of quarantined tests could not be read, so that each failed test counts.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub quarantine_list_error_message: ::std::option::Option<::std::string::String>,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
    ///The host or the pool's job that had the run refused the settings of the commit, so they are read again.
    pub settings_refused: bool,
    ///The RunResultSigned events that belong to it.
    pub signature_event_ids: ::std::vec::Vec<::std::string::String>,
    pub timed_out: bool,
}
///`RunFinishedCheckResultsItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct RunFinishedCheckResultsItem {
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub attempt_count: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cache_key: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cpu_ms: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub duration_ms: ::std::option::Option<i64>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    ///The first 50 tasks it needed that failed.
    pub failed_dependencies: ::std::vec::Vec<::std::string::String>,
    ///All failed tests, also those past the first 50; null when the report could not be read.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub failed_test_count: ::std::option::Option<i64>,
    ///The first 50.
    pub failed_tests: ::std::vec::Vec<::std::string::String>,
    pub from_cache: bool,
    ///A file the check reads that is not on the branch.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub missing_input_file: ::std::option::Option<::std::string::String>,
    pub never_cached: bool,
    ///Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub not_counted_reason: ::std::option::Option<::std::string::String>,
    ///What happened.
    pub outcome: RunFinishedCheckResultsItemOutcome,
    ///Differs from outcome when only quarantined tests failed.
    pub outcome_for_gate: RunFinishedCheckResultsItemOutcomeForGate,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub peak_memory_bytes: ::std::option::Option<i64>,
    ///The first 50; these do not fail the check.
    pub quarantined_tests_failed: ::std::vec::Vec<::std::string::String>,
    ///The first 50.
    pub quarantined_tests_passed: ::std::vec::Vec<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub test_report_sha256: ::std::option::Option<::std::string::String>,
}
///What happened.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum RunFinishedCheckResultsItemOutcome {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "no_result")]
    NoResult,
}
///Differs from outcome when only quarantined tests failed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum RunFinishedCheckResultsItemOutcomeForGate {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "no_result")]
    NoResult,
}
///A run ended without a report. One that never started does not count toward the retry limit.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunLost")]
pub struct RunLost {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///The run's first claim. An event of any other claim is ignored.
    pub claim_event_id: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The step of the start that failed, such as equip, checkout, room or dispatch; null where the run started or no step is known.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub failed_step: ::std::option::Option<::std::string::String>,
    ///The host that has the file, or null when the registry does or there is none.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub file_host: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///Null when the host that claimed the run writes it itself.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub lead_term: ::std::option::Option<i64>,
    ///The file with what it printed.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub output_sha256: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub pool_job_url: ::std::option::Option<::std::string::String>,
    ///result_refused: the store took no result, for example since it was too large.
    pub reason: RunLostReason,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
    ///The host or the pool's job that had the run refused the settings of the commit, so they are read again.
    pub settings_refused: bool,
}
///result_refused: the store took no result, for example since it was too large.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum RunLostReason {
    #[serde(rename = "not_started")]
    NotStarted,
    #[serde(rename = "executor_stopped")]
    ExecutorStopped,
    #[serde(rename = "host_went_silent")]
    HostWentSilent,
    #[serde(rename = "result_refused")]
    ResultRefused,
}
///A run of checks was created, and a host may claim it.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunPlanned")]
pub struct RunPlanned {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///For a requested commit that is not on the branch: the branch's commit that it is merged onto for the run; else null.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub branch_revision: ::std::option::Option<::std::string::String>,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///Null for a combination.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub check_request_id: ::std::option::Option<::std::string::String>,
    pub checks: ::std::vec::Vec<::std::string::String>,
    ///Null for a check request; exactly one of the two is set.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub combination_id: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub ignore_cache: bool,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///All runs planned for the combination or the check request, this one among them; it cannot pass while one is missing.
    pub planned_run_count: i64,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub platform: ::std::option::Option<::std::string::String>,
    pub repository: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub retry_of_run_id: ::std::option::Option<::std::string::String>,
    pub run_id: ::std::string::String,
    ///True where Sluice could not read what the work changes, so that every check of the run runs.
    pub runs_every_check: bool,
}
///The host signed a run's results. It comes just before RunFinished. The fields are those of the DSSE standard.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunResultSigned")]
pub struct RunResultSigned {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///Null for an agent's own run.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub claim_event_id: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub key_id: ::std::option::Option<::std::string::String>,
    ///Base64.
    pub payload: ::std::string::String,
    pub payload_type: ::std::string::String,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
    ///Base64.
    pub signature: ::std::string::String,
    ///Its name in the policy.
    pub signer: ::std::string::String,
    ///Base64 of the Sigstore bundle that proves a workflow's signature, as JSON without its envelope, whose parts are the fields here; null where a computer's own key signed.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub sigstore_bundle: ::std::option::Option<::std::string::String>,
}
///The checks of a run began.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.RunStarted")]
pub struct RunStarted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///For a pool job, when its checks really began.
    pub checks_began_at: ::std::string::String,
    ///The run's first claim. An event of any other claim is ignored.
    pub claim_event_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
}
///One check of an agent's own run. A replay is never one.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct SessionResult {
    ///How many times the runner tried it, or null.
    pub attempts: CountOrNone,
    ///The check.
    pub check: Check,
    ///What its processes measured, or null.
    pub figures: FiguresOrNone,
    ///The check's key.
    pub key: Key,
    ///The check's result.
    pub outcome: Outcome,
    ///The report of its tests, or null where it has none.
    pub tests: FileOrNone,
    ///How long it took, in milliseconds, or null.
    pub took_ms: CountOrNone,
}
///An error was found in the Sluice settings of a combination.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SettingsErrorFound")]
pub struct SettingsErrorFound {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The branch pattern whose settings are wrong.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub branch_pattern: ::std::option::Option<::std::string::String>,
    ///The rule of Sluice that the settings break, by its name.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub broken_rule: ::std::option::Option<::std::string::String>,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///The check or the settings key that is wrong.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub check: ::std::option::Option<::std::string::String>,
    pub combination_id: ::std::string::String,
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///Null where the task runner refused to list the tasks.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub file: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub line: ::std::option::Option<i64>,
    pub repository: ::std::string::String,
    ///The version of Sluice that found it; an older one refuses what a newer one knows.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub sluice_version: ::std::option::Option<::std::string::String>,
}
///Words that a person reads of one check. Longer words are cut, and end with the count of the characters left out.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ShortWords(pub ::std::string::String);
impl ::std::ops::Deref for ShortWords {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<ShortWords> for ::std::string::String {
    fn from(value: ShortWords) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for ShortWords {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///Words that a person reads of one check. Longer words are cut, and end with the count of the characters left out. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct ShortWordsOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for ShortWordsOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<ShortWordsOrNone>
for ::std::option::Option<::std::string::String> {
    fn from(value: ShortWordsOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>>
for ShortWordsOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///A signature's bytes, as base64.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Sig(pub ::std::string::String);
impl ::std::ops::Deref for Sig {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Sig> for ::std::string::String {
    fn from(value: Sig) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Sig {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///One signature over the payload.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Signature {
    ///The key that signed it, as the signer names it, or null.
    pub keyid: NameOrNone,
    ///The signature.
    pub sig: Sig,
}
///A submission, by its number.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Submission(pub i64);
impl ::std::ops::Deref for Submission {
    type Target = i64;
    fn deref(&self) -> &i64 {
        &self.0
    }
}
impl ::std::convert::From<Submission> for i64 {
    fn from(value: Submission) -> Self {
        value.0
    }
}
impl ::std::convert::From<i64> for Submission {
    fn from(value: i64) -> Self {
        Self(value)
    }
}
///Work was found on the branch that this queue did not land.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SubmissionAlreadyLanded")]
pub struct SubmissionAlreadyLanded {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///Its commit on the branch.
    pub landed_revision: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///The number that the first submission of this repository gets, so that numbers go on from the landings already on the remote. All its branches count together, but for those that only one computer has.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SubmissionNumberingStarted")]
pub struct SubmissionNumberingStarted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The first of these events of this repository counts, and only before any submission.
    pub first_submission_number: i64,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
}
///A submission caused a combination to fail, and went back to its submitter.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SubmissionRejected")]
pub struct SubmissionRejected {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///The combination that failed.
    pub combination_id: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///A waiting submission got another priority or another order.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SubmissionReordered")]
pub struct SubmissionReordered {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///Submissions that must land first.
    pub land_after_submission_ids: ::std::vec::Vec<::std::string::String>,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///Higher lands sooner.
    pub priority: i64,
    pub repository: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///A submission left the queue without landing.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SubmissionWithdrawn")]
pub struct SubmissionWithdrawn {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///Why the order is not possible, or what the group lacks.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    ///replaced: a newer submission came from the same branch, the launch has a newer lease, or the branch has a newer launch.
    pub reason: SubmissionWithdrawnReason,
    pub repository: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///replaced: a newer submission came from the same branch, the launch has a newer lease, or the branch has a newer launch.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum SubmissionWithdrawnReason {
    #[serde(rename = "requested")]
    Requested,
    #[serde(rename = "replaced")]
    Replaced,
    #[serde(rename = "invalid_order")]
    InvalidOrder,
    #[serde(rename = "group_incomplete")]
    GroupIncomplete,
    #[serde(rename = "no_longer_needed")]
    NoLongerNeeded,
}
///Where this computer tells the outcome of a submission, and the trace and the span that the submission goes on. It is written to the store of this computer alone, before the submission's own event, and never leaves the computer. It counts only where the submission's event names this computer and the same branch, number and head.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.SubmitterKept")]
pub struct SubmitterKept {
    ///The branch that the work was submitted to.
    pub branch: Branch,
    ///The commit that was submitted.
    pub head: Revision,
    ///The folder of the repository's clone on this computer.
    pub repository: HostPath,
    ///The session to tell, or null, as for a submission of a named branch or of a pull request.
    pub session: NameOrNone,
    ///The span that the submission goes on, or null.
    pub span: TraceOrNone,
    ///The submission, by its number.
    pub submission: Submission,
    ///The trace that the submission goes on, or null.
    pub trace: TraceOrNone,
    ///The worktree that it was submitted from, or null for a submission of a named branch or of a pull request.
    pub worktree: HostPathOrNone,
}
///What an act acts on, whole, on one line. A longer one is refused, and never cut.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Target(pub ::std::string::String);
impl ::std::ops::Deref for Target {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Target> for ::std::string::String {
    fn from(value: Target) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Target {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///Someone asked that a flaky test no longer fails its check.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.TestQuarantineRequested")]
pub struct TestQuarantineRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    ///The person who asked.
    pub requested_by: ::std::string::String,
    pub test: ::std::string::String,
}
///A flaky test no longer fails its check. It still runs.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.TestQuarantined")]
pub struct TestQuarantined {
    ///Empty when it was automatic.
    pub approved_by: ::std::vec::Vec<::std::string::String>,
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    pub test: ::std::string::String,
}
///The test passed often enough, so it counts again.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.TestReleased")]
pub struct TestReleased {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub check: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub passes_in_a_row: i64,
    pub repository: ::std::string::String,
    pub test: ::std::string::String,
}
///A time, by RFC 3339 with its offset, as the writer's clock read it.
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
///A time, by RFC 3339 with its offset, as the writer's clock read it. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TimeOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for TimeOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<TimeOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: TimeOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for TimeOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///Words that name what lands, on one line. Longer words are cut, and end with the count of the characters left out.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Title(pub ::std::string::String);
impl ::std::ops::Deref for Title {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Title> for ::std::string::String {
    fn from(value: Title) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Title {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///Words that name what lands, on one line. Longer words are cut, and end with the count of the characters left out. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TitleOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for TitleOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<TitleOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: TitleOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for TitleOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///The trace or the span that a submission goes on, as its submitter gave it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Trace(pub ::std::string::String);
impl ::std::ops::Deref for Trace {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Trace> for ::std::string::String {
    fn from(value: Trace) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Trace {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///The trace or the span that a submission goes on, as its submitter gave it. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct TraceOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for TraceOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<TraceOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: TraceOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for TraceOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///A check whose result the gate does not count.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Uncounted {
    ///The check.
    pub check: Check,
    ///The computer whose result is not counted.
    pub host: Name,
}
///A replay that no counted pass proves.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct Unproven {
    ///The check.
    pub check: Check,
    ///The replay's key.
    pub key: Key,
    ///Why.
    pub why: ShortWords,
}
///Someone asked to take a submission out of the queue.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.WithdrawalRequested")]
pub struct WithdrawalRequested {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    ///The program or person that asked.
    pub requested_by: ::std::string::String,
    pub submission_id: ::std::string::String,
}
///Words that a person reads. Longer words are cut, and end with the count of the characters left out.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Words(pub ::std::string::String);
impl ::std::ops::Deref for Words {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Words> for ::std::string::String {
    fn from(value: Words) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Words {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///Words that a person reads. Longer words are cut, and end with the count of the characters left out. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct WordsOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for WordsOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<WordsOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: WordsOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for WordsOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///The work submitted, as its driver names it: a branch, or pull/<n>.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Work(pub ::std::string::String);
impl ::std::ops::Deref for Work {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Work> for ::std::string::String {
    fn from(value: Work) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Work {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///The work submitted, as its driver names it: a branch, or pull/<n>. Or null.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct WorkOrNone(pub ::std::option::Option<::std::string::String>);
impl ::std::ops::Deref for WorkOrNone {
    type Target = ::std::option::Option<::std::string::String>;
    fn deref(&self) -> &::std::option::Option<::std::string::String> {
        &self.0
    }
}
impl ::std::convert::From<WorkOrNone> for ::std::option::Option<::std::string::String> {
    fn from(value: WorkOrNone) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::option::Option<::std::string::String>> for WorkOrNone {
    fn from(value: ::std::option::Option<::std::string::String>) -> Self {
        Self(value)
    }
}
///One piece of work was submitted to land on the branch.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v8.WorkSubmitted")]
pub struct WorkSubmitted {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///False for a branch that only this computer has.
    pub branch_has_remote: bool,
    ///The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub cause: ::std::option::Option<::std::string::String>,
    ///The drive that the caller named, which gets the outcomes; it can be local, a drive that stays on one computer. Null where the caller named none, and then the default drive of the submitting computer gets them.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub drive_id: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///Submissions of one group enter the queue together or not at all, and replace nothing until then.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub group_id: ::std::option::Option<::std::string::String>,
    ///The group is complete once this many are here.
    pub group_size: i64,
    ///Commit submitted.
    pub head_revision: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///Submissions that must land first.
    pub land_after_submission_ids: ::std::vec::Vec<::std::string::String>,
    ///The number, in Flume's log of the drive, of the launch's first event, the same under each of its leases; of two launches of one drive with work from one branch, the higher is the newer, in whatever order their work arrives. Null for work with no launch.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub launch_event_number: ::std::option::Option<i64>,
    ///The launch that the work belongs to, or null for work with no launch.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub launch_id: ::std::option::Option<::std::string::String>,
    ///The number of the launch's lease that Flume submits under; within one launch, a lower number never enters the queue after a higher one.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub lease_number: ::std::option::Option<i64>,
    ///Set when the work only merges the base branch in.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub merges_base_branch: ::std::option::Option<::std::string::String>,
    ///Higher lands sooner.
    pub priority: i64,
    ///The caller's: manual waits for a signed approval of this commit, and auto never lowers the branch's own gate.
    pub promotion_policy: WorkSubmittedPromotionPolicy,
    ///Its number.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub pull_request: ::std::option::Option<i64>,
    pub repository: ::std::string::String,
    ///The branch the work is on; a newer submission from the same branch replaces the older.
    pub source_branch: ::std::string::String,
    ///Its number, such as #42, is its place among the submissions of this repository.
    pub submission_id: ::std::string::String,
    ///The program or person that submitted it.
    pub submitted_by: ::std::string::String,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub title: ::std::option::Option<::std::string::String>,
}
///The caller's: manual waits for a signed approval of this commit, and auto never lowers the branch's own gate.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum WorkSubmittedPromotionPolicy {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "manual")]
    Manual,
}
impl ::livestore_schema::SchemaType for ActKind {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "push_ref",
            "dispatch",
            "check_run",
            "comment",
            "report",
        ])
    }
}
impl ::livestore_schema::SchemaType for ActResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "done",
            "failed",
            "timed_out",
            "unknown",
        ])
    }
}
impl ::livestore_schema::SchemaType for Address {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for AddressOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Agent {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for AgentRunFinishedCheckResultsItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "attempt_count",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "cache_key",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "check",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "cpu_ms",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "duration_ms",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "error_message",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_dependencies",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_test_count",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_tests",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("from_cache", <bool as ::livestore_schema::SchemaType>::schema()),
            (
                "missing_input_file",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("never_cached", <bool as ::livestore_schema::SchemaType>::schema()),
            (
                "not_counted_reason",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome",
                <AgentRunFinishedCheckResultsItemOutcome as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome_for_gate",
                <AgentRunFinishedCheckResultsItemOutcomeForGate as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "peak_memory_bytes",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "quarantined_tests_failed",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "quarantined_tests_passed",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "test_report_sha256",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for AgentRunFinishedCheckResultsItemOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "no_result"])
    }
}
impl ::livestore_schema::SchemaType for AgentRunFinishedCheckResultsItemOutcomeForGate {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "no_result"])
    }
}
impl ::livestore_schema::SchemaType for AgentRunFinishedConfinement {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "none",
            "sandbox",
            "container",
            "virtual_machine",
        ])
    }
}
impl ::livestore_schema::SchemaType for AskedCheck {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("by", <Name as ::livestore_schema::SchemaType>::schema()),
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            (
                "tasks",
                <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Base64 {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for BaseCommit {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("branch", <Branch as ::livestore_schema::SchemaType>::schema()),
            ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for BaseCommitOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            BaseCommitOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for BaseCommitOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("branch", <Branch as ::livestore_schema::SchemaType>::schema()),
            ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Bool {
    fn schema() -> ::livestore_schema::ValueSchema {
        <bool as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for BranchGatesChangedCheckPlatformsItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "branch_pattern",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "check",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "platform",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for BranchGatesChangedGatesItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("approval_count", <i64 as ::livestore_schema::SchemaType>::schema()),
            (
                "approvers",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "branch_pattern",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "promotion_policy",
                <BranchGatesChangedGatesItemPromotionPolicy as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "required_checks",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for BranchGatesChangedGatesItemPromotionPolicy {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["auto", "manual"])
    }
}
impl ::livestore_schema::SchemaType for BranchOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for BranchProblemFoundReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "input_file_missing",
            "settings_invalid",
        ])
    }
}
impl ::livestore_schema::SchemaType for Change {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::union([
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Submitted")),
                (
                    "after",
                    <::std::vec::Vec<
                        Submission,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("agent", <Agent as ::livestore_schema::SchemaType>::schema()),
                ("attempt", <Count as ::livestore_schema::SchemaType>::schema()),
                ("drive", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                (
                    "from_head",
                    <BranchOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                ("group", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("head", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("priority", <Priority as ::livestore_schema::SchemaType>::schema()),
                (
                    "promotion_policy",
                    <PromotionPolicy as ::livestore_schema::SchemaType>::schema(),
                ),
                ("subject", <TitleOrNone as ::livestore_schema::SchemaType>::schema()),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
                ("submitted_at", <Time as ::livestore_schema::SchemaType>::schema()),
                (
                    "takes",
                    <BaseCommitOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                ("work", <Work as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Withdrawn")),
                ("by", <Agent as ::livestore_schema::SchemaType>::schema()),
                (
                    "handed_over_to",
                    <NameOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Amended")),
                (
                    "after",
                    <::std::vec::Vec<
                        Submission,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("priority", <Priority as ::livestore_schema::SchemaType>::schema()),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Conflicted")),
                ("on", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "paths",
                    <::std::vec::Vec<Path> as ::livestore_schema::SchemaType>::schema(),
                ),
                ("paths_left_out", <Count as ::livestore_schema::SchemaType>::schema()),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
                (
                    "with",
                    <::std::vec::Vec<
                        Submission,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Combined")),
                ("combination", <Id as ::livestore_schema::SchemaType>::schema()),
                ("every_check", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("on", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "runs",
                    <::std::vec::Vec<
                        PlannedRun,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "submissions",
                    <::std::vec::Vec<
                        Submission,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                (
                    "change",
                    ::livestore_schema::value_schema::literal("CombinationDropped"),
                ),
                ("combination", <Id as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunOpened")),
                (
                    "checks",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                ("combination", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("follows", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("no_replay", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunClaimed")),
                ("by", <Name as ::livestore_schema::SchemaType>::schema()),
                ("place", <RefOrNone as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunDispatched")),
                ("dispatched_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("pool", <Name as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("unanswered", <WordsOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunStarted")),
                ("handle", <Ref as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("started_at", <Time as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunEnded")),
                ("detail", <DetailOrNone as ::livestore_schema::SchemaType>::schema()),
                (
                    "kept_out",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "never_cached",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "outcomes",
                    <::std::vec::Vec<
                        CheckEnd,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("output", <FileOrNone as ::livestore_schema::SchemaType>::schema()),
                ("page", <AddressOrNone as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("timed_out", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("untaken", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("why", <WordsOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunLost")),
                ("counts", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                (
                    "not_run",
                    <::std::vec::Vec<NotRun> as ::livestore_schema::SchemaType>::schema(),
                ),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ClaimLapsed")),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunClosed")),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunUnplaceable")),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("RunDeclined")),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ResultRecorded")),
                ("attempts", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
                ("check", <Check as ::livestore_schema::SchemaType>::schema()),
                ("combination", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                (
                    "executor",
                    <ExecutorOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                ("figures", <FiguresOrNone as ::livestore_schema::SchemaType>::schema()),
                ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("key", <Key as ::livestore_schema::SchemaType>::schema()),
                ("kind", <ResultKind as ::livestore_schema::SchemaType>::schema()),
                ("outcome", <Outcome as ::livestore_schema::SchemaType>::schema()),
                ("signer", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("tests", <FileOrNone as ::livestore_schema::SchemaType>::schema()),
                ("took_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ResultSigned")),
                ("bundle", <FileOrNone as ::livestore_schema::SchemaType>::schema()),
                ("combination", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("payload", <Base64 as ::livestore_schema::SchemaType>::schema()),
                ("payload_type", <Name as ::livestore_schema::SchemaType>::schema()),
                (
                    "revision",
                    <RevisionOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                ("run", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                (
                    "signatures",
                    <::std::vec::Vec<
                        Signature,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("signer", <Name as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("SessionChecked")),
                ("executor", <Executor as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                (
                    "results",
                    <::std::vec::Vec<
                        SessionResult,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("signer", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("worktree", <WorkOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Judged")),
                ("combination", <Id as ::livestore_schema::SchemaType>::schema()),
                (
                    "failed",
                    <::std::vec::Vec<
                        FailedCheck,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "quarantine_unread",
                    <WordsOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "quarantined",
                    <::std::vec::Vec<
                        Quarantined,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "result",
                    <CombinationResult as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "uncounted",
                    <::std::vec::Vec<
                        Uncounted,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "unproven",
                    <::std::vec::Vec<
                        Unproven,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "unsigned",
                    <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
                ),
                ("window", <Count as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Blamed")),
                ("combination", <Id as ::livestore_schema::SchemaType>::schema()),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("LandingStarted")),
                ("beside", <Bool as ::livestore_schema::SchemaType>::schema()),
                (
                    "commits",
                    <::std::vec::Vec<Commit> as ::livestore_schema::SchemaType>::schema(),
                ),
                (
                    "covering",
                    <CoveringOrNone as ::livestore_schema::SchemaType>::schema(),
                ),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("LandingRefused")),
                ("at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("words", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("LandingDropped")),
                ("found", <RevisionOrNone as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("Landed")),
                (
                    "commits",
                    <::std::vec::Vec<Commit> as ::livestore_schema::SchemaType>::schema(),
                ),
                ("how", <LandedHow as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("BranchMoved")),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("to", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("BranchCreated")),
                ("made_from", <Branch as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("BranchSetAside")),
                ("ref", <Ref as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("BranchHeld")),
                ("lacks", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("read", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("BranchAccepted")),
                ("lacked", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("KeyHeld")),
                ("check", <Check as ::livestore_schema::SchemaType>::schema()),
                ("combination", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("file", <Path as ::livestore_schema::SchemaType>::schema()),
                ("of", <HoldOf as ::livestore_schema::SchemaType>::schema()),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "submissions",
                    <::std::vec::Vec<
                        Submission,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("KeyHoldEnded")),
                ("check", <Check as ::livestore_schema::SchemaType>::schema()),
                ("of", <HoldOf as ::livestore_schema::SchemaType>::schema()),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("LeadTaken")),
                ("client", <Id as ::livestore_schema::SchemaType>::schema()),
                ("from", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("take", <Count as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("LeadKept")),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ReleaseDecided")),
                (
                    "places",
                    <::std::vec::Vec<Ref> as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("PlaceReleased")),
                ("failed", <WordsOrNone as ::livestore_schema::SchemaType>::schema()),
                ("forced", <WordsOrNone as ::livestore_schema::SchemaType>::schema()),
                ("gone", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("place", <Ref as ::livestore_schema::SchemaType>::schema()),
                ("ran", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("worktree", <WorkOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ReleaseFailed")),
                ("failed", <Words as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("place", <Ref as ::livestore_schema::SchemaType>::schema()),
                ("stopped", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("tries", <Count as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("CopyBehind")),
                ("holds", <RevisionOrNone as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("lacks", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("CopyLevelled")),
                ("holds", <RevisionOrNone as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("WriteRefused")),
                ("command", <Words as ::livestore_schema::SchemaType>::schema()),
                ("first_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("last_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("ref", <Ref as ::livestore_schema::SchemaType>::schema()),
                ("times", <Count as ::livestore_schema::SchemaType>::schema()),
                ("to", <RevisionOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                (
                    "change",
                    ::livestore_schema::value_schema::literal("WriteRefusalEnded"),
                ),
                ("command", <Words as ::livestore_schema::SchemaType>::schema()),
                ("first_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("from", <Revision as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("last_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("ref", <Ref as ::livestore_schema::SchemaType>::schema()),
                ("times", <Count as ::livestore_schema::SchemaType>::schema()),
                ("to", <RevisionOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ProofMissing")),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ProofKept")),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("StartFailed")),
                ("asked", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("step", <Name as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("words", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("StartedAgain")),
                ("asked", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("runs", <Count as ::livestore_schema::SchemaType>::schema()),
                ("since_at", <Time as ::livestore_schema::SchemaType>::schema()),
                ("step", <Name as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("words", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ReadRefused")),
                ("asked", <Words as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("of", <ReadOf as ::livestore_schema::SchemaType>::schema()),
                ("remote", <Name as ::livestore_schema::SchemaType>::schema()),
                ("rounds", <Count as ::livestore_schema::SchemaType>::schema()),
                ("said", <Words as ::livestore_schema::SchemaType>::schema()),
                ("since_at", <Time as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ReadAgain")),
                ("asked", <Words as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("of", <ReadOf as ::livestore_schema::SchemaType>::schema()),
                ("remote", <Name as ::livestore_schema::SchemaType>::schema()),
                ("rounds", <Count as ::livestore_schema::SchemaType>::schema()),
                ("said", <Words as ::livestore_schema::SchemaType>::schema()),
                ("since_at", <Time as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("HostAlive")),
                ("allocation", <Room as ::livestore_schema::SchemaType>::schema()),
                ("bound", <Count as ::livestore_schema::SchemaType>::schema()),
                ("drained", <Bool as ::livestore_schema::SchemaType>::schema()),
                ("held", <Count as ::livestore_schema::SchemaType>::schema()),
                ("holds", <Room as ::livestore_schema::SchemaType>::schema()),
                ("host", <Name as ::livestore_schema::SchemaType>::schema()),
                ("share", <Count as ::livestore_schema::SchemaType>::schema()),
                ("signer", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
                (
                    "systems",
                    <::std::vec::Vec<Name> as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ChecksAsked")),
                ("ask", <Id as ::livestore_schema::SchemaType>::schema()),
                (
                    "checks",
                    <::std::vec::Vec<
                        AskedCheck,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
                ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
                (
                    "runs",
                    <::std::vec::Vec<
                        PlannedRun,
                    > as ::livestore_schema::SchemaType>::schema(),
                ),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("AskFailed")),
                ("ask", <Id as ::livestore_schema::SchemaType>::schema()),
                ("error", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ActStarted")),
                ("act", <Id as ::livestore_schema::SchemaType>::schema()),
                ("kind", <ActKind as ::livestore_schema::SchemaType>::schema()),
                ("target", <Target as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("change", ::livestore_schema::value_schema::literal("ActEnded")),
                ("act", <Id as ::livestore_schema::SchemaType>::schema()),
                ("forge_id", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("outcome", <ActResult as ::livestore_schema::SchemaType>::schema()),
                ("why", <WordsOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                (
                    "change",
                    ::livestore_schema::value_schema::literal("OutcomeNotDelivered"),
                ),
                ("key", <Id as ::livestore_schema::SchemaType>::schema()),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
                ("why", <Words as ::livestore_schema::SchemaType>::schema()),
            ]),
        ])
    }
}
impl ::livestore_schema::SchemaType for Check {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for CheckEnd {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            ("failed_by", <CheckOrNone as ::livestore_schema::SchemaType>::schema()),
            ("failed_by_left_out", <Count as ::livestore_schema::SchemaType>::schema()),
            ("outcome", <EndOutcome as ::livestore_schema::SchemaType>::schema()),
            ("why", <ShortWordsOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for CheckOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for CheckResultsRecordedCheckResultsItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "attempt_count",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "cache_key",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "check",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "cpu_ms",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "duration_ms",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "error_message",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_dependencies",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_test_count",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_tests",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("from_cache", <bool as ::livestore_schema::SchemaType>::schema()),
            (
                "missing_input_file",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("never_cached", <bool as ::livestore_schema::SchemaType>::schema()),
            (
                "not_counted_reason",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome",
                <CheckResultsRecordedCheckResultsItemOutcome as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome_for_gate",
                <CheckResultsRecordedCheckResultsItemOutcomeForGate as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "peak_memory_bytes",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "quarantined_tests_failed",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "quarantined_tests_passed",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "test_report_sha256",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for CheckResultsRecordedCheckResultsItemOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "no_result"])
    }
}
impl ::livestore_schema::SchemaType
for CheckResultsRecordedCheckResultsItemOutcomeForGate {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "no_result"])
    }
}
impl ::livestore_schema::SchemaType for CombinationDiscardedReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "submission_left",
            "approval_missing",
            "order_changed",
            "no_longer_merges",
            "branch_moved",
            "checks_changed",
        ])
    }
}
impl ::livestore_schema::SchemaType for CombinationFailedReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "checks_failed",
            "timed_out",
            "no_result",
            "settings_invalid",
            "no_host",
            "branch_problem",
        ])
    }
}
impl ::livestore_schema::SchemaType for CombinationResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "passed",
            "failed",
            "timed out",
            "not passed",
        ])
    }
}
impl ::livestore_schema::SchemaType for Commit {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("commit", <Revision as ::livestore_schema::SchemaType>::schema()),
            ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
            ("tested", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Count {
    fn schema() -> ::livestore_schema::ValueSchema {
        <i64 as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for CountOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Covering {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("ran", <Count as ::livestore_schema::SchemaType>::schema()),
            ("replayed", <Count as ::livestore_schema::SchemaType>::schema()),
            ("result", <CombinationResult as ::livestore_schema::SchemaType>::schema()),
            ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for CoveringOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            CoveringOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for CoveringOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("ran", <Count as ::livestore_schema::SchemaType>::schema()),
            ("replayed", <Count as ::livestore_schema::SchemaType>::schema()),
            ("result", <CombinationResult as ::livestore_schema::SchemaType>::schema()),
            ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Detail {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "changed",
                <::std::vec::Vec<Path> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("changed_left_out", <Count as ::livestore_schema::SchemaType>::schema()),
            ("estimate_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            ("took_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for DetailOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            DetailOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for DetailOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "changed",
                <::std::vec::Vec<Path> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("changed_left_out", <Count as ::livestore_schema::SchemaType>::schema()),
            ("estimate_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            ("took_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Digest {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for EndOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "passed",
            "failed",
            "unproven",
            "none",
        ])
    }
}
impl ::livestore_schema::SchemaType for EventId {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for EventIdOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Executor {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("confined", <Bool as ::livestore_schema::SchemaType>::schema()),
            ("docker", <Bool as ::livestore_schema::SchemaType>::schema()),
            ("grant", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("kind", <ExecutorKind as ::livestore_schema::SchemaType>::schema()),
            ("memory_bytes", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            ("network", <NetworkOrNone as ::livestore_schema::SchemaType>::schema()),
            ("processors", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for ExecutorKind {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["open", "sandbox", "container"])
    }
}
impl ::livestore_schema::SchemaType for ExecutorOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ExecutorOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for ExecutorOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("confined", <Bool as ::livestore_schema::SchemaType>::schema()),
            ("docker", <Bool as ::livestore_schema::SchemaType>::schema()),
            ("grant", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("kind", <ExecutorKind as ::livestore_schema::SchemaType>::schema()),
            ("memory_bytes", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            ("network", <NetworkOrNone as ::livestore_schema::SchemaType>::schema()),
            ("processors", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for ExternalCallFinishedOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "done",
            "failed",
            "timed_out",
            "unknown",
        ])
    }
}
impl ::livestore_schema::SchemaType for ExternalCallStartedCallType {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "push_ref",
            "start_workflow",
            "report_check",
            "comment",
            "send_report",
        ])
    }
}
impl ::livestore_schema::SchemaType for FailedCheck {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "failed_by",
                <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("failed_by_left_out", <Count as ::livestore_schema::SchemaType>::schema()),
            ("flaky", <FlakyOrNone as ::livestore_schema::SchemaType>::schema()),
            ("hash", <KeyOrNone as ::livestore_schema::SchemaType>::schema()),
            ("not_run", <ShortWordsOrNone as ::livestore_schema::SchemaType>::schema()),
            ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("task", <Check as ::livestore_schema::SchemaType>::schema()),
            ("unsigned", <ShortWordsOrNone as ::livestore_schema::SchemaType>::schema()),
            (
                "unsigned_pass",
                <ShortWordsOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Figures {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("cpu_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            (
                "peak_memory_bytes",
                <CountOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
            ("run_cpu_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            (
                "run_peak_memory_bytes",
                <CountOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "unmeasured",
                <ShortWordsOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for FiguresOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            FiguresOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for FiguresOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("cpu_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            (
                "peak_memory_bytes",
                <CountOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
            ("run_cpu_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            (
                "run_peak_memory_bytes",
                <CountOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "unmeasured",
                <ShortWordsOrNone as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for File {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("digest", <Digest as ::livestore_schema::SchemaType>::schema()),
            ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for FileOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            FileOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for FileOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("digest", <Digest as ::livestore_schema::SchemaType>::schema()),
            ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Flaky {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <TimeOrNone as ::livestore_schema::SchemaType>::schema()),
            ("here", <Outcome as ::livestore_schema::SchemaType>::schema()),
            ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("other", <OtherResult as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for FlakyOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            FlakyOrNoneInner,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for FlakyOrNoneInner {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <TimeOrNone as ::livestore_schema::SchemaType>::schema()),
            ("here", <Outcome as ::livestore_schema::SchemaType>::schema()),
            ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("other", <OtherResult as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for HoldOf {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["key", "settings"])
    }
}
impl ::livestore_schema::SchemaType for HostPath {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for HostPathOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Id {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for IdOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Key {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for KeyOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for LandedHow {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["tested", "beside", "elsewhere"])
    }
}
impl ::livestore_schema::SchemaType for LandingCancelledReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "branch_moved",
            "commit_unavailable",
            "submission_left",
        ])
    }
}
impl ::livestore_schema::SchemaType for LandingStartedCommitsItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "combination_id",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "landed_revision",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "submission_id",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Name {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for NameOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Network {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["denied", "localhost", "allowed"])
    }
}
impl ::livestore_schema::SchemaType for NetworkOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for NotRun {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("key", <KeyOrNone as ::livestore_schema::SchemaType>::schema()),
            ("reason", <ShortWords as ::livestore_schema::SchemaType>::schema()),
            ("task", <Check as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for OtherResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            ("branch", <Branch as ::livestore_schema::SchemaType>::schema()),
            ("host", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("outcome", <Outcome as ::livestore_schema::SchemaType>::schema()),
            ("revision", <Revision as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Outcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["pass", "fail"])
    }
}
impl ::livestore_schema::SchemaType for Path {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for PlannedRun {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "checks",
                <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
            ),
            ("follows", <IdOrNone as ::livestore_schema::SchemaType>::schema()),
            ("no_replay", <Bool as ::livestore_schema::SchemaType>::schema()),
            ("run", <Id as ::livestore_schema::SchemaType>::schema()),
            ("system", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for PreviewEndedReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "stopped",
            "expired",
            "host_restarted",
            "command_failed",
            "checkout_missing",
            "cleanup_waived",
        ])
    }
}
impl ::livestore_schema::SchemaType for PreviewStartedAddressesItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "label",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            ("url", <::std::string::String as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Priority {
    fn schema() -> ::livestore_schema::ValueSchema {
        <i64 as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for PromotionPolicy {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["auto", "manual"])
    }
}
impl ::livestore_schema::SchemaType for Quarantined {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            ("tests", <File as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Read {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::union([
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("queue")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("lead")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("numbers")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("work")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("work", <Work as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("sub")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("submission", <Submission as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("comb")),
                ("combination", <Id as ::livestore_schema::SchemaType>::schema()),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("run")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("claim")),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
                ("run", <Id as ::livestore_schema::SchemaType>::schema()),
            ]),
            ::livestore_schema::value_schema::struct_([
                ("entity", ::livestore_schema::value_schema::literal("act")),
                ("act", <Id as ::livestore_schema::SchemaType>::schema()),
                ("event", <EventIdOrNone as ::livestore_schema::SchemaType>::schema()),
            ]),
        ])
    }
}
impl ::livestore_schema::SchemaType for ReadOf {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["remote", "intake", "pool"])
    }
}
impl ::livestore_schema::SchemaType for Ref {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for RefOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Repository {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for ResultKind {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["ran", "replayed"])
    }
}
impl ::livestore_schema::SchemaType for Revision {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for RevisionOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Room {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("cores", <Count as ::livestore_schema::SchemaType>::schema()),
            ("memory_bytes", <Count as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for RunFinishedCheckResultsItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "attempt_count",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "cache_key",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "check",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "cpu_ms",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "duration_ms",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "error_message",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_dependencies",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_test_count",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "failed_tests",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("from_cache", <bool as ::livestore_schema::SchemaType>::schema()),
            (
                "missing_input_file",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            ("never_cached", <bool as ::livestore_schema::SchemaType>::schema()),
            (
                "not_counted_reason",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome",
                <RunFinishedCheckResultsItemOutcome as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "outcome_for_gate",
                <RunFinishedCheckResultsItemOutcomeForGate as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "peak_memory_bytes",
                <::std::option::Option<i64> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "quarantined_tests_failed",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "quarantined_tests_passed",
                <::std::vec::Vec<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "test_report_sha256",
                <::std::option::Option<
                    ::std::string::String,
                > as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for RunFinishedCheckResultsItemOutcome {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "no_result"])
    }
}
impl ::livestore_schema::SchemaType for RunFinishedCheckResultsItemOutcomeForGate {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "no_result"])
    }
}
impl ::livestore_schema::SchemaType for RunLostReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "not_started",
            "executor_stopped",
            "host_went_silent",
            "result_refused",
        ])
    }
}
impl ::livestore_schema::SchemaType for SessionResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("attempts", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            ("figures", <FiguresOrNone as ::livestore_schema::SchemaType>::schema()),
            ("key", <Key as ::livestore_schema::SchemaType>::schema()),
            ("outcome", <Outcome as ::livestore_schema::SchemaType>::schema()),
            ("tests", <FileOrNone as ::livestore_schema::SchemaType>::schema()),
            ("took_ms", <CountOrNone as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for ShortWords {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for ShortWordsOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Sig {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Signature {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("keyid", <NameOrNone as ::livestore_schema::SchemaType>::schema()),
            ("sig", <Sig as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Submission {
    fn schema() -> ::livestore_schema::ValueSchema {
        <i64 as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for SubmissionWithdrawnReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "requested",
            "replaced",
            "invalid_order",
            "group_incomplete",
            "no_longer_needed",
        ])
    }
}
impl ::livestore_schema::SchemaType for Target {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Time {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for TimeOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Title {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for TitleOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Trace {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for TraceOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Uncounted {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            ("host", <Name as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Unproven {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            ("check", <Check as ::livestore_schema::SchemaType>::schema()),
            ("key", <Key as ::livestore_schema::SchemaType>::schema()),
            ("why", <ShortWords as ::livestore_schema::SchemaType>::schema()),
        ])
    }
}
impl ::livestore_schema::SchemaType for Words {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for WordsOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Work {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for WorkOrNone {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::option::Option<
            ::std::string::String,
        > as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for WorkSubmittedPromotionPolicy {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["auto", "manual"])
    }
}
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 8,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"The definitions of version 8's events: the things that a decision reads, its named changes and their types, and the types of a kept submitter. `<type>_or_none` is `<type>` or null. Each list and each text has a bound.\",\n  \"$defs\": {\n    \"act_kind\": {\n      \"description\": \"What an act outside the queue does.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"push_ref\",\n        \"dispatch\",\n        \"check_run\",\n        \"comment\",\n        \"report\"\n      ]\n    },\n    \"act_result\": {\n      \"description\": \"How an act ended.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"done\",\n        \"failed\",\n        \"timed_out\",\n        \"unknown\"\n      ]\n    },\n    \"address\": {\n      \"description\": \"The address of a page, which begins with https://.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 300,\n      \"pattern\": \"^https://\"\n    },\n    \"address_or_none\": {\n      \"description\": \"The address of a page, which begins with https://. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 300,\n      \"pattern\": \"^https://\"\n    },\n    \"agent\": {\n      \"description\": \"An agent, by its own name or by the name of its branch.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 255,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"asked_check\": {\n      \"description\": \"A check that was asked for.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"check\",\n        \"tasks\",\n        \"by\"\n      ],\n      \"properties\": {\n        \"check\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check, as it was asked for.\"\n        },\n        \"tasks\": {\n          \"description\": \"The tasks that the check means at the commit.\",\n          \"type\": \"array\",\n          \"items\": {\n            \"$ref\": \"#/$defs/check\"\n          },\n          \"maxItems\": 200\n        },\n        \"by\": {\n          \"$ref\": \"#/$defs/name\",\n          \"description\": \"The computer that asked.\"\n        }\n      }\n    },\n    \"base64\": {\n      \"description\": \"Bytes, as base64.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 200000,\n      \"pattern\": \"^[A-Za-z0-9+/]+={0,2}$\"\n    },\n    \"base_commit\": {\n      \"description\": \"A base branch at a commit, which a take merges into a branch that follows it.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"branch\",\n        \"revision\"\n      ],\n      \"properties\": {\n        \"branch\": {\n          \"$ref\": \"#/$defs/branch\",\n          \"description\": \"The base branch, which the branch follows.\"\n        },\n        \"revision\": {\n          \"$ref\": \"#/$defs/revision\",\n          \"description\": \"The commit of the base branch that is merged into the branch.\"\n        }\n      }\n    },\n    \"base_commit_or_none\": {\n      \"description\": \"A base branch at a commit, which a take merges into a branch that follows it. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"branch\",\n        \"revision\"\n      ],\n      \"properties\": {\n        \"branch\": {\n          \"$ref\": \"#/$defs/branch\",\n          \"description\": \"The base branch, which the branch follows.\"\n        },\n        \"revision\": {\n          \"$ref\": \"#/$defs/revision\",\n          \"description\": \"The commit of the base branch that is merged into the branch.\"\n        }\n      }\n    },\n    \"bool\": {\n      \"description\": \"True or false.\",\n      \"type\": \"boolean\"\n    },\n    \"branch\": {\n      \"description\": \"A branch, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 255,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"branch_or_none\": {\n      \"description\": \"A branch, by its name in git. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 255,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"change\": {\n      \"description\": \"One named change.\",\n      \"oneOf\": [\n        {\n          \"description\": \"Work was submitted to the branch. Reads: numbers, work. Becomes the last event of: numbers, work, the submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"submission\",\n            \"head\",\n            \"work\",\n            \"agent\",\n            \"from_head\",\n            \"host\",\n            \"subject\",\n            \"submitted_at\",\n            \"attempt\",\n            \"after\",\n            \"priority\",\n            \"group\",\n            \"drive\",\n            \"promotion_policy\",\n            \"takes\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Submitted\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"head\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that was submitted.\"\n            },\n            \"work\": {\n              \"$ref\": \"#/$defs/work\",\n              \"description\": \"The work, as its driver names it.\"\n            },\n            \"agent\": {\n              \"$ref\": \"#/$defs/agent\",\n              \"description\": \"The agent that submitted it.\"\n            },\n            \"from_head\": {\n              \"$ref\": \"#/$defs/branch_or_none\",\n              \"description\": \"The branch that a pull request was opened from, or null for work that no pull request holds.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"subject\": {\n              \"$ref\": \"#/$defs/title_or_none\",\n              \"description\": \"The submitter's words for what lands, or null.\"\n            },\n            \"submitted_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When it was submitted.\"\n            },\n            \"attempt\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many times its work was submitted to the branch, this time counted.\"\n            },\n            \"after\": {\n              \"description\": \"The submissions that it lands after.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/submission\"\n              },\n              \"maxItems\": 100\n            },\n            \"priority\": {\n              \"$ref\": \"#/$defs/priority\",\n              \"description\": \"Its priority.\"\n            },\n            \"group\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The group of submissions that it was submitted in, or null.\"\n            },\n            \"drive\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The drive that its work belongs to, as its submit named it, or null.\"\n            },\n            \"promotion_policy\": {\n              \"$ref\": \"#/$defs/promotion_policy\",\n              \"description\": \"The promotion policy that its caller named. It is no approval.\"\n            },\n            \"takes\": {\n              \"$ref\": \"#/$defs/base_commit_or_none\",\n              \"description\": \"The base branch and its commit, where sluice itself submitted the merge of a landing on the base into this branch, or null for every other work.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A submission was withdrawn. A resubmission holds this change and Submitted in one event. Reads: the submission, work. Becomes the last event of: the submission, each work read.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"submission\",\n            \"by\",\n            \"handed_over_to\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Withdrawn\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"by\": {\n              \"$ref\": \"#/$defs/agent\",\n              \"description\": \"Who did it.\"\n            },\n            \"handed_over_to\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The computer that the branch's intake was handed to, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The order of a submission was changed. Reads: the submission. Becomes the last event of: the submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"submission\",\n            \"after\",\n            \"priority\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Amended\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"after\": {\n              \"description\": \"The submissions that it lands after.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/submission\"\n              },\n              \"maxItems\": 100\n            },\n            \"priority\": {\n              \"$ref\": \"#/$defs/priority\",\n              \"description\": \"Its priority.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A submission does not merge onto the branch. Reads: queue, the submission. Becomes the last event of: queue, the submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"submission\",\n            \"on\",\n            \"paths\",\n            \"paths_left_out\",\n            \"with\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Conflicted\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"on\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the branch that it was formed on.\"\n            },\n            \"paths\": {\n              \"description\": \"The first paths that conflict.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/path\"\n              },\n              \"maxItems\": 50\n            },\n            \"paths_left_out\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many more paths conflict.\"\n            },\n            \"with\": {\n              \"description\": \"The submissions that it conflicts with.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/submission\"\n              },\n              \"maxItems\": 100\n            }\n          }\n        },\n        {\n          \"description\": \"Submissions were combined for a test. The runs of one combination hold 200 checks together at most. Reads: queue, each submission. Becomes the last event of: queue, each submission, the combination, each run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"combination\",\n            \"on\",\n            \"revision\",\n            \"submissions\",\n            \"every_check\",\n            \"runs\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Combined\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The combination, by its id.\"\n            },\n            \"on\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the branch that it was formed on.\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the combination.\"\n            },\n            \"submissions\": {\n              \"description\": \"The submissions, in order.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/submission\"\n              },\n              \"maxItems\": 100\n            },\n            \"every_check\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"No verdict covers the commit that it was formed on, so every required check has to run.\"\n            },\n            \"runs\": {\n              \"description\": \"Its runs.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/planned_run\"\n              },\n              \"maxItems\": 16\n            }\n          }\n        },\n        {\n          \"description\": \"A combination is tested no more, and lands nothing. Reads: queue, the combination, each run. Becomes the last event of: queue, the combination, each run read.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"combination\",\n            \"why\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"CombinationDropped\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The combination, by its id.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why it is dropped.\"\n            }\n          }\n        },\n        {\n          \"description\": \"One more run of a combination, or of an ask for checks, is to be done. Reads: the combination. Becomes the last event of: the combination, the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"combination\",\n            \"system\",\n            \"checks\",\n            \"follows\",\n            \"no_replay\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunOpened\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The combination, by its id, or null for a run of an ask for checks.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system, by the name that the policy gives it, or null for any system.\"\n            },\n            \"checks\": {\n              \"description\": \"The checks.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/check\"\n              },\n              \"maxItems\": 200\n            },\n            \"follows\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The run that this one follows, or null.\"\n            },\n            \"no_replay\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"The checks run again, and no result is replayed.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A computer or a pool's job took a run. Reads: the run, its claim. Becomes the last event of: the run, its claim.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"by\",\n            \"place\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunClaimed\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"by\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, or the job of a pool as pool/<pool>/<n>.\"\n            },\n            \"place\": {\n              \"$ref\": \"#/$defs/ref_or_none\",\n              \"description\": \"The place that the run has, by its name, or null for a pool's job.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The job of a pool was asked for a run. Reads: the run. Becomes the last event of: the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"pool\",\n            \"dispatched_at\",\n            \"unanswered\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunDispatched\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"pool\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The pool, by its name.\"\n            },\n            \"dispatched_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When the job was asked for.\"\n            },\n            \"unanswered\": {\n              \"$ref\": \"#/$defs/words_or_none\",\n              \"description\": \"The forge's words, where its answer to the dispatch could not be read, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The checks of a run started. Reads: the run. Becomes the last event of: the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"handle\",\n            \"started_at\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunStarted\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"handle\": {\n              \"$ref\": \"#/$defs/ref\",\n              \"description\": \"The name of the checks that were started.\"\n            },\n            \"started_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When the checks began, as the pool's job says it, else when it was decided.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A run ended. The event holds the results of the run and its signed result too, and reads the run's claim alone, so only a lapse or another claim passes it over. A combination's checks that end with no run opened end under the id of the combination with `/dropped` or `/settings` behind it. The output is one JSON object: what the run printed, and what each failed check printed, by its name. Reads: the run's claim. Becomes the last event of: the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"outcomes\",\n            \"timed_out\",\n            \"why\",\n            \"untaken\",\n            \"never_cached\",\n            \"kept_out\",\n            \"detail\",\n            \"output\",\n            \"page\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunEnded\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"outcomes\": {\n              \"description\": \"Each check that the run was given, with its outcome. A tag stands as one of them, and beside it each of its tasks that failed or has no result.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/check_end\"\n              },\n              \"maxItems\": 200\n            },\n            \"timed_out\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"Its time limit ended it.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words_or_none\",\n              \"description\": \"Why it ended with checks undecided, or null.\"\n            },\n            \"untaken\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"No computer that can take it was there before the time limit.\"\n            },\n            \"never_cached\": {\n              \"description\": \"The checks whose results the runner never keeps.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/check\"\n              },\n              \"maxItems\": 200\n            },\n            \"kept_out\": {\n              \"description\": \"The required checks that the runner leaves out.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/check\"\n              },\n              \"maxItems\": 200\n            },\n            \"detail\": {\n              \"$ref\": \"#/$defs/detail_or_none\",\n              \"description\": \"What the runner said of the whole run, which no verdict reads, or null.\"\n            },\n            \"output\": {\n              \"$ref\": \"#/$defs/file_or_none\",\n              \"description\": \"What a failed run printed, or null.\"\n            },\n            \"page\": {\n              \"$ref\": \"#/$defs/address_or_none\",\n              \"description\": \"The page of the pool's job, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A run ended with checks not run, and judged nothing. Reads: the run. Becomes the last event of: the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"host\",\n            \"system\",\n            \"not_run\",\n            \"counts\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunLost\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer that lost it.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system that it ran on, or null where the policy names none.\"\n            },\n            \"not_run\": {\n              \"description\": \"Each check that it left not run.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/not_run\"\n              },\n              \"maxItems\": 200\n            },\n            \"counts\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"It counts toward the runs in a row with no outcome. False only where the run never began.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A claim of a run lapsed, since its holder showed no sign of life. Reads: the run's claim. Becomes the last event of: the run's claim.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"host\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ClaimLapsed\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer whose claim lapsed.\"\n            }\n          }\n        },\n        {\n          \"description\": \"Nothing of a run is left to do. Reads: the run. Becomes the last event of: the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunClosed\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            }\n          }\n        },\n        {\n          \"description\": \"No computer and no pool can take a run. Reads: the run. Becomes the last event of: the run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"why\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunUnplaceable\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A computer turned a run down for what the computer lacks. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"host\",\n            \"why\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"RunDeclined\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What it lacks.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A check has a result. It stands in the event that ends the run, or, where the run has more than 200 results, in one before it. Reads: the run's claim. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"check\",\n            \"key\",\n            \"outcome\",\n            \"kind\",\n            \"host\",\n            \"executor\",\n            \"combination\",\n            \"system\",\n            \"signer\",\n            \"took_ms\",\n            \"attempts\",\n            \"tests\",\n            \"figures\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ResultRecorded\"\n            },\n            \"check\": {\n              \"$ref\": \"#/$defs/check\",\n              \"description\": \"The check.\"\n            },\n            \"key\": {\n              \"$ref\": \"#/$defs/key\",\n              \"description\": \"The check's key.\"\n            },\n            \"outcome\": {\n              \"$ref\": \"#/$defs/outcome\",\n              \"description\": \"The check's result.\"\n            },\n            \"kind\": {\n              \"$ref\": \"#/$defs/result_kind\",\n              \"description\": \"Whether it ran or was replayed.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The computer that ran the check, or null for a replay.\"\n            },\n            \"executor\": {\n              \"$ref\": \"#/$defs/executor_or_none\",\n              \"description\": \"What the executor held the run to, or null for a replay.\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The combination, by its id, or null for a run of an ask for checks.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system that it ran on, or null where the policy names none.\"\n            },\n            \"signer\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The signer, by the name that the policy gives it, or null where nobody signed.\"\n            },\n            \"took_ms\": {\n              \"$ref\": \"#/$defs/count_or_none\",\n              \"description\": \"How long it took, in milliseconds, or null.\"\n            },\n            \"attempts\": {\n              \"$ref\": \"#/$defs/count_or_none\",\n              \"description\": \"How many times the runner tried it, or null.\"\n            },\n            \"tests\": {\n              \"$ref\": \"#/$defs/file_or_none\",\n              \"description\": \"The report of its tests, or null where it has none.\"\n            },\n            \"figures\": {\n              \"$ref\": \"#/$defs/figures_or_none\",\n              \"description\": \"What its processes measured, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The signed result of a run, as a DSSE envelope of an in-toto statement. It stands in the event that ends the run. That of an agent's own run stands beside its SessionChecked, and reads nothing. Reads: the run's claim. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"run\",\n            \"revision\",\n            \"combination\",\n            \"system\",\n            \"signer\",\n            \"payload\",\n            \"payload_type\",\n            \"signatures\",\n            \"bundle\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ResultSigned\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The run, by its id, or null for an agent's own run.\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision_or_none\",\n              \"description\": \"The commit of an agent's own run, or null for every other run.\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The combination, by its id, or null for a run of an ask for checks and for an agent's own run.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system that it ran on, or null where the policy names none.\"\n            },\n            \"signer\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The signer, by the name that the policy gives it.\"\n            },\n            \"payload\": {\n              \"$ref\": \"#/$defs/base64\",\n              \"description\": \"The bytes of the statement, as base64.\"\n            },\n            \"payload_type\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The type of the payload.\"\n            },\n            \"signatures\": {\n              \"description\": \"The signatures over the payload and its type.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/signature\"\n              },\n              \"maxItems\": 8\n            },\n            \"bundle\": {\n              \"$ref\": \"#/$defs/file_or_none\",\n              \"description\": \"The file in the registry with the whole proof of a result that a workflow signed, or null for a computer's own key.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The checks that an agent's own run ran at a commit, in a worktree that held exactly that commit. More than 200 results go into a second event. Where the branch has signers, it stands in one event with the ResultSigned of exactly its results. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"revision\",\n            \"worktree\",\n            \"host\",\n            \"system\",\n            \"signer\",\n            \"executor\",\n            \"results\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"SessionChecked\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that the checks ran at.\"\n            },\n            \"worktree\": {\n              \"$ref\": \"#/$defs/work_or_none\",\n              \"description\": \"The worktree that they ran in, by its folder's name, or null.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system that they ran on, or null where the policy names none.\"\n            },\n            \"signer\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The signer, by the name that the policy gives it, or null where nobody signed.\"\n            },\n            \"executor\": {\n              \"$ref\": \"#/$defs/executor\",\n              \"description\": \"What the executor held the run to.\"\n            },\n            \"results\": {\n              \"description\": \"Each check that ran, with its result. A replay is never in it.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/session_result\"\n              },\n              \"maxItems\": 200\n            }\n          }\n        },\n        {\n          \"description\": \"A combination has its result. A required check stands in one of failed, unproven, uncounted and quarantined at most. Reads: queue, the combination, each run, each submission. Becomes the last event of: queue, the combination, each run read, each submission read.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"combination\",\n            \"result\",\n            \"failed\",\n            \"unsigned\",\n            \"unproven\",\n            \"uncounted\",\n            \"quarantined\",\n            \"quarantine_unread\",\n            \"window\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Judged\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The combination, by its id.\"\n            },\n            \"result\": {\n              \"$ref\": \"#/$defs/combination_result\",\n              \"description\": \"The result.\"\n            },\n            \"failed\": {\n              \"description\": \"The required checks that failed, or that have no result.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/failed_check\"\n              },\n              \"maxItems\": 200\n            },\n            \"unsigned\": {\n              \"description\": \"The checks that no signed result bears out.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/check\"\n              },\n              \"maxItems\": 200\n            },\n            \"unproven\": {\n              \"description\": \"The replays that no counted pass proves.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/unproven\"\n              },\n              \"maxItems\": 200\n            },\n            \"uncounted\": {\n              \"description\": \"The checks whose results the gate does not count.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/uncounted\"\n              },\n              \"maxItems\": 200\n            },\n            \"quarantined\": {\n              \"description\": \"The checks that pass because each test that failed is in quarantine.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/quarantined\"\n              },\n              \"maxItems\": 200\n            },\n            \"quarantine_unread\": {\n              \"$ref\": \"#/$defs/words_or_none\",\n              \"description\": \"Why the list of tests in quarantine could not be read, or null.\"\n            },\n            \"window\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many combinations the branch may test at once.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A submission is the cause of a combination's failure, and goes back to its submitter. Reads: queue, the submission. Becomes the last event of: queue, the submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"submission\",\n            \"combination\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Blamed\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The combination, by its id.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A landing was decided, before the branch moves. Reads: queue, lead, each submission. Becomes the last event of: queue, each submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"from\",\n            \"to\",\n            \"commits\",\n            \"beside\",\n            \"covering\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"LandingStarted\"\n            },\n            \"from\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that it moves from.\"\n            },\n            \"to\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that it moves to.\"\n            },\n            \"commits\": {\n              \"description\": \"The landing commits, in order.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/commit\"\n              },\n              \"maxItems\": 100\n            },\n            \"beside\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"It lands beside the queue, with no check run.\"\n            },\n            \"covering\": {\n              \"$ref\": \"#/$defs/covering_or_none\",\n              \"description\": \"The verdict that covers the commit that it lands on, for a landing beside the queue, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The remote refused the push of a landing. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"words\",\n            \"at\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"LandingRefused\"\n            },\n            \"words\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What was said.\"\n            },\n            \"at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A landing that was decided is not made. Reads: queue, each submission. Becomes the last event of: queue, each submission read.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"why\",\n            \"found\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"LandingDropped\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why it is not made.\"\n            },\n            \"found\": {\n              \"$ref\": \"#/$defs/revision_or_none\",\n              \"description\": \"The commit that the branch was found at, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"Work is on the branch, as the branch in Git holds it. Reads: queue. Becomes the last event of: queue, each submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"commits\",\n            \"how\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"Landed\"\n            },\n            \"commits\": {\n              \"description\": \"The landing commits, in order.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/commit\"\n              },\n              \"maxItems\": 100\n            },\n            \"how\": {\n              \"$ref\": \"#/$defs/landed_how\",\n              \"description\": \"How it landed.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The branch moved by a push that sluice did not make. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"from\",\n            \"to\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"BranchMoved\"\n            },\n            \"from\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that it moves from.\"\n            },\n            \"to\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that it moves to.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The branch was made from another. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"made_from\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"BranchCreated\"\n            },\n            \"made_from\": {\n              \"$ref\": \"#/$defs/branch\",\n              \"description\": \"The branch that it was made from.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The branch of an ended group was moved aside in Git with each commit on it, so that a new branch can take its name. It ends the queue that the branch had. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"ref\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"BranchSetAside\"\n            },\n            \"ref\": {\n              \"$ref\": \"#/$defs/ref\",\n              \"description\": \"The ref where the old branch now stands.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The branch was read at a commit that lacks a landing that it must hold, so nothing lands on it. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"read\",\n            \"lacks\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"BranchHeld\"\n            },\n            \"read\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that the branch was read at.\"\n            },\n            \"lacks\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the landing that is missing.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A person accepted the branch at a commit that lacks a landing. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"revision\",\n            \"lacked\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"BranchAccepted\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that was accepted.\"\n            },\n            \"lacked\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the landing that it lacks.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The branch waits on a check, since its key or the branch's own settings name a file that is not there. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"check\",\n            \"of\",\n            \"file\",\n            \"why\",\n            \"combination\",\n            \"revision\",\n            \"submissions\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"KeyHeld\"\n            },\n            \"check\": {\n              \"$ref\": \"#/$defs/check\",\n              \"description\": \"The check.\"\n            },\n            \"of\": {\n              \"$ref\": \"#/$defs/hold_of\",\n              \"description\": \"What lacks the file: the check's key, or the branch's own settings.\"\n            },\n            \"file\": {\n              \"$ref\": \"#/$defs/path\",\n              \"description\": \"The file that is not there.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why.\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The combination that was refused, by its id, or null where none was formed.\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the branch that the combination was formed on.\"\n            },\n            \"submissions\": {\n              \"description\": \"The submissions that wait.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/submission\"\n              },\n              \"maxItems\": 100\n            }\n          }\n        },\n        {\n          \"description\": \"The branch waits no more on the file that a check's key or the branch's own settings lacked. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"check\",\n            \"of\",\n            \"revision\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"KeyHoldEnded\"\n            },\n            \"check\": {\n              \"$ref\": \"#/$defs/check\",\n              \"description\": \"The check.\"\n            },\n            \"of\": {\n              \"$ref\": \"#/$defs/hold_of\",\n              \"description\": \"What lacked the file: the check's key, or the branch's own settings.\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the branch at which it ended.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A computer took the lead of the branch. Reads: lead, queue. Becomes the last event of: lead, queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"client\",\n            \"from\",\n            \"take\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"LeadTaken\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer that took the lead.\"\n            },\n            \"client\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The client id of the computer's copy of the store.\"\n            },\n            \"from\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The computer that led the branch before, or null where none did.\"\n            },\n            \"take\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many times the lead of the branch was taken, this time counted.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The computer that leads the branch keeps the lead. Reads: lead. Becomes the last event of: lead.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"LeadKept\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            }\n          }\n        },\n        {\n          \"description\": \"Places are to be released. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"places\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ReleaseDecided\"\n            },\n            \"places\": {\n              \"description\": \"The places, by their names.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/ref\"\n              },\n              \"maxItems\": 100\n            }\n          }\n        },\n        {\n          \"description\": \"A place was released. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"place\",\n            \"worktree\",\n            \"ran\",\n            \"failed\",\n            \"forced\",\n            \"gone\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"PlaceReleased\"\n            },\n            \"place\": {\n              \"$ref\": \"#/$defs/ref\",\n              \"description\": \"The place that sluice made, by its name.\"\n            },\n            \"worktree\": {\n              \"$ref\": \"#/$defs/work_or_none\",\n              \"description\": \"The work that the place was made for, or null.\"\n            },\n            \"ran\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"A release command was run.\"\n            },\n            \"failed\": {\n              \"$ref\": \"#/$defs/words_or_none\",\n              \"description\": \"How the release failed, or null.\"\n            },\n            \"forced\": {\n              \"$ref\": \"#/$defs/words_or_none\",\n              \"description\": \"What failed last, where a person had the place freed in spite of it, or null.\"\n            },\n            \"gone\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"The folder of the working copy was already gone when its release ran.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The release of a place failed. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"place\",\n            \"host\",\n            \"failed\",\n            \"tries\",\n            \"stopped\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ReleaseFailed\"\n            },\n            \"place\": {\n              \"$ref\": \"#/$defs/ref\",\n              \"description\": \"The place that sluice made, by its name.\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"failed\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What failed.\"\n            },\n            \"tries\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many times it was tried.\"\n            },\n            \"stopped\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"It is tried no more.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A computer's copy of the branch was left behind a landing. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"holds\",\n            \"lacks\",\n            \"why\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"CopyBehind\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"holds\": {\n              \"$ref\": \"#/$defs/revision_or_none\",\n              \"description\": \"The commit that the copy holds, or null.\"\n            },\n            \"lacks\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit of the landing that is missing.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why the copy could not be moved.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A computer's copy of the branch is level again. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"holds\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"CopyLevelled\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"holds\": {\n              \"$ref\": \"#/$defs/revision_or_none\",\n              \"description\": \"The commit that the copy holds, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The protection of a branch refused a write. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"ref\",\n            \"command\",\n            \"from\",\n            \"to\",\n            \"times\",\n            \"first_at\",\n            \"last_at\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"WriteRefused\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"ref\": {\n              \"$ref\": \"#/$defs/ref\",\n              \"description\": \"The ref.\"\n            },\n            \"command\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"The command that tried it.\"\n            },\n            \"from\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that the ref held.\"\n            },\n            \"to\": {\n              \"$ref\": \"#/$defs/revision_or_none\",\n              \"description\": \"The commit that the write would have set, or null for a deletion.\"\n            },\n            \"times\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many writes were refused.\"\n            },\n            \"first_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When the first one was refused.\"\n            },\n            \"last_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When the last one was refused.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The protection of a branch refuses a write no more. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"ref\",\n            \"command\",\n            \"from\",\n            \"to\",\n            \"times\",\n            \"first_at\",\n            \"last_at\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"WriteRefusalEnded\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"ref\": {\n              \"$ref\": \"#/$defs/ref\",\n              \"description\": \"The ref.\"\n            },\n            \"command\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"The command that tried it.\"\n            },\n            \"from\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that the ref held.\"\n            },\n            \"to\": {\n              \"$ref\": \"#/$defs/revision_or_none\",\n              \"description\": \"The commit that the write would have set, or null for a deletion.\"\n            },\n            \"times\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many writes were refused.\"\n            },\n            \"first_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When the first one was refused.\"\n            },\n            \"last_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"When the last one was refused.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The runs of a computer kept no proof of their passes. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"why\",\n            \"since_at\",\n            \"runs\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ProofMissing\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why.\"\n            },\n            \"since_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"Since when.\"\n            },\n            \"runs\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many of its runs it touched.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The runs of a computer keep proof of their passes again. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"why\",\n            \"since_at\",\n            \"runs\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ProofKept\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why.\"\n            },\n            \"since_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"Since when.\"\n            },\n            \"runs\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many of its runs it touched.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The runs of a computer could not start. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"system\",\n            \"step\",\n            \"words\",\n            \"since_at\",\n            \"runs\",\n            \"asked\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"StartFailed\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system whose runs could not start, or null where the policy names none.\"\n            },\n            \"step\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The step that failed.\"\n            },\n            \"words\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What was said.\"\n            },\n            \"since_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"Since when.\"\n            },\n            \"runs\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many of its runs could not start.\"\n            },\n            \"asked\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"They were runs of an ask for checks.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The runs of a computer start again. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"system\",\n            \"step\",\n            \"words\",\n            \"since_at\",\n            \"runs\",\n            \"asked\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"StartedAgain\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system whose runs could not start, or null where the policy names none.\"\n            },\n            \"step\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The step that failed.\"\n            },\n            \"words\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What was said.\"\n            },\n            \"since_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"Since when.\"\n            },\n            \"runs\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many of its runs could not start.\"\n            },\n            \"asked\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"They were runs of an ask for checks.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A remote refused a read. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"remote\",\n            \"asked\",\n            \"said\",\n            \"of\",\n            \"since_at\",\n            \"rounds\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ReadRefused\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"remote\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The remote or the pool that was asked.\"\n            },\n            \"asked\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What was asked.\"\n            },\n            \"said\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What the remote said.\"\n            },\n            \"of\": {\n              \"$ref\": \"#/$defs/read_of\",\n              \"description\": \"What could not be read.\"\n            },\n            \"since_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"Since when.\"\n            },\n            \"rounds\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many rounds it was refused.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A remote answers a read again. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"remote\",\n            \"asked\",\n            \"said\",\n            \"of\",\n            \"since_at\",\n            \"rounds\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ReadAgain\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"remote\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The remote or the pool that was asked.\"\n            },\n            \"asked\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What was asked.\"\n            },\n            \"said\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"What the remote said.\"\n            },\n            \"of\": {\n              \"$ref\": \"#/$defs/read_of\",\n              \"description\": \"What could not be read.\"\n            },\n            \"since_at\": {\n              \"$ref\": \"#/$defs/time\",\n              \"description\": \"Since when.\"\n            },\n            \"rounds\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many rounds it was refused.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A sign of life of a computer: what it can run, what it holds and what room it has. Its event has no branch. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"host\",\n            \"signer\",\n            \"system\",\n            \"systems\",\n            \"held\",\n            \"bound\",\n            \"drained\",\n            \"allocation\",\n            \"holds\",\n            \"share\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"HostAlive\"\n            },\n            \"host\": {\n              \"$ref\": \"#/$defs/name\",\n              \"description\": \"The computer, by the name that its peers know it by.\"\n            },\n            \"signer\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The signer that its results are signed by, or null.\"\n            },\n            \"system\": {\n              \"$ref\": \"#/$defs/name_or_none\",\n              \"description\": \"The system that it is, or null where the policy names none.\"\n            },\n            \"systems\": {\n              \"description\": \"The systems that it can run.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/name\"\n              },\n              \"maxItems\": 32\n            },\n            \"held\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many runs it holds.\"\n            },\n            \"bound\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many runs it may hold at once.\"\n            },\n            \"drained\": {\n              \"$ref\": \"#/$defs/bool\",\n              \"description\": \"It takes no new run.\"\n            },\n            \"allocation\": {\n              \"$ref\": \"#/$defs/room\",\n              \"description\": \"The cores and the memory that sluice may use.\"\n            },\n            \"holds\": {\n              \"$ref\": \"#/$defs/room\",\n              \"description\": \"The cores and the memory that its runs hold.\"\n            },\n            \"share\": {\n              \"$ref\": \"#/$defs/count\",\n              \"description\": \"How many cores are an even share of a run.\"\n            }\n          }\n        },\n        {\n          \"description\": \"Checks were asked for at a commit that is on the branch. The runs of one ask hold 200 checks together at most. Reads: queue. Becomes the last event of: queue, each run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"ask\",\n            \"revision\",\n            \"checks\",\n            \"runs\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ChecksAsked\"\n            },\n            \"ask\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The ask, by its id.\"\n            },\n            \"revision\": {\n              \"$ref\": \"#/$defs/revision\",\n              \"description\": \"The commit that the checks are asked at.\"\n            },\n            \"checks\": {\n              \"description\": \"What was asked for.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/asked_check\"\n              },\n              \"maxItems\": 20\n            },\n            \"runs\": {\n              \"description\": \"The runs.\",\n              \"type\": \"array\",\n              \"items\": {\n                \"$ref\": \"#/$defs/planned_run\"\n              },\n              \"maxItems\": 16\n            }\n          }\n        },\n        {\n          \"description\": \"An ask for checks cannot be run. Reads: queue. Becomes the last event of: queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"ask\",\n            \"error\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"AskFailed\"\n            },\n            \"ask\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The ask, by its id.\"\n            },\n            \"error\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why.\"\n            }\n          }\n        },\n        {\n          \"description\": \"An act outside the queue is to begin. Reads: lead. Becomes the last event of: the act.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"act\",\n            \"kind\",\n            \"target\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ActStarted\"\n            },\n            \"act\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The act, by its id. An act that is tried again has a new id.\"\n            },\n            \"kind\": {\n              \"$ref\": \"#/$defs/act_kind\",\n              \"description\": \"What the act does.\"\n            },\n            \"target\": {\n              \"$ref\": \"#/$defs/target\",\n              \"description\": \"What it acts on: a ref, a pull request or a run. It is whole, since the lead looks at it before it repeats an act that has no recorded end.\"\n            }\n          }\n        },\n        {\n          \"description\": \"An act outside the queue ended. Reads: the act. Becomes the last event of: the act.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"act\",\n            \"outcome\",\n            \"why\",\n            \"forge_id\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"ActEnded\"\n            },\n            \"act\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The act, by its id. An act that is tried again has a new id.\"\n            },\n            \"outcome\": {\n              \"$ref\": \"#/$defs/act_result\",\n              \"description\": \"How it ended. An act whose end is unknown may have happened, and nothing could tell. It is not begun again.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words_or_none\",\n              \"description\": \"Why, where it was not done, or null.\"\n            },\n            \"forge_id\": {\n              \"$ref\": \"#/$defs/id_or_none\",\n              \"description\": \"The id that the forge gave it, or null.\"\n            }\n          }\n        },\n        {\n          \"description\": \"An outcome of a submission could not be delivered. Reads: none. Becomes the last event of: none.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"change\",\n            \"submission\",\n            \"key\",\n            \"why\"\n          ],\n          \"properties\": {\n            \"change\": {\n              \"const\": \"OutcomeNotDelivered\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"key\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The notification of the outcome, as <n>:<outcome>.\"\n            },\n            \"why\": {\n              \"$ref\": \"#/$defs/words\",\n              \"description\": \"Why.\"\n            }\n          }\n        }\n      ]\n    },\n    \"check\": {\n      \"description\": \"A check or a task, by the name that the branch's gate gives it.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 128,\n      \"pattern\": \"^[^\\\\r\\\\n]+$\"\n    },\n    \"check_end\": {\n      \"description\": \"One check's outcome at a run's end.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"check\",\n        \"outcome\",\n        \"why\",\n        \"failed_by\",\n        \"failed_by_left_out\"\n      ],\n      \"properties\": {\n        \"check\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"outcome\": {\n          \"$ref\": \"#/$defs/end_outcome\",\n          \"description\": \"The outcome.\"\n        },\n        \"why\": {\n          \"$ref\": \"#/$defs/short_words_or_none\",\n          \"description\": \"Why, where the check has no result, or null.\"\n        },\n        \"failed_by\": {\n          \"$ref\": \"#/$defs/check_or_none\",\n          \"description\": \"The first task that it depends on and that failed, or null.\"\n        },\n        \"failed_by_left_out\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many more of the tasks that it depends on failed.\"\n        }\n      }\n    },\n    \"check_or_none\": {\n      \"description\": \"A check or a task, by the name that the branch's gate gives it. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 128,\n      \"pattern\": \"^[^\\\\r\\\\n]+$\"\n    },\n    \"combination_result\": {\n      \"description\": \"A combination's result.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"passed\",\n        \"failed\",\n        \"timed out\",\n        \"not passed\"\n      ]\n    },\n    \"commit\": {\n      \"description\": \"One landing commit.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"submission\",\n        \"commit\",\n        \"tested\"\n      ],\n      \"properties\": {\n        \"submission\": {\n          \"$ref\": \"#/$defs/submission\",\n          \"description\": \"The submission that it lands.\"\n        },\n        \"commit\": {\n          \"$ref\": \"#/$defs/revision\",\n          \"description\": \"The landing commit.\"\n        },\n        \"tested\": {\n          \"$ref\": \"#/$defs/id_or_none\",\n          \"description\": \"The combination whose verdict it landed on, or null.\"\n        }\n      }\n    },\n    \"count\": {\n      \"description\": \"A whole number from 0.\",\n      \"type\": \"integer\",\n      \"minimum\": 0,\n      \"maximum\": 9007199254740991\n    },\n    \"count_or_none\": {\n      \"description\": \"A whole number from 0. Or null.\",\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"minimum\": 0,\n      \"maximum\": 9007199254740991\n    },\n    \"covering\": {\n      \"description\": \"The verdict that covers the revision that work lands on beside the queue.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"revision\",\n        \"result\",\n        \"ran\",\n        \"replayed\"\n      ],\n      \"properties\": {\n        \"revision\": {\n          \"$ref\": \"#/$defs/revision\",\n          \"description\": \"The commit of the branch whose landing named it.\"\n        },\n        \"result\": {\n          \"$ref\": \"#/$defs/combination_result\",\n          \"description\": \"The result.\"\n        },\n        \"ran\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many checks ran.\"\n        },\n        \"replayed\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many checks were replayed.\"\n        }\n      }\n    },\n    \"covering_or_none\": {\n      \"description\": \"The verdict that covers the revision that work lands on beside the queue. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"revision\",\n        \"result\",\n        \"ran\",\n        \"replayed\"\n      ],\n      \"properties\": {\n        \"revision\": {\n          \"$ref\": \"#/$defs/revision\",\n          \"description\": \"The commit of the branch whose landing named it.\"\n        },\n        \"result\": {\n          \"$ref\": \"#/$defs/combination_result\",\n          \"description\": \"The result.\"\n        },\n        \"ran\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many checks ran.\"\n        },\n        \"replayed\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many checks were replayed.\"\n        }\n      }\n    },\n    \"detail\": {\n      \"description\": \"What the runner said of the whole run.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"took_ms\",\n        \"estimate_ms\",\n        \"changed\",\n        \"changed_left_out\"\n      ],\n      \"properties\": {\n        \"took_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"How long it took, in milliseconds, or null.\"\n        },\n        \"estimate_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"How long the runner estimates for the run with nothing replayed, in milliseconds, or null.\"\n        },\n        \"changed\": {\n          \"description\": \"The first files that the runner took as changed.\",\n          \"type\": \"array\",\n          \"items\": {\n            \"$ref\": \"#/$defs/path\"\n          },\n          \"maxItems\": 50\n        },\n        \"changed_left_out\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many more files the runner took as changed.\"\n        }\n      }\n    },\n    \"detail_or_none\": {\n      \"description\": \"What the runner said of the whole run. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"took_ms\",\n        \"estimate_ms\",\n        \"changed\",\n        \"changed_left_out\"\n      ],\n      \"properties\": {\n        \"took_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"How long it took, in milliseconds, or null.\"\n        },\n        \"estimate_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"How long the runner estimates for the run with nothing replayed, in milliseconds, or null.\"\n        },\n        \"changed\": {\n          \"description\": \"The first files that the runner took as changed.\",\n          \"type\": \"array\",\n          \"items\": {\n            \"$ref\": \"#/$defs/path\"\n          },\n          \"maxItems\": 50\n        },\n        \"changed_left_out\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many more files the runner took as changed.\"\n        }\n      }\n    },\n    \"digest\": {\n      \"description\": \"The SHA-256 of a file, as 64 hexadecimal digits.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{64}$\"\n    },\n    \"end_outcome\": {\n      \"description\": \"A check's outcome at a run's end.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"passed\",\n        \"failed\",\n        \"unproven\",\n        \"none\"\n      ]\n    },\n    \"event_id\": {\n      \"description\": \"An event's own id, a UUID in lower case that its writer makes.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"event_id_or_none\": {\n      \"description\": \"An event's own id, a UUID in lower case that its writer makes. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"executor\": {\n      \"description\": \"What the executor held the run to.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"kind\",\n        \"confined\",\n        \"processors\",\n        \"memory_bytes\",\n        \"network\",\n        \"docker\",\n        \"grant\"\n      ],\n      \"properties\": {\n        \"kind\": {\n          \"$ref\": \"#/$defs/executor_kind\",\n          \"description\": \"The executor's profile.\"\n        },\n        \"confined\": {\n          \"$ref\": \"#/$defs/bool\",\n          \"description\": \"No session could reach the run's place or what it wrote.\"\n        },\n        \"processors\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The processors that it could use, or null for no limit.\"\n        },\n        \"memory_bytes\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The memory that it could use, in bytes, or null for no limit.\"\n        },\n        \"network\": {\n          \"$ref\": \"#/$defs/network_or_none\",\n          \"description\": \"The network that it could reach, or null where nothing held it.\"\n        },\n        \"docker\": {\n          \"$ref\": \"#/$defs/bool\",\n          \"description\": \"The run could reach the computer's container engine.\"\n        },\n        \"grant\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"What the run could reach, as one word that results are weighed under, or null.\"\n        }\n      }\n    },\n    \"executor_kind\": {\n      \"description\": \"The executor's profile.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"open\",\n        \"sandbox\",\n        \"container\"\n      ]\n    },\n    \"executor_or_none\": {\n      \"description\": \"What the executor held the run to. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"kind\",\n        \"confined\",\n        \"processors\",\n        \"memory_bytes\",\n        \"network\",\n        \"docker\",\n        \"grant\"\n      ],\n      \"properties\": {\n        \"kind\": {\n          \"$ref\": \"#/$defs/executor_kind\",\n          \"description\": \"The executor's profile.\"\n        },\n        \"confined\": {\n          \"$ref\": \"#/$defs/bool\",\n          \"description\": \"No session could reach the run's place or what it wrote.\"\n        },\n        \"processors\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The processors that it could use, or null for no limit.\"\n        },\n        \"memory_bytes\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The memory that it could use, in bytes, or null for no limit.\"\n        },\n        \"network\": {\n          \"$ref\": \"#/$defs/network_or_none\",\n          \"description\": \"The network that it could reach, or null where nothing held it.\"\n        },\n        \"docker\": {\n          \"$ref\": \"#/$defs/bool\",\n          \"description\": \"The run could reach the computer's container engine.\"\n        },\n        \"grant\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"What the run could reach, as one word that results are weighed under, or null.\"\n        }\n      }\n    },\n    \"failed_check\": {\n      \"description\": \"A required check that failed, or that has no result.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"task\",\n        \"hash\",\n        \"system\",\n        \"not_run\",\n        \"failed_by\",\n        \"failed_by_left_out\",\n        \"unsigned\",\n        \"unsigned_pass\",\n        \"flaky\"\n      ],\n      \"properties\": {\n        \"task\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"hash\": {\n          \"$ref\": \"#/$defs/key_or_none\",\n          \"description\": \"The check's key, or null where no run gave it one.\"\n        },\n        \"system\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The system that it failed on, or null.\"\n        },\n        \"not_run\": {\n          \"$ref\": \"#/$defs/short_words_or_none\",\n          \"description\": \"Why it could not run, or null.\"\n        },\n        \"failed_by\": {\n          \"description\": \"The first tasks that it depends on and that failed. Each is in the list of failed checks too.\",\n          \"type\": \"array\",\n          \"items\": {\n            \"$ref\": \"#/$defs/check\"\n          },\n          \"maxItems\": 8\n        },\n        \"failed_by_left_out\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many more of the tasks that it depends on failed.\"\n        },\n        \"unsigned\": {\n          \"$ref\": \"#/$defs/short_words_or_none\",\n          \"description\": \"Why the combination does not bear its key out, or null.\"\n        },\n        \"unsigned_pass\": {\n          \"$ref\": \"#/$defs/short_words_or_none\",\n          \"description\": \"Why no signed result bears out its pass, or null.\"\n        },\n        \"flaky\": {\n          \"$ref\": \"#/$defs/flaky_or_none\",\n          \"description\": \"What its key holds, where that is a pass and a fail, or null.\"\n        }\n      }\n    },\n    \"figures\": {\n      \"description\": \"What the check's processes measured.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"cpu_ms\",\n        \"peak_memory_bytes\",\n        \"unmeasured\",\n        \"run_cpu_ms\",\n        \"run_peak_memory_bytes\"\n      ],\n      \"properties\": {\n        \"cpu_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The CPU time of its processes, in milliseconds, or null.\"\n        },\n        \"peak_memory_bytes\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The most memory that its processes held at once, in bytes, or null.\"\n        },\n        \"unmeasured\": {\n          \"$ref\": \"#/$defs/short_words_or_none\",\n          \"description\": \"Why nothing was measured, or null.\"\n        },\n        \"run_cpu_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The CPU time of the whole run, in milliseconds, where the check has none of its own, or null.\"\n        },\n        \"run_peak_memory_bytes\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The most memory of the whole run, in bytes, where the check has none of its own, or null.\"\n        }\n      }\n    },\n    \"figures_or_none\": {\n      \"description\": \"What the check's processes measured. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"cpu_ms\",\n        \"peak_memory_bytes\",\n        \"unmeasured\",\n        \"run_cpu_ms\",\n        \"run_peak_memory_bytes\"\n      ],\n      \"properties\": {\n        \"cpu_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The CPU time of its processes, in milliseconds, or null.\"\n        },\n        \"peak_memory_bytes\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The most memory that its processes held at once, in bytes, or null.\"\n        },\n        \"unmeasured\": {\n          \"$ref\": \"#/$defs/short_words_or_none\",\n          \"description\": \"Why nothing was measured, or null.\"\n        },\n        \"run_cpu_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The CPU time of the whole run, in milliseconds, where the check has none of its own, or null.\"\n        },\n        \"run_peak_memory_bytes\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"The most memory of the whole run, in bytes, where the check has none of its own, or null.\"\n        }\n      }\n    },\n    \"file\": {\n      \"description\": \"A file by its digest. It is in the drive's registry where host is null, else on that host's disk.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"digest\",\n        \"host\"\n      ],\n      \"properties\": {\n        \"digest\": {\n          \"$ref\": \"#/$defs/digest\",\n          \"description\": \"The file's digest.\"\n        },\n        \"host\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The computer whose disk holds it, or null where the drive's registry holds it.\"\n        }\n      }\n    },\n    \"file_or_none\": {\n      \"description\": \"A file by its digest. It is in the drive's registry where host is null, else on that host's disk. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"digest\",\n        \"host\"\n      ],\n      \"properties\": {\n        \"digest\": {\n          \"$ref\": \"#/$defs/digest\",\n          \"description\": \"The file's digest.\"\n        },\n        \"host\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The computer whose disk holds it, or null where the drive's registry holds it.\"\n        }\n      }\n    },\n    \"flaky\": {\n      \"description\": \"A key that holds a pass and a fail.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"here\",\n        \"at\",\n        \"host\",\n        \"other\"\n      ],\n      \"properties\": {\n        \"here\": {\n          \"$ref\": \"#/$defs/outcome\",\n          \"description\": \"What this run observed.\"\n        },\n        \"at\": {\n          \"$ref\": \"#/$defs/time_or_none\",\n          \"description\": \"When this run's result was recorded, or null.\"\n        },\n        \"host\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The computer that ran it, or null for a replay.\"\n        },\n        \"other\": {\n          \"$ref\": \"#/$defs/other_result\",\n          \"description\": \"The newest result at the key that says otherwise.\"\n        }\n      }\n    },\n    \"flaky_or_none\": {\n      \"description\": \"A key that holds a pass and a fail. Or null.\",\n      \"type\": [\n        \"object\",\n        \"null\"\n      ],\n      \"additionalProperties\": false,\n      \"required\": [\n        \"here\",\n        \"at\",\n        \"host\",\n        \"other\"\n      ],\n      \"properties\": {\n        \"here\": {\n          \"$ref\": \"#/$defs/outcome\",\n          \"description\": \"What this run observed.\"\n        },\n        \"at\": {\n          \"$ref\": \"#/$defs/time_or_none\",\n          \"description\": \"When this run's result was recorded, or null.\"\n        },\n        \"host\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The computer that ran it, or null for a replay.\"\n        },\n        \"other\": {\n          \"$ref\": \"#/$defs/other_result\",\n          \"description\": \"The newest result at the key that says otherwise.\"\n        }\n      }\n    },\n    \"hold_of\": {\n      \"description\": \"What lacks a file that a branch waits on: a check's key, or the branch's own settings.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"key\",\n        \"settings\"\n      ]\n    },\n    \"host_path\": {\n      \"description\": \"A path on this computer, absolute, of 1 to 4096 characters.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 4096,\n      \"pattern\": \"^/\"\n    },\n    \"host_path_or_none\": {\n      \"description\": \"A path on this computer, absolute, of 1 to 4096 characters. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 4096,\n      \"pattern\": \"^/\"\n    },\n    \"id\": {\n      \"description\": \"An id that sluice makes: of a combination, a run, an act, an ask or a store's client.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 64,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"id_or_none\": {\n      \"description\": \"An id that sluice makes: of a combination, a run, an act, an ask or a store's client. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 64,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"key\": {\n      \"description\": \"A check's key: the task runner's hash of its inputs.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 128,\n      \"pattern\": \"^[^\\\\r\\\\n]+$\"\n    },\n    \"key_or_none\": {\n      \"description\": \"A check's key: the task runner's hash of its inputs. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 128,\n      \"pattern\": \"^[^\\\\r\\\\n]+$\"\n    },\n    \"landed_how\": {\n      \"description\": \"How work landed: tested, beside the queue, or by a landing that this queue did not make.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"tested\",\n        \"beside\",\n        \"elsewhere\"\n      ]\n    },\n    \"name\": {\n      \"description\": \"A name on one line that does not begin with /, so no absolute path is one.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 100,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"name_or_none\": {\n      \"description\": \"A name on one line that does not begin with /, so no absolute path is one. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 100,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"network\": {\n      \"description\": \"The network that the executor held the run to.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"denied\",\n        \"localhost\",\n        \"allowed\"\n      ]\n    },\n    \"network_or_none\": {\n      \"description\": \"The network that the executor held the run to. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^(denied|localhost|allowed)$\"\n    },\n    \"not_run\": {\n      \"description\": \"A check that a run left with no result.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"task\",\n        \"reason\",\n        \"key\"\n      ],\n      \"properties\": {\n        \"task\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"reason\": {\n          \"$ref\": \"#/$defs/short_words\",\n          \"description\": \"Why.\"\n        },\n        \"key\": {\n          \"$ref\": \"#/$defs/key_or_none\",\n          \"description\": \"The key of the record that is missing, or null.\"\n        }\n      }\n    },\n    \"other_result\": {\n      \"description\": \"The result at the key that says otherwise.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"outcome\",\n        \"at\",\n        \"branch\",\n        \"revision\",\n        \"host\"\n      ],\n      \"properties\": {\n        \"outcome\": {\n          \"$ref\": \"#/$defs/outcome\",\n          \"description\": \"The outcome.\"\n        },\n        \"at\": {\n          \"$ref\": \"#/$defs/time\",\n          \"description\": \"When it was recorded.\"\n        },\n        \"branch\": {\n          \"$ref\": \"#/$defs/branch\",\n          \"description\": \"The branch.\"\n        },\n        \"revision\": {\n          \"$ref\": \"#/$defs/revision\",\n          \"description\": \"The commit that it was recorded for.\"\n        },\n        \"host\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The computer that ran it, or null.\"\n        }\n      }\n    },\n    \"outcome\": {\n      \"description\": \"A check's result.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"pass\",\n        \"fail\"\n      ]\n    },\n    \"path\": {\n      \"description\": \"A path in the repository, relative to its top.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 512,\n      \"pattern\": \"^[^/]\"\n    },\n    \"planned_run\": {\n      \"description\": \"A run that is to be done.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"run\",\n        \"system\",\n        \"checks\",\n        \"no_replay\",\n        \"follows\"\n      ],\n      \"properties\": {\n        \"run\": {\n          \"$ref\": \"#/$defs/id\",\n          \"description\": \"The run, by its id.\"\n        },\n        \"system\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The system that its checks must pass on, or null for any system.\"\n        },\n        \"checks\": {\n          \"description\": \"The checks.\",\n          \"type\": \"array\",\n          \"items\": {\n            \"$ref\": \"#/$defs/check\"\n          },\n          \"maxItems\": 200\n        },\n        \"no_replay\": {\n          \"$ref\": \"#/$defs/bool\",\n          \"description\": \"The checks run again, and no result is replayed.\"\n        },\n        \"follows\": {\n          \"$ref\": \"#/$defs/id_or_none\",\n          \"description\": \"The run that this one follows, or null.\"\n        }\n      }\n    },\n    \"priority\": {\n      \"description\": \"A priority: a higher number lands sooner.\",\n      \"type\": \"integer\",\n      \"minimum\": -9007199254740991,\n      \"maximum\": 9007199254740991\n    },\n    \"promotion_policy\": {\n      \"description\": \"Whether work lands once its required checks pass, or also waits for an approval.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"auto\",\n        \"manual\"\n      ]\n    },\n    \"quarantined\": {\n      \"description\": \"A check whose failed tests are all in quarantine.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"check\",\n        \"tests\"\n      ],\n      \"properties\": {\n        \"check\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"tests\": {\n          \"$ref\": \"#/$defs/file\",\n          \"description\": \"The report of its tests: those that failed and those that are flaky.\"\n        }\n      }\n    },\n    \"read\": {\n      \"description\": \"One thing that the decision read, with the last event of it that the decision saw, or null where it saw none.\",\n      \"oneOf\": [\n        {\n          \"description\": \"The queue of the branch.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"queue\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The lead of the branch.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"lead\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The count of submission numbers of the repository, or of one computer where the event has an owner.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"numbers\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A piece of work on the branch.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"work\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"work\"\n            },\n            \"work\": {\n              \"$ref\": \"#/$defs/work\",\n              \"description\": \"The work, as its driver names it.\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A submission.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"submission\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"sub\"\n            },\n            \"submission\": {\n              \"$ref\": \"#/$defs/submission\",\n              \"description\": \"The submission, by its number.\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A combination.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"combination\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"comb\"\n            },\n            \"combination\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The combination, by its id.\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"A run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"run\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"run\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"The claim of a run.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"run\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"claim\"\n            },\n            \"run\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The run, by its id.\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        },\n        {\n          \"description\": \"An act outside the queue.\",\n          \"type\": \"object\",\n          \"additionalProperties\": false,\n          \"required\": [\n            \"entity\",\n            \"act\",\n            \"event\"\n          ],\n          \"properties\": {\n            \"entity\": {\n              \"const\": \"act\"\n            },\n            \"act\": {\n              \"$ref\": \"#/$defs/id\",\n              \"description\": \"The act, by its id. An act that is tried again has a new id.\"\n            },\n            \"event\": {\n              \"$ref\": \"#/$defs/event_id_or_none\",\n              \"description\": \"The id of the last event of it that the decision saw, or null where it saw none.\"\n            }\n          }\n        }\n      ]\n    },\n    \"read_of\": {\n      \"description\": \"What could not be read: the branch at its remote, its intake, or a pool.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"remote\",\n        \"intake\",\n        \"pool\"\n      ]\n    },\n    \"ref\": {\n      \"description\": \"A ref, by its full name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 300,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"ref_or_none\": {\n      \"description\": \"A ref, by its full name in git. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 300,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"repository\": {\n      \"description\": \"The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 200,\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"result_kind\": {\n      \"description\": \"Whether the check ran, or its result was replayed.\",\n      \"type\": \"string\",\n      \"enum\": [\n        \"ran\",\n        \"replayed\"\n      ]\n    },\n    \"revision\": {\n      \"description\": \"A commit, by its full id.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"revision_or_none\": {\n      \"description\": \"A commit, by its full id. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"room\": {\n      \"description\": \"Cores and memory.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"cores\",\n        \"memory_bytes\"\n      ],\n      \"properties\": {\n        \"cores\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How many cores.\"\n        },\n        \"memory_bytes\": {\n          \"$ref\": \"#/$defs/count\",\n          \"description\": \"How much memory, in bytes.\"\n        }\n      }\n    },\n    \"session_result\": {\n      \"description\": \"One check of an agent's own run. A replay is never one.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"check\",\n        \"key\",\n        \"outcome\",\n        \"took_ms\",\n        \"attempts\",\n        \"tests\",\n        \"figures\"\n      ],\n      \"properties\": {\n        \"check\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"key\": {\n          \"$ref\": \"#/$defs/key\",\n          \"description\": \"The check's key.\"\n        },\n        \"outcome\": {\n          \"$ref\": \"#/$defs/outcome\",\n          \"description\": \"The check's result.\"\n        },\n        \"took_ms\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"How long it took, in milliseconds, or null.\"\n        },\n        \"attempts\": {\n          \"$ref\": \"#/$defs/count_or_none\",\n          \"description\": \"How many times the runner tried it, or null.\"\n        },\n        \"tests\": {\n          \"$ref\": \"#/$defs/file_or_none\",\n          \"description\": \"The report of its tests, or null where it has none.\"\n        },\n        \"figures\": {\n          \"$ref\": \"#/$defs/figures_or_none\",\n          \"description\": \"What its processes measured, or null.\"\n        }\n      }\n    },\n    \"short_words\": {\n      \"description\": \"Words that a person reads of one check. Longer words are cut, and end with the count of the characters left out.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 200\n    },\n    \"short_words_or_none\": {\n      \"description\": \"Words that a person reads of one check. Longer words are cut, and end with the count of the characters left out. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 200\n    },\n    \"sig\": {\n      \"description\": \"A signature's bytes, as base64.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 1024,\n      \"pattern\": \"^[A-Za-z0-9+/]+={0,2}$\"\n    },\n    \"signature\": {\n      \"description\": \"One signature over the payload.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"keyid\",\n        \"sig\"\n      ],\n      \"properties\": {\n        \"keyid\": {\n          \"$ref\": \"#/$defs/name_or_none\",\n          \"description\": \"The key that signed it, as the signer names it, or null.\"\n        },\n        \"sig\": {\n          \"$ref\": \"#/$defs/sig\",\n          \"description\": \"The signature.\"\n        }\n      }\n    },\n    \"submission\": {\n      \"description\": \"A submission, by its number.\",\n      \"type\": \"integer\",\n      \"minimum\": 1,\n      \"maximum\": 9007199254740991\n    },\n    \"target\": {\n      \"description\": \"What an act acts on, whole, on one line. A longer one is refused, and never cut.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 1000,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"time\": {\n      \"description\": \"A time, by RFC 3339 with its offset, as the writer's clock read it.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"time_or_none\": {\n      \"description\": \"A time, by RFC 3339 with its offset, as the writer's clock read it. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"format\": \"date-time\"\n    },\n    \"title\": {\n      \"description\": \"Words that name what lands, on one line. Longer words are cut, and end with the count of the characters left out.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 300\n    },\n    \"title_or_none\": {\n      \"description\": \"Words that name what lands, on one line. Longer words are cut, and end with the count of the characters left out. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 300\n    },\n    \"trace\": {\n      \"description\": \"The trace or the span that a submission goes on, as its submitter gave it.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 200\n    },\n    \"trace_or_none\": {\n      \"description\": \"The trace or the span that a submission goes on, as its submitter gave it. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 200\n    },\n    \"uncounted\": {\n      \"description\": \"A check whose result the gate does not count.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"check\",\n        \"host\"\n      ],\n      \"properties\": {\n        \"check\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"host\": {\n          \"$ref\": \"#/$defs/name\",\n          \"description\": \"The computer whose result is not counted.\"\n        }\n      }\n    },\n    \"unproven\": {\n      \"description\": \"A replay that no counted pass proves.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\n        \"check\",\n        \"key\",\n        \"why\"\n      ],\n      \"properties\": {\n        \"check\": {\n          \"$ref\": \"#/$defs/check\",\n          \"description\": \"The check.\"\n        },\n        \"key\": {\n          \"$ref\": \"#/$defs/key\",\n          \"description\": \"The replay's key.\"\n        },\n        \"why\": {\n          \"$ref\": \"#/$defs/short_words\",\n          \"description\": \"Why.\"\n        }\n      }\n    },\n    \"words\": {\n      \"description\": \"Words that a person reads. Longer words are cut, and end with the count of the characters left out.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 2000\n    },\n    \"words_or_none\": {\n      \"description\": \"Words that a person reads. Longer words are cut, and end with the count of the characters left out. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 2000\n    },\n    \"work\": {\n      \"description\": \"The work submitted, as its driver names it: a branch, or pull/<n>.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 255,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    },\n    \"work_or_none\": {\n      \"description\": \"The work submitted, as its driver names it: a branch, or pull/<n>. Or null.\",\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"minLength\": 1,\n      \"maxLength\": 255,\n      \"pattern\": \"^[^/\\\\r\\\\n][^\\\\r\\\\n]*$\"\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "AgentRunFinished",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"An agent's own run of checks finished, at a clean commit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"revision\",\n    \"platform\",\n    \"confinement\",\n    \"isolated_from_agents\",\n    \"network_access\",\n    \"docker_access\",\n    \"cpu_limit\",\n    \"memory_limit_bytes\",\n    \"executor_grant\",\n    \"check_results\",\n    \"check_result_count\",\n    \"signature_event_ids\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"What was checked.\"\n    },\n    \"platform\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"confinement\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"none\",\n        \"sandbox\",\n        \"container\",\n        \"virtual_machine\"\n      ],\n      \"description\": \"What confined it.\"\n    },\n    \"isolated_from_agents\": {\n      \"type\": \"boolean\"\n    },\n    \"network_access\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^(denied|localhost|allowed)$\",\n      \"description\": \"One of: denied, localhost, allowed; or null.\"\n    },\n    \"docker_access\": {\n      \"type\": \"boolean\"\n    },\n    \"cpu_limit\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"memory_limit_bytes\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"executor_grant\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the executor let the run reach, in one short text: a digest of the sandbox's settings, or the version of the open executor. A saved pass counts only for a run with the same.\"\n    },\n    \"check_results\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"check\": {\n            \"type\": \"string\"\n          },\n          \"cache_key\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"outcome\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"What happened.\"\n          },\n          \"outcome_for_gate\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"Differs from outcome when only quarantined tests failed.\"\n          },\n          \"not_counted_reason\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.\",\n            \"pattern\": \"^(unverified_cache_entry|untrusted_signer|record_not_saved)$\"\n          },\n          \"from_cache\": {\n            \"type\": \"boolean\"\n          },\n          \"never_cached\": {\n            \"type\": \"boolean\"\n          },\n          \"failed_dependencies\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50 tasks it needed that failed.\"\n          },\n          \"missing_input_file\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"A file the check reads that is not on the branch.\"\n          },\n          \"error_message\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"duration_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"attempt_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"cpu_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"peak_memory_bytes\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"failed_tests\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"failed_test_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"description\": \"All failed tests, also those past the first 50; null when the report could not be read.\",\n            \"maximum\": 9007199254740991\n          },\n          \"quarantined_tests_passed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"quarantined_tests_failed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50; these do not fail the check.\"\n          },\n          \"test_report_sha256\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"pattern\": \"^[0-9a-f]{64}$\"\n          }\n        },\n        \"required\": [\n          \"check\",\n          \"cache_key\",\n          \"outcome\",\n          \"outcome_for_gate\",\n          \"not_counted_reason\",\n          \"from_cache\",\n          \"never_cached\",\n          \"failed_dependencies\",\n          \"missing_input_file\",\n          \"error_message\",\n          \"duration_ms\",\n          \"attempt_count\",\n          \"cpu_ms\",\n          \"peak_memory_bytes\",\n          \"failed_tests\",\n          \"failed_test_count\",\n          \"quarantined_tests_passed\",\n          \"quarantined_tests_failed\",\n          \"test_report_sha256\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record per check, 200 at most; a longer run is recorded as several runs, each with its own id and signature.\"\n    },\n    \"check_result_count\": {\n      \"type\": \"integer\",\n      \"description\": \"All of them, so a missing part is seen.\",\n      \"maximum\": 9007199254740991\n    },\n    \"signature_event_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"The RunResultSigned events that belong to it.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0035-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0036-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"a7f3\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"platform\": \"linux-x64\",\n      \"confinement\": \"sandbox\",\n      \"isolated_from_agents\": false,\n      \"network_access\": \"allowed\",\n      \"docker_access\": true,\n      \"cpu_limit\": null,\n      \"memory_limit_bytes\": null,\n      \"executor_grant\": \"open:1\",\n      \"check_results\": [\n        {\n          \"check\": \"cli:test\",\n          \"cache_key\": \"c4ca4238a0b92382\",\n          \"outcome\": \"failed\",\n          \"outcome_for_gate\": \"failed\",\n          \"not_counted_reason\": null,\n          \"from_cache\": false,\n          \"never_cached\": false,\n          \"failed_dependencies\": [],\n          \"missing_input_file\": null,\n          \"error_message\": null,\n          \"duration_ms\": 81200,\n          \"attempt_count\": 1,\n          \"cpu_ms\": 240100,\n          \"peak_memory_bytes\": 734003200,\n          \"failed_tests\": [\n            \"cli::a_refund_is_refused\"\n          ],\n          \"failed_test_count\": 1,\n          \"quarantined_tests_passed\": [],\n          \"quarantined_tests_failed\": [],\n          \"test_report_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\"\n        }\n      ],\n      \"check_result_count\": 1,\n      \"signature_event_ids\": []\n    }\n  ]\n}\n",
        ),
        (
            "BranchArchived",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The branch was moved aside with its commits, so its name is free.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"archive_ref\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"archive_ref\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-004f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"feature-1\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0050-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"archive_ref\": \"refs/heads/ended/feature-1\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "BranchCreated",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice made the branch from another one.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"base_branch\",\n    \"revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"base_branch\": {\n      \"type\": \"string\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"Where it starts.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-004d-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"bolt/checkout\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-004e-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"base_branch\": \"main\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "BranchDeleted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice deleted the branch.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The branch's last commit; null where it was gone already.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0051-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"bolt/checkout\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0052-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "BranchGatesChanged",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"What must pass before work lands on each branch, from the commit named here on. A landing on main wrote it, or the first landing that Sluice made. Only the Teams page reads it: every decision reads the file itself.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"revision\",\n    \"gates\",\n    \"check_platforms\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit of main that changed it.\"\n    },\n    \"gates\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"branch_pattern\": {\n            \"type\": \"string\"\n          },\n          \"required_checks\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            }\n          },\n          \"promotion_policy\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"auto\",\n              \"manual\"\n            ],\n            \"description\": \"Manual also needs an approval.\"\n          },\n          \"approval_count\": {\n            \"type\": \"integer\",\n            \"description\": \"How many approvals a manual gate asks for.\",\n            \"maximum\": 9007199254740991\n          },\n          \"approvers\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The members who may approve, by id; empty means any member of the drive.\"\n          }\n        },\n        \"required\": [\n          \"branch_pattern\",\n          \"required_checks\",\n          \"promotion_policy\",\n          \"approval_count\",\n          \"approvers\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"Every branch pattern, in the order that Sluice matches them.\"\n    },\n    \"check_platforms\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"branch_pattern\": {\n            \"type\": \"string\"\n          },\n          \"check\": {\n            \"type\": \"string\"\n          },\n          \"platform\": {\n            \"type\": \"string\"\n          }\n        },\n        \"required\": [\n          \"branch_pattern\",\n          \"check\",\n          \"platform\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record for each platform that a required check must pass on; a check with none passes on any.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-005c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-005d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"gates\": [\n        {\n          \"branch_pattern\": \"bolt/*\",\n          \"required_checks\": [\n            \"#check-static\"\n          ],\n          \"promotion_policy\": \"auto\",\n          \"approval_count\": 1,\n          \"approvers\": []\n        }\n      ],\n      \"check_platforms\": [\n        {\n          \"branch_pattern\": \"bolt/*\",\n          \"check\": \"cli:test\",\n          \"platform\": \"linux-x64\"\n        }\n      ]\n    }\n  ]\n}\n",
        ),
        (
            "BranchMoved",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The branch moved, and Sluice did not move it.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"from_revision\",\n    \"to_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"from_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"to_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0043-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0044-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"from_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"to_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "BranchProblemFixed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The problem is gone.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"problem_id\",\n    \"fixed_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"problem_id\": {\n      \"type\": \"string\"\n    },\n    \"fixed_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0041-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0042-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"p3\",\n      \"fixed_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "BranchProblemFound",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The branch itself has a problem, so the submissions that it stops wait. Nobody is blamed. The same problem again replaces the list of those that wait.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"problem_id\",\n    \"reason\",\n    \"check\",\n    \"file\",\n    \"error_message\",\n    \"branch_revision\",\n    \"waiting_submission_ids\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"problem_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"input_file_missing\",\n        \"settings_invalid\"\n      ]\n    },\n    \"check\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"file\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"error_message\": {\n      \"type\": \"string\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit with the problem.\"\n    },\n    \"waiting_submission_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"These wait; a later one that brings the fix does not.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-003f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0040-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"p3\",\n      \"reason\": \"input_file_missing\",\n      \"check\": \"cli:test\",\n      \"file\": \"fixtures/lines.txt\",\n      \"error_message\": \"The file is not there.\",\n      \"branch_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"waiting_submission_ids\": [\n        \"s8f3k\"\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "CheckRequestDelayed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A requested check can't be run for now. Sluice tries again.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check_request_id\",\n    \"error_message\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check_request_id\": {\n      \"type\": \"string\"\n    },\n    \"error_message\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0056-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0057-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check_request_id\": \"q5\",\n      \"error_message\": \"The commit could not be read.\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "CheckRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Someone asked for checks of a commit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check_request_id\",\n    \"revision\",\n    \"check\",\n    \"matching_checks\",\n    \"source_branch\",\n    \"launch_id\",\n    \"requested_by\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check_request_id\": {\n      \"type\": \"string\",\n      \"description\": \"One for each commit of a branch, so a later request for that commit adds its checks.\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"check\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The name that was asked for, or null for every required check that the commit can change.\"\n    },\n    \"matching_checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"What the name stands for at that commit; empty where no name was asked for.\"\n    },\n    \"source_branch\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The branch that the commit is on; a newer request from it takes the place of one that still waits.\"\n    },\n    \"launch_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The launch that the work belongs to, or null for work with no launch.\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The program or person that asked.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0054-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0055-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check_request_id\": \"q5\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"check\": \"cli:test\",\n      \"matching_checks\": [\n        \"cli:test-unit\",\n        \"cli:test-seam\"\n      ],\n      \"source_branch\": null,\n      \"launch_id\": null,\n      \"requested_by\": \"flume\"\n    }\n  ]\n}\n",
        ),
        (
            "CheckResultsRecorded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A part of a run's results, written before the run's end where they are more than one event takes: 200 checks or 400,000 bytes.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"claim_event_id\",\n    \"check_results\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"claim_event_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for an agent's own run.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"check_results\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"check\": {\n            \"type\": \"string\"\n          },\n          \"cache_key\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"outcome\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"What happened.\"\n          },\n          \"outcome_for_gate\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"Differs from outcome when only quarantined tests failed.\"\n          },\n          \"not_counted_reason\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.\",\n            \"pattern\": \"^(unverified_cache_entry|untrusted_signer|record_not_saved)$\"\n          },\n          \"from_cache\": {\n            \"type\": \"boolean\"\n          },\n          \"never_cached\": {\n            \"type\": \"boolean\"\n          },\n          \"failed_dependencies\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50 tasks it needed that failed.\"\n          },\n          \"missing_input_file\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"A file the check reads that is not on the branch.\"\n          },\n          \"error_message\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"duration_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"attempt_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"cpu_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"peak_memory_bytes\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"failed_tests\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"failed_test_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"description\": \"All failed tests, also those past the first 50; null when the report could not be read.\",\n            \"maximum\": 9007199254740991\n          },\n          \"quarantined_tests_passed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"quarantined_tests_failed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50; these do not fail the check.\"\n          },\n          \"test_report_sha256\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"pattern\": \"^[0-9a-f]{64}$\"\n          }\n        },\n        \"required\": [\n          \"check\",\n          \"cache_key\",\n          \"outcome\",\n          \"outcome_for_gate\",\n          \"not_counted_reason\",\n          \"from_cache\",\n          \"never_cached\",\n          \"failed_dependencies\",\n          \"missing_input_file\",\n          \"error_message\",\n          \"duration_ms\",\n          \"attempt_count\",\n          \"cpu_ms\",\n          \"peak_memory_bytes\",\n          \"failed_tests\",\n          \"failed_test_count\",\n          \"quarantined_tests_passed\",\n          \"quarantined_tests_failed\",\n          \"test_report_sha256\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record per check, 200 at most.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0029-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-002a-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"claim_event_id\": \"0190b1c2-002b-7c3e-9e21-4f0d6b7c8a91\",\n      \"check_results\": [\n        {\n          \"check\": \"cli:test\",\n          \"cache_key\": \"c4ca4238a0b92382\",\n          \"outcome\": \"failed\",\n          \"outcome_for_gate\": \"failed\",\n          \"not_counted_reason\": null,\n          \"from_cache\": false,\n          \"never_cached\": false,\n          \"failed_dependencies\": [],\n          \"missing_input_file\": null,\n          \"error_message\": null,\n          \"duration_ms\": 81200,\n          \"attempt_count\": 1,\n          \"cpu_ms\": 240100,\n          \"peak_memory_bytes\": 734003200,\n          \"failed_tests\": [\n            \"cli::a_refund_is_refused\"\n          ],\n          \"failed_test_count\": 1,\n          \"quarantined_tests_passed\": [],\n          \"quarantined_tests_failed\": [],\n          \"test_report_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\"\n        }\n      ]\n    }\n  ]\n}\n",
        ),
        (
            "ChecksSkipped",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Checks of a run count as passed, because nothing they read has changed. A run with every check skipped is finished.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"skipped_checks\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"skipped_checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      }\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0020-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0021-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"skipped_checks\": [\n        \"ui:test\"\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "CombinationDiscarded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A combination is given up, and nobody is blamed.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"combination_id\",\n    \"reason\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"submission_left\",\n        \"approval_missing\",\n        \"order_changed\",\n        \"no_longer_merges\",\n        \"branch_moved\",\n        \"checks_changed\"\n      ],\n      \"description\": \"checks_changed: a landing asks for other checks while its runs were being planned; no_longer_merges: it does not merge with work that landed beside it; branch_moved: the branch moved, and Sluice did not move it.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0016-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0017-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"combination_id\": \"c17\",\n      \"reason\": \"approval_missing\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "CombinationFailed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A combination can't land as it is.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"combination_id\",\n    \"reason\",\n    \"failed_checks\",\n    \"unsigned_checks\",\n    \"blames_submission\",\n    \"lead_term\",\n    \"max_parallel_combinations\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"checks_failed\",\n        \"timed_out\",\n        \"no_result\",\n        \"settings_invalid\",\n        \"no_host\",\n        \"branch_problem\"\n      ],\n      \"description\": \"With no_host, no host could take its run; with branch_problem, a problem of the branch holds it; neither blames a submission.\"\n    },\n    \"failed_checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"The first 50; the runs hold them all.\"\n    },\n    \"unsigned_checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"Passed, but without a valid signature; the first 50.\"\n    },\n    \"blames_submission\": {\n      \"type\": \"boolean\",\n      \"description\": \"False where nothing says that the work is at fault, as when no host could take its run.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    },\n    \"max_parallel_combinations\": {\n      \"type\": \"integer\",\n      \"description\": \"How many may be tested at once from now on.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-001a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-001b-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"combination_id\": \"c17\",\n      \"reason\": \"checks_failed\",\n      \"failed_checks\": [\n        \"cli:test\"\n      ],\n      \"unsigned_checks\": [],\n      \"blames_submission\": true,\n      \"lead_term\": 7,\n      \"max_parallel_combinations\": 2\n    }\n  ]\n}\n",
        ),
        (
            "CombinationFormed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Submissions were merged onto the branch, in order, as one commit to test.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"combination_id\",\n    \"branch_revision\",\n    \"combined_revision\",\n    \"submission_ids\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The branch's commit it was merged onto.\"\n    },\n    \"combined_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit to test.\"\n    },\n    \"submission_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"In order.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0014-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0015-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"combination_id\": \"c17\",\n      \"branch_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"combined_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"submission_ids\": [\n        \"s2c9d\",\n        \"s8f3k\"\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "Decided",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"One decision of sluice, whole: the branch, what the decision read, and what it changes. It stands only where the last event of each thing that it read is still the one that it names, or where the thing still has none, by the events of this version that stood before it. It then becomes the last event of each thing that the descriptions of its changes name. The runs, the submissions and the work that a change does not name are those that the event read. A decision that does not stand changes nothing, and each copy keeps it with why. The things of a branch with no remote are those of its owner alone. The cloud takes no event above 900,000 bytes, so a decision that would be larger is made smaller or refused before its commit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"id\",\n    \"repository\",\n    \"branch\",\n    \"owner\",\n    \"computer\",\n    \"at\",\n    \"read\",\n    \"changes\"\n  ],\n  \"properties\": {\n    \"id\": {\n      \"$ref\": \"shared.schema.json#/$defs/event_id\",\n      \"description\": \"The decision's own id. The store numbers its events again when it orders them, so a number cannot name one.\"\n    },\n    \"repository\": {\n      \"$ref\": \"shared.schema.json#/$defs/repository\",\n      \"description\": \"The repository.\"\n    },\n    \"branch\": {\n      \"$ref\": \"shared.schema.json#/$defs/branch_or_none\",\n      \"description\": \"The branch, or null where each change is a fact of a computer and not of a branch.\"\n    },\n    \"owner\": {\n      \"$ref\": \"shared.schema.json#/$defs/id_or_none\",\n      \"description\": \"The client id of the store that alone keeps the branch, for a branch with no remote, or null for every other branch.\"\n    },\n    \"computer\": {\n      \"$ref\": \"shared.schema.json#/$defs/name\",\n      \"description\": \"The computer that decided.\"\n    },\n    \"at\": {\n      \"$ref\": \"shared.schema.json#/$defs/time\",\n      \"description\": \"When it was decided.\"\n    },\n    \"read\": {\n      \"description\": \"Each thing that the decision read. Empty for a fact, which rests on nothing.\",\n      \"type\": \"array\",\n      \"items\": {\n        \"$ref\": \"shared.schema.json#/$defs/read\"\n      },\n      \"maxItems\": 256\n    },\n    \"changes\": {\n      \"description\": \"What the decision changes, in order.\",\n      \"type\": \"array\",\n      \"items\": {\n        \"$ref\": \"shared.schema.json#/$defs/change\"\n      },\n      \"maxItems\": 300,\n      \"minItems\": 1\n    }\n  },\n  \"examples\": [\n    {\n      \"id\": \"0190b1c2-0001-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"numbers\",\n          \"event\": \"0190b1c2-0100-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"work\",\n          \"work\": \"change/wrap-lines\",\n          \"event\": null\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Submitted\",\n          \"submission\": 42,\n          \"head\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n          \"work\": \"change/wrap-lines\",\n          \"agent\": \"wrap-lines\",\n          \"from_head\": null,\n          \"host\": null,\n          \"subject\": null,\n          \"submitted_at\": \"2026-12-25T09:20:00Z\",\n          \"attempt\": 1,\n          \"after\": [],\n          \"priority\": 0,\n          \"group\": null,\n          \"drive\": null,\n          \"promotion_policy\": \"auto\",\n          \"takes\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0002-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"numbers\",\n          \"event\": \"0190b1c2-0110-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"work\",\n          \"work\": \"change/wrap-lines\",\n          \"event\": \"0190b1c2-0111-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0112-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Withdrawn\",\n          \"submission\": 42,\n          \"by\": \"studio\",\n          \"handed_over_to\": null\n        },\n        {\n          \"change\": \"Submitted\",\n          \"submission\": 43,\n          \"head\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n          \"work\": \"change/wrap-lines\",\n          \"agent\": \"wrap-lines\",\n          \"from_head\": null,\n          \"host\": null,\n          \"subject\": null,\n          \"submitted_at\": \"2026-12-25T09:20:00Z\",\n          \"attempt\": 2,\n          \"after\": [\n            41\n          ],\n          \"priority\": 0,\n          \"group\": \"g-3\",\n          \"drive\": null,\n          \"promotion_policy\": \"auto\",\n          \"takes\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0003-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0120-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Amended\",\n          \"submission\": 42,\n          \"after\": [],\n          \"priority\": 10\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0004-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0130-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0131-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0132-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Conflicted\",\n          \"submission\": 42,\n          \"on\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"paths\": [\n            \"src/lines.rs\"\n          ],\n          \"paths_left_out\": 0,\n          \"with\": [\n            41\n          ]\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0005-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0140-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0141-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0142-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Combined\",\n          \"combination\": \"c-17\",\n          \"on\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n          \"submissions\": [\n            42\n          ],\n          \"every_check\": false,\n          \"runs\": [\n            {\n              \"run\": \"r-31\",\n              \"system\": null,\n              \"checks\": [\n                \"cli:test\",\n                \"ui:test\"\n              ],\n              \"no_replay\": false,\n              \"follows\": null\n            }\n          ]\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0006-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0150-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0151-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"comb\",\n          \"combination\": \"c-17\",\n          \"event\": \"0190b1c2-0152-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-0153-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"CombinationDropped\",\n          \"combination\": \"c-17\",\n          \"why\": \"submission 41 was withdrawn\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0007-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0160-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"comb\",\n          \"combination\": \"c-17\",\n          \"event\": \"0190b1c2-0161-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunOpened\",\n          \"run\": \"r-32\",\n          \"combination\": \"c-17\",\n          \"system\": null,\n          \"checks\": [\n            \"cli:test\"\n          ],\n          \"follows\": \"r-31\",\n          \"no_replay\": true\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0008-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0170-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-0171-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"claim\",\n          \"run\": \"r-31\",\n          \"event\": null\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunClaimed\",\n          \"run\": \"r-31\",\n          \"by\": \"studio\",\n          \"place\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0009-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0180-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-0181-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunDispatched\",\n          \"run\": \"r-31\",\n          \"pool\": \"linux\",\n          \"dispatched_at\": \"2026-12-25T09:21:30Z\",\n          \"unanswered\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-000a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-0190-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunStarted\",\n          \"run\": \"r-31\",\n          \"handle\": \"sluice/try/main/17\",\n          \"started_at\": \"2026-12-25T09:21:40Z\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-000b-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"claim\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-01a0-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunEnded\",\n          \"run\": \"r-31\",\n          \"outcomes\": [\n            {\n              \"check\": \"cli:test\",\n              \"outcome\": \"passed\",\n              \"why\": null,\n              \"failed_by\": null,\n              \"failed_by_left_out\": 0\n            },\n            {\n              \"check\": \"ui:test\",\n              \"outcome\": \"failed\",\n              \"why\": null,\n              \"failed_by\": null,\n              \"failed_by_left_out\": 0\n            }\n          ],\n          \"timed_out\": false,\n          \"why\": null,\n          \"untaken\": false,\n          \"never_cached\": [],\n          \"kept_out\": [],\n          \"detail\": {\n            \"took_ms\": 48210,\n            \"estimate_ms\": 120000,\n            \"changed\": [\n              \"src/lines.rs\"\n            ],\n            \"changed_left_out\": 0\n          },\n          \"output\": {\n            \"digest\": \"5555555555555555555555555555555555555555555555555555555555555555\",\n            \"host\": \"studio\"\n          },\n          \"page\": null\n        },\n        {\n          \"change\": \"ResultRecorded\",\n          \"check\": \"cli:test\",\n          \"key\": \"8f14e45fceea167a5a36dedd4bea2543\",\n          \"outcome\": \"pass\",\n          \"kind\": \"ran\",\n          \"host\": \"studio\",\n          \"executor\": {\n            \"kind\": \"sandbox\",\n            \"confined\": true,\n            \"processors\": 3,\n            \"memory_bytes\": null,\n            \"network\": \"localhost\",\n            \"docker\": false,\n            \"grant\": \"sb2:7f3a\"\n          },\n          \"combination\": \"c-17\",\n          \"system\": null,\n          \"signer\": null,\n          \"took_ms\": 30100,\n          \"attempts\": 1,\n          \"tests\": null,\n          \"figures\": {\n            \"cpu_ms\": 61000,\n            \"peak_memory_bytes\": 734003200,\n            \"unmeasured\": null,\n            \"run_cpu_ms\": null,\n            \"run_peak_memory_bytes\": null\n          }\n        },\n        {\n          \"change\": \"ResultRecorded\",\n          \"check\": \"ui:test\",\n          \"key\": \"c9f0f895fb98ab9159f51fd0297e236d\",\n          \"outcome\": \"fail\",\n          \"kind\": \"ran\",\n          \"host\": \"studio\",\n          \"executor\": null,\n          \"combination\": \"c-17\",\n          \"system\": null,\n          \"signer\": null,\n          \"took_ms\": null,\n          \"attempts\": null,\n          \"tests\": {\n            \"digest\": \"6666666666666666666666666666666666666666666666666666666666666666\",\n            \"host\": null\n          },\n          \"figures\": null\n        },\n        {\n          \"change\": \"ResultSigned\",\n          \"run\": \"r-31\",\n          \"revision\": null,\n          \"combination\": \"c-17\",\n          \"system\": null,\n          \"signer\": \"studio\",\n          \"payload\": \"eyJfdHlwZSI6Imh0dHBzOi8vaW4tdG90by5pby9TdGF0ZW1lbnQvdjEifQ==\",\n          \"payload_type\": \"application/vnd.in-toto+json\",\n          \"signatures\": [\n            {\n              \"keyid\": \"studio\",\n              \"sig\": \"c2lnbmF0dXJl\"\n            }\n          ],\n          \"bundle\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-000c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-01b0-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunLost\",\n          \"run\": \"r-31\",\n          \"host\": \"studio\",\n          \"system\": null,\n          \"not_run\": [\n            {\n              \"task\": \"cli:test\",\n              \"reason\": \"the computer slept\",\n              \"key\": null\n            }\n          ],\n          \"counts\": true\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-000d-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-01c0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"claim\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-01c1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"ClaimLapsed\",\n          \"run\": \"r-31\",\n          \"host\": \"studio\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-000e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-01d0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-01d1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunClosed\",\n          \"run\": \"r-31\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-000f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-01e0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-01e1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunUnplaceable\",\n          \"run\": \"r-31\",\n          \"why\": \"no computer runs x86_64-linux\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0010-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"RunDeclined\",\n          \"run\": \"r-31\",\n          \"host\": \"studio\",\n          \"why\": \"it has no Docker\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0011-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0200-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0201-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"comb\",\n          \"combination\": \"c-17\",\n          \"event\": \"0190b1c2-0202-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-0203-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0204-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Judged\",\n          \"combination\": \"c-17\",\n          \"result\": \"failed\",\n          \"failed\": [\n            {\n              \"task\": \"ui:test\",\n              \"hash\": \"c9f0f895fb98ab9159f51fd0297e236d\",\n              \"system\": null,\n              \"not_run\": null,\n              \"failed_by\": [],\n              \"failed_by_left_out\": 0,\n              \"unsigned\": null,\n              \"unsigned_pass\": null,\n              \"flaky\": null\n            }\n          ],\n          \"unsigned\": [],\n          \"unproven\": [],\n          \"uncounted\": [],\n          \"quarantined\": [],\n          \"quarantine_unread\": null,\n          \"window\": 2\n        },\n        {\n          \"change\": \"Blamed\",\n          \"submission\": 42,\n          \"combination\": \"c-17\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0012-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0210-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0211-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"comb\",\n          \"combination\": \"c-17\",\n          \"event\": \"0190b1c2-0212-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"run\",\n          \"run\": \"r-31\",\n          \"event\": \"0190b1c2-0213-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0214-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Judged\",\n          \"combination\": \"c-17\",\n          \"result\": \"passed\",\n          \"failed\": [],\n          \"unsigned\": [],\n          \"unproven\": [],\n          \"uncounted\": [],\n          \"quarantined\": [],\n          \"quarantine_unread\": null,\n          \"window\": 2\n        },\n        {\n          \"change\": \"LandingStarted\",\n          \"from\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"to\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n          \"commits\": [\n            {\n              \"submission\": 42,\n              \"commit\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n              \"tested\": \"c-17\"\n            }\n          ],\n          \"beside\": false,\n          \"covering\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0013-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0220-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0221-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"LandingRefused\",\n          \"words\": \"protected branch hook declined\",\n          \"at\": \"2026-12-25T09:25:10Z\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0014-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0230-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0231-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"sub\",\n          \"submission\": 42,\n          \"event\": \"0190b1c2-0232-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"LandingDropped\",\n          \"why\": \"the branch moved\",\n          \"found\": \"0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0015-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0240-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0241-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Landed\",\n          \"commits\": [\n            {\n              \"submission\": 42,\n              \"commit\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n              \"tested\": \"c-17\"\n            }\n          ],\n          \"how\": \"tested\"\n        },\n        {\n          \"change\": \"ReleaseDecided\",\n          \"places\": [\n            \"sluice/try/main/16\"\n          ]\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0016-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0250-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0251-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"BranchMoved\",\n          \"from\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"to\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0017-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"bolt/lines\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0260-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0261-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"BranchCreated\",\n          \"made_from\": \"main\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0049-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"bolt/lines\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0490-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0491-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"BranchSetAside\",\n          \"ref\": \"refs/heads/ended/bolt/lines/1\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0018-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0270-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0271-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"BranchHeld\",\n          \"read\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"lacks\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0019-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0280-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"BranchAccepted\",\n          \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n          \"lacked\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-001a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-0290-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-0291-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"KeyHeld\",\n          \"check\": \"cli:test\",\n          \"of\": \"key\",\n          \"file\": \"schemas/cli.json\",\n          \"why\": \"the key names a file that is not there\",\n          \"combination\": \"c-17\",\n          \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n          \"submissions\": [\n            42\n          ]\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-001b-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-02a0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-02a1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"KeyHoldEnded\",\n          \"check\": \"cli:test\",\n          \"of\": \"key\",\n          \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-001c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-02b0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-02b1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"LeadTaken\",\n          \"host\": \"studio\",\n          \"client\": \"k3v9x2\",\n          \"from\": \"atlas\",\n          \"take\": 2\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-001d-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-02c0-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"LeadKept\",\n          \"host\": \"studio\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-001e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"PlaceReleased\",\n          \"place\": \"sluice/try/main/17\",\n          \"worktree\": \"change/wrap-lines\",\n          \"ran\": true,\n          \"failed\": null,\n          \"forced\": null,\n          \"gone\": false\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-001f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"ReleaseFailed\",\n          \"place\": \"sluice/try/main/17\",\n          \"host\": \"studio\",\n          \"failed\": \"docker compose down exited 1\",\n          \"tries\": 3,\n          \"stopped\": true\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0020-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"CopyBehind\",\n          \"host\": \"studio\",\n          \"holds\": null,\n          \"lacks\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n          \"why\": \"the worktree has changes\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0021-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"CopyLevelled\",\n          \"host\": \"studio\",\n          \"holds\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0022-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"WriteRefused\",\n          \"host\": \"studio\",\n          \"ref\": \"refs/heads/main\",\n          \"command\": \"git push\",\n          \"from\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"to\": null,\n          \"times\": 2,\n          \"first_at\": \"2026-12-25T08:00:00Z\",\n          \"last_at\": \"2026-12-25T08:05:00Z\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0023-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"WriteRefusalEnded\",\n          \"host\": \"studio\",\n          \"ref\": \"refs/heads/main\",\n          \"command\": \"git push\",\n          \"from\": \"1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d\",\n          \"to\": null,\n          \"times\": 2,\n          \"first_at\": \"2026-12-25T08:00:00Z\",\n          \"last_at\": \"2026-12-25T08:05:00Z\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0024-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"ProofMissing\",\n          \"host\": \"studio\",\n          \"why\": \"the runner kept no report\",\n          \"since_at\": \"2026-12-25T08:00:00Z\",\n          \"runs\": 2\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0025-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"ProofKept\",\n          \"host\": \"studio\",\n          \"why\": \"the runner kept no report\",\n          \"since_at\": \"2026-12-25T08:00:00Z\",\n          \"runs\": 2\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0026-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"StartFailed\",\n          \"host\": \"studio\",\n          \"system\": null,\n          \"step\": \"fetch\",\n          \"words\": \"no space left on device\",\n          \"since_at\": \"2026-12-25T08:00:00Z\",\n          \"runs\": 2,\n          \"asked\": false\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0027-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"StartedAgain\",\n          \"host\": \"studio\",\n          \"system\": null,\n          \"step\": \"fetch\",\n          \"words\": \"no space left on device\",\n          \"since_at\": \"2026-12-25T08:00:00Z\",\n          \"runs\": 2,\n          \"asked\": false\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0028-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"ReadRefused\",\n          \"host\": \"studio\",\n          \"remote\": \"origin\",\n          \"asked\": \"git fetch origin main\",\n          \"said\": \"connection timed out\",\n          \"of\": \"remote\",\n          \"since_at\": \"2026-12-25T08:00:00Z\",\n          \"rounds\": 4\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0029-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"ReadAgain\",\n          \"host\": \"studio\",\n          \"remote\": \"origin\",\n          \"asked\": \"git fetch origin main\",\n          \"said\": \"connection timed out\",\n          \"of\": \"remote\",\n          \"since_at\": \"2026-12-25T08:00:00Z\",\n          \"rounds\": 4\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-002a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": null,\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"HostAlive\",\n          \"host\": \"studio\",\n          \"signer\": null,\n          \"system\": \"aarch64-darwin\",\n          \"systems\": [\n            \"aarch64-darwin\"\n          ],\n          \"held\": 1,\n          \"bound\": 4,\n          \"drained\": false,\n          \"allocation\": {\n            \"cores\": 12,\n            \"memory_bytes\": 34359738368\n          },\n          \"holds\": {\n            \"cores\": 3,\n            \"memory_bytes\": 8589934592\n          },\n          \"share\": 3\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-002b-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-03a0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-03a1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"ChecksAsked\",\n          \"ask\": \"a-5\",\n          \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n          \"checks\": [\n            {\n              \"check\": \"#check-slow\",\n              \"tasks\": [\n                \"cli:slow\"\n              ],\n              \"by\": \"studio\"\n            }\n          ],\n          \"runs\": [\n            {\n              \"run\": \"r-40\",\n              \"system\": null,\n              \"checks\": [\n                \"cli:slow\"\n              ],\n              \"no_replay\": false,\n              \"follows\": null\n            }\n          ]\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-002c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"queue\",\n          \"event\": \"0190b1c2-03b0-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-03b1-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"AskFailed\",\n          \"ask\": \"a-5\",\n          \"error\": \"the commit holds no such task\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-002d-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"lead\",\n          \"event\": \"0190b1c2-03c0-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"ActStarted\",\n          \"act\": \"0190b1c2-7a10-7c3e-9e21-4f0d6b7c8a91\",\n          \"kind\": \"push_ref\",\n          \"target\": \"refs/heads/main\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-002e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"act\",\n          \"act\": \"0190b1c2-7a10-7c3e-9e21-4f0d6b7c8a91\",\n          \"event\": \"0190b1c2-03d0-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"ActEnded\",\n          \"act\": \"0190b1c2-7a10-7c3e-9e21-4f0d6b7c8a91\",\n          \"outcome\": \"done\",\n          \"why\": null,\n          \"forge_id\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-002f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"OutcomeNotDelivered\",\n          \"submission\": 42,\n          \"key\": \"42:landed\",\n          \"why\": \"no reader took it\"\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0030-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": \"k3v9x2\",\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"numbers\",\n          \"event\": null\n        },\n        {\n          \"entity\": \"work\",\n          \"work\": \"change/fix-typo\",\n          \"event\": null\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Submitted\",\n          \"submission\": 1,\n          \"head\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n          \"work\": \"change/fix-typo\",\n          \"agent\": \"fix-typo\",\n          \"from_head\": null,\n          \"host\": null,\n          \"subject\": null,\n          \"submitted_at\": \"2026-12-25T09:20:00Z\",\n          \"attempt\": 1,\n          \"after\": [],\n          \"priority\": 0,\n          \"group\": null,\n          \"drive\": null,\n          \"promotion_policy\": \"auto\",\n          \"takes\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0050-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"bolt/lines\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"numbers\",\n          \"event\": \"0190b1c2-0500-7c3e-9e21-4f0d6b7c8a91\"\n        },\n        {\n          \"entity\": \"work\",\n          \"work\": \"main\",\n          \"event\": null\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"Submitted\",\n          \"submission\": 43,\n          \"head\": \"7c6b5a4f4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d\",\n          \"work\": \"main\",\n          \"agent\": \"sluice\",\n          \"from_head\": null,\n          \"host\": null,\n          \"subject\": null,\n          \"submitted_at\": \"2026-12-25T09:20:00Z\",\n          \"attempt\": 1,\n          \"after\": [],\n          \"priority\": 0,\n          \"group\": null,\n          \"drive\": null,\n          \"promotion_policy\": \"auto\",\n          \"takes\": {\n            \"branch\": \"main\",\n            \"revision\": \"7c6b5a4f4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d\"\n          }\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0051-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [],\n      \"changes\": [\n        {\n          \"change\": \"SessionChecked\",\n          \"revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n          \"worktree\": \"change--wrap-lines\",\n          \"host\": \"studio\",\n          \"system\": null,\n          \"signer\": \"sessions\",\n          \"executor\": {\n            \"kind\": \"open\",\n            \"confined\": false,\n            \"processors\": null,\n            \"memory_bytes\": null,\n            \"network\": null,\n            \"docker\": true,\n            \"grant\": null\n          },\n          \"results\": [\n            {\n              \"check\": \"cli:test\",\n              \"key\": \"8f14e45fceea167a5a36dedd4bea2543\",\n              \"outcome\": \"pass\",\n              \"took_ms\": 30100,\n              \"attempts\": 1,\n              \"tests\": null,\n              \"figures\": null\n            }\n          ]\n        },\n        {\n          \"change\": \"ResultSigned\",\n          \"run\": null,\n          \"revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n          \"combination\": null,\n          \"system\": null,\n          \"signer\": \"sessions\",\n          \"payload\": \"eyJfdHlwZSI6Imh0dHBzOi8vaW4tdG90by5pby9TdGF0ZW1lbnQvdjEifQ==\",\n          \"payload_type\": \"application/vnd.in-toto+json\",\n          \"signatures\": [\n            {\n              \"keyid\": \"sessions\",\n              \"sig\": \"c2lnbmF0dXJl\"\n            }\n          ],\n          \"bundle\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0052-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"act\",\n          \"act\": \"0190b1c2-7a11-7c3e-9e21-4f0d6b7c8a91\",\n          \"event\": \"0190b1c2-0520-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"ActEnded\",\n          \"act\": \"0190b1c2-7a11-7c3e-9e21-4f0d6b7c8a91\",\n          \"outcome\": \"unknown\",\n          \"why\": \"the comment could not be looked for: GitHub did not answer\",\n          \"forge_id\": null\n        }\n      ]\n    },\n    {\n      \"id\": \"0190b1c2-0053-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"owner\": null,\n      \"computer\": \"studio\",\n      \"at\": \"2026-12-25T09:26:00Z\",\n      \"read\": [\n        {\n          \"entity\": \"claim\",\n          \"run\": \"r-41\",\n          \"event\": \"0190b1c2-0530-7c3e-9e21-4f0d6b7c8a91\"\n        }\n      ],\n      \"changes\": [\n        {\n          \"change\": \"RunEnded\",\n          \"run\": \"r-41\",\n          \"outcomes\": [\n            {\n              \"check\": \"api:test\",\n              \"outcome\": \"failed\",\n              \"why\": null,\n              \"failed_by\": null,\n              \"failed_by_left_out\": 0\n            },\n            {\n              \"check\": \"root:test\",\n              \"outcome\": \"none\",\n              \"why\": \"a task that it depends on failed\",\n              \"failed_by\": \"api:test\",\n              \"failed_by_left_out\": 0\n            }\n          ],\n          \"timed_out\": false,\n          \"why\": null,\n          \"untaken\": false,\n          \"never_cached\": [],\n          \"kept_out\": [],\n          \"detail\": null,\n          \"output\": {\n            \"digest\": \"7777777777777777777777777777777777777777777777777777777777777777\",\n            \"host\": null\n          },\n          \"page\": \"https://github.com/o/r/actions/runs/101/job/202\"\n        }\n      ]\n    }\n  ]\n}\n",
        ),
        (
            "ExternalCallFinished",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"That call ended.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"call_id\",\n    \"outcome\",\n    \"error_message\",\n    \"created_id\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"call_id\": {\n      \"type\": \"string\"\n    },\n    \"outcome\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"done\",\n        \"failed\",\n        \"timed_out\",\n        \"unknown\"\n      ],\n      \"description\": \"Unknown may have happened, so it's never repeated.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"created_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the forge calls the thing it made.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-005a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-005b-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"call_id\": \"x21\",\n      \"outcome\": \"done\",\n      \"error_message\": null,\n      \"created_id\": \"991\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "ExternalCallStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice is about to change something outside itself, other than the push of a landing.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"call_id\",\n    \"call_type\",\n    \"target\",\n    \"run_id\",\n    \"from_revision\",\n    \"to_revision\",\n    \"moved_to_ref\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"call_id\": {\n      \"type\": \"string\"\n    },\n    \"call_type\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"push_ref\",\n        \"start_workflow\",\n        \"report_check\",\n        \"comment\",\n        \"send_report\"\n      ]\n    },\n    \"target\": {\n      \"type\": \"string\",\n      \"description\": \"What the call acts on: the full name of a ref, a pull request, a commit, or the pool that runs a workflow.\"\n    },\n    \"run_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The run that the workflow does; null for any other call.\"\n    },\n    \"from_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"For push_ref, where the ref was; null where it was not there.\"\n    },\n    \"to_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"For push_ref, where the ref goes; null for any other call.\"\n    },\n    \"moved_to_ref\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"For push_ref, the ref that an old branch is moved aside to.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0058-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0059-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"call_id\": \"x21\",\n      \"call_type\": \"comment\",\n      \"target\": \"pull/88\",\n      \"run_id\": null,\n      \"from_revision\": null,\n      \"to_revision\": null,\n      \"moved_to_ref\": null,\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "FlakyTestFound",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"FlakyTestFound\",\n  \"description\": \"A test failed and then passed on a retry.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"combination_id\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991,\n      \"minimum\": 0\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-006a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-006b-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"combination_id\": \"c17\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "LandingCancelled",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A landing won't be made, and its submissions wait again.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"landing_id\",\n    \"reason\",\n    \"branch_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"landing_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"branch_moved\",\n        \"commit_unavailable\",\n        \"submission_left\"\n      ]\n    },\n    \"branch_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"Where the branch was found, or the commit that the landing started from where it was not read.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-003b-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-003c-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"landing_id\": \"l9\",\n      \"reason\": \"branch_moved\",\n      \"branch_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "LandingCompleted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The branch now has the landing, so every submission in it has landed.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"landing_id\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"landing_id\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-003d-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-003e-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"landing_id\": \"l9\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "LandingMissing",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The branch no longer has Sluice's last landing, so nothing lands.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"branch_revision\",\n    \"missing_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"missing_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The landing it lost.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0045-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0046-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"branch_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"missing_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "LandingPushRejected",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The remote refused the push. The landing is held, nobody is blamed, and Sluice tries it again.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"landing_id\",\n    \"error_message\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"landing_id\": {\n      \"type\": \"string\"\n    },\n    \"error_message\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0039-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-003a-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"landing_id\": \"l9\",\n      \"error_message\": \"The remote is read-only.\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "LandingStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice is about to push a landing.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"landing_id\",\n    \"from_revision\",\n    \"to_revision\",\n    \"commits\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"landing_id\": {\n      \"type\": \"string\"\n    },\n    \"from_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The branch before.\"\n    },\n    \"to_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The branch after.\"\n    },\n    \"commits\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"submission_id\": {\n            \"type\": \"string\"\n          },\n          \"landed_revision\": {\n            \"type\": \"string\",\n            \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n            \"description\": \"Its commit on the branch.\"\n          },\n          \"combination_id\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"The combination that tested it; null where no required check reads the work.\"\n          }\n        },\n        \"required\": [\n          \"submission_id\",\n          \"landed_revision\",\n          \"combination_id\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One per submission, in order.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0037-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0038-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"landing_id\": \"l9\",\n      \"from_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"to_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"commits\": [\n        {\n          \"submission_id\": \"s2c9d\",\n          \"landed_revision\": \"7c1e5a9b3d2f4a6c8e0b1d3f5a7c9e2b4d6f8a1c\",\n          \"combination_id\": \"c17\"\n        },\n        {\n          \"submission_id\": \"s8f3k\",\n          \"landed_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n          \"combination_id\": \"c17\"\n        }\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "LeadAcquired",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A host became the one that decides for the branch.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"One higher than any before; if another host took the same number first, this event is ignored.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0053-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": null,\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "MergeConflictFound",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A submission doesn't merge onto the branch, and went back to its submitter.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"branch_revision\",\n    \"conflicting_paths\",\n    \"conflicting_path_count\",\n    \"conflicting_submission_ids\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The branch's commit at the merge.\"\n    },\n    \"conflicting_paths\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"The first 50.\"\n    },\n    \"conflicting_path_count\": {\n      \"type\": \"integer\",\n      \"description\": \"All of them.\",\n      \"maximum\": 9007199254740991\n    },\n    \"conflicting_submission_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      }\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0010-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0011-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"branch_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"conflicting_paths\": [\n        \"src/lines.rs\"\n      ],\n      \"conflicting_path_count\": 1,\n      \"conflicting_submission_ids\": [\n        \"s2c9d\"\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "MissingLandingAcceptRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A person asked to go on without the landing that the branch lost.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"branch_revision\",\n    \"missing_revision\",\n    \"requested_by\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"missing_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The person who asked.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0049-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-004a-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"branch_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"missing_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"requested_by\": \"ada\"\n    }\n  ]\n}\n",
        ),
        (
            "MissingLandingAccepted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A person accepted the branch without the landing it lost.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"branch_revision\",\n    \"missing_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"missing_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-004b-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-004c-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"branch_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"missing_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "MissingLandingRestored",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The branch has the lost landing again.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"branch_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"branch_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The branch's last commit that Sluice knows, which holds the lost landing again.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0047-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0048-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"branch_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "PreviewDeclined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The host can't make the preview.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"preview_id\",\n    \"error_message\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"preview_id\": {\n      \"type\": \"string\"\n    },\n    \"error_message\": {\n      \"type\": \"string\",\n      \"description\": \"The host's own words.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0061-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"preview_id\": \"pv4\",\n      \"error_message\": \"The host does not have this repository.\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewEnded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The preview is gone, and its ports are free.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"preview_id\",\n    \"reason\",\n    \"error_message\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"preview_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"stopped\",\n        \"expired\",\n        \"host_restarted\",\n        \"command_failed\",\n        \"checkout_missing\",\n        \"cleanup_waived\"\n      ],\n      \"description\": \"command_failed: the command ended, was lost or did not answer in time; checkout_missing: its folder was gone; cleanup_waived: a person accepted that its cleanup failed.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the command said last, cleaned and cut; null where it did not fail.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0068-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0069-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"preview_id\": \"pv4\",\n      \"reason\": \"stopped\",\n      \"error_message\": null\n    }\n  ]\n}\n",
        ),
        (
            "PreviewReady",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The preview can be opened.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"preview_id\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"preview_id\": {\n      \"type\": \"string\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0064-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0065-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"preview_id\": \"pv4\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A member asked a host for a preview.\",\n  \"x-permission\": \"boomdrive.preview.ask\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"preview_id\",\n    \"revision\",\n    \"requested_by_member_id\",\n    \"requested_host_id\",\n    \"expires_at\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The computer that wrote the event, or null where the cloud wrote it for a member.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"preview_id\": {\n      \"type\": \"string\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"requested_by_member_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^mbr-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"requested_host_id\": {\n      \"type\": \"string\",\n      \"description\": \"The host that is to make it, by the cloud's id of it.\",\n      \"pattern\": \"^hst-[0-9a-f]{32}$\"\n    },\n    \"expires_at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\",\n      \"description\": \"The host ends the preview then, if nothing ended it before.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-005e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": null,\n      \"cause\": \"0190b1c2-005f-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"preview_id\": \"pv4\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"requested_by_member_id\": \"mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f\",\n      \"requested_host_id\": \"hst-0123456789abcdef0123456789abcdef\",\n      \"expires_at\": \"2026-12-25T11:20:04Z\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The preview's command started.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"preview_id\",\n    \"revision\",\n    \"addresses\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"preview_id\": {\n      \"type\": \"string\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"addresses\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"label\": {\n            \"type\": \"string\",\n            \"description\": \"The name that the branch's settings give it.\"\n          },\n          \"url\": {\n            \"type\": \"string\"\n          }\n        },\n        \"required\": [\n          \"label\",\n          \"url\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record for each address that a person opens.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0062-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0063-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"preview_id\": \"pv4\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"addresses\": [\n        {\n          \"label\": \"web\",\n          \"url\": \"http://localhost:20001\"\n        }\n      ]\n    }\n  ]\n}\n",
        ),
        (
            "PreviewStopRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A member asked for the preview to end.\",\n  \"x-permission\": \"boomdrive.preview.ask\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"preview_id\",\n    \"requested_by_member_id\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The computer that wrote the event, or null where the cloud wrote it for a member.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"preview_id\": {\n      \"type\": \"string\"\n    },\n    \"requested_by_member_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^mbr-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0066-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": null,\n      \"cause\": \"0190b1c2-0067-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"preview_id\": \"pv4\",\n      \"requested_by_member_id\": \"mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f\"\n    }\n  ]\n}\n",
        ),
        (
            "ReorderRefused",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The new order isn't possible.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"error_message\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"error_message\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-000a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-000b-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"error_message\": \"The submission is already landing.\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "ReorderRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Someone asked to change a submission's priority or order.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"requested_by\",\n    \"land_after_submission_ids\",\n    \"priority\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The program or person that asked.\"\n    },\n    \"land_after_submission_ids\": {\n      \"type\": [\n        \"array\",\n        \"null\"\n      ],\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"Null leaves the order as it is.\"\n    },\n    \"priority\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"Null leaves the priority as it is.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0008-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0009-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"requested_by\": \"flume\",\n      \"land_after_submission_ids\": [\n        \"s2c9d\"\n      ],\n      \"priority\": 5\n    }\n  ]\n}\n",
        ),
        (
            "RequiredChecksRemoved",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A combination's own changes delete required checks, so those need no result.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"combination_id\",\n    \"removed_checks\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\"\n    },\n    \"removed_checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      }\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0018-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0019-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"combination_id\": \"c17\",\n      \"removed_checks\": [\n        \"cli:old-test\"\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "RunClaimed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A host took a run, for itself or for a pool job.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"pool\",\n    \"pool_job_number\",\n    \"runs_every_check\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"pool\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"pool_job_number\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"Sluice's own number of the job, counted within this branch and given before the pool starts it.\",\n      \"maximum\": 9007199254740991\n    },\n    \"runs_every_check\": {\n      \"type\": \"boolean\",\n      \"description\": \"True where Sluice could not read what the work changes, so that every check of the run runs, also where that was found out after the run was planned.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0022-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0023-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"pool\": null,\n      \"pool_job_number\": null,\n      \"runs_every_check\": false\n    }\n  ]\n}\n",
        ),
        (
            "RunDeclined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A host can't do a run.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"error_message\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"error_message\": {\n      \"type\": \"string\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0024-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0025-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"error_message\": \"The host has no Docker.\"\n    }\n  ]\n}\n",
        ),
        (
            "RunFinished",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A run ended and reported.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"claim_event_id\",\n    \"timed_out\",\n    \"platform\",\n    \"confinement\",\n    \"isolated_from_agents\",\n    \"cpu_limit\",\n    \"memory_limit_bytes\",\n    \"network_access\",\n    \"docker_access\",\n    \"executor_grant\",\n    \"duration_ms\",\n    \"output_sha256\",\n    \"signature_event_ids\",\n    \"settings_refused\",\n    \"executor_refusal\",\n    \"executor_report_error_message\",\n    \"quarantine_list_error_message\",\n    \"counts_toward_retry_limit\",\n    \"file_host\",\n    \"check_results\",\n    \"check_result_count\",\n    \"estimated_duration_ms\",\n    \"pool_job_url\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"claim_event_id\": {\n      \"type\": \"string\",\n      \"description\": \"The run's first claim; an end of any other claim is ignored.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"timed_out\": {\n      \"type\": \"boolean\"\n    },\n    \"platform\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"confinement\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What confined it. One of: none, sandbox, container, virtual_machine; or null.\",\n      \"pattern\": \"^(none|sandbox|container|virtual_machine)$\"\n    },\n    \"isolated_from_agents\": {\n      \"type\": [\n        \"boolean\",\n        \"null\"\n      ],\n      \"description\": \"No agent session could reach it; null where no executor is known.\"\n    },\n    \"cpu_limit\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"memory_limit_bytes\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"network_access\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^(denied|localhost|allowed)$\",\n      \"description\": \"One of: denied, localhost, allowed; or null.\"\n    },\n    \"docker_access\": {\n      \"type\": [\n        \"boolean\",\n        \"null\"\n      ],\n      \"description\": \"Null where no executor is known.\"\n    },\n    \"executor_grant\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the executor let the run reach, in one short text: a digest of the sandbox's settings, or the version of the open executor. A saved pass counts only for a run with the same.\"\n    },\n    \"duration_ms\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"output_sha256\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^[0-9a-f]{64}$\",\n      \"description\": \"The file with what it printed.\"\n    },\n    \"signature_event_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"The RunResultSigned events that belong to it.\"\n    },\n    \"settings_refused\": {\n      \"type\": \"boolean\",\n      \"description\": \"The host or the pool's job that had the run refused the settings of the commit, so they are read again.\"\n    },\n    \"executor_refusal\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the executor says that it refused the run, such as a name on the network or a folder; it is read after a check did not pass, and a failed check stays failed.\"\n    },\n    \"executor_report_error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Why the executor's own report of that could not be read.\"\n    },\n    \"quarantine_list_error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Why the list of quarantined tests could not be read, so that each failed test counts.\"\n    },\n    \"counts_toward_retry_limit\": {\n      \"type\": \"boolean\",\n      \"description\": \"Some checks got no result; three such runs in a row end the retries.\"\n    },\n    \"file_host\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The host that has the files, or null when the registry does.\"\n    },\n    \"check_results\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"check\": {\n            \"type\": \"string\"\n          },\n          \"cache_key\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"outcome\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"What happened.\"\n          },\n          \"outcome_for_gate\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"Differs from outcome when only quarantined tests failed.\"\n          },\n          \"not_counted_reason\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.\",\n            \"pattern\": \"^(unverified_cache_entry|untrusted_signer|record_not_saved)$\"\n          },\n          \"from_cache\": {\n            \"type\": \"boolean\"\n          },\n          \"never_cached\": {\n            \"type\": \"boolean\"\n          },\n          \"failed_dependencies\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50 tasks it needed that failed.\"\n          },\n          \"missing_input_file\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"A file the check reads that is not on the branch.\"\n          },\n          \"error_message\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"duration_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"attempt_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"cpu_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"peak_memory_bytes\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"failed_tests\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"failed_test_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"description\": \"All failed tests, also those past the first 50; null when the report could not be read.\",\n            \"maximum\": 9007199254740991\n          },\n          \"quarantined_tests_passed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"quarantined_tests_failed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50; these do not fail the check.\"\n          },\n          \"test_report_sha256\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"pattern\": \"^[0-9a-f]{64}$\"\n          }\n        },\n        \"required\": [\n          \"check\",\n          \"cache_key\",\n          \"outcome\",\n          \"outcome_for_gate\",\n          \"not_counted_reason\",\n          \"from_cache\",\n          \"never_cached\",\n          \"failed_dependencies\",\n          \"missing_input_file\",\n          \"error_message\",\n          \"duration_ms\",\n          \"attempt_count\",\n          \"cpu_ms\",\n          \"peak_memory_bytes\",\n          \"failed_tests\",\n          \"failed_test_count\",\n          \"quarantined_tests_passed\",\n          \"quarantined_tests_failed\",\n          \"test_report_sha256\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record per check, 200 at most; more go into CheckResultsRecorded first.\"\n    },\n    \"check_result_count\": {\n      \"type\": \"integer\",\n      \"description\": \"All of them, so a missing part is seen.\",\n      \"maximum\": 9007199254740991\n    },\n    \"estimated_duration_ms\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"With nothing cached.\",\n      \"maximum\": 9007199254740991\n    },\n    \"pool_job_url\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-002c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-002d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"claim_event_id\": \"0190b1c2-002e-7c3e-9e21-4f0d6b7c8a91\",\n      \"timed_out\": false,\n      \"platform\": \"linux-x64\",\n      \"confinement\": \"sandbox\",\n      \"isolated_from_agents\": true,\n      \"cpu_limit\": 4,\n      \"memory_limit_bytes\": 8589934592,\n      \"network_access\": \"localhost\",\n      \"docker_access\": false,\n      \"executor_grant\": \"sandbox:5c5c\",\n      \"duration_ms\": 83000,\n      \"output_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\",\n      \"signature_event_ids\": [\n        \"0190b1c2-0f00-7c3e-9e21-4f0d6b7c8a91\"\n      ],\n      \"settings_refused\": false,\n      \"executor_refusal\": null,\n      \"executor_report_error_message\": null,\n      \"quarantine_list_error_message\": null,\n      \"counts_toward_retry_limit\": false,\n      \"file_host\": \"studio\",\n      \"check_results\": [\n        {\n          \"check\": \"cli:test\",\n          \"cache_key\": \"c4ca4238a0b92382\",\n          \"outcome\": \"failed\",\n          \"outcome_for_gate\": \"failed\",\n          \"not_counted_reason\": null,\n          \"from_cache\": false,\n          \"never_cached\": false,\n          \"failed_dependencies\": [],\n          \"missing_input_file\": null,\n          \"error_message\": null,\n          \"duration_ms\": 81200,\n          \"attempt_count\": 1,\n          \"cpu_ms\": 240100,\n          \"peak_memory_bytes\": 734003200,\n          \"failed_tests\": [\n            \"cli::a_refund_is_refused\"\n          ],\n          \"failed_test_count\": 1,\n          \"quarantined_tests_passed\": [],\n          \"quarantined_tests_failed\": [],\n          \"test_report_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\"\n        }\n      ],\n      \"check_result_count\": 1,\n      \"estimated_duration_ms\": 190000,\n      \"pool_job_url\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0f10-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0f11-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:40:00Z\",\n      \"run_id\": \"c18/0\",\n      \"claim_event_id\": \"0190b1c2-0f12-7c3e-9e21-4f0d6b7c8a91\",\n      \"timed_out\": false,\n      \"platform\": \"linux-x64\",\n      \"confinement\": \"sandbox\",\n      \"isolated_from_agents\": true,\n      \"cpu_limit\": 4,\n      \"memory_limit_bytes\": 8589934592,\n      \"network_access\": \"localhost\",\n      \"docker_access\": false,\n      \"executor_grant\": \"sandbox:5c5c\",\n      \"duration_ms\": 83000,\n      \"output_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\",\n      \"signature_event_ids\": [\n        \"0190b1c2-0f13-7c3e-9e21-4f0d6b7c8a91\"\n      ],\n      \"settings_refused\": false,\n      \"executor_refusal\": \"network: registry.npmjs.org:443\",\n      \"executor_report_error_message\": \"the last line of the report is not whole JSON\",\n      \"quarantine_list_error_message\": \"the store did not answer in 10 s\",\n      \"counts_toward_retry_limit\": false,\n      \"file_host\": \"studio\",\n      \"check_results\": [\n        {\n          \"check\": \"cli:test\",\n          \"cache_key\": \"c4ca4238a0b92382\",\n          \"outcome\": \"failed\",\n          \"outcome_for_gate\": \"failed\",\n          \"not_counted_reason\": null,\n          \"from_cache\": false,\n          \"never_cached\": false,\n          \"failed_dependencies\": [],\n          \"missing_input_file\": null,\n          \"error_message\": null,\n          \"duration_ms\": 81200,\n          \"attempt_count\": 1,\n          \"cpu_ms\": 240100,\n          \"peak_memory_bytes\": 734003200,\n          \"failed_tests\": [\n            \"cli::a_refund_is_refused\"\n          ],\n          \"failed_test_count\": 1,\n          \"quarantined_tests_passed\": [],\n          \"quarantined_tests_failed\": [],\n          \"test_report_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\"\n        }\n      ],\n      \"check_result_count\": 1,\n      \"estimated_duration_ms\": 190000,\n      \"pool_job_url\": null\n    }\n  ]\n}\n",
        ),
        (
            "RunLost",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A run ended without a report. One that never started does not count toward the retry limit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"claim_event_id\",\n    \"reason\",\n    \"error_message\",\n    \"failed_step\",\n    \"settings_refused\",\n    \"output_sha256\",\n    \"file_host\",\n    \"lead_term\",\n    \"pool_job_url\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"claim_event_id\": {\n      \"type\": \"string\",\n      \"description\": \"The run's first claim. An event of any other claim is ignored.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"not_started\",\n        \"executor_stopped\",\n        \"host_went_silent\",\n        \"result_refused\"\n      ],\n      \"description\": \"result_refused: the store took no result, for example since it was too large.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"failed_step\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The step of the start that failed, such as equip, checkout, room or dispatch; null where the run started or no step is known.\"\n    },\n    \"settings_refused\": {\n      \"type\": \"boolean\",\n      \"description\": \"The host or the pool's job that had the run refused the settings of the commit, so they are read again.\"\n    },\n    \"output_sha256\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^[0-9a-f]{64}$\",\n      \"description\": \"The file with what it printed.\"\n    },\n    \"file_host\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The host that has the file, or null when the registry does or there is none.\"\n    },\n    \"lead_term\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"Null when the host that claimed the run writes it itself.\",\n      \"maximum\": 9007199254740991\n    },\n    \"pool_job_url\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-002f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0030-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"claim_event_id\": \"0190b1c2-0031-7c3e-9e21-4f0d6b7c8a91\",\n      \"reason\": \"host_went_silent\",\n      \"error_message\": null,\n      \"failed_step\": null,\n      \"settings_refused\": false,\n      \"output_sha256\": null,\n      \"file_host\": null,\n      \"lead_term\": 7,\n      \"pool_job_url\": null\n    }\n  ]\n}\n",
        ),
        (
            "RunPlanned",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A run of checks was created, and a host may claim it.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"combination_id\",\n    \"planned_run_count\",\n    \"checks\",\n    \"platform\",\n    \"ignore_cache\",\n    \"runs_every_check\",\n    \"retry_of_run_id\",\n    \"lead_term\",\n    \"check_request_id\",\n    \"branch_revision\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"combination_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for a check request; exactly one of the two is set.\"\n    },\n    \"planned_run_count\": {\n      \"type\": \"integer\",\n      \"description\": \"All runs planned for the combination or the check request, this one among them; it cannot pass while one is missing.\",\n      \"maximum\": 9007199254740991\n    },\n    \"checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      }\n    },\n    \"platform\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"ignore_cache\": {\n      \"type\": \"boolean\"\n    },\n    \"runs_every_check\": {\n      \"type\": \"boolean\",\n      \"description\": \"True where Sluice could not read what the work changes, so that every check of the run runs.\"\n    },\n    \"retry_of_run_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    },\n    \"check_request_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for a combination.\"\n    },\n    \"branch_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"For a requested commit that is not on the branch: the branch's commit that it is merged onto for the run; else null.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-001e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-001f-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"combination_id\": \"c17\",\n      \"planned_run_count\": 1,\n      \"checks\": [\n        \"cli:test\",\n        \"ui:test\"\n      ],\n      \"platform\": \"linux-x64\",\n      \"ignore_cache\": false,\n      \"runs_every_check\": false,\n      \"retry_of_run_id\": null,\n      \"lead_term\": 7,\n      \"check_request_id\": null,\n      \"branch_revision\": null\n    }\n  ]\n}\n",
        ),
        (
            "RunResultSigned",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The host signed a run's results. It comes just before RunFinished. The fields are those of the DSSE standard.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"signer\",\n    \"payload_type\",\n    \"payload\",\n    \"key_id\",\n    \"signature\",\n    \"sigstore_bundle\",\n    \"claim_event_id\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"signer\": {\n      \"type\": \"string\",\n      \"description\": \"Its name in the policy.\"\n    },\n    \"payload_type\": {\n      \"type\": \"string\"\n    },\n    \"payload\": {\n      \"type\": \"string\",\n      \"description\": \"Base64.\"\n    },\n    \"key_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"signature\": {\n      \"type\": \"string\",\n      \"description\": \"Base64.\"\n    },\n    \"sigstore_bundle\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Base64 of the Sigstore bundle that proves a workflow's signature, as JSON without its envelope, whose parts are the fields here; null where a computer's own key signed.\"\n    },\n    \"claim_event_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for an agent's own run.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0032-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0033-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"signer\": \"studio\",\n      \"payload_type\": \"application/vnd.in-toto+json\",\n      \"payload\": \"e30=\",\n      \"key_id\": \"studio\",\n      \"signature\": \"c2ln\",\n      \"sigstore_bundle\": null,\n      \"claim_event_id\": \"0190b1c2-0034-7c3e-9e21-4f0d6b7c8a91\"\n    }\n  ]\n}\n",
        ),
        (
            "RunStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The checks of a run began.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"claim_event_id\",\n    \"checks_began_at\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"claim_event_id\": {\n      \"type\": \"string\",\n      \"description\": \"The run's first claim. An event of any other claim is ignored.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"checks_began_at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\",\n      \"description\": \"For a pool job, when its checks really began.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0026-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0027-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"claim_event_id\": \"0190b1c2-0028-7c3e-9e21-4f0d6b7c8a91\",\n      \"checks_began_at\": \"2026-12-25T09:20:04Z\"\n    }\n  ]\n}\n",
        ),
        (
            "SettingsErrorFound",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"An error was found in the Sluice settings of a combination.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"combination_id\",\n    \"file\",\n    \"line\",\n    \"check\",\n    \"branch_pattern\",\n    \"broken_rule\",\n    \"sluice_version\",\n    \"error_message\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\"\n    },\n    \"file\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null where the task runner refused to list the tasks.\"\n    },\n    \"line\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"check\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The check or the settings key that is wrong.\"\n    },\n    \"branch_pattern\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The branch pattern whose settings are wrong.\"\n    },\n    \"broken_rule\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The rule of Sluice that the settings break, by its name.\"\n    },\n    \"sluice_version\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The version of Sluice that found it; an older one refuses what a newer one knows.\"\n    },\n    \"error_message\": {\n      \"type\": \"string\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-001c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-001d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"combination_id\": \"c17\",\n      \"file\": \".config/sluice.toml\",\n      \"line\": 12,\n      \"check\": \"cli:test\",\n      \"branch_pattern\": \"bolt/*\",\n      \"broken_rule\": null,\n      \"sluice_version\": \"0.142.0\",\n      \"error_message\": \"No task has this name.\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "SubmissionAlreadyLanded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Work was found on the branch that this queue did not land.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"landed_revision\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"landed_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"Its commit on the branch.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0012-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0013-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"landed_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "SubmissionNumberingStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The number that the first submission of this repository gets, so that numbers go on from the landings already on the remote. All its branches count together, but for those that only one computer has.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"first_submission_number\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"first_submission_number\": {\n      \"type\": \"integer\",\n      \"description\": \"The first of these events of this repository counts, and only before any submission.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0001-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": null,\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"first_submission_number\": 562\n    }\n  ]\n}\n",
        ),
        (
            "SubmissionRejected",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A submission caused a combination to fail, and went back to its submitter.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"combination_id\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"combination_id\": {\n      \"type\": \"string\",\n      \"description\": \"The combination that failed.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-000e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-000f-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"combination_id\": \"c17\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "SubmissionReordered",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A waiting submission got another priority or another order.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"land_after_submission_ids\",\n    \"priority\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"land_after_submission_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"Submissions that must land first.\"\n    },\n    \"priority\": {\n      \"type\": \"integer\",\n      \"description\": \"Higher lands sooner.\",\n      \"maximum\": 9007199254740991\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-000c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-000d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"land_after_submission_ids\": [\n        \"s2c9d\"\n      ],\n      \"priority\": 5,\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "SubmissionWithdrawn",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A submission left the queue without landing.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"reason\",\n    \"error_message\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"requested\",\n        \"replaced\",\n        \"invalid_order\",\n        \"group_incomplete\",\n        \"no_longer_needed\"\n      ],\n      \"description\": \"replaced: a newer submission came from the same branch, the launch has a newer lease, or the branch has a newer launch.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Why the order is not possible, or what the group lacks.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0006-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0007-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"reason\": \"requested\",\n      \"error_message\": null,\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "SubmitterKept",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A submitter kept\",\n  \"description\": \"Where this computer tells the outcome of a submission, and the trace and the span that the submission goes on. It is written to the store of this computer alone, before the submission's own event, and never leaves the computer. It counts only where the submission's event names this computer and the same branch, number and head.\",\n  \"x-permission\": \"sluice.claim\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"repository\",\n    \"branch\",\n    \"submission\",\n    \"head\",\n    \"session\",\n    \"worktree\",\n    \"trace\",\n    \"span\"\n  ],\n  \"properties\": {\n    \"repository\": {\n      \"$ref\": \"shared.schema.json#/$defs/host_path\",\n      \"description\": \"The folder of the repository's clone on this computer.\"\n    },\n    \"branch\": {\n      \"$ref\": \"shared.schema.json#/$defs/branch\",\n      \"description\": \"The branch that the work was submitted to.\"\n    },\n    \"submission\": {\n      \"$ref\": \"shared.schema.json#/$defs/submission\",\n      \"description\": \"The submission, by its number.\"\n    },\n    \"head\": {\n      \"$ref\": \"shared.schema.json#/$defs/revision\",\n      \"description\": \"The commit that was submitted.\"\n    },\n    \"session\": {\n      \"$ref\": \"shared.schema.json#/$defs/name_or_none\",\n      \"description\": \"The session to tell, or null, as for a submission of a named branch or of a pull request.\"\n    },\n    \"worktree\": {\n      \"$ref\": \"shared.schema.json#/$defs/host_path_or_none\",\n      \"description\": \"The worktree that it was submitted from, or null for a submission of a named branch or of a pull request.\"\n    },\n    \"trace\": {\n      \"$ref\": \"shared.schema.json#/$defs/trace_or_none\",\n      \"description\": \"The trace that the submission goes on, or null.\"\n    },\n    \"span\": {\n      \"$ref\": \"shared.schema.json#/$defs/trace_or_none\",\n      \"description\": \"The span that the submission goes on, or null.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"/w/r\",\n      \"branch\": \"main\",\n      \"submission\": 42,\n      \"head\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"session\": \"wrap-lines\",\n      \"worktree\": \"/w/change--wrap-lines\",\n      \"trace\": \"4bf92f3577b34da6a3ce929d0e0e4736\",\n      \"span\": \"00f067aa0ba902b7\"\n    },\n    {\n      \"repository\": \"/home/ada/shop\",\n      \"branch\": \"bolt/checkout\",\n      \"submission\": 7,\n      \"head\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"session\": null,\n      \"worktree\": null,\n      \"trace\": null,\n      \"span\": null\n    }\n  ]\n}\n",
        ),
        (
            "TestQuarantineRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"TestQuarantineRequested\",\n  \"description\": \"Someone asked that a flaky test no longer fails its check.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"requested_by\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The person who asked.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-006c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-006d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"requested_by\": \"ada\"\n    }\n  ]\n}\n",
        ),
        (
            "TestQuarantined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"TestQuarantined\",\n  \"description\": \"A flaky test no longer fails its check. It still runs.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"approved_by\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"approved_by\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"Empty when it was automatic.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991,\n      \"minimum\": 0\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-006e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-006f-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"approved_by\": [],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "TestReleased",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"TestReleased\",\n  \"description\": \"The test passed often enough, so it counts again.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"passes_in_a_row\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"passes_in_a_row\": {\n      \"type\": \"integer\",\n      \"maximum\": 9007199254740991,\n      \"minimum\": 0\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991,\n      \"minimum\": 0\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0070-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0071-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"passes_in_a_row\": 20,\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "WithdrawalRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Someone asked to take a submission out of the queue.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"requested_by\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The program or person that asked.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0004-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0005-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"requested_by\": \"flume\"\n    }\n  ]\n}\n",
        ),
        (
            "WorkSubmitted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"One piece of work was submitted to land on the branch.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"submission_id\",\n    \"source_branch\",\n    \"pull_request\",\n    \"head_revision\",\n    \"title\",\n    \"submitted_by\",\n    \"launch_id\",\n    \"lease_number\",\n    \"drive_id\",\n    \"launch_event_number\",\n    \"promotion_policy\",\n    \"land_after_submission_ids\",\n    \"priority\",\n    \"merges_base_branch\",\n    \"group_id\",\n    \"group_size\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\",\n      \"description\": \"Its number, such as #42, is its place among the submissions of this repository.\"\n    },\n    \"source_branch\": {\n      \"type\": \"string\",\n      \"description\": \"The branch the work is on; a newer submission from the same branch replaces the older.\"\n    },\n    \"pull_request\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"Its number.\",\n      \"maximum\": 9007199254740991\n    },\n    \"head_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"Commit submitted.\"\n    },\n    \"title\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"submitted_by\": {\n      \"type\": \"string\",\n      \"description\": \"The program or person that submitted it.\"\n    },\n    \"launch_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The launch that the work belongs to, or null for work with no launch.\"\n    },\n    \"lease_number\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"The number of the launch's lease that Flume submits under; within one launch, a lower number never enters the queue after a higher one.\",\n      \"maximum\": 9007199254740991\n    },\n    \"drive_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The drive that the caller named, which gets the outcomes; it can be local, a drive that stays on one computer. Null where the caller named none, and then the default drive of the submitting computer gets them.\"\n    },\n    \"launch_event_number\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"The number, in Flume's log of the drive, of the launch's first event, the same under each of its leases; of two launches of one drive with work from one branch, the higher is the newer, in whatever order their work arrives. Null for work with no launch.\",\n      \"maximum\": 9007199254740991\n    },\n    \"promotion_policy\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"auto\",\n        \"manual\"\n      ],\n      \"description\": \"The caller's: manual waits for a signed approval of this commit, and auto never lowers the branch's own gate.\"\n    },\n    \"land_after_submission_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"Submissions that must land first.\"\n    },\n    \"priority\": {\n      \"type\": \"integer\",\n      \"description\": \"Higher lands sooner.\",\n      \"maximum\": 9007199254740991\n    },\n    \"merges_base_branch\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Set when the work only merges the base branch in.\"\n    },\n    \"group_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Submissions of one group enter the queue together or not at all, and replace nothing until then.\"\n    },\n    \"group_size\": {\n      \"type\": \"integer\",\n      \"description\": \"The group is complete once this many are here.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0002-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0003-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"source_branch\": \"change/wrap-lines\",\n      \"pull_request\": null,\n      \"head_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"title\": \"Wrap long lines\",\n      \"submitted_by\": \"flume\",\n      \"launch_id\": \"lch-6791e0ed211b1408b6d9da87523872c6\",\n      \"lease_number\": 2,\n      \"drive_id\": \"7b1e4c02-5d3a-4f86-9a17-2c8e6f0b4d95\",\n      \"launch_event_number\": 4711,\n      \"promotion_policy\": \"auto\",\n      \"land_after_submission_ids\": [],\n      \"priority\": 0,\n      \"merges_base_branch\": null,\n      \"group_id\": null,\n      \"group_size\": 1\n    }\n  ]\n}\n",
        ),
    ],
};
