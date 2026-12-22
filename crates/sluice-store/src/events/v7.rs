// Written by `weir schema gen` from version 7 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///An approval that a gate counted, in the gate's words: the entry it lets into the list, who signed it, when, and the signature.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    ///The approver who signed it, by their member id.
    pub approver: Member,
    ///The entry it lets into the list, by its digest.
    pub artifact: Entry,
    ///When it was approved.
    pub at: Time,
    pub signature: Signature,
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
///An entry of a repository's list of quarantined tests, by its digest: the lowercase hexadecimal SHA-256 of the repository, the task and the test, joined by newlines.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Entry(pub ::std::string::String);
impl ::std::ops::Deref for Entry {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Entry> for ::std::string::String {
    fn from(value: Entry) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Entry {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A branch's gate, in the words of the policy file's table for it: the checks it requires, its promotion policy and its approvers.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Gate {
    ///The teams whose approval the gate counts, each as the table writes it, in the order written; empty where it names none. A team the account does not have is recorded as written.
    pub approvers: ::std::vec::Vec<Team>,
    pub branch: Pattern,
    ///The gate's promotion policy: auto, where work lands once its checks pass, or manual, where a submission waits, untested, until an approval that the gate counts names its head; auto where the table writes none.
    pub policy: GatePolicy,
    ///The checks that must pass before work lands, as the table writes them, whether it names them `require` or by its old word `required`; empty where it writes none.
    pub require: ::std::vec::Vec<Check>,
}
///The gate's promotion policy: auto, where work lands once its checks pass, or manual, where a submission waits, untested, until an approval that the gate counts names its head; auto where the table writes none.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum GatePolicy {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "manual")]
    Manual,
}
///sluice recorded each branch's gate that a repository's policy file states at a commit of its main: at the landing that changed the file, or at the repository's first landing through sluice. It holds the gate of each `[branches]` table, in the order written, which is the order sluice matches a branch against them, so the newest record of a repository is its gates whole. sluice still gates each landing by the file at the revision it gates, so the record sets nothing.
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v7.GatesRecorded")]
#[serde(deny_unknown_fields)]
pub struct GatesRecorded {
    ///The commit of the repository's main at which sluice read the policy file.
    pub commit: Revision,
    ///The gate of each branch that the file's `[branches]` tables name, in the order written; empty where the file names none, or where the landing removed it.
    pub gates: ::std::vec::Vec<Gate>,
    ///When sluice recorded the gates.
    pub recorded_at: Time,
    pub repository: Repository,
}
///A member, by their id.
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
///A branch or a pattern of branches, as a `[branches]` table of the policy file names it, such as main or bolt/*.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Pattern(pub ::std::string::String);
impl ::std::ops::Deref for Pattern {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Pattern> for ::std::string::String {
    fn from(value: Pattern) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Pattern {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A counted run of one of a branch's combinations ran the task of a quarantined test, and the test's result in it is kept: passed, failed or flaky as the task's report gave it, or absent where the report did not hold it. A run of the repository's default branch counts toward the test's release: a pass adds one to its passes in a row, a failure or a flake sets them to 0, and an absence leaves them.
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v7.QuarantinedTestRan")]
#[serde(deny_unknown_fields)]
pub struct QuarantinedTestRan {
    ///The branch whose combination was run.
    pub branch: Branch,
    ///The combination that was run.
    pub combination: Revision,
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
///An approver's act, signed: an armored SSH signature, by the approver's passkey itself in OpenSSH's `webauthn-sk` form or by a security key, each a key that the ledger holds for them, as the approval's own record holds it.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Signature(pub ::std::string::String);
impl ::std::ops::Deref for Signature {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Signature> for ::std::string::String {
    fn from(value: Signature) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Signature {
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
///A team of the account, as the policy file writes it: @ and its name.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Team(pub ::std::string::String);
impl ::std::ops::Deref for Team {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Team> for ::std::string::String {
    fn from(value: Team) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Team {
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
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v7.TestFlaky")]
#[serde(deny_unknown_fields)]
pub struct TestFlaky {
    ///The branch whose combination's run found it.
    pub branch: Branch,
    ///The combination whose run found it.
    pub combination: Revision,
    ///When sluice host put the test on the list.
    pub found_at: Time,
    ///The repository whose list now holds the test.
    pub repository: Repository,
    ///The task whose report gave the test as flaky.
    pub task: Task,
    ///The test found flaky.
    pub test: Test,
}
///A test the repository's list held found flaky is quarantined: it keeps running in every run of its task, and a failed result whose report names only quarantined tests among its failures fails no required check. Under the list's auto gate it is quarantined by itself, on no approval; under its manual gate, on the approvals of its entry that the gate counted.
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v7.TestQuarantined")]
#[serde(deny_unknown_fields)]
pub struct TestQuarantined {
    ///The approvals of the test's entry that the list's gate counted, each as its own record holds it; empty where the list's gate is auto.
    pub approvals: ::std::vec::Vec<Approval>,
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
#[derive(::livestore_schema::Event, ::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[event(name = "v7.TestReleased")]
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
impl ::livestore_schema::SchemaType for Approval {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "approver",
                <Member as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "artifact",
                <Entry as ::livestore_schema::SchemaType>::schema(),
            ),
            ("at", <Time as ::livestore_schema::SchemaType>::schema()),
            (
                "signature",
                <Signature as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Check {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Entry {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Gate {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::struct_([
            (
                "approvers",
                <::std::vec::Vec<Team> as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "branch",
                <Pattern as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "policy",
                <GatePolicy as ::livestore_schema::SchemaType>::schema(),
            ),
            (
                "require",
                <::std::vec::Vec<Check> as ::livestore_schema::SchemaType>::schema(),
            ),
        ])
    }
}
impl ::livestore_schema::SchemaType for GatePolicy {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["auto", "manual"])
    }
}
impl ::livestore_schema::SchemaType for Member {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Pattern {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for QuarantinedTestRanResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["passed", "failed", "flaky", "absent"])
    }
}
impl ::livestore_schema::SchemaType for Repository {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Revision {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Signature {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Task {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Team {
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
    number: 7,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 7's five events share: the repository, a commit, a time, a check and a branch, each as version 6's are; a branch's gate in its policy file's words: the branch or pattern its table names, a team that approves, and the gate whole; and what an entry of a repository's list of quarantined tests names, its task and its test, with the entry's digest, a member, an approver's signature, and an approval in the gate's words.\",\n  \"$defs\": {\n    \"repository\": {\n      \"description\": \"The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"revision\": {\n      \"description\": \"A commit, by its full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"time\": {\n      \"description\": \"A time, by RFC 3339 with its offset, as sluice host's clock read it.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"check\": {\n      \"description\": \"A check or a task, by the name the branch's gate gives it.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"branch\": {\n      \"description\": \"A branch, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"pattern\": {\n      \"description\": \"A branch or a pattern of branches, as a `[branches]` table of the policy file names it, such as main or bolt/*.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"team\": {\n      \"description\": \"A team of the account, as the policy file writes it: @ and its name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^@[^@\\\\s]+$\"\n    },\n    \"gate\": {\n      \"description\": \"A branch's gate, in the words of the policy file's table for it: the checks it requires, its promotion policy and its approvers.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"branch\", \"require\", \"policy\", \"approvers\"],\n      \"properties\": {\n        \"branch\": { \"$ref\": \"#/$defs/pattern\" },\n        \"require\": {\n          \"description\": \"The checks that must pass before work lands, as the table writes them, whether it names them `require` or by its old word `required`; empty where it writes none.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/check\" }\n        },\n        \"policy\": {\n          \"description\": \"The gate's promotion policy: auto, where work lands once its checks pass, or manual, where a submission waits, untested, until an approval that the gate counts names its head; auto where the table writes none.\",\n          \"type\": \"string\",\n          \"enum\": [\"auto\", \"manual\"]\n        },\n        \"approvers\": {\n          \"description\": \"The teams whose approval the gate counts, each as the table writes it, in the order written; empty where it names none. A team the account does not have is recorded as written.\",\n          \"type\": \"array\",\n          \"items\": { \"$ref\": \"#/$defs/team\" }\n        }\n      }\n    },\n    \"task\": {\n      \"description\": \"The task whose report names the test, by its target in the task runner, as app:test. One line, never empty, with no space or tab at either end.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^ \\\\t\\\\r\\\\n]([^\\\\r\\\\n]*[^ \\\\t\\\\r\\\\n])?$\"\n    },\n    \"test\": {\n      \"description\": \"The test, as its task's report names it: its class and its name joined by ::, or its name alone where it has no class. One line, never empty, with no space or tab at either end.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^ \\\\t\\\\r\\\\n]([^\\\\r\\\\n]*[^ \\\\t\\\\r\\\\n])?$\"\n    },\n    \"entry\": {\n      \"description\": \"An entry of a repository's list of quarantined tests, by its digest: the lowercase hexadecimal SHA-256 of the repository, the task and the test, joined by newlines.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{64}$\"\n    },\n    \"member\": {\n      \"description\": \"A member, by their id.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 200\n    },\n    \"signature\": {\n      \"description\": \"An approver's act, signed: an armored SSH signature, by the approver's passkey itself in OpenSSH's `webauthn-sk` form or by a security key, each a key that the ledger holds for them, as the approval's own record holds it.\",\n      \"type\": \"string\",\n      \"maxLength\": 4000,\n      \"pattern\": \"^-----BEGIN SSH SIGNATURE-----\\n[A-Za-z0-9+/=\\n]+\\n-----END SSH SIGNATURE-----\\n?$\"\n    },\n    \"approval\": {\n      \"description\": \"An approval that a gate counted, in the gate's words: the entry it lets into the list, who signed it, when, and the signature.\",\n      \"type\": \"object\",\n      \"additionalProperties\": false,\n      \"required\": [\"artifact\", \"approver\", \"at\", \"signature\"],\n      \"properties\": {\n        \"artifact\": {\n          \"description\": \"The entry it lets into the list, by its digest.\",\n          \"$ref\": \"#/$defs/entry\"\n        },\n        \"approver\": {\n          \"description\": \"The approver who signed it, by their member id.\",\n          \"$ref\": \"#/$defs/member\"\n        },\n        \"at\": { \"description\": \"When it was approved.\", \"$ref\": \"#/$defs/time\" },\n        \"signature\": { \"$ref\": \"#/$defs/signature\" }\n      }\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "GatesRecorded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A repository's gates recorded\",\n  \"description\": \"sluice recorded each branch's gate that a repository's policy file states at a commit of its main: at the landing that changed the file, or at the repository's first landing through sluice. It holds the gate of each `[branches]` table, in the order written, which is the order sluice matches a branch against them, so the newest record of a repository is its gates whole. sluice still gates each landing by the file at the revision it gates, so the record sets nothing.\",\n  \"x-permission\": \"sluice.land\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"commit\", \"recorded_at\", \"gates\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"commit\": {\n      \"description\": \"The commit of the repository's main at which sluice read the policy file.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"recorded_at\": {\n      \"description\": \"When sluice recorded the gates.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    },\n    \"gates\": {\n      \"description\": \"The gate of each branch that the file's `[branches]` tables name, in the order written; empty where the file names none, or where the landing removed it.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/gate\" }\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"commit\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"recorded_at\": \"2026-12-14T09:25:08Z\",\n      \"gates\": [\n        {\n          \"branch\": \"main\",\n          \"require\": [\"#check-static\", \"#check-binary\"],\n          \"policy\": \"manual\",\n          \"approvers\": [\"@release\"]\n        },\n        { \"branch\": \"bolt/*\", \"require\": [\"#check-static\"], \"policy\": \"auto\", \"approvers\": [] }\n      ]\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"commit\": \"3b1f0e2d4c6a8b9e7f5d3c1a0b2e4d6f8a9c7e5b\",\n      \"recorded_at\": \"2026-12-14T10:02:41+01:00\",\n      \"gates\": [{ \"branch\": \"main\", \"require\": [\"test\"], \"policy\": \"auto\", \"approvers\": [] }]\n    },\n    {\n      \"repository\": \"o/r\",\n      \"commit\": \"c0ffee0a1b2c3d4e5f60718293a4b5c6d7e8f901\",\n      \"recorded_at\": \"2026-12-14T11:40:00Z\",\n      \"gates\": []\n    }\n  ]\n}\n",
        ),
        (
            "QuarantinedTestRan",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A quarantined test's result in a run\",\n  \"description\": \"A counted run of one of a branch's combinations ran the task of a quarantined test, and the test's result in it is kept: passed, failed or flaky as the task's report gave it, or absent where the report did not hold it. A run of the repository's default branch counts toward the test's release: a pass adds one to its passes in a row, a failure or a flake sets them to 0, and an absence leaves them.\",\n  \"x-permission\": \"sluice.judge\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"repository\",\n    \"task\",\n    \"test\",\n    \"branch\",\n    \"combination\",\n    \"result\",\n    \"toward_release\",\n    \"ran_at\"\n  ],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list holds the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task that ran.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The quarantined test.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"branch\": {\n      \"description\": \"The branch whose combination was run.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"combination\": {\n      \"description\": \"The combination that was run.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"result\": {\n      \"description\": \"The test's result in the run, as its task's report gave it: passed, failed or flaky, or absent where the report did not hold the test.\",\n      \"type\": \"string\",\n      \"enum\": [\"passed\", \"failed\", \"flaky\", \"absent\"]\n    },\n    \"toward_release\": {\n      \"description\": \"Whether the run was of the repository's default branch, and so counts toward the test's release.\",\n      \"type\": \"boolean\"\n    },\n    \"ran_at\": {\n      \"description\": \"When sluice host kept the result.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"branch\": \"main\",\n      \"combination\": \"4b825dc642cb6eb9a060e54bf8d69288fbee4904\",\n      \"result\": \"passed\",\n      \"toward_release\": true,\n      \"ran_at\": \"2026-12-14T10:05:00Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"branch\": \"bolt/checkout\",\n      \"combination\": \"e69de29bb2d1d6434b8b29ae775ad8c2e48c5391\",\n      \"result\": \"absent\",\n      \"toward_release\": false,\n      \"ran_at\": \"2026-12-14T10:07:12+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "TestFlaky",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A test found flaky\",\n  \"description\": \"A counted run of one of a branch's combinations gave a test as flaky, failed and then passed on a retry, and the repository's list, which held it neither found flaky nor quarantined, now holds it found flaky. A test released earlier is found flaky again, with no passes toward its release.\",\n  \"x-permission\": \"sluice.judge\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"branch\", \"combination\", \"found_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list now holds the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task whose report gave the test as flaky.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The test found flaky.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"branch\": {\n      \"description\": \"The branch whose combination's run found it.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"combination\": {\n      \"description\": \"The combination whose run found it.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"found_at\": {\n      \"description\": \"When sluice host put the test on the list.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"branch\": \"bolt/checkout\",\n      \"combination\": \"4b825dc642cb6eb9a060e54bf8d69288fbee4904\",\n      \"found_at\": \"2026-12-14T10:00:00Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"task\": \"site:test\",\n      \"test\": \"renders the cart\",\n      \"branch\": \"main\",\n      \"combination\": \"1f0e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0\",\n      \"found_at\": \"2026-12-14T11:02:41+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "TestQuarantined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A test quarantined\",\n  \"description\": \"A test the repository's list held found flaky is quarantined: it keeps running in every run of its task, and a failed result whose report names only quarantined tests among its failures fails no required check. Under the list's auto gate it is quarantined by itself, on no approval; under its manual gate, on the approvals of its entry that the gate counted.\",\n  \"x-permission\": \"sluice.judge\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"approvals\", \"quarantined_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list holds the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task the test is quarantined for; it excuses nothing of another task.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The test quarantined.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"approvals\": {\n      \"description\": \"The approvals of the test's entry that the list's gate counted, each as its own record holds it; empty where the list's gate is auto.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/approval\" }\n    },\n    \"quarantined_at\": {\n      \"description\": \"When sluice host quarantined the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"approvals\": [],\n      \"quarantined_at\": \"2026-12-14T10:00:00Z\"\n    },\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::totals_add_up\",\n      \"approvals\": [\n        {\n          \"artifact\": \"d55f56422e921adf4736b543f5ddc6e764df36889332f378f5aaac5ad5e0ba71\",\n          \"approver\": \"member-7f3a\",\n          \"at\": \"2026-12-14T12:28:40+01:00\",\n          \"signature\": \"-----BEGIN SSH SIGNATURE-----\\nU1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgU1fJ0V/FtxgsIMmNSpD6BSrrmU\\nzk2sA51n7a+QFuR10AAAAHcm9sbHdheQAAAAAAAAAGc2hhNTEyAAAAUwAAAAtzc2gtZWQy\\nNTUxOQAAAEASGz3J+U2eN67w+hDlkdlVvb5CUN8G3qxy1hjAJq6cTpDRT86vIKMSlgx7ae\\n+vXK8zG2aLQHl0j25L9jsFQegB\\n-----END SSH SIGNATURE-----\\n\"\n        }\n      ],\n      \"quarantined_at\": \"2026-12-14T12:30:05+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "TestReleased",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A test released\",\n  \"description\": \"A quarantined test passed in as many runs of the repository's default branch in a row as the list's gate asks for, and its entry closes: its failure counts again. Found flaky again, it is put on the list again.\",\n  \"x-permission\": \"sluice.judge\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"task\", \"test\", \"passes\", \"released_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository whose list held the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"task\": {\n      \"description\": \"The task the test was quarantined for.\",\n      \"$ref\": \"shared.schema.json#/$defs/task\"\n    },\n    \"test\": {\n      \"description\": \"The test released.\",\n      \"$ref\": \"shared.schema.json#/$defs/test\"\n    },\n    \"passes\": {\n      \"description\": \"The runs of the default branch in a row that the test passed, the number the list's gate asks for.\",\n      \"type\": \"integer\",\n      \"minimum\": 1,\n      \"maximum\": 9007199254740991\n    },\n    \"released_at\": {\n      \"description\": \"When sluice host released the test.\",\n      \"$ref\": \"shared.schema.json#/$defs/time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"acme/shop\",\n      \"task\": \"app:test\",\n      \"test\": \"app::cli::a_refund_is_refused\",\n      \"passes\": 20,\n      \"released_at\": \"2026-12-20T09:00:00Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"task\": \"site:test\",\n      \"test\": \"renders the cart\",\n      \"passes\": 3,\n      \"released_at\": \"2026-12-15T16:45:30+01:00\"\n    }\n  ]\n}\n",
        ),
    ],
};
