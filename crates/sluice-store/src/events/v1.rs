// Written by `weir schema gen` from version 1 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///A submission was blamed for its combination's failure, and lands nothing.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.Blamed")]
#[serde(deny_unknown_fields)]
pub struct Blamed {
    ///When the submission was blamed.
    pub blamed_at: ::std::string::String,
    pub branch: Branch,
    ///The commit of the combination that failed.
    pub combination: Revision,
    pub repository: Repository,
    pub submission: Submission,
}
///The branch that sluice lands work on, by its name in git.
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
///Submissions to a branch were combined, and the combination was put under test.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.Combined")]
#[serde(deny_unknown_fields)]
pub struct Combined {
    pub branch: Branch,
    ///The commit of the combination: the branch with the submissions' work on it.
    pub combination: Revision,
    ///When the combination was put under test.
    pub combined_at: ::std::string::String,
    pub repository: Repository,
    ///The submissions the combination holds, in the branch's order.
    pub submissions: ::std::vec::Vec<Submission>,
}
///A combination under test has its result, from the checks that the branch's gate requires.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.Judged")]
#[serde(deny_unknown_fields)]
pub struct Judged {
    pub branch: Branch,
    ///The commit of the combination that has the result.
    pub combination: Revision,
    ///The checks that failed, by the names that the branch's gate gives them; none for a combination that passed.
    pub failed: ::std::vec::Vec<::std::string::String>,
    ///When the combination had its result.
    pub judged_at: ::std::string::String,
    pub repository: Repository,
    ///The combination's result: passed, failed, timed out, or not passed where its checks did not all pass and none failed.
    pub result: JudgedResult,
}
///The combination's result: passed, failed, timed out, or not passed where its checks did not all pass and none failed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum JudgedResult {
    #[serde(rename = "passed")]
    Passed,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "timed out")]
    TimedOut,
    #[serde(rename = "not passed")]
    NotPassed,
}
///Submissions landed on a branch, which now stands at the revision named.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.Landed")]
#[serde(deny_unknown_fields)]
pub struct Landed {
    pub branch: Branch,
    ///How they landed: tested, as a combination that passed; beside, work that no required check reads, landed with no check run; or elsewhere, work that the branch already held, landed by a landing sluice did not make.
    pub how: LandedHow,
    ///When they landed, or when sluice found them landed.
    pub landed_at: ::std::string::String,
    pub repository: Repository,
    ///The branch's commit once they landed.
    pub revision: Revision,
    ///The submissions that landed.
    pub submissions: ::std::vec::Vec<Submission>,
}
///How they landed: tested, as a combination that passed; beside, work that no required check reads, landed with no check run; or elsewhere, work that the branch already held, landed by a landing sluice did not make.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum LandedHow {
    #[serde(rename = "tested")]
    Tested,
    #[serde(rename = "beside")]
    Beside,
    #[serde(rename = "elsewhere")]
    Elsewhere,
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
///A submission, by the number that the branch's records give it.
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
///Work was submitted to a branch, and the branch's records hold it as a new submission.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v1.Submitted")]
#[serde(deny_unknown_fields)]
pub struct Submitted {
    ///The submissions it waits to land after.
    pub after: ::std::vec::Vec<Submission>,
    ///The agent that submitted it.
    pub agent: ::std::string::String,
    ///How many times its work has been submitted to the branch, this time counted.
    pub attempt: i64,
    pub branch: Branch,
    ///The commit that was submitted.
    pub head: Revision,
    ///Its priority on the branch: a higher number lands sooner.
    pub priority: i64,
    pub repository: Repository,
    ///The submitter's own words for what lands, which the landing commit names it by.
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    pub subject: ::std::option::Option<::std::string::String>,
    pub submission: Submission,
    ///When it was submitted.
    pub submitted_at: ::std::string::String,
    ///The work submitted, as its driver names it: a checkout's branch, or a pull request's pull/<n>.
    pub work: ::std::string::String,
}
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for JudgedResult {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "passed",
            "failed",
            "timed out",
            "not passed",
        ])
    }
}
impl ::livestore_schema::SchemaType for LandedHow {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["tested", "beside", "elsewhere"])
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
impl ::livestore_schema::SchemaType for Submission {
    fn schema() -> ::livestore_schema::ValueSchema {
        <i64 as ::livestore_schema::SchemaType>::schema()
    }
}
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 1,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 1's events share: the repository and branch each names, a commit, and a submission's number.\",\n  \"$defs\": {\n    \"repository\": {\n      \"description\": \"The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"branch\": {\n      \"description\": \"The branch that sluice lands work on, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"revision\": {\n      \"description\": \"A commit, by its full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"submission\": {\n      \"description\": \"A submission, by the number that the branch's records give it.\",\n      \"type\": \"integer\",\n      \"minimum\": 1,\n      \"maximum\": 9007199254740991\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "Blamed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A submission blamed\",\n  \"description\": \"A submission was blamed for its combination's failure, and lands nothing.\",\n  \"x-permission\": \"sluice.judge\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"branch\", \"submission\", \"combination\", \"blamed_at\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"branch\": { \"$ref\": \"shared.schema.json#/$defs/branch\" },\n    \"submission\": { \"$ref\": \"shared.schema.json#/$defs/submission\" },\n    \"combination\": {\n      \"description\": \"The commit of the combination that failed.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"blamed_at\": {\n      \"description\": \"When the submission was blamed.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"submission\": 6,\n      \"combination\": \"0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c\",\n      \"blamed_at\": \"2026-11-30T09:40:12Z\"\n    }\n  ]\n}\n",
        ),
        (
            "Combined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A combination under test\",\n  \"description\": \"Submissions to a branch were combined, and the combination was put under test.\",\n  \"x-permission\": \"sluice.test\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"branch\", \"combination\", \"submissions\", \"combined_at\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"branch\": { \"$ref\": \"shared.schema.json#/$defs/branch\" },\n    \"combination\": {\n      \"description\": \"The commit of the combination: the branch with the submissions' work on it.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"submissions\": {\n      \"description\": \"The submissions the combination holds, in the branch's order.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/submission\" },\n      \"minItems\": 1\n    },\n    \"combined_at\": {\n      \"description\": \"When the combination was put under test.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"combination\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"submissions\": [4, 5],\n      \"combined_at\": \"2026-11-30T09:16:03Z\"\n    }\n  ]\n}\n",
        ),
        (
            "Judged",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A combination's result\",\n  \"description\": \"A combination under test has its result, from the checks that the branch's gate requires.\",\n  \"x-permission\": \"sluice.judge\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"branch\", \"combination\", \"result\", \"failed\", \"judged_at\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"branch\": { \"$ref\": \"shared.schema.json#/$defs/branch\" },\n    \"combination\": {\n      \"description\": \"The commit of the combination that has the result.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"result\": {\n      \"description\": \"The combination's result: passed, failed, timed out, or not passed where its checks did not all pass and none failed.\",\n      \"type\": \"string\",\n      \"enum\": [\"passed\", \"failed\", \"timed out\", \"not passed\"]\n    },\n    \"failed\": {\n      \"description\": \"The checks that failed, by the names that the branch's gate gives them; none for a combination that passed.\",\n      \"type\": \"array\",\n      \"items\": { \"type\": \"string\", \"minLength\": 1 }\n    },\n    \"judged_at\": {\n      \"description\": \"When the combination had its result.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"combination\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"result\": \"passed\",\n      \"failed\": [],\n      \"judged_at\": \"2026-11-30T09:24:51Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"combination\": \"0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c\",\n      \"result\": \"failed\",\n      \"failed\": [\"cli:test\"],\n      \"judged_at\": \"2026-11-30T09:40:12Z\"\n    }\n  ]\n}\n",
        ),
        (
            "Landed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A landing\",\n  \"description\": \"Submissions landed on a branch, which now stands at the revision named.\",\n  \"x-permission\": \"sluice.land\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"branch\", \"submissions\", \"revision\", \"how\", \"landed_at\"],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"branch\": { \"$ref\": \"shared.schema.json#/$defs/branch\" },\n    \"submissions\": {\n      \"description\": \"The submissions that landed.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/submission\" },\n      \"minItems\": 1\n    },\n    \"revision\": {\n      \"description\": \"The branch's commit once they landed.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"how\": {\n      \"description\": \"How they landed: tested, as a combination that passed; beside, work that no required check reads, landed with no check run; or elsewhere, work that the branch already held, landed by a landing sluice did not make.\",\n      \"type\": \"string\",\n      \"enum\": [\"tested\", \"beside\", \"elsewhere\"]\n    },\n    \"landed_at\": {\n      \"description\": \"When they landed, or when sluice found them landed.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"submissions\": [4, 5],\n      \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"how\": \"tested\",\n      \"landed_at\": \"2026-11-30T09:25:07Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"submissions\": [8],\n      \"revision\": \"5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d\",\n      \"how\": \"beside\",\n      \"landed_at\": \"2026-11-30T09:31:44Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"submissions\": [7],\n      \"revision\": \"e6d5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7\",\n      \"how\": \"elsewhere\",\n      \"landed_at\": \"2026-11-30T09:33:02Z\"\n    }\n  ]\n}\n",
        ),
        (
            "Submitted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A submission\",\n  \"description\": \"Work was submitted to a branch, and the branch's records hold it as a new submission.\",\n  \"x-permission\": \"sluice.submit\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"repository\",\n    \"branch\",\n    \"submission\",\n    \"head\",\n    \"work\",\n    \"agent\",\n    \"after\",\n    \"priority\",\n    \"attempt\",\n    \"submitted_at\"\n  ],\n  \"properties\": {\n    \"repository\": { \"$ref\": \"shared.schema.json#/$defs/repository\" },\n    \"branch\": { \"$ref\": \"shared.schema.json#/$defs/branch\" },\n    \"submission\": { \"$ref\": \"shared.schema.json#/$defs/submission\" },\n    \"head\": {\n      \"description\": \"The commit that was submitted.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"work\": {\n      \"description\": \"The work submitted, as its driver names it: a checkout's branch, or a pull request's pull/<n>.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"agent\": {\n      \"description\": \"The agent that submitted it.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"subject\": {\n      \"description\": \"The submitter's own words for what lands, which the landing commit names it by.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"after\": {\n      \"description\": \"The submissions it waits to land after.\",\n      \"type\": \"array\",\n      \"items\": { \"$ref\": \"shared.schema.json#/$defs/submission\" }\n    },\n    \"priority\": {\n      \"description\": \"Its priority on the branch: a higher number lands sooner.\",\n      \"type\": \"integer\",\n      \"maximum\": 9007199254740991\n    },\n    \"attempt\": {\n      \"description\": \"How many times its work has been submitted to the branch, this time counted.\",\n      \"type\": \"integer\",\n      \"minimum\": 1,\n      \"maximum\": 9007199254740991\n    },\n    \"submitted_at\": {\n      \"description\": \"When it was submitted.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"submission\": 4,\n      \"head\": \"3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a\",\n      \"work\": \"feature/store\",\n      \"agent\": \"claude\",\n      \"subject\": \"feat(store): keep a store for each drive\",\n      \"after\": [],\n      \"priority\": 0,\n      \"attempt\": 1,\n      \"submitted_at\": \"2026-11-30T09:15:00Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"submission\": 12,\n      \"head\": \"a1b2c3d4e5f60718293a4b5c6d7e8f9012345678\",\n      \"work\": \"pull/12\",\n      \"agent\": \"ada\",\n      \"after\": [4, 5],\n      \"priority\": 1,\n      \"attempt\": 2,\n      \"submitted_at\": \"2026-11-30T10:02:41+01:00\"\n    }\n  ]\n}\n",
        ),
    ],
};
