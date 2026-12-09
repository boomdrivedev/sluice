// Written by `weir schema gen` from version 5 of the store's schema. Do not edit it by hand.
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
///A path on this host, absolute, of 1 to 4096 characters.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Path(pub ::std::string::String);
impl ::std::ops::Deref for Path {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Path> for ::std::string::String {
    fn from(value: Path) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Path {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A submitter claimed a worktree for its socket: from then on, sluice host takes a submission of the worktree only from the process serving that socket.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v5.WorktreeClaimed")]
#[serde(deny_unknown_fields)]
pub struct WorktreeClaimed {
    ///The branch the claim gives, the worktree's branch.
    pub branch: Branch,
    ///When sluice host took the claim.
    pub claimed_at: ::std::string::String,
    ///The socket of the submitter that claims the worktree, its folder resolved through every link.
    pub socket: Path,
    ///The top of the worktree claimed, resolved through every link.
    pub worktree: Path,
}
///A worktree's claim for a socket ended: its submitter released it, or sluice host found the worktree removed.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v5.WorktreeReleased")]
#[serde(deny_unknown_fields)]
pub struct WorktreeReleased {
    ///When the claim ended.
    pub released_at: ::std::string::String,
    ///The socket whose claim ended; a claim for another socket stands.
    pub socket: Path,
    ///Why the claim ended: released, by its submitter, or removed, its worktree gone.
    pub why: WorktreeReleasedWhy,
    ///The top of the worktree whose claim ended, resolved through every link.
    pub worktree: Path,
}
///Why the claim ended: released, by its submitter, or removed, its worktree gone.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum WorktreeReleasedWhy {
    #[serde(rename = "released")]
    Released,
    #[serde(rename = "removed")]
    Removed,
}
impl ::livestore_schema::SchemaType for Branch {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Path {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for WorktreeReleasedWhy {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["released", "removed"])
    }
}
/// The text of each file of the version, as the schema's folder
/// holds it.
pub const SCHEMA: ::weir_instance::Version<'static> = ::weir_instance::Version {
    number: 5,
    shared: ::std::option::Option::Some(
        "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$comment\": \"What version 5's events share: a path on this host, and the branch a claim gives.\",\n  \"$defs\": {\n    \"path\": {\n      \"description\": \"A path on this host, absolute, of 1 to 4096 characters.\",\n      \"type\": \"string\",\n      \"minLength\": 1,\n      \"maxLength\": 4096,\n      \"pattern\": \"^/\"\n    },\n    \"branch\": {\n      \"description\": \"The branch that sluice lands work on, by its name in git.\",\n      \"type\": \"string\",\n      \"minLength\": 1\n    }\n  }\n}\n",
    ),
    files: &[
        (
            "WorktreeClaimed",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A worktree claimed\",\n  \"description\": \"A submitter claimed a worktree for its socket: from then on, sluice host takes a submission of the worktree only from the process serving that socket.\",\n  \"x-permission\": \"sluice.claim\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"worktree\", \"branch\", \"socket\", \"claimed_at\"],\n  \"properties\": {\n    \"worktree\": {\n      \"description\": \"The top of the worktree claimed, resolved through every link.\",\n      \"$ref\": \"shared.schema.json#/$defs/path\"\n    },\n    \"branch\": {\n      \"description\": \"The branch the claim gives, the worktree's branch.\",\n      \"$ref\": \"shared.schema.json#/$defs/branch\"\n    },\n    \"socket\": {\n      \"description\": \"The socket of the submitter that claims the worktree, its folder resolved through every link.\",\n      \"$ref\": \"shared.schema.json#/$defs/path\"\n    },\n    \"claimed_at\": {\n      \"description\": \"When sluice host took the claim.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"worktree\": \"/w/change--x\",\n      \"branch\": \"change/x\",\n      \"socket\": \"/tmp/flume-501/host-0a1b2c3d4e.sock\",\n      \"claimed_at\": \"2026-12-08T10:00:00Z\"\n    },\n    {\n      \"worktree\": \"/home/ada/places/shop/fix--checkout\",\n      \"branch\": \"change/checkout-totals\",\n      \"socket\": \"/tmp/flume-1000/host-9f8e7d6c5b.sock\",\n      \"claimed_at\": \"2026-12-08T10:02:41+01:00\"\n    }\n  ]\n}\n",
        ),
        (
            "WorktreeReleased",
            "{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"title\": \"A worktree released\",\n  \"description\": \"A worktree's claim for a socket ended: its submitter released it, or sluice host found the worktree removed.\",\n  \"x-permission\": \"sluice.claim\",\n  \"type\": \"object\",\n  \"additionalProperties\": false,\n  \"required\": [\"worktree\", \"socket\", \"why\", \"released_at\"],\n  \"properties\": {\n    \"worktree\": {\n      \"description\": \"The top of the worktree whose claim ended, resolved through every link.\",\n      \"$ref\": \"shared.schema.json#/$defs/path\"\n    },\n    \"socket\": {\n      \"description\": \"The socket whose claim ended; a claim for another socket stands.\",\n      \"$ref\": \"shared.schema.json#/$defs/path\"\n    },\n    \"why\": {\n      \"description\": \"Why the claim ended: released, by its submitter, or removed, its worktree gone.\",\n      \"type\": \"string\",\n      \"enum\": [\"released\", \"removed\"]\n    },\n    \"released_at\": {\n      \"description\": \"When the claim ended.\",\n      \"type\": \"string\",\n      \"format\": \"date-time\"\n    }\n  },\n  \"examples\": [\n    {\n      \"worktree\": \"/w/change--x\",\n      \"socket\": \"/tmp/flume-501/host-0a1b2c3d4e.sock\",\n      \"why\": \"released\",\n      \"released_at\": \"2026-12-08T11:00:00Z\"\n    },\n    {\n      \"worktree\": \"/home/ada/places/shop/fix--checkout\",\n      \"socket\": \"/tmp/flume-1000/host-9f8e7d6c5b.sock\",\n      \"why\": \"removed\",\n      \"released_at\": \"2026-12-08T11:15:09+01:00\"\n    }\n  ]\n}\n",
        ),
    ],
};
