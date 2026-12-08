// Written by `weir schema gen` from version 3 of the store's schema. Do not edit it by hand.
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
///A host, by its id as the cloud names it: hst- and 32 hexadecimal digits in lower case.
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
///A member, by the id the cloud mints for them: mbr- and a UUID, hyphenated and in lower case.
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
///The drive asked a host for a preview of a revision that a branch has landed, at a member's asking, under the preview's own lease.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v3.PreviewAsked")]
#[serde(deny_unknown_fields)]
pub struct PreviewAsked {
    ///When the drive asked.
    pub asked_at: ::std::string::String,
    ///The branch the preview is asked through.
    pub branch: Branch,
    ///The end of the preview's lease: when the host ends the preview, if no stop ends it first.
    pub expires_at: ::std::string::String,
    ///The host asked to make the preview.
    pub host: Host,
    ///The member the drive asked for.
    pub member: Member,
    ///The id the preview is made under.
    pub preview: Preview,
    ///The repository the preview is of.
    pub repository: Repository,
    ///The commit the preview is to hold, one the branch has landed.
    pub revision: Revision,
}
///The host asked for a preview cannot make it, and says the first thing it lacks.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v3.PreviewDeclined")]
#[serde(deny_unknown_fields)]
pub struct PreviewDeclined {
    ///When the host declined.
    pub declined_at: ::std::string::String,
    ///The first thing the host lacks to make the preview, in sluice's words.
    pub lacks: ::std::string::String,
    ///The id of the preview declined, the one its ask gave.
    pub preview: Preview,
    ///The repository the ask named.
    pub repository: Repository,
}
///The drive asked, at a member's asking, that the preview it asked for end.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v3.PreviewStopAsked")]
#[serde(deny_unknown_fields)]
pub struct PreviewStopAsked {
    ///When the drive asked.
    pub asked_at: ::std::string::String,
    ///The member the drive asked for.
    pub member: Member,
    ///The id of the preview to end, the one its ask gave.
    pub preview: Preview,
    ///The repository the preview is of.
    pub repository: Repository,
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
impl ::livestore_schema::SchemaType for Host {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Member {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Preview {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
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
