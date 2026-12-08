// Written by `weir schema gen` from version 4 of the store's schema. Do not edit it by hand.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, missing_docs)]
///A reader's confirmation of the last delivery it took, by its key, in weir's form weir-confirmation/3. The reader's position in the store moves to that delivery's number.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v4.Confirmation")]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    ///When the reader confirmed it.
    pub at: Time,
    ///The form of the event, weir-confirmation/3.
    pub format: ConfirmationFormat,
    ///The key of the delivery confirmed.
    pub key: Key,
    ///The reader that confirmed it.
    pub reader: Reader,
}
///The form of the event, weir-confirmation/3.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum ConfirmationFormat {
    #[serde(rename = "weir-confirmation/3")]
    WeirConfirmation3,
}
///A submission's outcome, recorded once under its key for the reader it is owed to, with its notice and when it expires, in weir's form weir-delivery/3. Its number is its place in the store's order.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v4.Delivery")]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    ///When the outcome expires, fixed when it was recorded: the host's span after it.
    pub expires_at: Time,
    ///The form of the event, weir-delivery/3.
    pub format: DeliveryFormat,
    ///The key the outcome is recorded under.
    pub key: Key,
    ///The outcome's notice, as sluice words it: one line or more, never empty.
    pub message: ::std::string::String,
    ///The readers the outcome is owed to, one or more, none named twice.
    pub readers: ::std::vec::Vec<Reader>,
    ///When the round that decided the outcome recorded it.
    pub recorded_at: Time,
}
///The form of the event, weir-delivery/3.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum DeliveryFormat {
    #[serde(rename = "weir-delivery/3")]
    WeirDelivery3,
}
///A delivery handed over to one of its readers, by a way and when, in weir's form weir-handover/1. It moves no reader's position.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v4.Handover")]
#[serde(deny_unknown_fields)]
pub struct Handover {
    ///When it was handed over.
    pub at: Time,
    ///The way it was handed over.
    pub by: Way,
    ///The form of the event, weir-handover/1.
    pub format: HandoverFormat,
    ///The key of the delivery handed over.
    pub key: Key,
    ///The reader it was handed over to.
    pub reader: Reader,
}
///The form of the event, weir-handover/1.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum HandoverFormat {
    #[serde(rename = "weir-handover/1")]
    WeirHandover1,
}
///A delivery's key, naming it alone in the store: the repository, the branch, the submission's number and its outcome, each after a colon, as in o/r:main:12:landed. One line, never empty, with no space or tab at either end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Key(pub ::std::string::String);
impl ::std::ops::Deref for Key {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Key> for ::std::string::String {
    fn from(value: Key) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Key {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
///A name a reader has confirmed under, and when it first did, in weir's form weir-known/1.
#[derive(
    ::livestore_schema::Event,
    ::serde::Deserialize,
    ::serde::Serialize,
    Clone,
    Debug
)]
#[event(name = "v4.Known")]
#[serde(deny_unknown_fields)]
pub struct Known {
    ///The form of the event, weir-known/1.
    pub format: KnownFormat,
    ///When a reader first confirmed under it.
    pub known_at: Time,
    ///The name.
    pub reader: Reader,
}
///The form of the event, weir-known/1.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
pub enum KnownFormat {
    #[serde(rename = "weir-known/1")]
    WeirKnown1,
}
///A reader of a delivery: the repository and the work the outcome is owed to, a worktree's branch or a pull request as pull/<n>, after a colon, as in o/r:unit-a. One line, never empty, with no space or tab at either end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Reader(pub ::std::string::String);
impl ::std::ops::Deref for Reader {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Reader> for ::std::string::String {
    fn from(value: Reader) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Reader {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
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
///The way a delivery was handed over: notice, inbox, wait or pull-request. One line, never empty, with no space or tab at either end.
#[derive(::serde::Deserialize, ::serde::Serialize, Clone, Debug)]
#[serde(transparent)]
pub struct Way(pub ::std::string::String);
impl ::std::ops::Deref for Way {
    type Target = ::std::string::String;
    fn deref(&self) -> &::std::string::String {
        &self.0
    }
}
impl ::std::convert::From<Way> for ::std::string::String {
    fn from(value: Way) -> Self {
        value.0
    }
}
impl ::std::convert::From<::std::string::String> for Way {
    fn from(value: ::std::string::String) -> Self {
        Self(value)
    }
}
impl ::livestore_schema::SchemaType for ConfirmationFormat {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["weir-confirmation/3"])
    }
}
impl ::livestore_schema::SchemaType for DeliveryFormat {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["weir-delivery/3"])
    }
}
impl ::livestore_schema::SchemaType for HandoverFormat {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["weir-handover/1"])
    }
}
impl ::livestore_schema::SchemaType for Key {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for KnownFormat {
    fn schema() -> ::livestore_schema::ValueSchema {
        ::livestore_schema::value_schema::literals(["weir-known/1"])
    }
}
impl ::livestore_schema::SchemaType for Reader {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Time {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
impl ::livestore_schema::SchemaType for Way {
    fn schema() -> ::livestore_schema::ValueSchema {
        <::std::string::String as ::livestore_schema::SchemaType>::schema()
    }
}
