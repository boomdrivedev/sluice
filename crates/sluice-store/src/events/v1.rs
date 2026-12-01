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
