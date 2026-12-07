// Written by `weir schema gen` from version 2 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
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
///A preview, by the id sluice gives it when it makes the preview: a UUID of version 4, hyphenated and in lower case.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Preview(pub ::std::string::String);
impl ::std::ops::Deref for Preview {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Preview> for ::std::string::String {
    fn from(value: Preview) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Preview {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///sluice let a preview go: its checkout removed, its ports and names let go, and nothing left to open.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v2.PreviewEnded")]
#[serde(deny_unknown_fields)]
pub struct PreviewEnded {
    ///When sluice let the preview go.
    pub ended_at: ::std::string::String,
    ///How it ended: released, at its caller's asking; failed, released because its command failed, timed out or was lost; gone, freed because its checkout was gone; or accepted, freed once its caller accepted that its release failed.
    pub how: PreviewEndedHow,
    ///The preview's id.
    pub preview: Preview,
    ///The repository the preview is of.
    pub repository: Repository,
}
///How it ended: released, at its caller's asking; failed, released because its command failed, timed out or was lost; gone, freed because its checkout was gone; or accepted, freed once its caller accepted that its release failed.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum PreviewEndedHow {
    #[serde(rename = "released")]
    Released,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "gone")]
    Gone,
    #[serde(rename = "accepted")]
    Accepted,
}
///sluice started the command of a preview of a revision that a branch has landed, at addresses a person opens.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v2.PreviewStarted")]
#[serde(deny_unknown_fields)]
pub struct PreviewStarted {
    ///Each address a person opens, by the label the branch's policy gives it, filled in as sluice preview prints it.
    pub addresses: ::std::collections::BTreeMap<
        ::std::string::String,
        ::std::string::String,
    >,
    ///The branch the preview was asked through.
    pub branch: Branch,
    ///The preview's id.
    pub preview: Preview,
    ///The repository the preview is of.
    pub repository: Repository,
    ///The commit the preview holds, one the branch has landed.
    pub revision: Revision,
    ///When the preview's command started.
    pub started_at: ::std::string::String,
}
///sluice read that a preview's command ended well, so the preview is up at its addresses.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v2.PreviewUp")]
#[serde(deny_unknown_fields)]
pub struct PreviewUp {
    ///The preview's id.
    pub preview: Preview,
    ///The repository the preview is of.
    pub repository: Repository,
    ///When sluice first read that the preview's command ended well.
    pub up_at: ::std::string::String,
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
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Preview {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for PreviewEndedHow {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals([
            "released",
            "failed",
            "gone",
            "accepted",
        ])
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
