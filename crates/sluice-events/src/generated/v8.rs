// Written by `weir schema gen` from version 8 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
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
    ///True: the check runs again although a pass of it stands, and its result never changes how its key reads.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub run_again: ::std::option::Option<bool>,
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
    ///Null where a requested check showed it.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub combination_id: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The branch whose run showed it; the event's own branch is the default branch, which keeps the list, or this one where no default branch is known.
    pub found_on_branch: ::std::string::String,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    ///The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.
    pub lead_term: i64,
    pub repository: ::std::string::String,
    ///The commit that the test ran on.
    pub revision: ::std::string::String,
    pub test: ::std::string::String,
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
    ///Whether the run pushed its files; null means that no result of the run names a file.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub files_pushed: ::std::option::Option<bool>,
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
    ///result_refused: the store took no result, for example since it was too large. push_failed: the checks ran and the push did not finish; the command's words are in error_message.
    pub reason: RunLostReason,
    pub repository: ::std::string::String,
    pub run_id: ::std::string::String,
    ///The host or the pool's job that had the run refused the settings of the commit, so they are read again.
    pub settings_refused: bool,
}
///result_refused: the store took no result, for example since it was too large. push_failed: the checks ran and the push did not finish; the command's words are in error_message.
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
    #[serde(rename = "push_failed")]
    PushFailed,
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
    ///The combination whose run showed it, or null where there is none.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub combination_id: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///The branch whose run showed it, or null where a person asked.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub found_on_branch: ::std::option::Option<::std::string::String>,
    ///The computer that wrote the event.
    pub host: ::std::string::String,
    pub repository: ::std::string::String,
    ///The program or person that asked: sluice, where a computer found the test flaky and asked by itself.
    pub requested_by: ::std::string::String,
    ///The commit that the test ran on, or null where a person asked.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub revision: ::std::option::Option<::std::string::String>,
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
    ///One plain record per approval; empty when it was automatic.
    pub approvals: ::std::vec::Vec<TestQuarantinedApprovalsItem>,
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
///`TestQuarantinedApprovalsItem`
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub struct TestQuarantinedApprovalsItem {
    pub approved_at: ::std::string::String,
    pub approved_by: ::std::string::String,
    ///The entry of the list that was approved: the SHA-256 of the repository, the check and the test.
    pub approved_entry_sha256: ::std::string::String,
    pub signature: ::std::string::String,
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
impl ::livestore_schema::SchemaType for BranchProblemFoundReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "input_file_missing",
            "settings_invalid",
        ])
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
            "push_failed",
        ])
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
impl ::livestore_schema::SchemaType for TestQuarantinedApprovalsItem {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "approved_at",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "approved_by",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "approved_entry_sha256",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "signature",
                <::std::string::String as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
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
    shared: ::std::option::Option::None,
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
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Someone asked for checks of a commit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check_request_id\",\n    \"revision\",\n    \"check\",\n    \"matching_checks\",\n    \"source_branch\",\n    \"launch_id\",\n    \"requested_by\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check_request_id\": {\n      \"type\": \"string\",\n      \"description\": \"One for each commit of a branch, so a later request for that commit adds its checks.\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"check\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The name that was asked for, or null for every required check that the commit can change.\"\n    },\n    \"matching_checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"What the name stands for at that commit; empty where no name was asked for.\"\n    },\n    \"run_again\": {\n      \"type\": \"boolean\",\n      \"description\": \"True: the check runs again although a pass of it stands, and its result never changes how its key reads.\"\n    },\n    \"source_branch\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The branch that the commit is on; a newer request from it takes the place of one that still waits.\"\n    },\n    \"launch_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The launch that the work belongs to, or null for work with no launch.\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The program or person that asked.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0054-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0055-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check_request_id\": \"q5\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"check\": \"cli:test\",\n      \"matching_checks\": [\n        \"cli:test-unit\",\n        \"cli:test-seam\"\n      ],\n      \"run_again\": false,\n      \"source_branch\": null,\n      \"launch_id\": null,\n      \"requested_by\": \"flume\"\n    }\n  ]\n}\n",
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
            "ExternalCallFinished",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"That call ended.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"call_id\",\n    \"outcome\",\n    \"error_message\",\n    \"created_id\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"call_id\": {\n      \"type\": \"string\"\n    },\n    \"outcome\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"done\",\n        \"failed\",\n        \"timed_out\",\n        \"unknown\"\n      ],\n      \"description\": \"Unknown may have happened, so it's never repeated.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"created_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the forge calls the thing it made.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-005a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-005b-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"call_id\": \"x21\",\n      \"outcome\": \"done\",\n      \"error_message\": null,\n      \"created_id\": \"991\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "ExternalCallStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice is about to change something outside itself, other than the push of a landing.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"call_id\",\n    \"call_type\",\n    \"target\",\n    \"run_id\",\n    \"from_revision\",\n    \"to_revision\",\n    \"moved_to_ref\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"call_id\": {\n      \"type\": \"string\"\n    },\n    \"call_type\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"push_ref\",\n        \"start_workflow\",\n        \"report_check\",\n        \"comment\",\n        \"send_report\"\n      ]\n    },\n    \"target\": {\n      \"type\": \"string\",\n      \"description\": \"What the call acts on: the full name of a ref, a pull request, a commit, or the pool that runs a workflow.\"\n    },\n    \"run_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The run that the workflow does; null for any other call.\"\n    },\n    \"from_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"For push_ref, where the ref was; null where it was not there.\"\n    },\n    \"to_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"For push_ref, where the ref goes; null for any other call.\"\n    },\n    \"moved_to_ref\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"For push_ref, the ref that an old branch is moved aside to.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0058-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0059-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"call_id\": \"x21\",\n      \"call_type\": \"comment\",\n      \"target\": \"pull/88\",\n      \"run_id\": null,\n      \"from_revision\": null,\n      \"to_revision\": null,\n      \"moved_to_ref\": null,\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "FlakyTestFound",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A test failed and then passed on a retry.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"found_on_branch\",\n    \"revision\",\n    \"combination_id\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"found_on_branch\": {\n      \"type\": \"string\",\n      \"description\": \"The branch whose run showed it; the event's own branch is the default branch, which keeps the list, or this one where no default branch is known.\"\n    },\n    \"revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit that the test ran on.\"\n    },\n    \"combination_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null where a requested check showed it.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-006a-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-006b-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"found_on_branch\": \"bolt/wrap-lines\",\n      \"revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"combination_id\": \"c17\",\n      \"lead_term\": 7\n    }\n  ]\n}\n",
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
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A run ended and reported.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"claim_event_id\",\n    \"timed_out\",\n    \"platform\",\n    \"confinement\",\n    \"isolated_from_agents\",\n    \"cpu_limit\",\n    \"memory_limit_bytes\",\n    \"network_access\",\n    \"docker_access\",\n    \"executor_grant\",\n    \"duration_ms\",\n    \"output_sha256\",\n    \"signature_event_ids\",\n    \"settings_refused\",\n    \"executor_refusal\",\n    \"executor_report_error_message\",\n    \"quarantine_list_error_message\",\n    \"counts_toward_retry_limit\",\n    \"file_host\",\n    \"check_results\",\n    \"check_result_count\",\n    \"estimated_duration_ms\",\n    \"pool_job_url\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"claim_event_id\": {\n      \"type\": \"string\",\n      \"description\": \"The run's first claim; an end of any other claim is ignored.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"timed_out\": {\n      \"type\": \"boolean\"\n    },\n    \"platform\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"confinement\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What confined it. One of: none, sandbox, container, virtual_machine; or null.\",\n      \"pattern\": \"^(none|sandbox|container|virtual_machine)$\"\n    },\n    \"isolated_from_agents\": {\n      \"type\": [\n        \"boolean\",\n        \"null\"\n      ],\n      \"description\": \"No agent session could reach it; null where no executor is known.\"\n    },\n    \"cpu_limit\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"memory_limit_bytes\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"network_access\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^(denied|localhost|allowed)$\",\n      \"description\": \"One of: denied, localhost, allowed; or null.\"\n    },\n    \"docker_access\": {\n      \"type\": [\n        \"boolean\",\n        \"null\"\n      ],\n      \"description\": \"Null where no executor is known.\"\n    },\n    \"executor_grant\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the executor let the run reach, in one short text: a digest of the sandbox's settings, or the version of the open executor. A saved pass counts only for a run with the same.\"\n    },\n    \"duration_ms\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"maximum\": 9007199254740991\n    },\n    \"output_sha256\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^[0-9a-f]{64}$\",\n      \"description\": \"The file with what it printed.\"\n    },\n    \"signature_event_ids\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      },\n      \"description\": \"The RunResultSigned events that belong to it.\"\n    },\n    \"settings_refused\": {\n      \"type\": \"boolean\",\n      \"description\": \"The host or the pool's job that had the run refused the settings of the commit, so they are read again.\"\n    },\n    \"executor_refusal\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What the executor says that it refused the run, such as a name on the network or a folder; it is read after a check did not pass, and a failed check stays failed.\"\n    },\n    \"executor_report_error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Why the executor's own report of that could not be read.\"\n    },\n    \"quarantine_list_error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Why the list of quarantined tests could not be read, so that each failed test counts.\"\n    },\n    \"counts_toward_retry_limit\": {\n      \"type\": \"boolean\",\n      \"description\": \"Some checks got no result; three such runs in a row end the retries.\"\n    },\n    \"file_host\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The host that has the files, or null when the registry does.\"\n    },\n    \"files_pushed\": {\n      \"type\": [\n        \"boolean\",\n        \"null\"\n      ],\n      \"description\": \"Whether the run pushed its files; null means that no result of the run names a file.\"\n    },\n    \"check_results\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"check\": {\n            \"type\": \"string\"\n          },\n          \"cache_key\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"outcome\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"What happened.\"\n          },\n          \"outcome_for_gate\": {\n            \"type\": \"string\",\n            \"enum\": [\n              \"passed\",\n              \"failed\",\n              \"no_result\"\n            ],\n            \"description\": \"Differs from outcome when only quarantined tests failed.\"\n          },\n          \"not_counted_reason\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"Why a pass does not count. One of: unverified_cache_entry, untrusted_signer, record_not_saved; or null.\",\n            \"pattern\": \"^(unverified_cache_entry|untrusted_signer|record_not_saved)$\"\n          },\n          \"from_cache\": {\n            \"type\": \"boolean\"\n          },\n          \"never_cached\": {\n            \"type\": \"boolean\"\n          },\n          \"failed_dependencies\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50 tasks it needed that failed.\"\n          },\n          \"missing_input_file\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"description\": \"A file the check reads that is not on the branch.\"\n          },\n          \"error_message\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ]\n          },\n          \"duration_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"attempt_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"cpu_ms\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"peak_memory_bytes\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"maximum\": 9007199254740991\n          },\n          \"failed_tests\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"failed_test_count\": {\n            \"type\": [\n              \"integer\",\n              \"null\"\n            ],\n            \"description\": \"All failed tests, also those past the first 50; null when the report could not be read.\",\n            \"maximum\": 9007199254740991\n          },\n          \"quarantined_tests_passed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50.\"\n          },\n          \"quarantined_tests_failed\": {\n            \"type\": \"array\",\n            \"items\": {\n              \"type\": \"string\"\n            },\n            \"description\": \"The first 50; these do not fail the check.\"\n          },\n          \"test_report_sha256\": {\n            \"type\": [\n              \"string\",\n              \"null\"\n            ],\n            \"pattern\": \"^[0-9a-f]{64}$\"\n          }\n        },\n        \"required\": [\n          \"check\",\n          \"cache_key\",\n          \"outcome\",\n          \"outcome_for_gate\",\n          \"not_counted_reason\",\n          \"from_cache\",\n          \"never_cached\",\n          \"failed_dependencies\",\n          \"missing_input_file\",\n          \"error_message\",\n          \"duration_ms\",\n          \"attempt_count\",\n          \"cpu_ms\",\n          \"peak_memory_bytes\",\n          \"failed_tests\",\n          \"failed_test_count\",\n          \"quarantined_tests_passed\",\n          \"quarantined_tests_failed\",\n          \"test_report_sha256\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record per check, 200 at most; more go into CheckResultsRecorded first.\"\n    },\n    \"check_result_count\": {\n      \"type\": \"integer\",\n      \"description\": \"All of them, so a missing part is seen.\",\n      \"maximum\": 9007199254740991\n    },\n    \"estimated_duration_ms\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"With nothing cached.\",\n      \"maximum\": 9007199254740991\n    },\n    \"pool_job_url\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-002c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-002d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"claim_event_id\": \"0190b1c2-002e-7c3e-9e21-4f0d6b7c8a91\",\n      \"timed_out\": false,\n      \"platform\": \"linux-x64\",\n      \"confinement\": \"sandbox\",\n      \"isolated_from_agents\": true,\n      \"cpu_limit\": 4,\n      \"memory_limit_bytes\": 8589934592,\n      \"network_access\": \"localhost\",\n      \"docker_access\": false,\n      \"executor_grant\": \"sandbox:5c5c\",\n      \"duration_ms\": 83000,\n      \"output_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\",\n      \"signature_event_ids\": [\n        \"0190b1c2-0f00-7c3e-9e21-4f0d6b7c8a91\"\n      ],\n      \"settings_refused\": false,\n      \"executor_refusal\": null,\n      \"executor_report_error_message\": null,\n      \"quarantine_list_error_message\": null,\n      \"counts_toward_retry_limit\": false,\n      \"file_host\": \"studio\",\n      \"files_pushed\": true,\n      \"check_results\": [\n        {\n          \"check\": \"cli:test\",\n          \"cache_key\": \"c4ca4238a0b92382\",\n          \"outcome\": \"failed\",\n          \"outcome_for_gate\": \"failed\",\n          \"not_counted_reason\": null,\n          \"from_cache\": false,\n          \"never_cached\": false,\n          \"failed_dependencies\": [],\n          \"missing_input_file\": null,\n          \"error_message\": null,\n          \"duration_ms\": 81200,\n          \"attempt_count\": 1,\n          \"cpu_ms\": 240100,\n          \"peak_memory_bytes\": 734003200,\n          \"failed_tests\": [\n            \"cli::a_refund_is_refused\"\n          ],\n          \"failed_test_count\": 1,\n          \"quarantined_tests_passed\": [],\n          \"quarantined_tests_failed\": [],\n          \"test_report_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\"\n        }\n      ],\n      \"check_result_count\": 1,\n      \"estimated_duration_ms\": 190000,\n      \"pool_job_url\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0f10-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0f11-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:40:00Z\",\n      \"run_id\": \"c18/0\",\n      \"claim_event_id\": \"0190b1c2-0f12-7c3e-9e21-4f0d6b7c8a91\",\n      \"timed_out\": false,\n      \"platform\": \"linux-x64\",\n      \"confinement\": \"sandbox\",\n      \"isolated_from_agents\": true,\n      \"cpu_limit\": 4,\n      \"memory_limit_bytes\": 8589934592,\n      \"network_access\": \"localhost\",\n      \"docker_access\": false,\n      \"executor_grant\": \"sandbox:5c5c\",\n      \"duration_ms\": 83000,\n      \"output_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\",\n      \"signature_event_ids\": [\n        \"0190b1c2-0f13-7c3e-9e21-4f0d6b7c8a91\"\n      ],\n      \"settings_refused\": false,\n      \"executor_refusal\": \"network: registry.npmjs.org:443\",\n      \"executor_report_error_message\": \"the last line of the report is not whole JSON\",\n      \"quarantine_list_error_message\": \"the store did not answer in 10 s\",\n      \"counts_toward_retry_limit\": false,\n      \"file_host\": \"studio\",\n      \"files_pushed\": true,\n      \"check_results\": [\n        {\n          \"check\": \"cli:test\",\n          \"cache_key\": \"c4ca4238a0b92382\",\n          \"outcome\": \"failed\",\n          \"outcome_for_gate\": \"failed\",\n          \"not_counted_reason\": null,\n          \"from_cache\": false,\n          \"never_cached\": false,\n          \"failed_dependencies\": [],\n          \"missing_input_file\": null,\n          \"error_message\": null,\n          \"duration_ms\": 81200,\n          \"attempt_count\": 1,\n          \"cpu_ms\": 240100,\n          \"peak_memory_bytes\": 734003200,\n          \"failed_tests\": [\n            \"cli::a_refund_is_refused\"\n          ],\n          \"failed_test_count\": 1,\n          \"quarantined_tests_passed\": [],\n          \"quarantined_tests_failed\": [],\n          \"test_report_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\"\n        }\n      ],\n      \"check_result_count\": 1,\n      \"estimated_duration_ms\": 190000,\n      \"pool_job_url\": null\n    }\n  ]\n}\n",
        ),
        (
            "RunLost",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A run ended without a report. One that never started does not count toward the retry limit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"claim_event_id\",\n    \"reason\",\n    \"error_message\",\n    \"failed_step\",\n    \"settings_refused\",\n    \"output_sha256\",\n    \"file_host\",\n    \"lead_term\",\n    \"pool_job_url\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"claim_event_id\": {\n      \"type\": \"string\",\n      \"description\": \"The run's first claim. An event of any other claim is ignored.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"not_started\",\n        \"executor_stopped\",\n        \"host_went_silent\",\n        \"result_refused\",\n        \"push_failed\"\n      ],\n      \"description\": \"result_refused: the store took no result, for example since it was too large. push_failed: the checks ran and the push did not finish; the command's words are in error_message.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"failed_step\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The step of the start that failed, such as equip, checkout, room or dispatch; null where the run started or no step is known.\"\n    },\n    \"settings_refused\": {\n      \"type\": \"boolean\",\n      \"description\": \"The host or the pool's job that had the run refused the settings of the commit, so they are read again.\"\n    },\n    \"output_sha256\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^[0-9a-f]{64}$\",\n      \"description\": \"The file with what it printed.\"\n    },\n    \"file_host\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The host that has the file, or null when the registry does or there is none.\"\n    },\n    \"lead_term\": {\n      \"type\": [\n        \"integer\",\n        \"null\"\n      ],\n      \"description\": \"Null when the host that claimed the run writes it itself.\",\n      \"maximum\": 9007199254740991\n    },\n    \"pool_job_url\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-002f-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0030-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"claim_event_id\": \"0190b1c2-0031-7c3e-9e21-4f0d6b7c8a91\",\n      \"reason\": \"host_went_silent\",\n      \"error_message\": null,\n      \"failed_step\": null,\n      \"settings_refused\": false,\n      \"output_sha256\": null,\n      \"file_host\": null,\n      \"lead_term\": 7,\n      \"pool_job_url\": null\n    }\n  ]\n}\n",
        ),
        (
            "RunPlanned",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A run of checks was created, and a host may claim it.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"combination_id\",\n    \"planned_run_count\",\n    \"checks\",\n    \"platform\",\n    \"ignore_cache\",\n    \"runs_every_check\",\n    \"retry_of_run_id\",\n    \"lead_term\",\n    \"check_request_id\",\n    \"branch_revision\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"combination_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for a check request; exactly one of the two is set.\"\n    },\n    \"planned_run_count\": {\n      \"type\": \"integer\",\n      \"description\": \"All runs planned for the combination or the check request, this one among them; it cannot pass while one is missing.\",\n      \"maximum\": 9007199254740991\n    },\n    \"checks\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"string\"\n      }\n    },\n    \"platform\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"ignore_cache\": {\n      \"type\": \"boolean\"\n    },\n    \"runs_every_check\": {\n      \"type\": \"boolean\",\n      \"description\": \"True where Sluice could not read what the work changes, so that every check of the run runs.\"\n    },\n    \"retry_of_run_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    },\n    \"check_request_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for a combination.\"\n    },\n    \"branch_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"For a requested commit that is not on the branch: the branch's commit that it is merged onto for the run; else null.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-001e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-001f-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"combination_id\": \"c17\",\n      \"planned_run_count\": 1,\n      \"checks\": [\n        \"cli:test\",\n        \"ui:test\"\n      ],\n      \"platform\": \"linux-x64\",\n      \"ignore_cache\": false,\n      \"runs_every_check\": false,\n      \"retry_of_run_id\": null,\n      \"lead_term\": 7,\n      \"check_request_id\": null,\n      \"branch_revision\": null\n    }\n  ]\n}\n",
        ),
        (
            "RunResultSigned",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The host signed a run's results. It comes just before RunFinished. The fields are those of the DSSE standard.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"run_id\",\n    \"signer\",\n    \"payload_type\",\n    \"payload\",\n    \"key_id\",\n    \"signature\",\n    \"sigstore_bundle\",\n    \"claim_event_id\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"run_id\": {\n      \"type\": \"string\"\n    },\n    \"signer\": {\n      \"type\": \"string\",\n      \"description\": \"Its name in the policy.\"\n    },\n    \"payload_type\": {\n      \"type\": \"string\"\n    },\n    \"payload\": {\n      \"type\": \"string\",\n      \"description\": \"Base64.\"\n    },\n    \"key_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    },\n    \"signature\": {\n      \"type\": \"string\",\n      \"description\": \"Base64.\"\n    },\n    \"sigstore_bundle\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Base64 of the Sigstore bundle that proves a workflow's signature, as JSON without its envelope, whose parts are the fields here; null where a computer's own key signed.\"\n    },\n    \"claim_event_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"Null for an agent's own run.\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0032-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0033-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/0\",\n      \"signer\": \"studio\",\n      \"payload_type\": \"application/vnd.in-toto+json\",\n      \"payload\": \"e30=\",\n      \"key_id\": \"studio\",\n      \"signature\": \"c2ln\",\n      \"sigstore_bundle\": null,\n      \"claim_event_id\": \"0190b1c2-0034-7c3e-9e21-4f0d6b7c8a91\"\n    },\n    {\n      \"event_id\": \"0190b1c2-0035-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0037-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"run_id\": \"c17/1\",\n      \"signer\": \"pool-ubuntu\",\n      \"payload_type\": \"application/vnd.in-toto+json\",\n      \"payload\": \"e30=\",\n      \"key_id\": null,\n      \"signature\": \"c2ln\",\n      \"sigstore_bundle\": \"eyJtZWRpYVR5cGUiOiJhcHBsaWNhdGlvbi92bmQuZGV2LnNpZ3N0b3JlLmJ1bmRsZS52MC4zK2pzb24iLCJ2ZXJpZmljYXRpb25NYXRlcmlhbCI6eyJ0aW1lc3RhbXBWZXJpZmljYXRpb25EYXRhIjp7InJmYzMxNjFUaW1lc3RhbXBzIjpbeyJzaWduZWRUaW1lc3RhbXAiOiJjM1JoYlhBPSJ9XX0sImNlcnRpZmljYXRlIjp7InJhd0J5dGVzIjoiWTJWeWRBPT0ifX19\",\n      \"claim_event_id\": \"0190b1c2-0036-7c3e-9e21-4f0d6b7c8a91\"\n    }\n  ]\n}\n",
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
            "TestQuarantineRequested",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Someone asked that a flaky test no longer fails its check.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"requested_by\",\n    \"found_on_branch\",\n    \"revision\",\n    \"combination_id\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"requested_by\": {\n      \"type\": \"string\",\n      \"description\": \"The program or person that asked: sluice, where a computer found the test flaky and asked by itself.\"\n    },\n    \"found_on_branch\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The branch whose run showed it, or null where a person asked.\"\n    },\n    \"revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit that the test ran on, or null where a person asked.\"\n    },\n    \"combination_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The combination whose run showed it, or null where there is none.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-006c-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-006d-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"requested_by\": \"ada\",\n      \"found_on_branch\": null,\n      \"revision\": null,\n      \"combination_id\": null\n    }\n  ]\n}\n",
        ),
        (
            "TestQuarantined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"A flaky test no longer fails its check. It still runs.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"approvals\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"approvals\": {\n      \"type\": \"array\",\n      \"items\": {\n        \"type\": \"object\",\n        \"properties\": {\n          \"approved_by\": {\n            \"type\": \"string\"\n          },\n          \"approved_at\": {\n            \"type\": \"string\",\n            \"format\": \"date-time\"\n          },\n          \"approved_entry_sha256\": {\n            \"type\": \"string\",\n            \"pattern\": \"^[0-9a-f]{64}$\",\n            \"description\": \"The entry of the list that was approved: the SHA-256 of the repository, the check and the test.\"\n          },\n          \"signature\": {\n            \"type\": \"string\"\n          }\n        },\n        \"required\": [\n          \"approved_by\",\n          \"approved_at\",\n          \"approved_entry_sha256\",\n          \"signature\"\n        ],\n        \"additionalProperties\": false\n      },\n      \"description\": \"One plain record per approval; empty when it was automatic.\"\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-006e-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-006f-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"approvals\": [\n        {\n          \"approved_by\": \"ada\",\n          \"approved_at\": \"2026-12-25T09:20:04Z\",\n          \"approved_entry_sha256\": \"5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c5c\",\n          \"signature\": \"c2lnbmF0dXJl\"\n        }\n      ],\n      \"lead_term\": 7\n    }\n  ]\n}\n",
        ),
        (
            "TestReleased",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The test passed often enough, so it counts again.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository\",\n    \"branch\",\n    \"branch_has_remote\",\n    \"host\",\n    \"cause\",\n    \"at\",\n    \"check\",\n    \"test\",\n    \"passes_in_a_row\",\n    \"lead_term\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository\": {\n      \"type\": \"string\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"branch_has_remote\": {\n      \"type\": \"boolean\",\n      \"description\": \"False for a branch that only this computer has.\"\n    },\n    \"host\": {\n      \"type\": \"string\",\n      \"description\": \"The computer that wrote the event.\"\n    },\n    \"cause\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The request or the event that made Sluice write this one, by its id. Null where neither did, as when a host starts or finds something at the remote.\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"type\": \"string\"\n    },\n    \"test\": {\n      \"type\": \"string\"\n    },\n    \"passes_in_a_row\": {\n      \"type\": \"integer\",\n      \"maximum\": 9007199254740991\n    },\n    \"lead_term\": {\n      \"type\": \"integer\",\n      \"description\": \"The number of the lead's term when this was decided. Ignored where an event of this branch with a higher term stands before it in the log.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0070-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository\": \"acme/shop\",\n      \"branch\": \"main\",\n      \"branch_has_remote\": true,\n      \"host\": \"studio\",\n      \"cause\": \"0190b1c2-0071-7c3e-9e21-4f0d6b7c8a91\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"check\": \"app:test\",\n      \"test\": \"cli::a_refund_is_refused\",\n      \"passes_in_a_row\": 20,\n      \"lead_term\": 7\n    }\n  ]\n}\n",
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
