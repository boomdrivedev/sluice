//! The hook a submission's life is sent by, once the write that ends it is
//! written (`each-entrys-life-is-one-span`). The core names no telemetry
//! backend, so it hands each life, as the facts it is sent with, to a function
//! the binary sets once as its telemetry starts sending traces, as it hands a
//! kept context to [`crate::links`]. Until one is set it does nothing.
//!
//! Each step of a submission is handed so too, once the write that ends it
//! stands, to a second function the binary sets beside the life's.
//!
//! So too the name of a submission's own span, which the write that makes
//! it keeps on its record: the core has no random source, so it asks a
//! function the binary sets as each command starts, whatever its telemetry
//! settings say, and names none while none is set (the design of
//! `sluice-traces-each-submission`, decision 2).

use std::sync::OnceLock;

/// The facts a submission's life is sent with: from its submission to the
/// write that ended it.
#[derive(Clone, Debug, PartialEq)]
pub struct Life {
    /// The repository, as the host's binding names it, which every metric
    /// carries (`metrics-grow-with-branches-not-submissions`).
    pub repository: String,
    pub branch: String,
    /// Its number.
    pub submission: u64,
    /// The head it submitted.
    pub head: String,
    /// The work it was submitted from: a worktree's branch or a request's
    /// `pull/<n>`.
    pub work: String,
    /// The agent that submitted it.
    pub agent: String,
    /// The `TRACEPARENT` its submit was started under, where it kept one.
    pub trace: Option<String>,
    /// The `TRACEPARENT` naming its own span, as its record names it; `None`
    /// for a record written before it, whose span takes an id of its own.
    pub span: Option<String>,
    /// When it was submitted, RFC 3339.
    pub submitted: String,
    /// The time of the write that ended it, RFC 3339.
    pub ended: String,
    /// How it ended, its state's own word: `landed` or `withdrawn`.
    pub outcome: &'static str,
    /// The way back that sent its work back to its submitter, `blamed` or
    /// `conflicting`, where one did.
    pub sent_back: Option<&'static str>,
    /// Its seconds waiting with no combination of it under test, up to its
    /// end or the way back that sent it back.
    pub waited_seconds: f64,
    /// Its seconds under test.
    pub tested_seconds: f64,
    /// The runs of its combinations that decided nothing, which never read
    /// as its failure (`a-check-the-run-did-not-judge-has-no-outcome`).
    pub no_outcome: u32,
}

/// What sends a life.
pub type Send = fn(&Life);

static SEND: OnceLock<Send> = OnceLock::new();

/// Set the function every life is sent by, once for the process; a later
/// set changes nothing.
pub fn set(send: Send) {
    let _ = SEND.set(send);
}

/// Send `life` where a function is set; nothing otherwise.
pub fn ended(life: &Life) {
    if let Some(send) = SEND.get() {
        send(life);
    }
}

/// The facts a step's span is sent with: a submission's step, from the write
/// that moved it in to the write that moved it out, beneath its life's span
/// (the design of `sluice-traces-each-submission`, decisions 4 and 5).
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The repository, as the host's binding names it.
    pub repository: String,
    pub branch: String,
    /// Its submission's number.
    pub submission: u64,
    /// The `TRACEPARENT` naming its submission's own span, its parent;
    /// `None` for a record written before it, whose steps are not sent.
    pub span: Option<String>,
    /// The step: `intake`, `combine`, `gate` or `land`.
    pub step: &'static str,
    /// When its submission moved into it, RFC 3339.
    pub since: String,
    /// The time of the write that moved its submission out of it, RFC 3339.
    pub ended: String,
    /// Each way back that left its submission in it, with its first time
    /// and how many times it came.
    pub ways_back: Vec<crate::records::KeptWayBack>,
    /// What came next: the next step, `landed`, `withdrawn`, or the way back
    /// that sent its work back, `blamed` or `conflicting`.
    pub next: &'static str,
}

/// What sends a step.
pub type SendStep = fn(&Step);

static SEND_STEP: OnceLock<SendStep> = OnceLock::new();

/// Set the function every step is sent by, once for the process; a later
/// set changes nothing.
pub fn set_step(send: SendStep) {
    let _ = SEND_STEP.set(send);
}

/// Send `step` where a function is set; nothing otherwise.
pub fn step_ended(step: &Step) {
    if let Some(send) = SEND_STEP.get() {
        send(step);
    }
}

/// What names a submission's own span, given the `TRACEPARENT` its submit
/// was started under, where it kept one: a `TRACEPARENT` in that trace
/// where it reads, else in a trace of its own, with a span id of its own.
pub type Name = fn(Option<&str>) -> String;

static NAME: OnceLock<Name> = OnceLock::new();

/// Set the function each submission's span is named by, once for the
/// process; a later set changes nothing.
pub fn set_name(name: Name) {
    let _ = NAME.set(name);
}

/// The `TRACEPARENT` naming the own span of a submission that kept `kept`,
/// where a function is set; `None` otherwise.
pub fn span_of(kept: Option<&str>) -> Option<String> {
    NAME.get().map(|name| name(kept))
}
