// Written by `weir schema gen` from version 1 of the store's schema. Do not edit it by hand.
#![allow(dead_code, missing_docs, clippy::all, clippy::pedantic, clippy::nursery)]
pub mod v1;
/// The number of each version of the schema, in order.
pub const VERSIONS: &[u32] = &[1];
/// The name `v<N>.<Name>` of each event or body, by version and
/// then by name.
pub const NAMES: &[&str] = &[
    "v1.CheckoutReleaseFailed",
    "v1.CheckoutReleased",
    "v1.HostProblemFixed",
    "v1.HostProblemFound",
    "v1.RefWriteRefused",
    "v1.SubmitterRecorded",
];
/// The text of each version's files.
const SCHEMA: &[::weir_instance::Version<'static>] = &[v1::SCHEMA];
/// Holds `args` to the file of `name`, `v<N>.<Name>`, as weir's one
/// check does: every limit and format of the file, with the
/// version's own shared definitions, fetching nothing.
pub fn check(
    name: &str,
    args: &::serde_json::Value,
) -> ::std::result::Result<(), ::weir_instance::Refused> {
    ::weir_instance::check(SCHEMA, name, args)
}
/// Builds the checker of `name`, `v<N>.<Name>`, as weir's one check
/// builds it: it holds any number of values to the file and builds
/// nothing more. The caller keeps it. A name of no event is refused.
pub fn checker(
    name: &str,
) -> ::std::result::Result<::weir_instance::Checker, ::weir_instance::Refused> {
    ::weir_instance::checker(SCHEMA, name)
}
/// The name `v<N>.<Name>` of each event marked skippable, by
/// version and then by name: a reader that does not know one of
/// these events may pass over it. Every other event is critical,
/// and a reader that does not know it stops at it.
pub const SKIPPABLE: &[&str] = &[];
/// Each event of each version: `<Name>` in the lowest version that
/// holds `<Name>`, and `V<N><Name>` in each later version `<N>`.
#[derive(Clone, Debug)]
pub enum Event {
    CheckoutReleaseFailed(v1::CheckoutReleaseFailed),
    CheckoutReleased(v1::CheckoutReleased),
    HostProblemFixed(v1::HostProblemFixed),
    HostProblemFound(v1::HostProblemFound),
    RefWriteRefused(v1::RefWriteRefused),
    SubmitterRecorded(v1::SubmitterRecorded),
}
impl ::std::convert::From<v1::CheckoutReleaseFailed> for Event {
    fn from(event: v1::CheckoutReleaseFailed) -> Self {
        Event::CheckoutReleaseFailed(event)
    }
}
impl ::std::convert::From<v1::CheckoutReleased> for Event {
    fn from(event: v1::CheckoutReleased) -> Self {
        Event::CheckoutReleased(event)
    }
}
impl ::std::convert::From<v1::HostProblemFixed> for Event {
    fn from(event: v1::HostProblemFixed) -> Self {
        Event::HostProblemFixed(event)
    }
}
impl ::std::convert::From<v1::HostProblemFound> for Event {
    fn from(event: v1::HostProblemFound) -> Self {
        Event::HostProblemFound(event)
    }
}
impl ::std::convert::From<v1::RefWriteRefused> for Event {
    fn from(event: v1::RefWriteRefused) -> Self {
        Event::RefWriteRefused(event)
    }
}
impl ::std::convert::From<v1::SubmitterRecorded> for Event {
    fn from(event: v1::SubmitterRecorded) -> Self {
        Event::SubmitterRecorded(event)
    }
}
impl Event {
    /// The name `v<N>.<Name>` of each event, by version and then by
    /// name.
    pub const NAMES: &'static [&'static str] = self::NAMES;
    /// The event's name, `v<N>.<Name>`.
    pub fn name(&self) -> &'static str {
        match self {
            Event::CheckoutReleaseFailed(_) => "v1.CheckoutReleaseFailed",
            Event::CheckoutReleased(_) => "v1.CheckoutReleased",
            Event::HostProblemFixed(_) => "v1.HostProblemFixed",
            Event::HostProblemFound(_) => "v1.HostProblemFound",
            Event::RefWriteRefused(_) => "v1.RefWriteRefused",
            Event::SubmitterRecorded(_) => "v1.SubmitterRecorded",
        }
    }
    /// The number of the event's version.
    pub fn version(&self) -> u32 {
        match self {
            Event::CheckoutReleaseFailed(_) => 1,
            Event::CheckoutReleased(_) => 1,
            Event::HostProblemFixed(_) => 1,
            Event::HostProblemFound(_) => 1,
            Event::RefWriteRefused(_) => 1,
            Event::SubmitterRecorded(_) => 1,
        }
    }
    /// The event's arguments, the JSON its type writes: null where
    /// its type could not write it, which its check refuses.
    pub fn args(&self) -> ::serde_json::Value {
        let written = match self {
            Event::CheckoutReleaseFailed(event) => ::serde_json::to_value(event),
            Event::CheckoutReleased(event) => ::serde_json::to_value(event),
            Event::HostProblemFixed(event) => ::serde_json::to_value(event),
            Event::HostProblemFound(event) => ::serde_json::to_value(event),
            Event::RefWriteRefused(event) => ::serde_json::to_value(event),
            Event::SubmitterRecorded(event) => ::serde_json::to_value(event),
        };
        written.unwrap_or(::serde_json::Value::Null)
    }
    /// Holds the event's arguments to its version. A writer makes its
    /// event from JSON with `write`, which refuses a property that the
    /// version lacks and names its place. It builds a checker for
    /// this one event: for many events, call `check_by`.
    pub fn check(&self) -> ::std::result::Result<(), ::weir_instance::Refused> {
        self::check(self.name(), &self.args())
    }
    /// `check`, by the checker of the event's name that `checkers`
    /// hold.
    pub fn check_by(
        &self,
        checkers: &(impl ::weir_instance::Checkers + ?Sized),
    ) -> ::std::result::Result<(), ::weir_instance::Refused> {
        checkers.checker(self.name())?.check(&self.args())
    }
    /// Reads the event of `name`, which a store gave, from its
    /// arguments: leaves out each property that the event's version
    /// lacks, at any depth, and holds the rest to the version. A
    /// name of no event is refused, and so are arguments whose rest
    /// the check refuses, as it refuses it. A writer makes its event
    /// with `write`, which refuses a property that this read would
    /// leave out. It builds a checker for this one event: for many
    /// events, call `read_by`.
    pub fn read(
        name: &str,
        args: ::serde_json::Value,
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        let args = ::weir_instance::read(SCHEMA, name, args)?;
        Event::typed(name, args)
    }
    /// `read`, by the checker of `name` that `checkers` hold.
    pub fn read_by(
        name: &str,
        args: ::serde_json::Value,
        checkers: &(impl ::weir_instance::Checkers + ?Sized),
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        let args = checkers.checker(name)?.read(args)?;
        Event::typed(name, args)
    }
    /// Makes the event of `name`, which a tool means to write, from
    /// its arguments. It refuses a property that the event's version
    /// lacks, at any depth, naming the place of each, and then what
    /// the check refuses. It writes nothing. It builds a checker for
    /// this one event: for many events, call `write_by`.
    pub fn write(
        name: &str,
        args: ::serde_json::Value,
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        ::weir_instance::write(SCHEMA, name, &args)?;
        Event::typed(name, args)
    }
    /// `write`, by the checker of `name` that `checkers` hold.
    pub fn write_by(
        name: &str,
        args: ::serde_json::Value,
        checkers: &(impl ::weir_instance::Checkers + ?Sized),
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        checkers.checker(name)?.write(&args)?;
        Event::typed(name, args)
    }
    /// The event of `name` from arguments that its version takes.
    fn typed(
        name: &str,
        args: ::serde_json::Value,
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        let unread = || ::weir_instance::Refused::Unread {
            name: name.to_string(),
        };
        match name {
            "v1.CheckoutReleaseFailed" => {
                ::serde_json::from_value(args)
                    .map(Event::CheckoutReleaseFailed)
                    .map_err(|_| unread())
            }
            "v1.CheckoutReleased" => {
                ::serde_json::from_value(args)
                    .map(Event::CheckoutReleased)
                    .map_err(|_| unread())
            }
            "v1.HostProblemFixed" => {
                ::serde_json::from_value(args)
                    .map(Event::HostProblemFixed)
                    .map_err(|_| unread())
            }
            "v1.HostProblemFound" => {
                ::serde_json::from_value(args)
                    .map(Event::HostProblemFound)
                    .map_err(|_| unread())
            }
            "v1.RefWriteRefused" => {
                ::serde_json::from_value(args)
                    .map(Event::RefWriteRefused)
                    .map_err(|_| unread())
            }
            "v1.SubmitterRecorded" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmitterRecorded)
                    .map_err(|_| unread())
            }
            _ => {
                Err(::weir_instance::Refused::Unknown {
                    name: name.to_string(),
                })
            }
        }
    }
    /// LiveStore's input of the event, only once it passes its check.
    /// It builds a checker for this one event: for many events, call
    /// `input_by`.
    pub fn input(
        &self,
    ) -> ::std::result::Result<
        ::livestore_schema::EventInput,
        ::weir_instance::Refused,
    > {
        self.check()?;
        Ok(self.unchecked())
    }
    /// `input`, by the checker of the event's name that `checkers`
    /// hold.
    pub fn input_by(
        &self,
        checkers: &(impl ::weir_instance::Checkers + ?Sized),
    ) -> ::std::result::Result<
        ::livestore_schema::EventInput,
        ::weir_instance::Refused,
    > {
        self.check_by(checkers)?;
        Ok(self.unchecked())
    }
    /// LiveStore's input of the event, which passed its check.
    fn unchecked(&self) -> ::livestore_schema::EventInput {
        match self {
            Event::CheckoutReleaseFailed(event) => {
                ::livestore_schema::EventInput::from(event.clone())
            }
            Event::CheckoutReleased(event) => {
                ::livestore_schema::EventInput::from(event.clone())
            }
            Event::HostProblemFixed(event) => {
                ::livestore_schema::EventInput::from(event.clone())
            }
            Event::HostProblemFound(event) => {
                ::livestore_schema::EventInput::from(event.clone())
            }
            Event::RefWriteRefused(event) => {
                ::livestore_schema::EventInput::from(event.clone())
            }
            Event::SubmitterRecorded(event) => {
                ::livestore_schema::EventInput::from(event.clone())
            }
        }
    }
}
impl ::std::cmp::PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name() && self.args() == other.args()
    }
}
impl ::std::cmp::Eq for Event {}
impl ::serde::Serialize for Event {
    fn serialize<S: ::serde::Serializer>(
        &self,
        serializer: S,
    ) -> ::std::result::Result<S::Ok, S::Error> {
        use ::serde::ser::SerializeStruct;
        let mut form = serializer.serialize_struct("Event", 2)?;
        form.serialize_field("name", self.name())?;
        form.serialize_field("args", &self.args())?;
        form.end()
    }
}
impl<'de> ::serde::Deserialize<'de> for Event {
    fn deserialize<D: ::serde::Deserializer<'de>>(
        deserializer: D,
    ) -> ::std::result::Result<Self, D::Error> {
        #[derive(::serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Form {
            name: ::std::string::String,
            args: ::serde_json::Value,
        }
        let form = Form::deserialize(deserializer)?;
        Event::read(&form.name, form.args).map_err(::serde::de::Error::custom)
    }
}
