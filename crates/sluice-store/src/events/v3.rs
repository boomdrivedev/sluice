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
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 3,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 3's events share: the repository and branch each names, a commit, a preview's id, and the host and member an ask names.\",\n  \"$defs\": {\n    \"repository\": {\n      \"description\": \"The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"branch\": {\n      \"description\": \"The branch that sluice lands work on, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"revision\": {\n      \"description\": \"A commit, by its full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"preview\": {\n      \"description\": \"A preview, by the id sluice gives it when it makes the preview: a UUID of version 4, hyphenated and in lower case.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$\"\n    },\n    \"host\": {\n      \"description\": \"A host, by its id as the cloud names it: hst- and 32 hexadecimal digits in lower case.\",\n      \"type\": \"string\",\n      \"pattern\": \"^hst-[0-9a-f]{32}$\"\n    },\n    \"member\": {\n      \"description\": \"A member, by the id the cloud mints for them: mbr- and a UUID, hyphenated and in lower case.\",\n      \"type\": \"string\",\n      \"pattern\": \"^mbr-[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$\"\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "PreviewAsked",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A preview asked\",\n  \"description\": \"The drive asked a host for a preview of a revision that a branch has landed, at a member's asking, under the preview's own lease.\",\n  \"x-permission\": \"boomdrive.preview.ask\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\n    \"preview\",\n    \"repository\",\n    \"branch\",\n    \"revision\",\n    \"host\",\n    \"member\",\n    \"asked_at\",\n    \"expires_at\"\n  ],\n  \"properties\": {\n    \"preview\": {\n      \"description\": \"The id the preview is made under.\",\n      \"$ref\": \"shared.schema.json#/$defs/preview\"\n    },\n    \"repository\": {\n      \"description\": \"The repository the preview is of.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"branch\": {\n      \"description\": \"The branch the preview is asked through.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"revision\": {\n      \"description\": \"The commit the preview is to hold, one the branch has landed.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"host\": {\n      \"description\": \"The host asked to make the preview.\",\n      \"$ref\": \"shared.schema.json#/$defs/host\"\n    },\n    \"member\": {\n      \"description\": \"The member the drive asked for.\",\n      \"$ref\": \"shared.schema.json#/$defs/member\"\n    },\n    \"asked_at\": {\n      \"description\": \"When the drive asked.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    },\n    \"expires_at\": {\n      \"description\": \"The end of the preview's lease: when the host ends the preview, if no stop ends it first.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"preview\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"host\": \"hst-0123456789abcdef0123456789abcdef\",\n      \"member\": \"mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f\",\n      \"asked_at\": \"2026-12-08T10:00:00Z\",\n      \"expires_at\": \"2026-12-08T12:00:00Z\"\n    },\n    {\n      \"preview\": \"f47ac10b-58cc-4372-a567-0e02b2c3d479\",\n      \"repository\": \"shop\",\n      \"branch\": \"bolt/checkout\",\n      \"revision\": \"5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d\",\n      \"host\": \"hst-fedcba9876543210fedcba9876543210\",\n      \"member\": \"mbr-0e1d2c3b-4a59-4687-b6a5-948372615049\",\n      \"asked_at\": \"2026-12-08T10:02:41+01:00\",\n      \"expires_at\": \"2026-12-08T12:02:41+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewDeclined",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A preview declined\",\n  \"description\": \"The host asked for a preview cannot make it, and says the first thing it lacks.\",\n  \"x-permission\": \"sluice.preview\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"preview\", \"repository\", \"lacks\", \"declined_at\"],\n  \"properties\": {\n    \"preview\": {\n      \"description\": \"The id of the preview declined, the one its ask gave.\",\n      \"$ref\": \"shared.schema.json#/$defs/preview\"\n    },\n    \"repository\": {\n      \"description\": \"The repository the ask named.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"lacks\": {\n      \"description\": \"The first thing the host lacks to make the preview, in sluice's words.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 500\n    },\n    \"declined_at\": {\n      \"description\": \"When the host declined.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"preview\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",\n      \"repository\": \"o/studio\",\n      \"lacks\": \"no repository named o/studio is held with sluice on this host\",\n      \"declined_at\": \"2026-12-08T10:00:02Z\"\n    },\n    {\n      \"preview\": \"f47ac10b-58cc-4372-a567-0e02b2c3d479\",\n      \"repository\": \"shop\",\n      \"lacks\": \"bolt/checkout has not landed 5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d\",\n      \"declined_at\": \"2026-12-08T10:02:43+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewStopAsked",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A preview's stop asked\",\n  \"description\": \"The drive asked, at a member's asking, that the preview it asked for end.\",\n  \"x-permission\": \"boomdrive.preview.ask\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"preview\", \"repository\", \"member\", \"asked_at\"],\n  \"properties\": {\n    \"preview\": {\n      \"description\": \"The id of the preview to end, the one its ask gave.\",\n      \"$ref\": \"shared.schema.json#/$defs/preview\"\n    },\n    \"repository\": {\n      \"description\": \"The repository the preview is of.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"member\": {\n      \"description\": \"The member the drive asked for.\",\n      \"$ref\": \"shared.schema.json#/$defs/member\"\n    },\n    \"asked_at\": {\n      \"description\": \"When the drive asked.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"preview\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",\n      \"repository\": \"o/r\",\n      \"member\": \"mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f\",\n      \"asked_at\": \"2026-12-08T10:30:00Z\"\n    },\n    {\n      \"preview\": \"f47ac10b-58cc-4372-a567-0e02b2c3d479\",\n      \"repository\": \"shop\",\n      \"member\": \"mbr-0e1d2c3b-4a59-4687-b6a5-948372615049\",\n      \"asked_at\": \"2026-12-08T10:04:09+01:00\"\n    }\n  ]\n}\n",
        ),
    ],
};
