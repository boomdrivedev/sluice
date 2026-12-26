// Written by `weir schema gen` from version 1 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///Sluice could not let go of a checkout, so its folder and its ports stay held. The branch's work goes on.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.CheckoutReleaseFailed")]
pub struct CheckoutReleaseFailed {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///The name that `sluice status` shows, and by which a person lets it go.
    pub checkout_name: ::std::string::String,
    ///What failed, with no credential.
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///How many times in a row it has failed.
    pub failed_count: i64,
    ///The folder of the clone on this computer.
    pub repository_path: ::std::string::String,
    ///False once it failed as often as the branch's settings allow, and for a worktree of a person's own, which no round tries again.
    pub will_retry: bool,
}
///Sluice let go of a checkout: its ports are free, and a folder that Sluice made is gone. A worktree of a person's own stays. Nothing is left of the run that it was for.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.CheckoutReleased")]
pub struct CheckoutReleased {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    pub checkout_name: ::std::string::String,
    ///The last failure, where it was let go in spite of that, with no credential.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub error_message: ::std::option::Option<::std::string::String>,
    pub event_id: ::std::string::String,
    ///True where the folder was gone before Sluice removed it.
    pub folder_was_missing: bool,
    ///The person or the program that let it go by hand, whether or not a release had failed; null where Sluice did it by itself.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub let_go_by: ::std::option::Option<::std::string::String>,
    ///False where the branch's settings give none, and where it was let go with nothing run.
    pub release_command_ran: bool,
    ///The folder of the clone on this computer.
    pub repository_path: ::std::string::String,
}
///The problem is gone.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.HostProblemFixed")]
pub struct HostProblemFixed {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    pub event_id: ::std::string::String,
    ///How many tries met it since this Sluice started.
    pub failed_count: i64,
    pub problem_id: ::std::string::String,
    ///The folder of the clone on this computer.
    pub repository_path: ::std::string::String,
}
///Something of a branch's work fails on this computer alone. It is written once for each cause, and not at each try. A cause is the reason, what was asked, and the message.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.HostProblemFound")]
pub struct HostProblemFound {
    ///What was asked for, such as a ref or a job; null where nothing was asked.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub asked_for: ::std::option::Option<::std::string::String>,
    ///The remote or the pool that was asked, by its name; each pool is a problem of its own; null for the other reasons.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub asked_of: ::std::option::Option<::std::string::String>,
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///What failed, with no credential.
    pub error_message: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The step that failed, for checks_not_listed.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub failed_step: ::std::option::Option<::std::string::String>,
    ///The landing that it lacks, for local_branch_not_updated.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub landed_revision: ::std::option::Option<::std::string::String>,
    ///Where this computer's own branch stands, for local_branch_not_updated.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub local_revision: ::std::option::Option<::std::string::String>,
    pub problem_id: ::std::string::String,
    ///local_branch_not_updated: this computer's own branch is behind the last landing; checks_not_listed: the program that lists the checks did not start; passes_not_proven: checks passed, and the task runner kept no proof of it.
    pub reason: HostProblemFoundReason,
    ///The folder of the clone on this computer.
    pub repository_path: ::std::string::String,
}
///local_branch_not_updated: this computer's own branch is behind the last landing; checks_not_listed: the program that lists the checks did not start; passes_not_proven: checks passed, and the task runner kept no proof of it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum HostProblemFoundReason {
    #[serde(rename = "remote_not_read")]
    RemoteNotRead,
    #[serde(rename = "pull_requests_not_read")]
    PullRequestsNotRead,
    #[serde(rename = "pool_not_read")]
    PoolNotRead,
    #[serde(rename = "local_branch_not_updated")]
    LocalBranchNotUpdated,
    #[serde(rename = "checks_not_listed")]
    ChecksNotListed,
    #[serde(rename = "passes_not_proven")]
    PassesNotProven,
}
///The protection of a branch refused a write on this computer. There is one event for each refused write.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.RefWriteRefused")]
pub struct RefWriteRefused {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    ///The command, with each commit as `<revision>`, and with no credential.
    pub command: ::std::string::String,
    pub event_id: ::std::string::String,
    ///What the ref held.
    pub from_revision: ::std::string::String,
    #[serde(rename = "ref")]
    pub ref_: ::std::string::String,
    ///The folder of the clone on this computer.
    pub repository_path: ::std::string::String,
    ///The ref that the write would have made this one point to; null with to_revision null means a removal.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub to_ref: ::std::option::Option<::std::string::String>,
    ///The commit that the write asked for; null where it asked for another ref, or for a removal.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub to_revision: ::std::option::Option<::std::string::String>,
}
///Who submitted a piece of work from this computer. It is written before the work's WorkSubmitted, and counts only where that event names the same submission and commit.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.SubmitterRecorded")]
pub struct SubmitterRecorded {
    pub at: ::std::string::String,
    pub branch: ::std::string::String,
    pub event_id: ::std::string::String,
    ///The commit that was submitted.
    pub head_revision: ::std::string::String,
    ///The folder of the clone on this computer.
    pub repository_path: ::std::string::String,
    ///The session that hears of the outcome, as its terminal program names it, path and all; null for a submission with no session.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub session: ::std::option::Option<::std::string::String>,
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub span_id: ::std::option::Option<::std::string::String>,
    pub submission_id: ::std::string::String,
    ///The trace that telemetry of the submission goes on.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub trace_id: ::std::option::Option<::std::string::String>,
    ///The worktree that it was submitted from; null for a named branch or a pull request.
    #[serde(deserialize_with = "::std::option::Option::deserialize")]
    pub worktree_path: ::std::option::Option<::std::string::String>,
}
impl ::livestore_schema::SchemaType for HostProblemFoundReason {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "remote_not_read",
            "pull_requests_not_read",
            "pool_not_read",
            "local_branch_not_updated",
            "checks_not_listed",
            "passes_not_proven",
        ])
    }
}
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 1,
    shared: ::std::option::Option::None,
    files: &[
        (
            "CheckoutReleaseFailed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice could not let go of a checkout, so its folder and its ports stay held. The branch's work goes on.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository_path\",\n    \"branch\",\n    \"at\",\n    \"checkout_name\",\n    \"error_message\",\n    \"failed_count\",\n    \"will_retry\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository_path\": {\n      \"type\": \"string\",\n      \"description\": \"The folder of the clone on this computer.\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"checkout_name\": {\n      \"type\": \"string\",\n      \"description\": \"The name that `sluice status` shows, and by which a person lets it go.\"\n    },\n    \"error_message\": {\n      \"type\": \"string\",\n      \"description\": \"What failed, with no credential.\"\n    },\n    \"failed_count\": {\n      \"type\": \"integer\",\n      \"description\": \"How many times in a row it has failed.\",\n      \"maximum\": 9007199254740991\n    },\n    \"will_retry\": {\n      \"type\": \"boolean\",\n      \"description\": \"False once it failed as often as the branch's settings allow, and for a worktree of a person's own, which no round tries again.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0002-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"checkout_name\": \"sluice/try/main/3\",\n      \"error_message\": \"The command `docker compose down` exited with 1.\",\n      \"failed_count\": 2,\n      \"will_retry\": true\n    },\n    {\n      \"event_id\": \"0190b1c2-0002-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"checkout_name\": \"sluice/try/main/3\",\n      \"error_message\": \"The command `docker compose down` exited with 1.\",\n      \"failed_count\": 5,\n      \"will_retry\": false\n    }\n  ]\n}\n",
        ),
        (
            "CheckoutReleased",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Sluice let go of a checkout: its ports are free, and a folder that Sluice made is gone. A worktree of a person's own stays. Nothing is left of the run that it was for.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository_path\",\n    \"branch\",\n    \"at\",\n    \"checkout_name\",\n    \"release_command_ran\",\n    \"folder_was_missing\",\n    \"error_message\",\n    \"let_go_by\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository_path\": {\n      \"type\": \"string\",\n      \"description\": \"The folder of the clone on this computer.\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"checkout_name\": {\n      \"type\": \"string\"\n    },\n    \"release_command_ran\": {\n      \"type\": \"boolean\",\n      \"description\": \"False where the branch's settings give none, and where it was let go with nothing run.\"\n    },\n    \"folder_was_missing\": {\n      \"type\": \"boolean\",\n      \"description\": \"True where the folder was gone before Sluice removed it.\"\n    },\n    \"error_message\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The last failure, where it was let go in spite of that, with no credential.\"\n    },\n    \"let_go_by\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The person or the program that let it go by hand, whether or not a release had failed; null where Sluice did it by itself.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0003-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"checkout_name\": \"sluice/try/main/3\",\n      \"release_command_ran\": true,\n      \"folder_was_missing\": false,\n      \"error_message\": null,\n      \"let_go_by\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0003-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"checkout_name\": \"sluice/try/main/3\",\n      \"release_command_ran\": false,\n      \"folder_was_missing\": true,\n      \"error_message\": \"The command `docker compose down` exited with 1.\",\n      \"let_go_by\": \"ada\"\n    }\n  ]\n}\n",
        ),
        (
            "HostProblemFixed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The problem is gone.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository_path\",\n    \"branch\",\n    \"at\",\n    \"problem_id\",\n    \"failed_count\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository_path\": {\n      \"type\": \"string\",\n      \"description\": \"The folder of the clone on this computer.\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"problem_id\": {\n      \"type\": \"string\"\n    },\n    \"failed_count\": {\n      \"type\": \"integer\",\n      \"description\": \"How many tries met it since this Sluice started.\",\n      \"maximum\": 9007199254740991\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0005-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"h4\",\n      \"failed_count\": 14\n    }\n  ]\n}\n",
        ),
        (
            "HostProblemFound",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Something of a branch's work fails on this computer alone. It is written once for each cause, and not at each try. A cause is the reason, what was asked, and the message.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository_path\",\n    \"branch\",\n    \"at\",\n    \"problem_id\",\n    \"reason\",\n    \"asked_of\",\n    \"asked_for\",\n    \"failed_step\",\n    \"error_message\",\n    \"local_revision\",\n    \"landed_revision\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository_path\": {\n      \"type\": \"string\",\n      \"description\": \"The folder of the clone on this computer.\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"problem_id\": {\n      \"type\": \"string\"\n    },\n    \"reason\": {\n      \"type\": \"string\",\n      \"enum\": [\n        \"remote_not_read\",\n        \"pull_requests_not_read\",\n        \"pool_not_read\",\n        \"local_branch_not_updated\",\n        \"checks_not_listed\",\n        \"passes_not_proven\"\n      ],\n      \"description\": \"local_branch_not_updated: this computer's own branch is behind the last landing; checks_not_listed: the program that lists the checks did not start; passes_not_proven: checks passed, and the task runner kept no proof of it.\"\n    },\n    \"asked_of\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The remote or the pool that was asked, by its name; each pool is a problem of its own; null for the other reasons.\"\n    },\n    \"asked_for\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"What was asked for, such as a ref or a job; null where nothing was asked.\"\n    },\n    \"failed_step\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The step that failed, for checks_not_listed.\"\n    },\n    \"error_message\": {\n      \"type\": \"string\",\n      \"description\": \"What failed, with no credential.\"\n    },\n    \"local_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"Where this computer's own branch stands, for local_branch_not_updated.\"\n    },\n    \"landed_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The landing that it lacks, for local_branch_not_updated.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0004-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"h4\",\n      \"reason\": \"remote_not_read\",\n      \"asked_of\": \"origin\",\n      \"asked_for\": \"refs/heads/main\",\n      \"failed_step\": null,\n      \"error_message\": \"Could not read from remote repository.\",\n      \"local_revision\": null,\n      \"landed_revision\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0004-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"h4\",\n      \"reason\": \"pool_not_read\",\n      \"asked_of\": \"github\",\n      \"asked_for\": null,\n      \"failed_step\": null,\n      \"error_message\": \"The pool did not answer in 30 seconds.\",\n      \"local_revision\": null,\n      \"landed_revision\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0004-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"h4\",\n      \"reason\": \"local_branch_not_updated\",\n      \"asked_of\": null,\n      \"asked_for\": null,\n      \"failed_step\": null,\n      \"error_message\": \"The branch is checked out with edits that are not committed.\",\n      \"local_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"landed_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\"\n    },\n    {\n      \"event_id\": \"0190b1c2-0004-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"problem_id\": \"h4\",\n      \"reason\": \"checks_not_listed\",\n      \"asked_of\": null,\n      \"asked_for\": null,\n      \"failed_step\": \"moon query projects\",\n      \"error_message\": \"The program `moon` was not found.\",\n      \"local_revision\": null,\n      \"landed_revision\": null\n    }\n  ]\n}\n",
        ),
        (
            "RefWriteRefused",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"The protection of a branch refused a write on this computer. There is one event for each refused write.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository_path\",\n    \"branch\",\n    \"at\",\n    \"ref\",\n    \"command\",\n    \"from_revision\",\n    \"to_revision\",\n    \"to_ref\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository_path\": {\n      \"type\": \"string\",\n      \"description\": \"The folder of the clone on this computer.\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"ref\": {\n      \"type\": \"string\"\n    },\n    \"command\": {\n      \"type\": \"string\",\n      \"description\": \"The command, with each commit as `<revision>`, and with no credential.\"\n    },\n    \"from_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"What the ref held.\"\n    },\n    \"to_revision\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit that the write asked for; null where it asked for another ref, or for a removal.\"\n    },\n    \"to_ref\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The ref that the write would have made this one point to; null with to_revision null means a removal.\"\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0006-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"ref\": \"refs/heads/main\",\n      \"command\": \"git push origin <revision>:main\",\n      \"from_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"to_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"to_ref\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0006-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"ref\": \"refs/heads/main\",\n      \"command\": \"git update-ref -d refs/heads/main\",\n      \"from_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"to_revision\": null,\n      \"to_ref\": null\n    },\n    {\n      \"event_id\": \"0190b1c2-0006-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"ref\": \"HEAD\",\n      \"command\": \"git symbolic-ref HEAD refs/heads/other\",\n      \"from_revision\": \"9b2d7c1e0f3a4b5c6d7e8f901a2b3c4d5e6f7a8b\",\n      \"to_revision\": null,\n      \"to_ref\": \"refs/heads/other\"\n    }\n  ]\n}\n",
        ),
        (
            "SubmitterRecorded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"description\": \"Who submitted a piece of work from this computer. It is written before the work's WorkSubmitted, and counts only where that event names the same submission and commit.\",\n  \"x-permission\": \"boomdrive.host.report\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"event_id\",\n    \"repository_path\",\n    \"branch\",\n    \"at\",\n    \"submission_id\",\n    \"head_revision\",\n    \"session\",\n    \"worktree_path\",\n    \"trace_id\",\n    \"span_id\"\n  ],\n  \"properties\": {\n    \"event_id\": {\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    },\n    \"repository_path\": {\n      \"type\": \"string\",\n      \"description\": \"The folder of the clone on this computer.\"\n    },\n    \"branch\": {\n      \"type\": \"string\"\n    },\n    \"at\": {\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"submission_id\": {\n      \"type\": \"string\"\n    },\n    \"head_revision\": {\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\",\n      \"description\": \"The commit that was submitted.\"\n    },\n    \"session\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The session that hears of the outcome, as its terminal program names it, path and all; null for a submission with no session.\"\n    },\n    \"worktree_path\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The worktree that it was submitted from; null for a named branch or a pull request.\"\n    },\n    \"trace_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ],\n      \"description\": \"The trace that telemetry of the submission goes on.\"\n    },\n    \"span_id\": {\n      \"type\": [\n        \"string\",\n        \"null\"\n      ]\n    }\n  },\n  \"examples\": [\n    {\n      \"event_id\": \"0190b1c2-0001-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"head_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"session\": \"herdr:w1:p3\",\n      \"worktree_path\": \"/Users/ada/shop/places/wrap-lines\",\n      \"trace_id\": \"7f3c1a9e5b2d4c6f8a0b1c2d3e4f5a6b\",\n      \"span_id\": \"9e5b2d4c6f8a0b1c\"\n    },\n    {\n      \"event_id\": \"0190b1c2-0001-7c3e-9e21-4f0d6b7c8a91\",\n      \"repository_path\": \"/Users/ada/shop\",\n      \"branch\": \"main\",\n      \"at\": \"2026-12-25T09:20:00Z\",\n      \"submission_id\": \"s8f3k\",\n      \"head_revision\": \"4e1f0a2c9d8b7a6f5e4d3c2b1a0f9e8d7c6b5a4f\",\n      \"session\": null,\n      \"worktree_path\": null,\n      \"trace_id\": null,\n      \"span_id\": null\n    }\n  ]\n}\n",
        ),
    ],
};
