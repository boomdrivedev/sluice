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
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 2,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 2's events share: the repository and branch each names, a commit, and a preview's id.\",\n  \"$defs\": {\n    \"repository\": {\n      \"description\": \"The repository, as sluice names it: owner/name from the address of its origin, else its folder's name.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[^/]+(/[^/]+)?$\"\n    },\n    \"branch\": {\n      \"description\": \"The branch that sluice lands work on, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    },\n    \"revision\": {\n      \"description\": \"A commit, by its full id: 40 hexadecimal digits for SHA-1, or 64 for SHA-256.\",\n      \"type\": \"string\",\n      \"pattern\": \"^([0-9a-f]{40}|[0-9a-f]{64})$\"\n    },\n    \"preview\": {\n      \"description\": \"A preview, by the id sluice gives it when it makes the preview: a UUID of version 4, hyphenated and in lower case.\",\n      \"type\": \"string\",\n      \"pattern\": \"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$\"\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "PreviewEnded",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A preview ended\",\n  \"description\": \"sluice let a preview go: its checkout removed, its ports and names let go, and nothing left to open.\",\n  \"x-permission\": \"sluice.preview\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"preview\", \"how\", \"ended_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository the preview is of.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"preview\": {\n      \"description\": \"The preview's id.\",\n      \"$ref\": \"shared.schema.json#/$defs/preview\"\n    },\n    \"how\": {\n      \"description\": \"How it ended: released, at its caller's asking; failed, released because its command failed, timed out or was lost; gone, freed because its checkout was gone; or accepted, freed once its caller accepted that its release failed.\",\n      \"type\": \"string\",\n      \"enum\": [\"released\", \"failed\", \"gone\", \"accepted\"]\n    },\n    \"ended_at\": {\n      \"description\": \"When sluice let the preview go.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"preview\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",\n      \"how\": \"released\",\n      \"ended_at\": \"2026-11-30T11:40:02Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"preview\": \"f47ac10b-58cc-4372-a567-0e02b2c3d479\",\n      \"how\": \"failed\",\n      \"ended_at\": \"2026-11-30T10:04:09+01:00\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"preview\": \"3b241101-e2bb-4255-8caf-4136c566a962\",\n      \"how\": \"gone\",\n      \"ended_at\": \"2026-11-30T12:00:30Z\"\n    },\n    {\n      \"repository\": \"o/r\",\n      \"preview\": \"16fd2706-8baf-433b-82eb-8c7fada847da\",\n      \"how\": \"accepted\",\n      \"ended_at\": \"2026-11-30T12:15:00Z\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewStarted",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A preview started\",\n  \"description\": \"sluice started the command of a preview of a revision that a branch has landed, at addresses a person opens.\",\n  \"x-permission\": \"sluice.preview\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"branch\", \"preview\", \"revision\", \"addresses\", \"started_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository the preview is of.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"branch\": {\n      \"description\": \"The branch the preview was asked through.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"preview\": {\n      \"description\": \"The preview's id.\",\n      \"$ref\": \"shared.schema.json#/$defs/preview\"\n    },\n    \"revision\": {\n      \"description\": \"The commit the preview holds, one the branch has landed.\",\n      \"$ref\": \"shared.schema.json#/$defs/revision\"\n    },\n    \"addresses\": {\n      \"description\": \"Each address a person opens, by the label the branch's policy gives it, filled in as sluice preview prints it.\",\n      \"type\": \"object\",\n      \"additionalProperties\": { \"type\": \"string\", \"minLength\": 1 }\n    },\n    \"started_at\": {\n      \"description\": \"When the preview's command started.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"branch\": \"main\",\n      \"preview\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",\n      \"revision\": \"9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d\",\n      \"addresses\": {\n        \"api\": \"http://localhost:20001/docs\",\n        \"web\": \"https://web-9e8d7c6--main--r.localhost\"\n      },\n      \"started_at\": \"2026-11-30T09:26:10Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"branch\": \"bolt/checkout\",\n      \"preview\": \"f47ac10b-58cc-4372-a567-0e02b2c3d479\",\n      \"revision\": \"5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d\",\n      \"addresses\": {},\n      \"started_at\": \"2026-11-30T10:02:41+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "PreviewUp",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A preview up\",\n  \"description\": \"sluice read that a preview's command ended well, so the preview is up at its addresses.\",\n  \"x-permission\": \"sluice.preview\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"repository\", \"preview\", \"up_at\"],\n  \"properties\": {\n    \"repository\": {\n      \"description\": \"The repository the preview is of.\",\n      \"$ref\": \"shared.schema.json#/$defs/repository\"\n    },\n    \"preview\": {\n      \"description\": \"The preview's id.\",\n      \"$ref\": \"shared.schema.json#/$defs/preview\"\n    },\n    \"up_at\": {\n      \"description\": \"When sluice first read that the preview's command ended well.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"repository\": \"o/r\",\n      \"preview\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",\n      \"up_at\": \"2026-11-30T09:26:48Z\"\n    },\n    {\n      \"repository\": \"shop\",\n      \"preview\": \"f47ac10b-58cc-4372-a567-0e02b2c3d479\",\n      \"up_at\": \"2026-11-30T10:03:15+01:00\"\n    }\n  ]\n}\n",
        ),
    ],
};
