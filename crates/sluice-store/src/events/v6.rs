// Written by `weir schema gen` from version 6 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///The branch whose combination was run, by its name in git.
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
///The combination that was run, by its commit's full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Combination(pub ::std::string::String);
impl ::std::ops::Deref for Combination {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Combination> for ::std::string::String {
    fn from(value: Combination) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Combination {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A member of the drive, by the id the drive gives the member. One line, never empty, with no space or tab at either end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Member(pub ::std::string::String);
impl ::std::ops::Deref for Member {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Member> for ::std::string::String {
    fn from(value: Member) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Member {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A counted run of one of a branch's combinations ran the task of a quarantined test, and the test's result in it is kept: passed, failed or flaky as the task's report gave it, or absent where the report did not hold it. A run of the repository's default branch counts toward the test's release: a pass adds one to its passes in a row, a failure or a flake sets them to 0, and an absence leaves them.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v6.QuarantinedTestRan")]
#[serde(deny_unknown_fields)]
pub struct QuarantinedTestRan {
    ///The branch whose combination was run.
    pub branch: Branch,
    ///The combination that was run.
    pub combination: Combination,
    ///When sluice host kept the result.
    pub ran_at: Time,
    ///The repository whose list holds the test.
    pub repository: Repository,
    ///The test's result in the run, as its task's report gave it: passed, failed or flaky, or absent where the report did not hold the test.
    pub result: QuarantinedTestRanResult,
    ///The task that ran.
    pub task: Task,
    ///The quarantined test.
    pub test: Test,
    ///Whether the run was of the repository's default branch, and so counts toward the test's release.
    pub toward_release: bool,
}
///The test's result in the run, as its task's report gave it: passed, failed or flaky, or absent where the report did not hold the test.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum QuarantinedTestRanResult {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "flaky")]
    Flaky,
    #[serde(rename = "absent")]
    Absent,
}
///The repository whose list holds the test, as sluice names it: owner/name from the address of its origin, else its folder's name.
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
///The task whose report names the test, by its target in the task runner, as app:test. One line, never empty, with no space or tab at either end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Task(pub ::std::string::String);
impl ::std::ops::Deref for Task {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Task> for ::std::string::String {
    fn from(value: Task) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Task {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///The test, as its task's report names it: its class and its name joined by ::, or its name alone where it has no class. One line, never empty, with no space or tab at either end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Test(pub ::std::string::String);
impl ::std::ops::Deref for Test {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Test> for ::std::string::String {
    fn from(value: Test) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Test {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A counted run of one of a branch's combinations gave a test as flaky, failed and then passed on a retry, and the repository's list, which held it neither found flaky nor quarantined, now holds it found flaky. A test released earlier is found flaky again, with no passes toward its release.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v6.TestFlaky")]
#[serde(deny_unknown_fields)]
pub struct TestFlaky {
    ///The branch whose combination's run found it.
    pub branch: Branch,
    ///The combination whose run found it.
    pub combination: Combination,
    ///When sluice host put the test on the list.
    pub found_at: Time,
    ///The repository whose list now holds the test.
    pub repository: Repository,
    ///The task whose report gave the test as flaky.
    pub task: Task,
    ///The test found flaky.
    pub test: Test,
}
///A test the repository's list held found flaky is quarantined: it keeps running in every run of its task, and a failed result whose report names only quarantined tests among its failures fails no required check. Under the list's auto gate it is quarantined by no approver; under its manual gate, by the approvers whose approvals of its entry the gate counts.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v6.TestQuarantined")]
#[serde(deny_unknown_fields)]
pub struct TestQuarantined {
    ///The members whose approvals of the test's entry the gate counted; empty where the list's gate is auto.
    pub approvers: ::std::vec::Vec<Member>,
    ///When sluice host quarantined the test.
    pub quarantined_at: Time,
    ///The repository whose list holds the test.
    pub repository: Repository,
    ///The task the test is quarantined for; it excuses nothing of another task.
    pub task: Task,
    ///The test quarantined.
    pub test: Test,
}
///A quarantined test passed in as many runs of the repository's default branch in a row as the list's gate asks for, and its entry closes: its failure counts again. Found flaky again, it is put on the list again.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v6.TestReleased")]
#[serde(deny_unknown_fields)]
pub struct TestReleased {
    ///The runs of the default branch in a row that the test passed, the number the list's gate asks for.
    pub passes: i64,
    ///When sluice host released the test.
    pub released_at: Time,
    ///The repository whose list held the test.
    pub repository: Repository,
    ///The task the test was quarantined for.
    pub task: Task,
    ///The test released.
    pub test: Test,
}
///A time, by RFC 3339 with its offset, kept as written.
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
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Combination {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Member {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for QuarantinedTestRanResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "passed",
            "failed",
            "flaky",
            "absent",
        ])
    }
}
impl ::livestore_schema::SchemaType for Repository {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Task {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Test {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Time {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 6,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 6's events share: the repository, the task and the test that an entry of a repository's list of quarantined tests names, the branch and combination a run was of, a member of the drive, and a time.\",\n  \"$defs\": {\n    \"repository\": {\n      \"description\": \"The repository whose list holds the test, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"task\": {\n      \"description\": \"The task whose report names the test, by its target in the task runner, as app:test. One line, never empty, with no space or tab at either end.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^ \\\\t\\\\r\\\\n]([^\\\\r\\\\n]*[^ \\\\t\\\\r\\\\n])?$\"\n    },\n    \"test\": {\n      \"description\": \"The test, as its task's report names it: its class and its name joined by ::, or its name alone where it has no class. One line, never empty, with no space or tab at either end.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^ \\\\t\\\\r\\\\n]([^\\\\r\\\\n]*[^ \\\\t\\\\r\\\\n])?$\"\n    },\n    \"branch\": {\n      \"description\": \"The branch whose combination was run, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"combination\": {\n      \"description\": \"The combination that was run, by its commit's full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"member\": {\n      \"description\": \"A member of the drive, by the id the drive gives the member. One line, never empty, with no space or tab at either end.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^ \\\\t\\\\r\\\\n]([^\\\\r\\\\n]*[^ \\\\t\\\\r\\\\n])?$\"\n    },\n    \"time\": {\n      \"description\": \"A time, by RFC 3339 with its offset, kept as written.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "QuarantinedTestRan",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A quarantined test's result in a run\",\n  \"description\": \"A counted run of one of a branch's combinations ran the task of a quarantined test, and the test's result in it is kept: passed, failed or flaky as the task's report gave it, or absent where the report did not hold it. A run of the repository's default branch counts toward the test's release: a pass adds one to its passes in a row, a failure or a flake sets them to 0, and an absence leaves them.\",\n  \"x-permission\": \"sluice.quarantine\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"branch\", \"combination\", \"result\", \"toward_release\", \"ran_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list holds the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task that ran.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The quarantined test.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"branch\": {\n      \"description\": \"The branch whose combination was run.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"combination\": {\n      \"description\": \"The combination that was run.\",\n      \"$ref\": \"shared.schema.json#/$defs/combination\"\n    },\n    \"result\": {\n      \"description\": \"The test's result in the run, as its task's report gave it: passed, failed or flaky, or absent where the report did not hold the test.\",\n      \"type\": \"string\",\n      \"enum\": [\"passed\", \"failed\", \"flaky\", \"absent\"]\n    },\n    \"toward_release\": {\n      \"description\": \"Whether the run was of the repository's default branch, and so counts toward the test's release.\",\n      \"type\": \"boolean\"\n    },\n    \"ran_at\": {\n      \"description\": \"When sluice host kept the result.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"branch\": \"main\",\n      \"combination\": \"4b825dc642cb6eb9a060e54bf8d69288fbee4904\",\n      \"result\": \"passed\",\n      \"toward_release\": true,\n      \"ran_at\": \"2026-12-14T10:05:00Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"branch\": \"bolt/checkout\",\n      \"combination\": \"e69de29bb2d1d6434b8b29ae775ad8c2e48c5391\",\n      \"result\": \"absent\",\n      \"toward_release\": false,\n      \"ran_at\": \"2026-12-14T10:07:12+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "TestFlaky",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A test found flaky\",\n  \"description\": \"A counted run of one of a branch's combinations gave a test as flaky, failed and then passed on a retry, and the repository's list, which held it neither found flaky nor quarantined, now holds it found flaky. A test released earlier is found flaky again, with no passes toward its release.\",\n  \"x-permission\": \"sluice.quarantine\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"branch\", \"combination\", \"found_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list now holds the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task whose report gave the test as flaky.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The test found flaky.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"branch\": {\n      \"description\": \"The branch whose combination's run found it.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"combination\": {\n      \"description\": \"The combination whose run found it.\",\n      \"$ref\": \"shared.schema.json#/$defs/combination\"\n    },\n    \"found_at\": {\n      \"description\": \"When sluice host put the test on the list.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"branch\": \"bolt/checkout\",\n      \"combination\": \"4b825dc642cb6eb9a060e54bf8d69288fbee4904\",\n      \"found_at\": \"2026-12-14T10:00:00Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"task\": \"site:test\",\n      \"test\": \"renders the cart\",\n      \"branch\": \"main\",\n      \"combination\": \"1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0\",\n      \"found_at\": \"2026-12-14T11:02:41+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "TestQuarantined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A test quarantined\",\n  \"description\": \"A test the repository's list held found flaky is quarantined: it keeps running in every run of its task, and a failed result whose report names only quarantined tests among its failures fails no required check. Under the list's auto gate it is quarantined by no approver; under its manual gate, by the approvers whose approvals of its entry the gate counts.\",\n  \"x-permission\": \"sluice.quarantine\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"approvers\", \"quarantined_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list holds the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task the test is quarantined for; it excuses nothing of another task.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The test quarantined.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"approvers\": {\n      \"description\": \"The members whose approvals of the test's entry the gate counted; empty where the list's gate is auto.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/member\" }\n    },\n    \"quarantined_at\": {\n      \"description\": \"When sluice host quarantined the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"approvers\": [],\n      \"quarantined_at\": \"2026-12-14T10:00:00Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::totals_add_up\",\n      \"approvers\": [\"member-7f3a\"],\n      \"quarantined_at\": \"2026-12-14T12:30:05+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "TestReleased",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A test released\",\n  \"description\": \"A quarantined test passed in as many runs of the repository's default branch in a row as the list's gate asks for, and its entry closes: its failure counts again. Found flaky again, it is put on the list again.\",\n  \"x-permission\": \"sluice.quarantine\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"passes\", \"released_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list held the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task the test was quarantined for.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The test released.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"passes\": {\n      \"description\": \"The runs of the default branch in a row that the test passed, the number the list's gate asks for.\",\n      \"type\": \"integer\",\n      \"minimum\": 1,\n      \"maximum\": 9007199254740991\n    },\n    \"released_at\": {\n      \"description\": \"When sluice host released the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"passes\": 20,\n      \"released_at\": \"2026-12-20T09:00:00Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"task\": \"site:test\",\n      \"test\": \"renders the cart\",\n      \"passes\": 3,\n      \"released_at\": \"2026-12-15T16:45:30+01:00\"\n    }\n  ]\n}\n",
        ),
    ],
};
