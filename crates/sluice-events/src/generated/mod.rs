// Written by `weir schema gen` from versions 1, 2, 3, 4, 5, 6, 7 and 8 of the store's schema. Do not edit it by hand.
#![allow(dead_code, missing_docs, clippy::all, clippy::pedantic, clippy::nursery)]
pub mod v1;
pub mod v2;
pub mod v3;
pub mod v4;
pub mod v5;
pub mod v6;
pub mod v7;
pub mod v8;
/// The number of each version of the schema, in order.
pub const VERSIONS: &[u32] = &[1, 2, 3, 4, 5, 6, 7, 8];
/// The name `v<N>.<Name>` of each event or body, by version and
/// then by name.
pub const NAMES: &[&str] = &[
    "v1.Blamed",
    "v1.Combined",
    "v1.Judged",
    "v1.Landed",
    "v1.Submitted",
    "v2.PreviewEnded",
    "v2.PreviewStarted",
    "v2.PreviewUp",
    "v3.PreviewAsked",
    "v3.PreviewDeclined",
    "v3.PreviewStopAsked",
    "v4.Confirmation",
    "v4.Delivery",
    "v4.Handover",
    "v4.Known",
    "v5.WorktreeClaimed",
    "v5.WorktreeReleased",
    "v6.HostAlive",
    "v6.RecordsWritten",
    "v6.RunsSigned",
    "v7.GatesRecorded",
    "v7.QuarantinedTestRan",
    "v7.TestFlaky",
    "v7.TestQuarantined",
    "v7.TestReleased",
    "v8.Decided",
    "v8.SubmitterKept",
];
/// The text of each version's files.
const SCHEMA: &[::weir_instance::Version<'static>] = &[
    v1::SCHEMA,
    v2::SCHEMA,
    v3::SCHEMA,
    v4::SCHEMA,
    v5::SCHEMA,
    v6::SCHEMA,
    v7::SCHEMA,
    v8::SCHEMA,
];
/// Holds `args` to the file of `name`, `v<N>.<Name>`, as weir's one
/// check does: every limit and format of the file, with the
/// version's own shared definitions, fetching nothing.
pub fn check(
    name: &str,
    args: &::serde_json::Value,
) -> ::std::result::Result<(), ::weir_instance::Refused> {
    ::weir_instance::check(SCHEMA, name, args)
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
    Blamed(v1::Blamed),
    Combined(v1::Combined),
    Judged(v1::Judged),
    Landed(v1::Landed),
    Submitted(v1::Submitted),
    PreviewEnded(v2::PreviewEnded),
    PreviewStarted(v2::PreviewStarted),
    PreviewUp(v2::PreviewUp),
    PreviewAsked(v3::PreviewAsked),
    PreviewDeclined(v3::PreviewDeclined),
    PreviewStopAsked(v3::PreviewStopAsked),
    Confirmation(v4::Confirmation),
    Delivery(v4::Delivery),
    Handover(v4::Handover),
    Known(v4::Known),
    WorktreeClaimed(v5::WorktreeClaimed),
    WorktreeReleased(v5::WorktreeReleased),
    HostAlive(v6::HostAlive),
    RecordsWritten(v6::RecordsWritten),
    RunsSigned(v6::RunsSigned),
    GatesRecorded(v7::GatesRecorded),
    QuarantinedTestRan(v7::QuarantinedTestRan),
    TestFlaky(v7::TestFlaky),
    TestQuarantined(v7::TestQuarantined),
    TestReleased(v7::TestReleased),
    Decided(v8::Decided),
    SubmitterKept(v8::SubmitterKept),
}
impl ::std::convert::From<v1::Blamed> for Event {
    fn from(event: v1::Blamed) -> Self {
        Event::Blamed(event)
    }
}
impl ::std::convert::From<v1::Combined> for Event {
    fn from(event: v1::Combined) -> Self {
        Event::Combined(event)
    }
}
impl ::std::convert::From<v1::Judged> for Event {
    fn from(event: v1::Judged) -> Self {
        Event::Judged(event)
    }
}
impl ::std::convert::From<v1::Landed> for Event {
    fn from(event: v1::Landed) -> Self {
        Event::Landed(event)
    }
}
impl ::std::convert::From<v1::Submitted> for Event {
    fn from(event: v1::Submitted) -> Self {
        Event::Submitted(event)
    }
}
impl ::std::convert::From<v2::PreviewEnded> for Event {
    fn from(event: v2::PreviewEnded) -> Self {
        Event::PreviewEnded(event)
    }
}
impl ::std::convert::From<v2::PreviewStarted> for Event {
    fn from(event: v2::PreviewStarted) -> Self {
        Event::PreviewStarted(event)
    }
}
impl ::std::convert::From<v2::PreviewUp> for Event {
    fn from(event: v2::PreviewUp) -> Self {
        Event::PreviewUp(event)
    }
}
impl ::std::convert::From<v3::PreviewAsked> for Event {
    fn from(event: v3::PreviewAsked) -> Self {
        Event::PreviewAsked(event)
    }
}
impl ::std::convert::From<v3::PreviewDeclined> for Event {
    fn from(event: v3::PreviewDeclined) -> Self {
        Event::PreviewDeclined(event)
    }
}
impl ::std::convert::From<v3::PreviewStopAsked> for Event {
    fn from(event: v3::PreviewStopAsked) -> Self {
        Event::PreviewStopAsked(event)
    }
}
impl ::std::convert::From<v4::Confirmation> for Event {
    fn from(event: v4::Confirmation) -> Self {
        Event::Confirmation(event)
    }
}
impl ::std::convert::From<v4::Delivery> for Event {
    fn from(event: v4::Delivery) -> Self {
        Event::Delivery(event)
    }
}
impl ::std::convert::From<v4::Handover> for Event {
    fn from(event: v4::Handover) -> Self {
        Event::Handover(event)
    }
}
impl ::std::convert::From<v4::Known> for Event {
    fn from(event: v4::Known) -> Self {
        Event::Known(event)
    }
}
impl ::std::convert::From<v5::WorktreeClaimed> for Event {
    fn from(event: v5::WorktreeClaimed) -> Self {
        Event::WorktreeClaimed(event)
    }
}
impl ::std::convert::From<v5::WorktreeReleased> for Event {
    fn from(event: v5::WorktreeReleased) -> Self {
        Event::WorktreeReleased(event)
    }
}
impl ::std::convert::From<v6::HostAlive> for Event {
    fn from(event: v6::HostAlive) -> Self {
        Event::HostAlive(event)
    }
}
impl ::std::convert::From<v6::RecordsWritten> for Event {
    fn from(event: v6::RecordsWritten) -> Self {
        Event::RecordsWritten(event)
    }
}
impl ::std::convert::From<v6::RunsSigned> for Event {
    fn from(event: v6::RunsSigned) -> Self {
        Event::RunsSigned(event)
    }
}
impl ::std::convert::From<v7::GatesRecorded> for Event {
    fn from(event: v7::GatesRecorded) -> Self {
        Event::GatesRecorded(event)
    }
}
impl ::std::convert::From<v7::QuarantinedTestRan> for Event {
    fn from(event: v7::QuarantinedTestRan) -> Self {
        Event::QuarantinedTestRan(event)
    }
}
impl ::std::convert::From<v7::TestFlaky> for Event {
    fn from(event: v7::TestFlaky) -> Self {
        Event::TestFlaky(event)
    }
}
impl ::std::convert::From<v7::TestQuarantined> for Event {
    fn from(event: v7::TestQuarantined) -> Self {
        Event::TestQuarantined(event)
    }
}
impl ::std::convert::From<v7::TestReleased> for Event {
    fn from(event: v7::TestReleased) -> Self {
        Event::TestReleased(event)
    }
}
impl ::std::convert::From<v8::Decided> for Event {
    fn from(event: v8::Decided) -> Self {
        Event::Decided(event)
    }
}
impl ::std::convert::From<v8::SubmitterKept> for Event {
    fn from(event: v8::SubmitterKept) -> Self {
        Event::SubmitterKept(event)
    }
}
impl Event {
    /// The name `v<N>.<Name>` of each event, by version and then by
    /// name.
    pub const NAMES: &'static [&'static str] = self::NAMES;
    /// The event's name, `v<N>.<Name>`.
    pub fn name(&self) -> &'static str {
        match self {
            Event::Blamed(_) => "v1.Blamed",
            Event::Combined(_) => "v1.Combined",
            Event::Judged(_) => "v1.Judged",
            Event::Landed(_) => "v1.Landed",
            Event::Submitted(_) => "v1.Submitted",
            Event::PreviewEnded(_) => "v2.PreviewEnded",
            Event::PreviewStarted(_) => "v2.PreviewStarted",
            Event::PreviewUp(_) => "v2.PreviewUp",
            Event::PreviewAsked(_) => "v3.PreviewAsked",
            Event::PreviewDeclined(_) => "v3.PreviewDeclined",
            Event::PreviewStopAsked(_) => "v3.PreviewStopAsked",
            Event::Confirmation(_) => "v4.Confirmation",
            Event::Delivery(_) => "v4.Delivery",
            Event::Handover(_) => "v4.Handover",
            Event::Known(_) => "v4.Known",
            Event::WorktreeClaimed(_) => "v5.WorktreeClaimed",
            Event::WorktreeReleased(_) => "v5.WorktreeReleased",
            Event::HostAlive(_) => "v6.HostAlive",
            Event::RecordsWritten(_) => "v6.RecordsWritten",
            Event::RunsSigned(_) => "v6.RunsSigned",
            Event::GatesRecorded(_) => "v7.GatesRecorded",
            Event::QuarantinedTestRan(_) => "v7.QuarantinedTestRan",
            Event::TestFlaky(_) => "v7.TestFlaky",
            Event::TestQuarantined(_) => "v7.TestQuarantined",
            Event::TestReleased(_) => "v7.TestReleased",
            Event::Decided(_) => "v8.Decided",
            Event::SubmitterKept(_) => "v8.SubmitterKept",
        }
    }
    /// The number of the event's version.
    pub fn version(&self) -> u32 {
        match self {
            Event::Blamed(_) => 1,
            Event::Combined(_) => 1,
            Event::Judged(_) => 1,
            Event::Landed(_) => 1,
            Event::Submitted(_) => 1,
            Event::PreviewEnded(_) => 2,
            Event::PreviewStarted(_) => 2,
            Event::PreviewUp(_) => 2,
            Event::PreviewAsked(_) => 3,
            Event::PreviewDeclined(_) => 3,
            Event::PreviewStopAsked(_) => 3,
            Event::Confirmation(_) => 4,
            Event::Delivery(_) => 4,
            Event::Handover(_) => 4,
            Event::Known(_) => 4,
            Event::WorktreeClaimed(_) => 5,
            Event::WorktreeReleased(_) => 5,
            Event::HostAlive(_) => 6,
            Event::RecordsWritten(_) => 6,
            Event::RunsSigned(_) => 6,
            Event::GatesRecorded(_) => 7,
            Event::QuarantinedTestRan(_) => 7,
            Event::TestFlaky(_) => 7,
            Event::TestQuarantined(_) => 7,
            Event::TestReleased(_) => 7,
            Event::Decided(_) => 8,
            Event::SubmitterKept(_) => 8,
        }
    }
    /// The event's arguments, the JSON its type writes: null where
    /// its type could not write it, which its check refuses.
    pub fn args(&self) -> ::serde_json::Value {
        let written = match self {
            Event::Blamed(event) => ::serde_json::to_value(event),
            Event::Combined(event) => ::serde_json::to_value(event),
            Event::Judged(event) => ::serde_json::to_value(event),
            Event::Landed(event) => ::serde_json::to_value(event),
            Event::Submitted(event) => ::serde_json::to_value(event),
            Event::PreviewEnded(event) => ::serde_json::to_value(event),
            Event::PreviewStarted(event) => ::serde_json::to_value(event),
            Event::PreviewUp(event) => ::serde_json::to_value(event),
            Event::PreviewAsked(event) => ::serde_json::to_value(event),
            Event::PreviewDeclined(event) => ::serde_json::to_value(event),
            Event::PreviewStopAsked(event) => ::serde_json::to_value(event),
            Event::Confirmation(event) => ::serde_json::to_value(event),
            Event::Delivery(event) => ::serde_json::to_value(event),
            Event::Handover(event) => ::serde_json::to_value(event),
            Event::Known(event) => ::serde_json::to_value(event),
            Event::WorktreeClaimed(event) => ::serde_json::to_value(event),
            Event::WorktreeReleased(event) => ::serde_json::to_value(event),
            Event::HostAlive(event) => ::serde_json::to_value(event),
            Event::RecordsWritten(event) => ::serde_json::to_value(event),
            Event::RunsSigned(event) => ::serde_json::to_value(event),
            Event::GatesRecorded(event) => ::serde_json::to_value(event),
            Event::QuarantinedTestRan(event) => ::serde_json::to_value(event),
            Event::TestFlaky(event) => ::serde_json::to_value(event),
            Event::TestQuarantined(event) => ::serde_json::to_value(event),
            Event::TestReleased(event) => ::serde_json::to_value(event),
            Event::Decided(event) => ::serde_json::to_value(event),
            Event::SubmitterKept(event) => ::serde_json::to_value(event),
        };
        written.unwrap_or(::serde_json::Value::Null)
    }
    /// Holds the event's arguments to its version. A writer makes its
    /// event from JSON with `write`, which refuses a property that the
    /// version lacks and names its place.
    pub fn check(&self) -> ::std::result::Result<(), ::weir_instance::Refused> {
        self::check(self.name(), &self.args())
    }
    /// Reads the event of `name`, which a store gave, from its
    /// arguments: leaves out each property that the event's version
    /// lacks, at any depth, and holds the rest to the version. A
    /// name of no event is refused, and so are arguments whose rest
    /// the check refuses, as it refuses it. A writer makes its event
    /// with `write`, which refuses a property that this read would
    /// leave out.
    pub fn read(
        name: &str,
        args: ::serde_json::Value,
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        let args = ::weir_instance::read(SCHEMA, name, args)?;
        Event::typed(name, args)
    }
    /// Makes the event of `name`, which a tool means to write, from
    /// its arguments. It refuses a property that the event's version
    /// lacks, at any depth, naming the place of each, and then what
    /// the check refuses. It writes nothing.
    pub fn write(
        name: &str,
        args: ::serde_json::Value,
    ) -> ::std::result::Result<Event, ::weir_instance::Refused> {
        ::weir_instance::write(SCHEMA, name, &args)?;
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
            "v1.Blamed" => {
                ::serde_json::from_value(args).map(Event::Blamed).map_err(|_| unread())
            }
            "v1.Combined" => {
                ::serde_json::from_value(args).map(Event::Combined).map_err(|_| unread())
            }
            "v1.Judged" => {
                ::serde_json::from_value(args).map(Event::Judged).map_err(|_| unread())
            }
            "v1.Landed" => {
                ::serde_json::from_value(args).map(Event::Landed).map_err(|_| unread())
            }
            "v1.Submitted" => {
                ::serde_json::from_value(args)
                    .map(Event::Submitted)
                    .map_err(|_| unread())
            }
            "v2.PreviewEnded" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewEnded)
                    .map_err(|_| unread())
            }
            "v2.PreviewStarted" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewStarted)
                    .map_err(|_| unread())
            }
            "v2.PreviewUp" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewUp)
                    .map_err(|_| unread())
            }
            "v3.PreviewAsked" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewAsked)
                    .map_err(|_| unread())
            }
            "v3.PreviewDeclined" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewDeclined)
                    .map_err(|_| unread())
            }
            "v3.PreviewStopAsked" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewStopAsked)
                    .map_err(|_| unread())
            }
            "v4.Confirmation" => {
                ::serde_json::from_value(args)
                    .map(Event::Confirmation)
                    .map_err(|_| unread())
            }
            "v4.Delivery" => {
                ::serde_json::from_value(args).map(Event::Delivery).map_err(|_| unread())
            }
            "v4.Handover" => {
                ::serde_json::from_value(args).map(Event::Handover).map_err(|_| unread())
            }
            "v4.Known" => {
                ::serde_json::from_value(args).map(Event::Known).map_err(|_| unread())
            }
            "v5.WorktreeClaimed" => {
                ::serde_json::from_value(args)
                    .map(Event::WorktreeClaimed)
                    .map_err(|_| unread())
            }
            "v5.WorktreeReleased" => {
                ::serde_json::from_value(args)
                    .map(Event::WorktreeReleased)
                    .map_err(|_| unread())
            }
            "v6.HostAlive" => {
                ::serde_json::from_value(args)
                    .map(Event::HostAlive)
                    .map_err(|_| unread())
            }
            "v6.RecordsWritten" => {
                ::serde_json::from_value(args)
                    .map(Event::RecordsWritten)
                    .map_err(|_| unread())
            }
            "v6.RunsSigned" => {
                ::serde_json::from_value(args)
                    .map(Event::RunsSigned)
                    .map_err(|_| unread())
            }
            "v7.GatesRecorded" => {
                ::serde_json::from_value(args)
                    .map(Event::GatesRecorded)
                    .map_err(|_| unread())
            }
            "v7.QuarantinedTestRan" => {
                ::serde_json::from_value(args)
                    .map(Event::QuarantinedTestRan)
                    .map_err(|_| unread())
            }
            "v7.TestFlaky" => {
                ::serde_json::from_value(args)
                    .map(Event::TestFlaky)
                    .map_err(|_| unread())
            }
            "v7.TestQuarantined" => {
                ::serde_json::from_value(args)
                    .map(Event::TestQuarantined)
                    .map_err(|_| unread())
            }
            "v7.TestReleased" => {
                ::serde_json::from_value(args)
                    .map(Event::TestReleased)
                    .map_err(|_| unread())
            }
            "v8.Decided" => {
                ::serde_json::from_value(args).map(Event::Decided).map_err(|_| unread())
            }
            "v8.SubmitterKept" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmitterKept)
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
    pub fn input(
        &self,
    ) -> ::std::result::Result<
        ::livestore_schema::EventInput,
        ::weir_instance::Refused,
    > {
        self.check()?;
        Ok(
            match self {
                Event::Blamed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Combined(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Judged(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Landed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Submitted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewEnded(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewStarted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewUp(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewAsked(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewDeclined(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewStopAsked(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Confirmation(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Delivery(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Handover(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Known(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::WorktreeClaimed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::WorktreeReleased(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::HostAlive(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RecordsWritten(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunsSigned(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::GatesRecorded(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::QuarantinedTestRan(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::TestFlaky(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::TestQuarantined(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::TestReleased(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Decided(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmitterKept(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
            },
        )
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
