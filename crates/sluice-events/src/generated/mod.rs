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
    "v8.AgentRunFinished",
    "v8.BranchArchived",
    "v8.BranchCreated",
    "v8.BranchDeleted",
    "v8.BranchGatesChanged",
    "v8.BranchMoved",
    "v8.BranchProblemFixed",
    "v8.BranchProblemFound",
    "v8.CheckRequestDelayed",
    "v8.CheckRequested",
    "v8.CheckResultsRecorded",
    "v8.ChecksSkipped",
    "v8.CombinationDiscarded",
    "v8.CombinationFailed",
    "v8.CombinationFormed",
    "v8.Decided",
    "v8.ExternalCallFinished",
    "v8.ExternalCallStarted",
    "v8.FlakyTestFound",
    "v8.LandingCancelled",
    "v8.LandingCompleted",
    "v8.LandingMissing",
    "v8.LandingPushRejected",
    "v8.LandingStarted",
    "v8.LeadAcquired",
    "v8.MergeConflictFound",
    "v8.MissingLandingAcceptRequested",
    "v8.MissingLandingAccepted",
    "v8.MissingLandingRestored",
    "v8.PreviewDeclined",
    "v8.PreviewEnded",
    "v8.PreviewReady",
    "v8.PreviewRequested",
    "v8.PreviewStarted",
    "v8.PreviewStopRequested",
    "v8.ReorderRefused",
    "v8.ReorderRequested",
    "v8.RequiredChecksRemoved",
    "v8.RunClaimed",
    "v8.RunDeclined",
    "v8.RunFinished",
    "v8.RunLost",
    "v8.RunPlanned",
    "v8.RunResultSigned",
    "v8.RunStarted",
    "v8.SettingsErrorFound",
    "v8.SubmissionAlreadyLanded",
    "v8.SubmissionNumberingStarted",
    "v8.SubmissionRejected",
    "v8.SubmissionReordered",
    "v8.SubmissionWithdrawn",
    "v8.SubmitterKept",
    "v8.TestQuarantineRequested",
    "v8.TestQuarantined",
    "v8.TestReleased",
    "v8.WithdrawalRequested",
    "v8.WorkSubmitted",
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
    AgentRunFinished(v8::AgentRunFinished),
    BranchArchived(v8::BranchArchived),
    BranchCreated(v8::BranchCreated),
    BranchDeleted(v8::BranchDeleted),
    BranchGatesChanged(v8::BranchGatesChanged),
    BranchMoved(v8::BranchMoved),
    BranchProblemFixed(v8::BranchProblemFixed),
    BranchProblemFound(v8::BranchProblemFound),
    CheckRequestDelayed(v8::CheckRequestDelayed),
    CheckRequested(v8::CheckRequested),
    CheckResultsRecorded(v8::CheckResultsRecorded),
    ChecksSkipped(v8::ChecksSkipped),
    CombinationDiscarded(v8::CombinationDiscarded),
    CombinationFailed(v8::CombinationFailed),
    CombinationFormed(v8::CombinationFormed),
    Decided(v8::Decided),
    ExternalCallFinished(v8::ExternalCallFinished),
    ExternalCallStarted(v8::ExternalCallStarted),
    FlakyTestFound(v8::FlakyTestFound),
    LandingCancelled(v8::LandingCancelled),
    LandingCompleted(v8::LandingCompleted),
    LandingMissing(v8::LandingMissing),
    LandingPushRejected(v8::LandingPushRejected),
    LandingStarted(v8::LandingStarted),
    LeadAcquired(v8::LeadAcquired),
    MergeConflictFound(v8::MergeConflictFound),
    MissingLandingAcceptRequested(v8::MissingLandingAcceptRequested),
    MissingLandingAccepted(v8::MissingLandingAccepted),
    MissingLandingRestored(v8::MissingLandingRestored),
    V8PreviewDeclined(v8::PreviewDeclined),
    V8PreviewEnded(v8::PreviewEnded),
    PreviewReady(v8::PreviewReady),
    PreviewRequested(v8::PreviewRequested),
    V8PreviewStarted(v8::PreviewStarted),
    PreviewStopRequested(v8::PreviewStopRequested),
    ReorderRefused(v8::ReorderRefused),
    ReorderRequested(v8::ReorderRequested),
    RequiredChecksRemoved(v8::RequiredChecksRemoved),
    RunClaimed(v8::RunClaimed),
    RunDeclined(v8::RunDeclined),
    RunFinished(v8::RunFinished),
    RunLost(v8::RunLost),
    RunPlanned(v8::RunPlanned),
    RunResultSigned(v8::RunResultSigned),
    RunStarted(v8::RunStarted),
    SettingsErrorFound(v8::SettingsErrorFound),
    SubmissionAlreadyLanded(v8::SubmissionAlreadyLanded),
    SubmissionNumberingStarted(v8::SubmissionNumberingStarted),
    SubmissionRejected(v8::SubmissionRejected),
    SubmissionReordered(v8::SubmissionReordered),
    SubmissionWithdrawn(v8::SubmissionWithdrawn),
    SubmitterKept(v8::SubmitterKept),
    TestQuarantineRequested(v8::TestQuarantineRequested),
    V8TestQuarantined(v8::TestQuarantined),
    V8TestReleased(v8::TestReleased),
    WithdrawalRequested(v8::WithdrawalRequested),
    WorkSubmitted(v8::WorkSubmitted),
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
impl ::std::convert::From<v8::AgentRunFinished> for Event {
    fn from(event: v8::AgentRunFinished) -> Self {
        Event::AgentRunFinished(event)
    }
}
impl ::std::convert::From<v8::BranchArchived> for Event {
    fn from(event: v8::BranchArchived) -> Self {
        Event::BranchArchived(event)
    }
}
impl ::std::convert::From<v8::BranchCreated> for Event {
    fn from(event: v8::BranchCreated) -> Self {
        Event::BranchCreated(event)
    }
}
impl ::std::convert::From<v8::BranchDeleted> for Event {
    fn from(event: v8::BranchDeleted) -> Self {
        Event::BranchDeleted(event)
    }
}
impl ::std::convert::From<v8::BranchGatesChanged> for Event {
    fn from(event: v8::BranchGatesChanged) -> Self {
        Event::BranchGatesChanged(event)
    }
}
impl ::std::convert::From<v8::BranchMoved> for Event {
    fn from(event: v8::BranchMoved) -> Self {
        Event::BranchMoved(event)
    }
}
impl ::std::convert::From<v8::BranchProblemFixed> for Event {
    fn from(event: v8::BranchProblemFixed) -> Self {
        Event::BranchProblemFixed(event)
    }
}
impl ::std::convert::From<v8::BranchProblemFound> for Event {
    fn from(event: v8::BranchProblemFound) -> Self {
        Event::BranchProblemFound(event)
    }
}
impl ::std::convert::From<v8::CheckRequestDelayed> for Event {
    fn from(event: v8::CheckRequestDelayed) -> Self {
        Event::CheckRequestDelayed(event)
    }
}
impl ::std::convert::From<v8::CheckRequested> for Event {
    fn from(event: v8::CheckRequested) -> Self {
        Event::CheckRequested(event)
    }
}
impl ::std::convert::From<v8::CheckResultsRecorded> for Event {
    fn from(event: v8::CheckResultsRecorded) -> Self {
        Event::CheckResultsRecorded(event)
    }
}
impl ::std::convert::From<v8::ChecksSkipped> for Event {
    fn from(event: v8::ChecksSkipped) -> Self {
        Event::ChecksSkipped(event)
    }
}
impl ::std::convert::From<v8::CombinationDiscarded> for Event {
    fn from(event: v8::CombinationDiscarded) -> Self {
        Event::CombinationDiscarded(event)
    }
}
impl ::std::convert::From<v8::CombinationFailed> for Event {
    fn from(event: v8::CombinationFailed) -> Self {
        Event::CombinationFailed(event)
    }
}
impl ::std::convert::From<v8::CombinationFormed> for Event {
    fn from(event: v8::CombinationFormed) -> Self {
        Event::CombinationFormed(event)
    }
}
impl ::std::convert::From<v8::Decided> for Event {
    fn from(event: v8::Decided) -> Self {
        Event::Decided(event)
    }
}
impl ::std::convert::From<v8::ExternalCallFinished> for Event {
    fn from(event: v8::ExternalCallFinished) -> Self {
        Event::ExternalCallFinished(event)
    }
}
impl ::std::convert::From<v8::ExternalCallStarted> for Event {
    fn from(event: v8::ExternalCallStarted) -> Self {
        Event::ExternalCallStarted(event)
    }
}
impl ::std::convert::From<v8::FlakyTestFound> for Event {
    fn from(event: v8::FlakyTestFound) -> Self {
        Event::FlakyTestFound(event)
    }
}
impl ::std::convert::From<v8::LandingCancelled> for Event {
    fn from(event: v8::LandingCancelled) -> Self {
        Event::LandingCancelled(event)
    }
}
impl ::std::convert::From<v8::LandingCompleted> for Event {
    fn from(event: v8::LandingCompleted) -> Self {
        Event::LandingCompleted(event)
    }
}
impl ::std::convert::From<v8::LandingMissing> for Event {
    fn from(event: v8::LandingMissing) -> Self {
        Event::LandingMissing(event)
    }
}
impl ::std::convert::From<v8::LandingPushRejected> for Event {
    fn from(event: v8::LandingPushRejected) -> Self {
        Event::LandingPushRejected(event)
    }
}
impl ::std::convert::From<v8::LandingStarted> for Event {
    fn from(event: v8::LandingStarted) -> Self {
        Event::LandingStarted(event)
    }
}
impl ::std::convert::From<v8::LeadAcquired> for Event {
    fn from(event: v8::LeadAcquired) -> Self {
        Event::LeadAcquired(event)
    }
}
impl ::std::convert::From<v8::MergeConflictFound> for Event {
    fn from(event: v8::MergeConflictFound) -> Self {
        Event::MergeConflictFound(event)
    }
}
impl ::std::convert::From<v8::MissingLandingAcceptRequested> for Event {
    fn from(event: v8::MissingLandingAcceptRequested) -> Self {
        Event::MissingLandingAcceptRequested(event)
    }
}
impl ::std::convert::From<v8::MissingLandingAccepted> for Event {
    fn from(event: v8::MissingLandingAccepted) -> Self {
        Event::MissingLandingAccepted(event)
    }
}
impl ::std::convert::From<v8::MissingLandingRestored> for Event {
    fn from(event: v8::MissingLandingRestored) -> Self {
        Event::MissingLandingRestored(event)
    }
}
impl ::std::convert::From<v8::PreviewDeclined> for Event {
    fn from(event: v8::PreviewDeclined) -> Self {
        Event::V8PreviewDeclined(event)
    }
}
impl ::std::convert::From<v8::PreviewEnded> for Event {
    fn from(event: v8::PreviewEnded) -> Self {
        Event::V8PreviewEnded(event)
    }
}
impl ::std::convert::From<v8::PreviewReady> for Event {
    fn from(event: v8::PreviewReady) -> Self {
        Event::PreviewReady(event)
    }
}
impl ::std::convert::From<v8::PreviewRequested> for Event {
    fn from(event: v8::PreviewRequested) -> Self {
        Event::PreviewRequested(event)
    }
}
impl ::std::convert::From<v8::PreviewStarted> for Event {
    fn from(event: v8::PreviewStarted) -> Self {
        Event::V8PreviewStarted(event)
    }
}
impl ::std::convert::From<v8::PreviewStopRequested> for Event {
    fn from(event: v8::PreviewStopRequested) -> Self {
        Event::PreviewStopRequested(event)
    }
}
impl ::std::convert::From<v8::ReorderRefused> for Event {
    fn from(event: v8::ReorderRefused) -> Self {
        Event::ReorderRefused(event)
    }
}
impl ::std::convert::From<v8::ReorderRequested> for Event {
    fn from(event: v8::ReorderRequested) -> Self {
        Event::ReorderRequested(event)
    }
}
impl ::std::convert::From<v8::RequiredChecksRemoved> for Event {
    fn from(event: v8::RequiredChecksRemoved) -> Self {
        Event::RequiredChecksRemoved(event)
    }
}
impl ::std::convert::From<v8::RunClaimed> for Event {
    fn from(event: v8::RunClaimed) -> Self {
        Event::RunClaimed(event)
    }
}
impl ::std::convert::From<v8::RunDeclined> for Event {
    fn from(event: v8::RunDeclined) -> Self {
        Event::RunDeclined(event)
    }
}
impl ::std::convert::From<v8::RunFinished> for Event {
    fn from(event: v8::RunFinished) -> Self {
        Event::RunFinished(event)
    }
}
impl ::std::convert::From<v8::RunLost> for Event {
    fn from(event: v8::RunLost) -> Self {
        Event::RunLost(event)
    }
}
impl ::std::convert::From<v8::RunPlanned> for Event {
    fn from(event: v8::RunPlanned) -> Self {
        Event::RunPlanned(event)
    }
}
impl ::std::convert::From<v8::RunResultSigned> for Event {
    fn from(event: v8::RunResultSigned) -> Self {
        Event::RunResultSigned(event)
    }
}
impl ::std::convert::From<v8::RunStarted> for Event {
    fn from(event: v8::RunStarted) -> Self {
        Event::RunStarted(event)
    }
}
impl ::std::convert::From<v8::SettingsErrorFound> for Event {
    fn from(event: v8::SettingsErrorFound) -> Self {
        Event::SettingsErrorFound(event)
    }
}
impl ::std::convert::From<v8::SubmissionAlreadyLanded> for Event {
    fn from(event: v8::SubmissionAlreadyLanded) -> Self {
        Event::SubmissionAlreadyLanded(event)
    }
}
impl ::std::convert::From<v8::SubmissionNumberingStarted> for Event {
    fn from(event: v8::SubmissionNumberingStarted) -> Self {
        Event::SubmissionNumberingStarted(event)
    }
}
impl ::std::convert::From<v8::SubmissionRejected> for Event {
    fn from(event: v8::SubmissionRejected) -> Self {
        Event::SubmissionRejected(event)
    }
}
impl ::std::convert::From<v8::SubmissionReordered> for Event {
    fn from(event: v8::SubmissionReordered) -> Self {
        Event::SubmissionReordered(event)
    }
}
impl ::std::convert::From<v8::SubmissionWithdrawn> for Event {
    fn from(event: v8::SubmissionWithdrawn) -> Self {
        Event::SubmissionWithdrawn(event)
    }
}
impl ::std::convert::From<v8::SubmitterKept> for Event {
    fn from(event: v8::SubmitterKept) -> Self {
        Event::SubmitterKept(event)
    }
}
impl ::std::convert::From<v8::TestQuarantineRequested> for Event {
    fn from(event: v8::TestQuarantineRequested) -> Self {
        Event::TestQuarantineRequested(event)
    }
}
impl ::std::convert::From<v8::TestQuarantined> for Event {
    fn from(event: v8::TestQuarantined) -> Self {
        Event::V8TestQuarantined(event)
    }
}
impl ::std::convert::From<v8::TestReleased> for Event {
    fn from(event: v8::TestReleased) -> Self {
        Event::V8TestReleased(event)
    }
}
impl ::std::convert::From<v8::WithdrawalRequested> for Event {
    fn from(event: v8::WithdrawalRequested) -> Self {
        Event::WithdrawalRequested(event)
    }
}
impl ::std::convert::From<v8::WorkSubmitted> for Event {
    fn from(event: v8::WorkSubmitted) -> Self {
        Event::WorkSubmitted(event)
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
            Event::AgentRunFinished(_) => "v8.AgentRunFinished",
            Event::BranchArchived(_) => "v8.BranchArchived",
            Event::BranchCreated(_) => "v8.BranchCreated",
            Event::BranchDeleted(_) => "v8.BranchDeleted",
            Event::BranchGatesChanged(_) => "v8.BranchGatesChanged",
            Event::BranchMoved(_) => "v8.BranchMoved",
            Event::BranchProblemFixed(_) => "v8.BranchProblemFixed",
            Event::BranchProblemFound(_) => "v8.BranchProblemFound",
            Event::CheckRequestDelayed(_) => "v8.CheckRequestDelayed",
            Event::CheckRequested(_) => "v8.CheckRequested",
            Event::CheckResultsRecorded(_) => "v8.CheckResultsRecorded",
            Event::ChecksSkipped(_) => "v8.ChecksSkipped",
            Event::CombinationDiscarded(_) => "v8.CombinationDiscarded",
            Event::CombinationFailed(_) => "v8.CombinationFailed",
            Event::CombinationFormed(_) => "v8.CombinationFormed",
            Event::Decided(_) => "v8.Decided",
            Event::ExternalCallFinished(_) => "v8.ExternalCallFinished",
            Event::ExternalCallStarted(_) => "v8.ExternalCallStarted",
            Event::FlakyTestFound(_) => "v8.FlakyTestFound",
            Event::LandingCancelled(_) => "v8.LandingCancelled",
            Event::LandingCompleted(_) => "v8.LandingCompleted",
            Event::LandingMissing(_) => "v8.LandingMissing",
            Event::LandingPushRejected(_) => "v8.LandingPushRejected",
            Event::LandingStarted(_) => "v8.LandingStarted",
            Event::LeadAcquired(_) => "v8.LeadAcquired",
            Event::MergeConflictFound(_) => "v8.MergeConflictFound",
            Event::MissingLandingAcceptRequested(_) => "v8.MissingLandingAcceptRequested",
            Event::MissingLandingAccepted(_) => "v8.MissingLandingAccepted",
            Event::MissingLandingRestored(_) => "v8.MissingLandingRestored",
            Event::V8PreviewDeclined(_) => "v8.PreviewDeclined",
            Event::V8PreviewEnded(_) => "v8.PreviewEnded",
            Event::PreviewReady(_) => "v8.PreviewReady",
            Event::PreviewRequested(_) => "v8.PreviewRequested",
            Event::V8PreviewStarted(_) => "v8.PreviewStarted",
            Event::PreviewStopRequested(_) => "v8.PreviewStopRequested",
            Event::ReorderRefused(_) => "v8.ReorderRefused",
            Event::ReorderRequested(_) => "v8.ReorderRequested",
            Event::RequiredChecksRemoved(_) => "v8.RequiredChecksRemoved",
            Event::RunClaimed(_) => "v8.RunClaimed",
            Event::RunDeclined(_) => "v8.RunDeclined",
            Event::RunFinished(_) => "v8.RunFinished",
            Event::RunLost(_) => "v8.RunLost",
            Event::RunPlanned(_) => "v8.RunPlanned",
            Event::RunResultSigned(_) => "v8.RunResultSigned",
            Event::RunStarted(_) => "v8.RunStarted",
            Event::SettingsErrorFound(_) => "v8.SettingsErrorFound",
            Event::SubmissionAlreadyLanded(_) => "v8.SubmissionAlreadyLanded",
            Event::SubmissionNumberingStarted(_) => "v8.SubmissionNumberingStarted",
            Event::SubmissionRejected(_) => "v8.SubmissionRejected",
            Event::SubmissionReordered(_) => "v8.SubmissionReordered",
            Event::SubmissionWithdrawn(_) => "v8.SubmissionWithdrawn",
            Event::SubmitterKept(_) => "v8.SubmitterKept",
            Event::TestQuarantineRequested(_) => "v8.TestQuarantineRequested",
            Event::V8TestQuarantined(_) => "v8.TestQuarantined",
            Event::V8TestReleased(_) => "v8.TestReleased",
            Event::WithdrawalRequested(_) => "v8.WithdrawalRequested",
            Event::WorkSubmitted(_) => "v8.WorkSubmitted",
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
            Event::AgentRunFinished(_) => 8,
            Event::BranchArchived(_) => 8,
            Event::BranchCreated(_) => 8,
            Event::BranchDeleted(_) => 8,
            Event::BranchGatesChanged(_) => 8,
            Event::BranchMoved(_) => 8,
            Event::BranchProblemFixed(_) => 8,
            Event::BranchProblemFound(_) => 8,
            Event::CheckRequestDelayed(_) => 8,
            Event::CheckRequested(_) => 8,
            Event::CheckResultsRecorded(_) => 8,
            Event::ChecksSkipped(_) => 8,
            Event::CombinationDiscarded(_) => 8,
            Event::CombinationFailed(_) => 8,
            Event::CombinationFormed(_) => 8,
            Event::Decided(_) => 8,
            Event::ExternalCallFinished(_) => 8,
            Event::ExternalCallStarted(_) => 8,
            Event::FlakyTestFound(_) => 8,
            Event::LandingCancelled(_) => 8,
            Event::LandingCompleted(_) => 8,
            Event::LandingMissing(_) => 8,
            Event::LandingPushRejected(_) => 8,
            Event::LandingStarted(_) => 8,
            Event::LeadAcquired(_) => 8,
            Event::MergeConflictFound(_) => 8,
            Event::MissingLandingAcceptRequested(_) => 8,
            Event::MissingLandingAccepted(_) => 8,
            Event::MissingLandingRestored(_) => 8,
            Event::V8PreviewDeclined(_) => 8,
            Event::V8PreviewEnded(_) => 8,
            Event::PreviewReady(_) => 8,
            Event::PreviewRequested(_) => 8,
            Event::V8PreviewStarted(_) => 8,
            Event::PreviewStopRequested(_) => 8,
            Event::ReorderRefused(_) => 8,
            Event::ReorderRequested(_) => 8,
            Event::RequiredChecksRemoved(_) => 8,
            Event::RunClaimed(_) => 8,
            Event::RunDeclined(_) => 8,
            Event::RunFinished(_) => 8,
            Event::RunLost(_) => 8,
            Event::RunPlanned(_) => 8,
            Event::RunResultSigned(_) => 8,
            Event::RunStarted(_) => 8,
            Event::SettingsErrorFound(_) => 8,
            Event::SubmissionAlreadyLanded(_) => 8,
            Event::SubmissionNumberingStarted(_) => 8,
            Event::SubmissionRejected(_) => 8,
            Event::SubmissionReordered(_) => 8,
            Event::SubmissionWithdrawn(_) => 8,
            Event::SubmitterKept(_) => 8,
            Event::TestQuarantineRequested(_) => 8,
            Event::V8TestQuarantined(_) => 8,
            Event::V8TestReleased(_) => 8,
            Event::WithdrawalRequested(_) => 8,
            Event::WorkSubmitted(_) => 8,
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
            Event::AgentRunFinished(event) => ::serde_json::to_value(event),
            Event::BranchArchived(event) => ::serde_json::to_value(event),
            Event::BranchCreated(event) => ::serde_json::to_value(event),
            Event::BranchDeleted(event) => ::serde_json::to_value(event),
            Event::BranchGatesChanged(event) => ::serde_json::to_value(event),
            Event::BranchMoved(event) => ::serde_json::to_value(event),
            Event::BranchProblemFixed(event) => ::serde_json::to_value(event),
            Event::BranchProblemFound(event) => ::serde_json::to_value(event),
            Event::CheckRequestDelayed(event) => ::serde_json::to_value(event),
            Event::CheckRequested(event) => ::serde_json::to_value(event),
            Event::CheckResultsRecorded(event) => ::serde_json::to_value(event),
            Event::ChecksSkipped(event) => ::serde_json::to_value(event),
            Event::CombinationDiscarded(event) => ::serde_json::to_value(event),
            Event::CombinationFailed(event) => ::serde_json::to_value(event),
            Event::CombinationFormed(event) => ::serde_json::to_value(event),
            Event::Decided(event) => ::serde_json::to_value(event),
            Event::ExternalCallFinished(event) => ::serde_json::to_value(event),
            Event::ExternalCallStarted(event) => ::serde_json::to_value(event),
            Event::FlakyTestFound(event) => ::serde_json::to_value(event),
            Event::LandingCancelled(event) => ::serde_json::to_value(event),
            Event::LandingCompleted(event) => ::serde_json::to_value(event),
            Event::LandingMissing(event) => ::serde_json::to_value(event),
            Event::LandingPushRejected(event) => ::serde_json::to_value(event),
            Event::LandingStarted(event) => ::serde_json::to_value(event),
            Event::LeadAcquired(event) => ::serde_json::to_value(event),
            Event::MergeConflictFound(event) => ::serde_json::to_value(event),
            Event::MissingLandingAcceptRequested(event) => ::serde_json::to_value(event),
            Event::MissingLandingAccepted(event) => ::serde_json::to_value(event),
            Event::MissingLandingRestored(event) => ::serde_json::to_value(event),
            Event::V8PreviewDeclined(event) => ::serde_json::to_value(event),
            Event::V8PreviewEnded(event) => ::serde_json::to_value(event),
            Event::PreviewReady(event) => ::serde_json::to_value(event),
            Event::PreviewRequested(event) => ::serde_json::to_value(event),
            Event::V8PreviewStarted(event) => ::serde_json::to_value(event),
            Event::PreviewStopRequested(event) => ::serde_json::to_value(event),
            Event::ReorderRefused(event) => ::serde_json::to_value(event),
            Event::ReorderRequested(event) => ::serde_json::to_value(event),
            Event::RequiredChecksRemoved(event) => ::serde_json::to_value(event),
            Event::RunClaimed(event) => ::serde_json::to_value(event),
            Event::RunDeclined(event) => ::serde_json::to_value(event),
            Event::RunFinished(event) => ::serde_json::to_value(event),
            Event::RunLost(event) => ::serde_json::to_value(event),
            Event::RunPlanned(event) => ::serde_json::to_value(event),
            Event::RunResultSigned(event) => ::serde_json::to_value(event),
            Event::RunStarted(event) => ::serde_json::to_value(event),
            Event::SettingsErrorFound(event) => ::serde_json::to_value(event),
            Event::SubmissionAlreadyLanded(event) => ::serde_json::to_value(event),
            Event::SubmissionNumberingStarted(event) => ::serde_json::to_value(event),
            Event::SubmissionRejected(event) => ::serde_json::to_value(event),
            Event::SubmissionReordered(event) => ::serde_json::to_value(event),
            Event::SubmissionWithdrawn(event) => ::serde_json::to_value(event),
            Event::SubmitterKept(event) => ::serde_json::to_value(event),
            Event::TestQuarantineRequested(event) => ::serde_json::to_value(event),
            Event::V8TestQuarantined(event) => ::serde_json::to_value(event),
            Event::V8TestReleased(event) => ::serde_json::to_value(event),
            Event::WithdrawalRequested(event) => ::serde_json::to_value(event),
            Event::WorkSubmitted(event) => ::serde_json::to_value(event),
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
            "v8.AgentRunFinished" => {
                ::serde_json::from_value(args)
                    .map(Event::AgentRunFinished)
                    .map_err(|_| unread())
            }
            "v8.BranchArchived" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchArchived)
                    .map_err(|_| unread())
            }
            "v8.BranchCreated" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchCreated)
                    .map_err(|_| unread())
            }
            "v8.BranchDeleted" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchDeleted)
                    .map_err(|_| unread())
            }
            "v8.BranchGatesChanged" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchGatesChanged)
                    .map_err(|_| unread())
            }
            "v8.BranchMoved" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchMoved)
                    .map_err(|_| unread())
            }
            "v8.BranchProblemFixed" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchProblemFixed)
                    .map_err(|_| unread())
            }
            "v8.BranchProblemFound" => {
                ::serde_json::from_value(args)
                    .map(Event::BranchProblemFound)
                    .map_err(|_| unread())
            }
            "v8.CheckRequestDelayed" => {
                ::serde_json::from_value(args)
                    .map(Event::CheckRequestDelayed)
                    .map_err(|_| unread())
            }
            "v8.CheckRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::CheckRequested)
                    .map_err(|_| unread())
            }
            "v8.CheckResultsRecorded" => {
                ::serde_json::from_value(args)
                    .map(Event::CheckResultsRecorded)
                    .map_err(|_| unread())
            }
            "v8.ChecksSkipped" => {
                ::serde_json::from_value(args)
                    .map(Event::ChecksSkipped)
                    .map_err(|_| unread())
            }
            "v8.CombinationDiscarded" => {
                ::serde_json::from_value(args)
                    .map(Event::CombinationDiscarded)
                    .map_err(|_| unread())
            }
            "v8.CombinationFailed" => {
                ::serde_json::from_value(args)
                    .map(Event::CombinationFailed)
                    .map_err(|_| unread())
            }
            "v8.CombinationFormed" => {
                ::serde_json::from_value(args)
                    .map(Event::CombinationFormed)
                    .map_err(|_| unread())
            }
            "v8.Decided" => {
                ::serde_json::from_value(args).map(Event::Decided).map_err(|_| unread())
            }
            "v8.ExternalCallFinished" => {
                ::serde_json::from_value(args)
                    .map(Event::ExternalCallFinished)
                    .map_err(|_| unread())
            }
            "v8.ExternalCallStarted" => {
                ::serde_json::from_value(args)
                    .map(Event::ExternalCallStarted)
                    .map_err(|_| unread())
            }
            "v8.FlakyTestFound" => {
                ::serde_json::from_value(args)
                    .map(Event::FlakyTestFound)
                    .map_err(|_| unread())
            }
            "v8.LandingCancelled" => {
                ::serde_json::from_value(args)
                    .map(Event::LandingCancelled)
                    .map_err(|_| unread())
            }
            "v8.LandingCompleted" => {
                ::serde_json::from_value(args)
                    .map(Event::LandingCompleted)
                    .map_err(|_| unread())
            }
            "v8.LandingMissing" => {
                ::serde_json::from_value(args)
                    .map(Event::LandingMissing)
                    .map_err(|_| unread())
            }
            "v8.LandingPushRejected" => {
                ::serde_json::from_value(args)
                    .map(Event::LandingPushRejected)
                    .map_err(|_| unread())
            }
            "v8.LandingStarted" => {
                ::serde_json::from_value(args)
                    .map(Event::LandingStarted)
                    .map_err(|_| unread())
            }
            "v8.LeadAcquired" => {
                ::serde_json::from_value(args)
                    .map(Event::LeadAcquired)
                    .map_err(|_| unread())
            }
            "v8.MergeConflictFound" => {
                ::serde_json::from_value(args)
                    .map(Event::MergeConflictFound)
                    .map_err(|_| unread())
            }
            "v8.MissingLandingAcceptRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::MissingLandingAcceptRequested)
                    .map_err(|_| unread())
            }
            "v8.MissingLandingAccepted" => {
                ::serde_json::from_value(args)
                    .map(Event::MissingLandingAccepted)
                    .map_err(|_| unread())
            }
            "v8.MissingLandingRestored" => {
                ::serde_json::from_value(args)
                    .map(Event::MissingLandingRestored)
                    .map_err(|_| unread())
            }
            "v8.PreviewDeclined" => {
                ::serde_json::from_value(args)
                    .map(Event::V8PreviewDeclined)
                    .map_err(|_| unread())
            }
            "v8.PreviewEnded" => {
                ::serde_json::from_value(args)
                    .map(Event::V8PreviewEnded)
                    .map_err(|_| unread())
            }
            "v8.PreviewReady" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewReady)
                    .map_err(|_| unread())
            }
            "v8.PreviewRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewRequested)
                    .map_err(|_| unread())
            }
            "v8.PreviewStarted" => {
                ::serde_json::from_value(args)
                    .map(Event::V8PreviewStarted)
                    .map_err(|_| unread())
            }
            "v8.PreviewStopRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::PreviewStopRequested)
                    .map_err(|_| unread())
            }
            "v8.ReorderRefused" => {
                ::serde_json::from_value(args)
                    .map(Event::ReorderRefused)
                    .map_err(|_| unread())
            }
            "v8.ReorderRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::ReorderRequested)
                    .map_err(|_| unread())
            }
            "v8.RequiredChecksRemoved" => {
                ::serde_json::from_value(args)
                    .map(Event::RequiredChecksRemoved)
                    .map_err(|_| unread())
            }
            "v8.RunClaimed" => {
                ::serde_json::from_value(args)
                    .map(Event::RunClaimed)
                    .map_err(|_| unread())
            }
            "v8.RunDeclined" => {
                ::serde_json::from_value(args)
                    .map(Event::RunDeclined)
                    .map_err(|_| unread())
            }
            "v8.RunFinished" => {
                ::serde_json::from_value(args)
                    .map(Event::RunFinished)
                    .map_err(|_| unread())
            }
            "v8.RunLost" => {
                ::serde_json::from_value(args).map(Event::RunLost).map_err(|_| unread())
            }
            "v8.RunPlanned" => {
                ::serde_json::from_value(args)
                    .map(Event::RunPlanned)
                    .map_err(|_| unread())
            }
            "v8.RunResultSigned" => {
                ::serde_json::from_value(args)
                    .map(Event::RunResultSigned)
                    .map_err(|_| unread())
            }
            "v8.RunStarted" => {
                ::serde_json::from_value(args)
                    .map(Event::RunStarted)
                    .map_err(|_| unread())
            }
            "v8.SettingsErrorFound" => {
                ::serde_json::from_value(args)
                    .map(Event::SettingsErrorFound)
                    .map_err(|_| unread())
            }
            "v8.SubmissionAlreadyLanded" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmissionAlreadyLanded)
                    .map_err(|_| unread())
            }
            "v8.SubmissionNumberingStarted" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmissionNumberingStarted)
                    .map_err(|_| unread())
            }
            "v8.SubmissionRejected" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmissionRejected)
                    .map_err(|_| unread())
            }
            "v8.SubmissionReordered" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmissionReordered)
                    .map_err(|_| unread())
            }
            "v8.SubmissionWithdrawn" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmissionWithdrawn)
                    .map_err(|_| unread())
            }
            "v8.SubmitterKept" => {
                ::serde_json::from_value(args)
                    .map(Event::SubmitterKept)
                    .map_err(|_| unread())
            }
            "v8.TestQuarantineRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::TestQuarantineRequested)
                    .map_err(|_| unread())
            }
            "v8.TestQuarantined" => {
                ::serde_json::from_value(args)
                    .map(Event::V8TestQuarantined)
                    .map_err(|_| unread())
            }
            "v8.TestReleased" => {
                ::serde_json::from_value(args)
                    .map(Event::V8TestReleased)
                    .map_err(|_| unread())
            }
            "v8.WithdrawalRequested" => {
                ::serde_json::from_value(args)
                    .map(Event::WithdrawalRequested)
                    .map_err(|_| unread())
            }
            "v8.WorkSubmitted" => {
                ::serde_json::from_value(args)
                    .map(Event::WorkSubmitted)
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
                Event::AgentRunFinished(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchArchived(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchCreated(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchDeleted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchGatesChanged(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchMoved(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchProblemFixed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::BranchProblemFound(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::CheckRequestDelayed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::CheckRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::CheckResultsRecorded(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::ChecksSkipped(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::CombinationDiscarded(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::CombinationFailed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::CombinationFormed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::Decided(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::ExternalCallFinished(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::ExternalCallStarted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::FlakyTestFound(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::LandingCancelled(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::LandingCompleted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::LandingMissing(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::LandingPushRejected(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::LandingStarted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::LeadAcquired(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::MergeConflictFound(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::MissingLandingAcceptRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::MissingLandingAccepted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::MissingLandingRestored(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::V8PreviewDeclined(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::V8PreviewEnded(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewReady(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::V8PreviewStarted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::PreviewStopRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::ReorderRefused(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::ReorderRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RequiredChecksRemoved(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunClaimed(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunDeclined(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunFinished(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunLost(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunPlanned(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunResultSigned(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::RunStarted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SettingsErrorFound(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmissionAlreadyLanded(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmissionNumberingStarted(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmissionRejected(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmissionReordered(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmissionWithdrawn(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::SubmitterKept(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::TestQuarantineRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::V8TestQuarantined(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::V8TestReleased(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::WithdrawalRequested(event) => {
                    ::livestore_schema::EventInput::from(event.clone())
                }
                Event::WorkSubmitted(event) => {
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
