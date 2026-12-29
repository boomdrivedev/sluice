//! The forms in which the core reads and answers a branch's state, worked
//! out from the store's events alone: named documents in memory, and no file.
//!
//! - [`BRANCH_FILE`]: the queue's own state, one document;
//! - `submissions/<id>.json`: one document for each submission;
//! - [`LOG_FILE`]: every submission, run, result, blame and landing, one
//!   event for each line, in the order of the store
//!   (`a-log-line-never-changes-once-written`).
//!
//! A result is asked for by its key, for any branch's gate to read
//! (`a-result-belongs-to-its-key-and-its-system`). No delivery, hand-over,
//! confirmation or position is among them: each outcome is an event of the
//! store of its submission's drive
//! (`sluices-outcomes-are-events-of-its-store`).
//!
//! Every document names its schema, and so does each line of the log. The
//! branch's document names the log's too (`log`).

use std::collections::{BTreeMap, BTreeSet};

use crate::machine::log::Named;
use serde::{Deserialize, Serialize};
use sluice_seams::{
    Contested, CoveringVerdict, Decided, Enforced, NotRun, OpenAct, Outcome, Rev, RunDetail,
    RunHandle, SettingsRefusal, Submitter, TaskLog,
};

use crate::settings::{branch_lacks, mended_by, GateEntry};

pub const SUBMISSION_SCHEMA: &str = "sluice/submission@1";
pub const BRANCH_SCHEMA: &str = "sluice/branch@1";
pub const LOG_SCHEMA: &str = "sluice/log@1";
pub const RESULT_SCHEMA: &str = "sluice/result@1";

fn log_schema() -> String {
    LOG_SCHEMA.into()
}

fn result_schema() -> String {
    RESULT_SCHEMA.into()
}

pub const BRANCH_FILE: &str = "branch";
pub const LOG_FILE: &str = "log";
pub fn submission_file(id: u64) -> String {
    format!("submissions/{id}.json")
}

/// The live index of a branch's finished submissions, one line each.
pub const FINISHED_INDEX: &str = "finished";

/// A finished submission's name under the finished records.
pub fn finished_name(id: u64) -> String {
    format!("{id}.json")
}

/// The submission a name under the finished records holds, where it is
/// a finished submission's: any other file there, such as one an earlier
/// sluice left, is none.
pub fn finished_id(name: &str) -> Option<u64> {
    let id = name.strip_suffix(".json")?.parse().ok()?;
    (finished_name(id) == name).then_some(id)
}

/// A finished submission's file, as a write puts it.
pub fn finished_file(id: u64) -> String {
    format!("{}/{}", sluice_seams::FINISHED, finished_name(id))
}

/// What the live records keep of a submission moved to the finished
/// ones: enough to order a chain whose `after` names it and to count a
/// worktree's attempts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedLine {
    pub id: u64,
    pub state: State,
    pub worktree: String,
    /// Its submission's subject, for a reader to name it by; `None` where
    /// its submit gave none, and in lines written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// The id by which the events name it, that nothing else in the world has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
}

impl FinishedLine {
    /// What a person is shown it by: as [`Submission::name`].
    pub fn name(&self) -> &str {
        self.subject.as_deref().unwrap_or(&self.worktree)
    }
}

// ---------------------------------------------------------------------------
// A submission
// ---------------------------------------------------------------------------

/// The states a submission is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// In the queue, not under test.
    Queued,
    /// An `after` submission is neither landed nor ahead of it.
    Waiting,
    /// In a combination under test.
    Testing,
    /// Its combination passed; it lands next.
    Passed,
    /// Its landing is written and the branch is being moved.
    Landing,
    /// Its landing the forge refused, with the branch where the landing
    /// expected it: held, its submitter's to withdraw or replace, and
    /// pushed again only on the operator's word.
    Refused,
    Landed,
    /// Blamed for a failure.
    Failed,
    Conflict,
    Withdrawn,
}

impl State {
    /// Left the queue for good.
    pub fn is_final(self) -> bool {
        matches!(self, State::Landed | State::Withdrawn)
    }

    /// Out of every chain: final, or parked as blamed or conflicting
    /// until withdrawn.
    pub fn is_out(self) -> bool {
        matches!(
            self,
            State::Landed | State::Withdrawn | State::Failed | State::Conflict
        )
    }

    /// Parked as blamed or conflicting, until its submitter withdraws it or
    /// submits newer work.
    pub fn is_sent_back(self) -> bool {
        matches!(self, State::Failed | State::Conflict)
    }

    /// An end of its life: its landing or its withdrawal. A blame, a
    /// conflict and a refused push are ways back on its steps, and end
    /// nothing; the write that moves it into an end sends its life (the
    /// design of `sluice-traces-each-submission`, decision 1;
    /// `each-step-is-a-span-of-the-tool-that-keeps-it`).
    pub fn ends(self) -> bool {
        matches!(self, State::Landed | State::Withdrawn)
    }

    /// The step of the queue it stands in, as its state reads it, once a
    /// round has taken it in: `gate` while testing, `land` while passed,
    /// landing or refused, `combine` while queued or waiting, and none once
    /// it is sent back or ends (the design of
    /// `sluice-traces-each-submission`, decision 3).
    pub fn step(self) -> Option<QueueStep> {
        match self {
            State::Queued | State::Waiting => Some(QueueStep::Combine),
            State::Testing => Some(QueueStep::Gate),
            State::Passed | State::Landing | State::Refused => Some(QueueStep::Land),
            State::Landed | State::Failed | State::Conflict | State::Withdrawn => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            State::Queued => "queued",
            State::Waiting => "waiting",
            State::Testing => "testing",
            State::Passed => "passed",
            State::Landing => "landing",
            State::Refused => "refused",
            State::Landed => "landed",
            State::Failed => "failed",
            State::Conflict => "conflict",
            State::Withdrawn => "withdrawn",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tested {
    pub combination: Rev,
    pub on: Rev,
    pub submissions: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedTask {
    pub task: String,
    /// Empty for a required check no run gave a key: left without a
    /// result, or failed by a task it depends on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hash: String,
    /// Where what it printed is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// Its key held both a pass and a fail, which the branch's `flaky`
    /// reads as failed; `None` for a task that failed on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flaky: Option<FlakyKey>,
    /// The system it failed on, or was missing on; `None` when the policy
    /// names no systems.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The check could not run in as many runs in a row as the bound, and
    /// why it last could not; or no host took its run before the time
    /// limit, each that turned it down for what it lacks named with why.
    /// `None` for a check with a result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_run: Option<String>,
    /// The tasks this required check depends on that ran and failed, which
    /// its runner skipped it for; each is in the same list with its key.
    /// Empty for a check that failed, or was left without a result, on
    /// its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_by: Vec<String>,
    /// How many more tasks failed it than `failed_by` names.
    #[serde(default, skip_serializing_if = "none_more")]
    pub failed_by_left_out: usize,
    /// The check profile's words for why the combination's tree does not
    /// bear this check's key out, for a cause other than a missing record,
    /// on a branch that reads a key only where the tree bears it out;
    /// `None` for a check that failed on its result, and in records written
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsigned: Option<String>,
    /// Why no signed result the gate counts bears out the check's pass,
    /// as a landing read the signed run records again: its combination
    /// read failed for it, and nothing ran it again
    /// (`a-landing-reads-its-verdict-again-from-the-signed-runs`). `None`
    /// for any other check, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsigned_pass: Option<String>,
    /// What the settings check refused in the combination's tree, each with
    /// its file, line, gate, entry and why, where `task` is
    /// [`SETTINGS_CHECK`]; empty for any other check, and in records written
    /// before it
    /// (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingsRefusal>,
}

/// What a combination that fails the settings check names as failed. It
/// holds a space, which no task of a runner and no tag a policy names does,
/// so it is taken for no required check.
pub const SETTINGS_CHECK: &str = "settings check";

/// What withdraws a submission that newer work of its branch replaces.
pub const RESUBMISSION: &str = "resubmission";

/// What withdraws a take that the branch does not need any more.
pub const NOT_NEEDED: &str = "landing";

/// What withdraws a submission that is to land after one that the branch
/// never had.
pub const NO_SUCH_ORDER: &str = "order";

/// What withdraws the submissions of a group that one of them left before it
/// was whole.
pub const GROUP_BROKEN: &str = "group";

impl FailedTask {
    /// The settings check, failed for `refusals`: under no key, so nothing
    /// replays it and no run again of unchanged work is offered. What a tree
    /// names in them is told in names that the store takes.
    pub fn settings_check(mut refusals: Vec<SettingsRefusal>) -> FailedTask {
        for r in &mut refusals {
            let names = [r.gate.as_mut(), r.entry.as_mut()];
            for name in names.into_iter().flatten() {
                *name = crate::told::name(name);
            }
            if !r.file.is_empty() {
                r.file = crate::told::name(&r.file);
            }
        }
        FailedTask {
            task: SETTINGS_CHECK.into(),
            hash: String::new(),
            log: None,
            flaky: None,
            system: None,
            not_run: None,
            failed_by: Vec::new(),
            failed_by_left_out: 0,
            unsigned: None,
            unsigned_pass: None,
            settings: refusals,
        }
    }
}

/// Where what a failed run printed of its own is kept
/// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`),
/// beside each failed task's `log`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunLog {
    /// The system the run was on; `None` when the policy names no systems.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Where what it printed is kept; `None` where that was gone before
    /// sluice read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// Where the output of each check that passed in it is kept, by the
    /// check, where the run kept one: a check that failed under the same key
    /// before is blamed, and names it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub passed: BTreeMap<String, String>,
}

/// A replay no counted pass proves, with its key and why none does: the
/// first that holds of no run of its key recorded, none on the run's
/// system, none by a signer or executor the branch counts, none held to
/// this run's limits, and no counted result that is a pass; or one that has
/// no result on its run's combination, with why the run kept none
/// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnprovenKey {
    pub task: String,
    pub key: String,
    pub why: String,
}

/// A task read as failed for its key holding a pass and a fail: what this
/// run observed, and the newest result recorded at the key that
/// says otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlakyKey {
    /// A pass when the failure is only the key's earlier fail.
    pub here: Outcome,
    /// When this run's result was recorded; `None` for a result with no
    /// line, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// The host that ran this run's check; `None` for a replay, and in
    /// records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    pub other: Recorded,
}

/// A result recorded under a key, as a submitter is pointed at it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recorded {
    pub outcome: Outcome,
    pub at: String,
    pub branch: String,
    pub combination: Rev,
    /// The host that ran it, as its line says; `None` for a line with
    /// none, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// The worktree of a session run; `None` for a combination's run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// Where what that run printed is kept, when the branch's records
    /// name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictRecord {
    pub paths: Vec<String>,
    pub with: Vec<Contested>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Withdrawal {
    pub by: String,
    pub at: String,
    /// The host that takes the branch's pull requests in, where this host
    /// withdrew the submission at a hand-over of its intake to it, which
    /// holds no request; `None` for any other withdrawal, and in records
    /// written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed_over_to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Submission {
    pub schema: String,
    pub id: u64,
    /// The id by which the events name it, that nothing else in the world has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub branch: String,
    pub head: Rev,
    pub from: Submitter,
    pub submitted: String,
    pub after: Vec<u64>,
    pub priority: i64,
    pub attempt: u32,
    pub state: State,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tested: Option<Tested>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<FailedTask>,
    /// Where what each run of its blamed combination read failed printed
    /// is kept; empty otherwise, and in records written before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run_logs: Vec<RunLog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<ConflictRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<Withdrawal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landed_as: Option<Rev>,
    /// Landed by a landing this queue did not make, found when the branch
    /// it was formed on already held its work; `landed_as` is the commit
    /// that landed it there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub landed_elsewhere: bool,
    /// Passed and waiting to land with a deeper candidate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
    /// The submitter's words for what lands, which its landing commit
    /// names it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// Landed beside the chain, or, read at the first round and not landed
    /// so, the entry ahead it waits behind and why; `None` for work some
    /// required check reads at the branch's revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<Beside>,
    /// For work landed beside the chain, the verdict that covered the
    /// revision it landed on, which its landing commit names; `None`
    /// otherwise, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered_by: Option<CoveringVerdict>,
    /// The first head of the act it was submitted in, where the act gave
    /// several; `None` for a submission made alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<u64>,
    /// The `TRACEPARENT` of the trace context its submit was started under,
    /// as W3C writes it, kept whether or not the submit sent telemetry;
    /// `None` for one submitted under none, a pull request's taken in from
    /// the forge, and records written before it. Nothing sluice decides
    /// reads it: a round's spans link to it alone
    /// (`a-round-links-to-each-submissions-trace-context`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<String>,
    /// The drive the submission's work belongs to, as its submit named it
    /// (`a-submissions-drive-is-the-one-its-caller-names`): the drive whose
    /// store holds the delivery of its outcome. `None` for one submitted
    /// naming none and for a pull request's taken in from the forge, whose
    /// delivery goes to the drive `local`. The branch's own events are in
    /// the store of the drive that registers its repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<String>,
    /// The branch whose landing it takes in; none where it brings work
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@8412dd3852ce`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<String>,
    /// The milliseconds a combination on the branch's revision holding it
    /// was under test, through the last write, combinations that overlap
    /// counted once, stopping once it is sent back or ends. Kept by every
    /// write whether or not telemetry is on; nothing sluice decides reads
    /// it.
    #[serde(default, skip_serializing_if = "is_zero_ms")]
    pub under_test_ms: u64,
    /// Since when a combination holding it is under test, RFC 3339; `None`
    /// while none is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under_test_since: Option<String>,
    /// The runs of its combinations that decided nothing, which its life
    /// names and which never make it a failure.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub runs_with_no_outcome: u32,
    /// The `TRACEPARENT` naming the submission's own span, named by the
    /// write that made it: in the trace its submit was started under where
    /// that reads, else in a trace of its own (design of
    /// `sluice-traces-each-submission`, decision 2). `None` in records
    /// written before it, and where no function names one. A carry keeps
    /// it, as it copies the record whole. Nothing sluice decides reads it:
    /// its life's span and each of its steps' are sent under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<String>,
    /// The step it stands in, since when, and each way back that left it
    /// there; `None` once it is sent back or ends, and in records written
    /// before it (decisions 3 and 6). Kept by every write whether or not
    /// telemetry is on; nothing sluice decides reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<InStep>,
    /// The way back that sent its work back to its submitter, `blamed` or
    /// `conflicting`, and when; `None` for one never sent back (decision
    /// 6). Nothing sluice decides reads it: its life names it, and its time
    /// waiting stops there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_back: Option<SentBack>,
}

/// Whether a list leaves none out.
pub(crate) fn none_more(n: &usize) -> bool {
    *n == 0
}

fn is_zero_ms(n: &u64) -> bool {
    *n == 0
}

/// A step of the queue, as the drive's model names it
/// (`each-step-is-a-span-of-the-tool-that-keeps-it`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueStep {
    /// From its submission until the first round that reads it.
    Intake,
    /// In the queue, out of any combination under test.
    Combine,
    /// In a combination under test.
    Gate,
    /// Passed, landing, or its landing refused by the forge.
    Land,
}

impl QueueStep {
    pub fn word(self) -> &'static str {
        match self {
            QueueStep::Intake => "intake",
            QueueStep::Combine => "combine",
            QueueStep::Gate => "gate",
            QueueStep::Land => "land",
        }
    }
}

/// A way back, named as the drive's model names it: one that sends the
/// work back to its submitter, `blamed` or `conflicting`, or one that
/// leaves it in its step, `a refused push` or `a check with no outcome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WayBack {
    #[serde(rename = "blamed")]
    Blamed,
    #[serde(rename = "conflicting")]
    Conflicting,
    #[serde(rename = "a refused push")]
    RefusedPush,
    #[serde(rename = "a check with no outcome")]
    NoOutcome,
}

impl WayBack {
    pub fn word(self) -> &'static str {
        match self {
            WayBack::Blamed => "blamed",
            WayBack::Conflicting => "conflicting",
            WayBack::RefusedPush => "a refused push",
            WayBack::NoOutcome => "a check with no outcome",
        }
    }
}

/// The step a submission stands in: its name, since when, RFC 3339, and
/// each way back that left it there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InStep {
    pub name: QueueStep,
    pub since: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ways_back: Vec<KeptWayBack>,
}

impl InStep {
    pub fn new(name: QueueStep, since: &str) -> InStep {
        InStep {
            name,
            since: since.into(),
            ways_back: Vec::new(),
        }
    }
}

/// A way back that left a submission in its step, kept once with its first
/// time and how many times it came, so a landing the forge refuses at each
/// round grows the record by nothing (decision 6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptWayBack {
    pub name: WayBack,
    pub first: String,
    pub times: u32,
}

/// The way back that sent a submission's work back, and when, RFC 3339.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentBack {
    pub name: WayBack,
    pub at: String,
}

/// What a submission's work was read as at the first round that read it.
/// On disk and in JSON, `true` once landed beside the chain, or
/// `{"behind": <n>, "why": "read" | "conflict"}` while it waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "BesideForm", try_from = "BesideForm")]
pub enum Beside {
    /// Landed beside the chain, with nothing run.
    Landed,
    /// Takes the chain behind entry `behind`, for `why`.
    Behind { behind: u64, why: BesideWhy },
}

pub use sluice_seams::BesideWhy;

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum BesideForm {
    Landed(bool),
    Behind { behind: u64, why: BesideWhy },
}

impl From<Beside> for BesideForm {
    fn from(b: Beside) -> BesideForm {
        match b {
            Beside::Landed => BesideForm::Landed(true),
            Beside::Behind { behind, why } => BesideForm::Behind { behind, why },
        }
    }
}

impl TryFrom<BesideForm> for Beside {
    type Error = String;

    fn try_from(f: BesideForm) -> Result<Beside, String> {
        match f {
            BesideForm::Landed(true) => Ok(Beside::Landed),
            BesideForm::Landed(false) => Err("beside is true or an entry it waits behind".into()),
            BesideForm::Behind { behind, why } => Ok(Beside::Behind { behind, why }),
        }
    }
}

impl Submission {
    /// Keep `way`, a way back that left it in its step, on that step at
    /// `at`, where it stands in `step`: once, with its first time and how
    /// many times it came (the design of `sluice-traces-each-submission`,
    /// decision 6). In any other step, or in none, nothing is kept.
    pub fn keep_way_back(&mut self, step: QueueStep, way: WayBack, at: &str) {
        let Some(st) = self.step.as_mut().filter(|st| st.name == step) else {
            return;
        };
        match st.ways_back.iter_mut().find(|w| w.name == way) {
            Some(kept) => kept.times += 1,
            None => st.ways_back.push(KeptWayBack {
                name: way,
                first: at.into(),
                times: 1,
            }),
        }
    }

    /// Its seconds under test, as its record keeps them.
    pub fn tested_seconds(&self) -> f64 {
        self.under_test_ms as f64 / 1000.0
    }

    /// Its seconds waiting with no combination of it under test: from its
    /// submission to `end`, RFC 3339, or to the way back that sent it back
    /// where one did, less its time under test, never below zero, so the
    /// time its submitter spends on the work is in no measure of the queue
    /// (the design of `sluice-traces-each-submission`, decision 7).
    pub fn waited_seconds(&self, end: &str) -> f64 {
        let until = self.sent_back.as_ref().map_or(end, |b| b.at.as_str());
        let read = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
        let life = read(&self.submitted)
            .zip(read(until))
            .map_or(0.0, |(from, to)| {
                (to - from).num_milliseconds() as f64 / 1000.0
            });
        (life - self.tested_seconds()).max(0.0)
    }

    /// What a person is shown it by: its subject, or where its submit gave
    /// none, the branch it was submitted from, as its landing commit
    /// names it.
    pub fn name(&self) -> &str {
        self.subject.as_deref().unwrap_or(&self.from.worktree)
    }

    /// The outcome a round delivers of it, read from its record as the
    /// round's outbox item holds it; `None` for a submission that has not
    /// landed, been blamed or met a conflict, which the round delivers
    /// nothing of, and for a record lacking what its outcome names.
    pub fn decided(&self) -> Option<Decided> {
        match self.state {
            State::Landed => Some(Decided::Landed {
                landed_as: self.landed_as.clone()?,
                beside: self.beside == Some(Beside::Landed),
                covered_by: self.covered_by.clone(),
            }),
            State::Failed => {
                let tested = self.tested.as_ref()?;
                Some(Decided::Failed {
                    failed: self.failed.iter().map(|f| f.task.clone()).collect(),
                    combination: tested.combination.clone(),
                    submissions: tested.submissions.clone(),
                    timed_out: self.result.as_deref() == Some("timed out"),
                    logs: self
                        .failed
                        .iter()
                        .filter_map(|f| {
                            f.log.clone().map(|at| TaskLog {
                                task: f.task.clone(),
                                text: at,
                            })
                        })
                        .collect(),
                })
            }
            State::Conflict => {
                let conflict = self.conflict.as_ref()?;
                Some(Decided::Conflict {
                    paths: conflict.paths.clone(),
                    with: conflict.with.clone(),
                })
            }
            _ => None,
        }
    }

    /// The notification its outcome is delivered under, `<id>:<outcome>`,
    /// as the round's outbox names it, so a repeat is known as one; for one
    /// whose landing the forge refused, `<id>:refused`, under which the
    /// refusal is owed though it decides no outcome; `None` otherwise where
    /// [`Submission::decided`] is.
    pub fn notification(&self) -> Option<String> {
        match self.state {
            State::Refused => Some(format!("{}:refused", self.id)),
            _ => self
                .decided()
                .map(|decided| format!("{}:{}", self.id, decided.word())),
        }
    }
}

/// What a passed submission waits for under a hold: the deeper candidate
/// under test, by its submissions, and when the hold runs out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub by: Vec<u64>,
    pub until: String,
}

// ---------------------------------------------------------------------------
// The branch's own state
// ---------------------------------------------------------------------------

/// A candidate's state: its lifecycle from formed to a verdict. Its runs
/// carry where each of them is, claimed among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CandidateState {
    /// Formed and not started.
    Formed,
    Testing,
    Passed,
    Failed,
    TimedOut,
    /// A run of it no live executor may take ended at the time limit with
    /// no outcome: a verdict with no culprit, no check failed and nothing
    /// counted toward its runs in a row with no outcome.
    NotPassed,
}

impl CandidateState {
    pub fn has_verdict(self) -> bool {
        matches!(
            self,
            CandidateState::Passed
                | CandidateState::Failed
                | CandidateState::TimedOut
                | CandidateState::NotPassed
        )
    }

    /// A verdict that blames its newest submission.
    pub fn failed(self) -> bool {
        matches!(self, CandidateState::Failed | CandidateState::TimedOut)
    }

    pub fn under_test(self) -> bool {
        self == CandidateState::Testing
    }

    /// Fixes the order of its submissions: under test or judged.
    pub fn pins(self) -> bool {
        self != CandidateState::Formed
    }
}

/// One run of a candidate: the required checks that need one system, or
/// any one system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemRun {
    /// The system its checks must pass on, by the policy's name; `None`
    /// for any one system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The checks it runs.
    pub checks: Vec<String>,
    pub state: RunState,
    /// Named at its claim, on the host that claimed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// The handle of its started checks, named at `running`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunHandle>,
    /// Started again with no replay, after a replay no trusted pass
    /// proved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_replay: bool,
    /// Each host that turned the run down for what it lacks of what the
    /// run asks of it, a container engine that answers, with why; a host's
    /// entry goes when it claims the run.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub declined: BTreeMap<String, String>,
    /// Why its last run had no outcome, whatever the cause, kept from the
    /// read that opened it again until its next report is read; `None`
    /// otherwise, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<LostRun>,
    /// When it was opened; a status reads an open run as waiting
    /// since then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    /// The instance, or `pool/<pool>/<n>-<revision>`, whose claim holds it, and when
    /// it claimed; on a branch kept in one host's files, `None`, its lead
    /// every claim holder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claim>,
    /// The run's own start, read from the supervisor's proof or a pool's
    /// run job; its time limit counts from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<String>,
    /// Its report, each given check's outcome; once written, never
    /// written again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
    /// When nothing of it was left to do, its checkout released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    /// The run of the same combination it follows up, by its index, holding
    /// only the checks that run left undecided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<usize>,
    /// While it is open, the lead's last reading found no live executor
    /// that may take it, so a status reads it as waiting for a host of its
    /// system rather than for room; `false` once one may. No event says it
    /// ([`sluice_seams::Own::unplaceable`]).
    #[serde(skip)]
    pub no_executor: bool,
    /// Its end counts toward the runs in a row that end the retries.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub counted: bool,
}

impl SystemRun {
    /// The instance, or pool's job, whose claim holds it; `None` where no
    /// claim does.
    pub fn holder(&self) -> Option<&str> {
        self.claim.as_ref().map(|c| c.by.as_str())
    }
}

/// Who holds a run, an instance or a pool's job `pool/<pool>/<n>-<revision>`, and when
/// it claimed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub by: String,
    pub at: String,
    /// For a pool's claim, when its job was dispatched, or found
    /// dispatched, after the claim was written; a dispatch is never sent
    /// twice under one claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dispatched: Option<String>,
}

impl Claim {
    pub fn new(by: &str, at: &str) -> Claim {
        Claim {
            by: by.into(),
            at: at.into(),
            dispatched: None,
        }
    }
}

/// A run's end: when, each check it was given with its outcome, whether its
/// time limit ended it, and, for a run that ended with nothing run, why (a
/// lapsed claim, a run no executor took, checks that its combination cannot
/// change).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    pub at: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outcomes: BTreeMap<String, CheckOutcome>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub timed_out: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Ended at the time limit with no live executor that may take it,
    /// nothing of it run: its combination is not passed and nobody
    /// is blamed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untaken: bool,
    /// The tests the run reported that its runner never caches: a landing,
    /// and the answer to an ask for checks, take a result of one from the
    /// run's own commit alone
    /// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub never_cached: Vec<String>,
    /// What the run's reading of its tree's own list of tasks refused, no
    /// task of it started: with [`SETTINGS_CHECK`] failed among `outcomes`
    /// where a host made the reading, and with each check undecided where a
    /// pool's job handed it over, until the leading host reads it too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingsRefusal>,
    /// Each replay among `outcomes` that no counted pass proves, with its
    /// key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unproven: Vec<UnprovenKey>,
    /// Why the list of tests in quarantine could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarantine_unread: Option<String>,
    /// Whether the run pushed the files that its results name, and its signed
    /// result with them. `None` where no result of it names a file, and where
    /// its end does not say, which reads as not pushed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files_pushed: Option<bool>,
}

/// One check's outcome in a run's end: passed, failed, a replay no counted
/// pass proved, or none, with why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckOutcome {
    Passed,
    Failed,
    Unproven,
    None { why: String },
}

/// What a run's end reads as for its combination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunVerdict {
    Passed,
    Failed,
    TimedOut,
}

impl Ended {
    /// Its time limit ended it, a check failed, or every check it was given
    /// passed; a check left undecided is no pass.
    pub fn verdict(&self) -> RunVerdict {
        if self.timed_out {
            RunVerdict::TimedOut
        } else if self.outcomes.values().all(|o| *o == CheckOutcome::Passed) {
            RunVerdict::Passed
        } else {
            RunVerdict::Failed
        }
    }

    /// A run its time limit did not end in which no check passed or failed:
    /// one no host took, one whose every check is `none` or `unproven`, and
    /// one given no check.
    pub fn decided_nothing(&self) -> bool {
        !self.timed_out
            && (self.untaken
                || self
                    .outcomes
                    .values()
                    .all(|o| matches!(o, CheckOutcome::Unproven | CheckOutcome::None { .. })))
    }
}

/// A run that left checks not run and judged nothing, read on `host`, the
/// run's system where the policy names one, and each check it left not run
/// with why, in the run's order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LostRun {
    pub host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub not_run: Vec<NotRun>,
}

/// A run's state, written in its branch's home, moving only forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunState {
    /// Waiting for an executor of its system, or for room.
    Open,
    /// Held by one claim, its checkout named.
    Claimed,
    /// Its checks started, since `running`.
    Running,
    /// Holding its report, under `ended`.
    Ended,
    /// Nothing of it left to do.
    Closed,
}

impl RunState {
    /// Its report is written: ended or closed.
    pub fn done(self) -> bool {
        matches!(self, RunState::Ended | RunState::Closed)
    }

    /// Holding a place on the host whose claim holds it.
    pub fn held(self) -> bool {
        matches!(self, RunState::Claimed | RunState::Running)
    }
}

/// A candidate: the branch's revision `on` extended, in order, by
/// `submissions`. Identified by exactly those two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "CandidateForm")]
pub struct Candidate {
    pub id: String,
    pub on: Rev,
    pub submissions: Vec<u64>,
    pub revision: Rev,
    pub state: CandidateState,
    /// Its runs, one per system its checks need, opened when it is chosen
    /// for testing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<SystemRun>,
    /// When it was chosen for testing: its time limit counts from here
    /// for a run no executor took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<FailedTask>,
    /// Where what each of its runs read failed printed is kept, in the
    /// order they were read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub run_logs: Vec<RunLog>,
    /// Its runs run every check they hold, and narrow them by no reading:
    /// it was started on a revision covered by no verdict, or the reading of
    /// what it affects failed before a pool's job of it started.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every_check: bool,
    #[serde(default)]
    pub ran: usize,
    #[serde(default)]
    pub replayed: usize,
    /// Its runs in a row that left a check not run and failed none on its
    /// own result; as many as the deployment states read it as not passed
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub not_run_runs: u32,
    /// When its verdict read passed: a hold runs from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passed_at: Option<String>,
    /// The heads of the work landed beside the chain since it was formed,
    /// in order. It lands as `revision` with each of them, its runs and
    /// verdict standing
    /// (`a-landing-moves-the-branch-only-from-the-revision-it-expects`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carries: Vec<Rev>,
    /// The revisions of the branch that it stood on before `on`, in order: a
    /// run started on one of them is still its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stood_on: Vec<StoodOn>,
    /// The checks the branch's gate requires that this combination's own
    /// policy drops and no task of its tree gives, as the leading host read
    /// it: no result of them is asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_asked: Vec<String>,
    /// Each check of it that passed by passing over quarantined tests, with
    /// them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quarantined: Vec<(String, Vec<String>)>,
}

/// A revision of the branch that a combination, or a revision that checks are
/// asked for at, stood on while its runs were open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoodOn {
    pub at: Rev,
    /// The branch's gate was verified there, so affected checks may be taken
    /// against it.
    pub verified: bool,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A candidate as records written before runs per system hold it: one
/// place and one run, read as its one run for any system.
#[derive(Deserialize)]
struct CandidateForm {
    id: String,
    on: Rev,
    submissions: Vec<u64>,
    revision: Rev,
    state: CandidateState,
    #[serde(default)]
    runs: Vec<SystemRun>,
    #[serde(default)]
    opened: Option<String>,
    #[serde(default)]
    place: Option<String>,
    #[serde(default)]
    run: Option<RunHandle>,
    #[serde(default)]
    failed: Vec<FailedTask>,
    #[serde(default)]
    run_logs: Vec<RunLog>,
    #[serde(default)]
    every_check: bool,
    #[serde(default)]
    ran: usize,
    #[serde(default)]
    replayed: usize,
    #[serde(default)]
    not_run_runs: u32,
    #[serde(default)]
    passed_at: Option<String>,
    #[serde(default)]
    carries: Vec<Rev>,
    #[serde(default)]
    stood_on: Vec<StoodOn>,
    #[serde(default)]
    not_asked: Vec<String>,
    #[serde(default)]
    quarantined: Vec<(String, Vec<String>)>,
}

impl From<CandidateForm> for Candidate {
    fn from(f: CandidateForm) -> Candidate {
        let mut runs = f.runs;
        if runs.is_empty() && (f.place.is_some() || f.run.is_some()) {
            runs.push(SystemRun {
                system: None,
                checks: Vec::new(),
                state: match f.state {
                    CandidateState::Testing => RunState::Running,
                    CandidateState::Formed => RunState::Open,
                    _ => RunState::Closed,
                },
                place: f.place,
                run: f.run,
                no_replay: false,
                declined: BTreeMap::new(),
                lost: None,
                opened: None,
                claim: None,
                running: None,
                ended: None,
                closed: None,
                follows: None,
                no_executor: false,
                counted: false,
            });
        }
        Candidate {
            id: f.id,
            on: f.on,
            submissions: f.submissions,
            revision: f.revision,
            state: f.state,
            runs,
            opened: f.opened,
            failed: f.failed,
            run_logs: f.run_logs,
            every_check: f.every_check,
            ran: f.ran,
            replayed: f.replayed,
            not_run_runs: f.not_run_runs,
            passed_at: f.passed_at,
            carries: f.carries,
            stood_on: f.stood_on,
            not_asked: f.not_asked,
            quarantined: f.quarantined,
        }
    }
}

impl Candidate {
    /// The places its runs hold on this host.
    pub fn places(&self) -> impl Iterator<Item = &String> {
        self.runs.iter().filter_map(|r| r.place.as_ref())
    }

    /// Its runs holding a place on this host.
    pub fn held(&self) -> usize {
        self.runs.iter().filter(|r| r.state.held()).count()
    }

    pub fn newest(&self) -> u64 {
        *self
            .submissions
            .last()
            .expect("a candidate holds a submission")
    }

    pub fn result_word(&self) -> &'static str {
        match self.state {
            CandidateState::Passed => "passed",
            CandidateState::TimedOut => "timed out",
            CandidateState::NotPassed => "not passed",
            _ => "failed",
        }
    }
}

/// The checks asked for at one landed revision of the branch, apart from
/// its queue: no combination, no verdict and no landing reads it
/// (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedChecks {
    /// `a<n>`, from the branch's count of places.
    pub id: String,
    pub revision: Rev,
    /// One request with `--again`, whose runs are its own; else all that is
    /// asked at the revision.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// Each check asked for, in the order it was first asked.
    pub checks: Vec<AskedCheck>,
    /// The runs opened for them, as a combination's are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<SystemRun>,
    /// What failed in each run, by its index.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub failed: BTreeMap<usize, Vec<FailedTask>>,
    /// Where what each failed run printed is kept, by its index: a path on
    /// the host that read it, or its pool's job's address.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub run_logs: BTreeMap<usize, String>,
    /// Its runs in a row that left a check with no result, as a
    /// combination counts them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub not_run_runs: u32,
    /// The branch's revisions that it stood at while a run of it was open, as
    /// a combination's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stood_on: Vec<StoodOn>,
    /// What stopped the last round's step of it, until a round takes the
    /// step whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One check asked for at a revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedCheck {
    /// The task or the `#tag`, as asked.
    pub check: String,
    /// The tasks it has at the revision.
    pub tasks: Vec<String>,
    /// When it was last asked for with something to run.
    pub at: String,
    /// The host that asked.
    pub by: String,
    /// Asked, and no round of the lead has opened its runs since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wanted: bool,
    /// The branch's own `after_merge` asked for it here, and has not given it
    /// up for a newer commit while it waited.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub listed: bool,
    /// Somebody other than the list asked for it here. A check with neither
    /// mark is one that the list gave up, or is of a document from before both
    /// and somebody's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub others: bool,
}

impl AskedCheck {
    /// Whether the branch's list alone asked for it here, so that it moves
    /// on with the list while it waits.
    pub fn of_list_alone(&self) -> bool {
        self.listed && !self.others
    }

    /// `c`, the same check asked for once more here.
    pub(crate) fn asked_again(&mut self, c: AskedCheck) {
        let listed = self.listed || c.listed;
        let others = self.others || c.others || !self.listed;
        if c.wanted {
            *self = c;
        }
        (self.listed, self.others) = (listed, others);
    }
}

/// One ask of a branch's `after_merge`: the merged commit, and the names
/// asked for there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListAsk {
    pub revision: Rev,
    pub checks: Vec<String>,
}

/// How many asks of its list a branch's records keep, but for those that what
/// the list last found is read from ([`BranchDoc::let_go_of_list_asks`]).
pub const KEPT_LIST_ASKS: usize = 200;

impl AskedChecks {
    /// The tasks that `name`, a check as a run of it holds one, stands for:
    /// those of the check asked for by that name, or itself, a single task
    /// run again.
    pub fn tasks_of(&self, name: &str) -> BTreeSet<String> {
        match self.checks.iter().find(|c| c.check == name) {
            Some(c) => c.tasks.iter().cloned().collect(),
            None => BTreeSet::from([name.to_string()]),
        }
    }

    /// Every task that `names` stand for.
    pub fn tasks_of_all<'n>(
        &self,
        names: impl IntoIterator<Item = &'n String>,
    ) -> BTreeSet<String> {
        names.into_iter().flat_map(|n| self.tasks_of(n)).collect()
    }

    /// The run that run `i` follows up, first of its chain: the one that
    /// holds the checks by the names they were asked by.
    pub fn root_of(&self, mut i: usize) -> usize {
        while let Some(before) = self.runs[i].follows {
            i = before;
        }
        i
    }

    /// Whether nothing of it is left to run: every run closed, with nothing
    /// of it to run again, and every ask taken up.
    pub fn ended(&self) -> bool {
        self.runs.iter().all(|r| r.state == RunState::Closed)
            && !self.checks.iter().any(|c| c.wanted)
            && crate::asked::chains(&self.runs)
                .iter()
                .all(|chain| self.left(chain).is_empty())
    }

    /// Whether a round has something to do for it, or waits on a run of it:
    /// not where every run left is one that no machine may take.
    pub fn at_work(&self) -> bool {
        let idle = |chain: &Vec<usize>| {
            let last = &self.runs[*chain.last().expect("a chain holds a run")];
            last.state == RunState::Open && last.no_executor
        };
        let every = |r: &SystemRun| r.state == RunState::Closed || r.state == RunState::Open;
        self.checks.iter().any(|c| c.wanted)
            || !self.runs.iter().all(every)
            || crate::asked::chains(&self.runs)
                .iter()
                .any(|chain| !idle(chain) && !self.left(chain).is_empty())
    }
}

/// How many ended [`AskedChecks`] a branch's records keep, for a wait that
/// reads its end and for the logs they name.
pub const KEPT_ASKED: usize = 20;

/// One landing commit of a landing, for the submission it lands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandingCommitRecord {
    pub id: u64,
    pub commit: Rev,
    /// The candidate whose verdict it landed on.
    pub tested: Rev,
}

/// A landing decided and written before the branch moves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandingIntent {
    pub ids: Vec<u64>,
    pub from: Rev,
    pub to: Rev,
    pub commits: Vec<LandingCommitRecord>,
    /// A landing beside the chain, of work no required check reads, with
    /// nothing run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beside: bool,
    /// The verdict that covers `to` once the branch is there: for a landing
    /// through the chain, the one its last commit names; for a landing
    /// beside, the one that covered `from`. `None` in an intent written
    /// before it, whose landing leaves the branch's `covered_by` unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covering: Option<CoveringVerdict>,
    /// The forge refused it, the branch where it expected it: the forge's
    /// words and when. A landing so refused is held, and pushed again by
    /// its rounds alone, once a minute at most
    /// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`,
    /// `rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<LandingRefused>,
}

/// A landing's refusal by the forge: its words, whole, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandingRefused {
    pub words: String,
    pub at: String,
}

/// An outcome that was decided. Whether it is delivered, the store of its
/// drive alone says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxItem {
    pub id: String,
    pub submission: u64,
    /// The host that its submission was made on, whose own store holds its
    /// delivery where the submission names no drive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// The drive that its submission names, whose store holds its delivery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drive: Option<String>,
    /// The carrier refused its push, so no round pushes it again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refused: bool,
    /// Kept under the key `told` on disk, which an older sluice on another
    /// host reads to run its rounds.
    #[serde(rename = "told")]
    pub outcome: DecidedRecord,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "lowercase")]
pub enum DecidedRecord {
    Landed {
        landed_as: Rev,
        /// Landed beside the chain, with no check run.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        beside: bool,
        /// For a landing beside, the verdict that covers the revision it
        /// landed on; `None` otherwise, and in outcomes recorded before it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        covered_by: Option<CoveringVerdict>,
    },
    Failed {
        failed: Vec<String>,
        combination: Rev,
        submissions: Vec<u64>,
        #[serde(default)]
        timed_out: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        logs: Vec<TaskLog>,
    },
    Conflict {
        paths: Vec<String>,
        with: Vec<Contested>,
    },
    /// The forge refused its landing.
    Refused { words: String },
    /// The branch holds on `check`, whose key names `file`, and the
    /// submission waits on the hold: it decides nothing.
    Held { check: String, file: String },
}

impl DecidedRecord {
    pub fn to_decided(&self) -> Decided {
        match self.clone() {
            DecidedRecord::Landed {
                landed_as,
                beside,
                covered_by,
            } => Decided::Landed {
                landed_as,
                beside,
                covered_by,
            },
            DecidedRecord::Failed {
                failed,
                combination,
                submissions,
                timed_out,
                logs,
            } => Decided::Failed {
                failed,
                combination,
                submissions,
                timed_out,
                logs,
            },
            DecidedRecord::Conflict { paths, with } => Decided::Conflict { paths, with },
            DecidedRecord::Refused { words } => Decided::Refused { words },
            DecidedRecord::Held { check, file } => Decided::Held { check, file },
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            DecidedRecord::Landed { .. } => "landed",
            DecidedRecord::Failed { .. } => "failed",
            DecidedRecord::Conflict { .. } => "conflict",
            DecidedRecord::Refused { .. } => "refused",
            DecidedRecord::Held { .. } => "held",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchDoc {
    pub schema: String,
    pub branch: String,
    pub log: String,
    /// The branch's revision the candidates are formed on.
    #[serde(default)]
    pub base: Option<Rev>,
    /// `base` is covered by a verdict: sluice landed it.
    #[serde(default)]
    pub verified: bool,
    /// The verdict that covers `base`, which each landing beside on it
    /// names; set beside `verified` by a landing under the gate the branch
    /// carries, and `None` where `verified` is not, and in records written
    /// before it, on which nothing lands beside until a landing names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covered_by: Option<CoveringVerdict>,
    /// How many candidates are under test at once.
    #[serde(default)]
    pub window: usize,
    #[serde(default)]
    pub next_place: u64,
    #[serde(default)]
    pub next_candidate: u64,
    #[serde(default)]
    pub candidates: Vec<Candidate>,
    #[serde(default)]
    pub landing: Option<LandingIntent>,
    /// Places decided released and not yet confirmed.
    #[serde(default)]
    pub release: Vec<String>,
    /// Each place whose release failed, still tried or held.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_releases: Vec<FailedRelease>,
    #[serde(default)]
    pub outbox: Vec<OutboxItem>,
    /// Each act outside the queue that began and has no recorded end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open_acts: Vec<OpenAct>,
    /// The instance that keeps the branch, on a branch whose records are
    /// on its remote; `None` until one takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<String>,
    /// How many times the lead of the branch was taken.
    #[serde(default, skip_serializing_if = "is_zero_ms")]
    pub take: u64,
    /// The client ids that the takes of the lead name, each once: the copies
    /// of this store that led the branch. A lead ref that names another is
    /// of a store that does not sync with this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clients: Vec<String>,
    /// The revision every read of the branch must contain: its last
    /// landing, the revision the operator accepted, or the one sluice made
    /// it at. `None` in records written before it, until a round takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landed: Option<Rev>,
    /// The branch sluice made it from, which it follows unless its table
    /// gives `follow_base = false`; `None` for a branch sluice did not
    /// make, and in records written before it
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_from: Option<String>,
    /// The branch was last read at a revision lacking `landed`, and nothing
    /// is formed or landed on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<BranchHold>,
    /// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: a
    /// check whose key names a file the combination's tree does not hold
    /// holds the branch, blaming no one, until a revision of the branch
    /// changes the check's inputs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_held: Option<KeyHold>,
    /// The branch's own policy requires checks that no task of its own tree
    /// gives, or names a setup that sluice does not know, and submissions
    /// wait on it, blaming no one, until a revision of the branch mends it
    /// (`a-branch-already-naming-a-check-nothing-gives-blames-no-one`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_held: Option<GateHold>,
    /// Each host whose copy of the branch a round could not level to
    /// `landed`, by the instance's name; a host whose copy holds it has no
    /// entry, and each host writes only its own.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub copies: BTreeMap<String, CopyBehind>,
    /// Each write the protection refused whose cause stands, one entry per
    /// host, ref and command; each host writes its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused_writes: Vec<RefusedWrite>,
    /// Each cause of passes a host's runs kept no proof of, standing until
    /// that host's next run proves its passes; one entry per host and
    /// reason, each host's written by the round that reads its run. No
    /// round, gate or landing reads it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub proof_missing: Vec<ProofMissing>,
    /// Each host or pool whose runs of the branch could not start, the
    /// queue's own fault, for each system: standing until that host starts
    /// a run of the branch, or a run of that pool on that system starts.
    /// Nobody is blamed for it. A round reads only its wait, by which the
    /// host or pool takes no run of the branch on that system
    /// ([`crate::start_failures::waits`];
    /// `a-run-whose-gate-never-started-blames-no-one`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_failures: Vec<StartFailure>,
    /// Each pool's last [`POOL_STARTS`] times from a run's dispatch to its
    /// start, in whole seconds, oldest first, by the pool's name: written
    /// as the lead writes each pool's run running, and read for the pool's
    /// usual start ([`BranchDoc::usual_start`]; design 9 of
    /// `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pool_starts: BTreeMap<String, Vec<u64>>,
    /// The checks asked for at landed revisions, one entry for each
    /// revision, the last asked last
    /// (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<AskedChecks>,
    /// The revision that the newest landing of sluice's own gave the branch;
    /// none where none did, as on a branch just made. The checks that run
    /// after each merge are asked for there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged: Option<Rev>,
    /// The last [`KEPT_LIST_ASKS`] asks of the branch's `after_merge`, oldest
    /// first, and before them each older one that a standing failure can be
    /// read from. They are apart from [`BranchDoc::asked`], which lets go of
    /// old ones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_merge_asks: Vec<ListAsk>,
    /// What the events of the branch name by ids of their own.
    #[serde(default, skip_serializing_if = "Named::is_empty")]
    pub named: Named,
}

/// How many of a pool's starts a branch's records keep.
pub const POOL_STARTS: usize = 20;

/// A cause of passes `host`'s runs kept no proof of, in the check profile's
/// words `why`, since the run that first met it, and how many of that
/// host's runs it touched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofMissing {
    pub host: String,
    pub why: String,
    pub since: String,
    pub runs: u64,
}

/// A host or pool whose runs of the branch on one system could not start:
/// the step of the start that failed last, [`sluice_seams::StartFailed`]'s,
/// and its words, since the first run that could not start and over how
/// many runs (`a-run-whose-gate-never-started-blames-no-one`), and how long
/// it waits before it tries the branch there again. One an older sluice
/// wrote has no wait.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartFailure {
    /// The host's name, or `pool/<pool>`.
    pub host: String,
    /// The system of its runs, where the policy names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Its runs were an asked check's, and no combination's.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    pub step: String,
    pub words: String,
    pub since: String,
    pub runs: u64,
    /// How long it waits, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait: Option<u64>,
    /// When it may try again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at: Option<String>,
    /// The first combination in the queue when the wait began, whose change
    /// ends the wait; `None` where the queue had none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<Rev>,
}

/// A branch read at a revision that lacks the landing its records say it
/// must contain, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchHold {
    pub read: Rev,
    pub lacks: Rev,
    pub since: String,
}

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: the
/// branch held on a check whose key names a file the combination's tree
/// does not hold. No entry is blamed for it: the entries it holds stay
/// queued and are formed again once a revision of the branch changes the
/// check's inputs from `at`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyHold {
    /// The check, by the runner's name.
    pub check: String,
    /// The file its key names, as a path of the tree.
    pub file: String,
    /// The check profile's words for it.
    pub why: String,
    /// The branch's revision the refused combination was formed on.
    pub at: Rev,
    /// The entries it holds: those of each combination refused so.
    pub ids: Vec<u64>,
    pub since: String,
    /// The entries told of it, each once; left out while there are none,
    /// as in a hold recorded before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<u64>,
}

/// How the outcome of a hold's notice begins in its key, `<id>:held-<start>`.
const HELD: &str = "held-";

impl KeyHold {
    /// The key of the notice that tells submission `id` of this hold,
    /// `<id>:held-<start>`, its start `since` with no `-` and no `:`. A
    /// later hold starts later, so its notice has another key.
    pub fn notice_key(&self, id: u64) -> String {
        let start: String = self
            .since
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        format!("{id}:{HELD}{start}")
    }

    /// Whether `key`, `<id>:<outcome>`, is of a hold's notice, this one's
    /// or another's.
    pub fn is_notice_key(key: &str) -> bool {
        key.split_once(':')
            .is_some_and(|(_, outcome)| outcome.starts_with(HELD))
    }

    /// The submissions of `subs`, the branch's, that this hold keeps
    /// waiting: each in the queue that it holds, and each queued after one
    /// of them, directly or through another.
    pub fn keeps<'a>(&self, subs: impl IntoIterator<Item = &'a Submission>) -> BTreeSet<u64> {
        let mut rest: Vec<&Submission> = subs.into_iter().filter(|s| !s.state.is_out()).collect();
        let mut kept = BTreeSet::new();
        loop {
            let before = kept.len();
            rest.retain(|s| {
                let keeps = self.ids.contains(&s.id) || s.after.iter().any(|a| kept.contains(a));
                if keeps {
                    kept.insert(s.id);
                }
                !keeps
            });
            if kept.len() == before {
                return kept;
            }
        }
    }

    /// What its notice says it is.
    pub fn told_as(&self) -> DecidedRecord {
        DecidedRecord::Held {
            check: self.check.clone(),
            file: self.file.clone(),
        }
    }
}

/// A check that a gate of the branch requires and no task of its own tree
/// gives, or a key of its policy that sluice cannot read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldEntry {
    /// The check, or the key.
    pub check: String,
    /// What the branch lacks, whole: the gate that requires the check and
    /// its line, or why the key cannot be read.
    pub why: String,
}

impl HeldEntry {
    /// `entry`, which `branch` itself lacks.
    pub fn of(branch: &str, entry: &GateEntry) -> HeldEntry {
        HeldEntry {
            check: crate::told::name(&entry.entry),
            why: crate::told::Words::of(&branch_lacks(branch, entry)).into(),
        }
    }

    /// It is a key of the branch's policy, written with its table, and no
    /// check.
    pub fn is_key(&self) -> bool {
        self.check.starts_with('[')
    }

    /// What work does to it to land.
    pub fn mended_by(&self) -> &'static str {
        mended_by(&GateEntry {
            gate: String::new(),
            entry: self.check.clone(),
            line: None,
            why: self.is_key().then(|| self.why.clone()),
        })
    }
}

/// Checks a branch's own policy requires that no task of its own tree
/// gives, and keys of it that sluice cannot read, with the submissions that
/// wait on them: each failed the settings check for these alone, so none is
/// blamed, and each is formed again once a revision of the branch gives or
/// drops the checks, and sluice reads the keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateHold {
    /// Each check nothing gives, in each gate that requires it, and each
    /// key with why it cannot be read.
    pub entries: Vec<HeldEntry>,
    /// The branch's revision they were last read at.
    pub at: Rev,
    /// The submissions that wait.
    pub ids: Vec<u64>,
    pub since: String,
}

/// A host's copy of the branch left behind its landing: the value it
/// holds, `None` when the host has none, the landing it lacks, why the
/// levelling failed, and since when it has been behind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyBehind {
    pub at: Option<Rev>,
    pub lacks: Rev,
    pub why: String,
    pub since: String,
}

/// A cause of writes the protection refused, standing until a day passes
/// with none of its writes refused, counted here and never from the log
/// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedWrite {
    /// The instance whose ref was tried.
    pub host: String,
    #[serde(rename = "ref")]
    pub reference: String,
    /// What wrote, as the kernel tells the host process, and the rule that
    /// refused it, in the host process's words. One that an older sluice
    /// wrote is the command, each full object name in it as `<revision>`
    /// ([`crate::refused_writes::command_of`]).
    pub command: String,
    /// How many of its writes were refused while it stood.
    pub times: u64,
    pub first: String,
    pub last: String,
    /// The last refused write's: the value the ref held on the host, and
    /// the one it would have set, `None` for a deletion and zeros for one
    /// this host does not hold ([`crate::refused_writes::unheld`]).
    pub from: Rev,
    pub to: Option<Rev>,
}

impl BranchDoc {
    /// The first combination in the branch's queue, by its revision: the
    /// one every other extends. `None` where none is formed.
    pub fn first_combination(&self) -> Option<&Rev> {
        self.candidates
            .iter()
            .min_by_key(|c| c.submissions.len())
            .map(|c| &c.revision)
    }

    pub fn new(branch: &str) -> Self {
        BranchDoc {
            schema: BRANCH_SCHEMA.into(),
            branch: branch.into(),
            log: LOG_SCHEMA.into(),
            base: None,
            verified: false,
            covered_by: None,
            window: 0,
            next_place: 1,
            next_candidate: 1,
            candidates: Vec::new(),
            landing: None,
            release: Vec::new(),
            failed_releases: Vec::new(),
            outbox: Vec::new(),
            open_acts: Vec::new(),
            lead: None,
            landed: None,
            made_from: None,
            take: 0,
            clients: Vec::new(),
            held: None,
            key_held: None,
            gate_held: None,
            copies: BTreeMap::new(),
            refused_writes: Vec::new(),
            proof_missing: Vec::new(),
            start_failures: Vec::new(),
            pool_starts: BTreeMap::new(),
            asked: Vec::new(),
            merged: None,
            after_merge_asks: Vec::new(),
            named: Named::default(),
        }
    }

    /// The checks asked for at `revision`, those by `--again` apart: each
    /// request of theirs is an entry of its own.
    pub fn asked_at(&self, revision: &Rev) -> Option<&AskedChecks> {
        let mut plain = self.asked.iter().filter(|a| !a.again);
        plain.find(|a| a.revision == *revision)
    }

    /// Whether the branch's `after_merge` was asked for at `revision`.
    pub fn list_asked_at(&self, revision: &Rev) -> bool {
        let mut asks = self.after_merge_asks.iter().rev();
        asks.any(|a| a.revision == *revision)
    }

    /// Whether a run that the list asked for is under way: a machine took it
    /// and it has not closed, or it ended with a check of the list to be
    /// tried again by a machine that may take it. The list is asked for at no
    /// newer commit meanwhile.
    pub fn list_goes(&self) -> bool {
        self.asked.iter().any(AskedChecks::list_goes)
    }

    /// The asks of the list that its newest answer for `check` is read from,
    /// the newest first, each with its place among the list's asks: each that
    /// failed on one system, back to the first with an answer on every system.
    /// What a check that runs once more came to before counts until the new
    /// run ends. Both the status and what is kept for it read this, so that
    /// the two take one ask as the newest answer.
    pub(crate) fn list_answers(&self, check: &str) -> Vec<(usize, &AskedChecks)> {
        let mut answers = Vec::new();
        for (n, ask) in self.after_merge_asks.iter().enumerate().rev() {
            if !ask.checks.iter().any(|c| c == check) {
                continue;
            }
            let Some(a) = self.asked_at(&ask.revision) else {
                continue;
            };
            let whole = a.has_answer(check);
            if whole || a.failed_somewhere(check) {
                answers.push((n, a));
            }
            if whole {
                break;
            }
        }
        answers
    }

    /// Every name that the list's kept asks were for.
    fn list_names(&self) -> BTreeSet<&String> {
        let asks = self.after_merge_asks.iter();
        asks.flat_map(|ask| &ask.checks).collect()
    }

    /// The last [`KEPT_LIST_ASKS`] asks of the list, oldest first, with none
    /// left out between them.
    pub(crate) fn last_list_asks(&self) -> &[ListAsk] {
        let asks = &self.after_merge_asks;
        &asks[asks.len().saturating_sub(KEPT_LIST_ASKS)..]
    }

    /// Let go of the list's asks before the last [`KEPT_LIST_ASKS`]. A failure
    /// stands until the check passes, however often the list is asked for
    /// since, so of each check's [`BranchDoc::list_answers`] among them the
    /// newest and the oldest stay, two for each name at most: the oldest is
    /// the one with an answer on every system. So does each ask with a run
    /// still to end.
    pub(crate) fn let_go_of_list_asks(&mut self) {
        let over = self.after_merge_asks.len() - self.last_list_asks().len();
        if over == 0 {
            return;
        }
        let mut kept: BTreeSet<usize> = BTreeSet::new();
        for check in self.list_names() {
            let answers = self.list_answers(check).into_iter();
            let old: Vec<usize> = answers.map(|(n, _)| n).filter(|n| *n < over).collect();
            kept.extend(old.first().into_iter().chain(old.last()));
        }
        let runs = |ask: &ListAsk| self.asked_at(&ask.revision).is_some_and(|a| !a.ended());
        let asks = self.after_merge_asks.iter().enumerate();
        let asks = asks.filter(|(n, ask)| *n >= over || kept.contains(n) || runs(ask));
        self.after_merge_asks = asks.map(|(_, ask)| ask.clone()).collect();
    }

    /// The asks that the status can read what the list last found from, by
    /// their ids. A pass at a commit that holds the one of the newest answer
    /// clears a failure. The records do not say which answer is a pass, since
    /// that is read from the results by the policy, nor which commit holds
    /// which. So for each check that the list asked for these are kept:
    ///
    /// - its [`BranchDoc::list_answers`];
    /// - each ask of anybody with an answer, where it can be of a commit that
    ///   holds the oldest of those.
    fn list_found(&self) -> BTreeSet<String> {
        let mut kept = BTreeSet::new();
        for check in self.list_names() {
            let answers = self.list_answers(check);
            let Some((oldest, _)) = answers.last() else {
                continue;
            };
            kept.extend(answers.iter().map(|(_, a)| a.id.clone()));
            let since = self.asked_before_merge(*oldest);
            let can_hold = self.asked[since..].iter().filter(|a| !a.again);
            let answered = can_hold.filter(|a| a.has_answer(check));
            kept.extend(answered.map(|a| a.id.clone()));
        }
        kept
    }

    /// How many of the first asks were made before the commit of the list's
    /// ask `n` landed, as far as the records tell. The list was asked for at an
    /// older merge while that was the newest, so what was asked for before
    /// that ask was asked for before the commit landed, and is at none that
    /// holds it. An ask that somebody else has a part in can stand later than
    /// the list's request, so it tells nothing.
    fn asked_before_merge(&self, n: usize) -> usize {
        let older = self.after_merge_asks[..n].iter().rev();
        let mut at = older.filter_map(|ask| {
            let of = |a: &AskedChecks| !a.again && a.revision == ask.revision;
            let at = self.asked.iter().position(of)?;
            let alone = !self.asked[at].checks.iter().any(|c| c.others);
            alone.then_some(at)
        });
        at.next().map_or(0, |at| at + 1)
    }

    /// Let go of the ended asks before the last [`KEPT_ASKED`]; one with
    /// anything left to run stays however old it is, and so does each that
    /// what the branch's list last found is read from
    /// ([`BranchDoc::list_found`]).
    pub fn prune_asked(&mut self) {
        let ended = self.asked.iter().filter(|a| a.ended()).count();
        let mut over = ended.saturating_sub(KEPT_ASKED);
        if over == 0 {
            return;
        }
        let found = self.list_found();
        self.asked.retain(|a| {
            let old = over > 0 && a.ended();
            over -= usize::from(old);
            !old || found.contains(&a.id)
        });
    }

    /// The pool `pool` started a run `seconds` after its dispatch: kept
    /// among its last [`POOL_STARTS`], the oldest let go.
    pub fn note_pool_start(&mut self, pool: &str, seconds: u64) {
        let starts = self.pool_starts.entry(pool.to_string()).or_default();
        starts.push(seconds);
        starts.drain(..starts.len().saturating_sub(POOL_STARTS));
    }

    /// The pool `pool`'s usual start: the median of its starts the records
    /// keep, the lower of the two middle ones where they are even in
    /// number; none where they keep none.
    pub fn usual_start(&self, pool: &str) -> Option<u64> {
        let mut starts = self.pool_starts.get(pool)?.clone();
        if starts.is_empty() {
            return None;
        }
        starts.sort_unstable();
        Some(starts[(starts.len() - 1) / 2])
    }
}

/// A place whose release failed. It stays in the branch's `release` while
/// it is tried; once its tries pass the branch's `release_retries` it
/// leaves `release`, `stopped`, and is held until the operator releases it
/// or accepts its failure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedRelease {
    pub place: String,
    /// What failed, the end of what the release command printed included.
    pub failed: String,
    /// How many times its release was tried, the first included.
    pub tries: u32,
    /// When it last failed.
    pub at: String,
    /// It is tried no more: held.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// The instance that made it, on a branch whose records are on its
    /// remote: only that host can release it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
}

// ---------------------------------------------------------------------------
// The log
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    #[serde(default = "log_schema")]
    pub schema: String,
    pub at: String,
    #[serde(flatten)]
    pub event: Event,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Submitted {
        id: u64,
        head: Rev,
    },
    Withdrawn {
        id: u64,
        by: String,
        /// As the submission's [`Withdrawal`] names it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handed_over_to: Option<String>,
    },
    Amended {
        id: u64,
        after: Vec<u64>,
        priority: i64,
    },
    /// The branch was found at a revision sluice did not move it to.
    Moved {
        from: Rev,
        to: Rev,
    },
    /// Submissions whose work the branch already held when a round came to
    /// form them, landed by a landing this queue did not make, at `to`, the
    /// commit that landed it.
    FoundLanded {
        ids: Vec<u64>,
        to: Rev,
    },
    Conflict {
        id: u64,
        paths: Vec<String>,
        with: Vec<u64>,
    },
    Testing {
        combination: Rev,
        submissions: Vec<u64>,
        place: String,
    },
    Ran {
        combination: Rev,
        task: String,
        hash: String,
        outcome: Outcome,
        host: String,
    },
    Replayed {
        combination: Rev,
        task: String,
        hash: String,
        outcome: Outcome,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_run_at: Option<String>,
    },
    /// An instance took the branch, from the lead it names or from none.
    Took {
        by: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
    /// A candidate the records said passed, with no signed results to bear
    /// it out: it lands nothing, reads failed for `checks`, and runs
    /// nothing again (`a-landing-reads-its-verdict-again-from-the-signed-runs`).
    Unsigned {
        combination: Rev,
        /// The checks no signed result bears out; empty in lines written
        /// before it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        checks: Vec<String>,
    },
    /// An instance claimed one of a candidate's runs.
    Claimed {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        host: String,
        /// A pool's run whose dispatch went unanswered, claimed as
        /// dispatched: the forge's words saying its answer was not read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unanswered: Option<String>,
    },
    /// A combination's run `run`, by its index, opened.
    Opened {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        run: usize,
    },
    /// Run `run` written running, from its own start.
    Running {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        run: usize,
    },
    /// Run `run` written ended; `why` where it ended with checks undecided
    /// or nothing run, its cause.
    Ended {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        run: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Run `run` written closed.
    Closed {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        run: usize,
    },
    /// The forge refused the landing of `ids` with the branch where it
    /// expected it, in the forge's words.
    ForgeRefused {
        ids: Vec<u64>,
        words: String,
    },
    /// A claim whose host showed no sign of life for the bound: its run has
    /// no outcome and is open again
    /// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
    Lapsed {
        combination: Rev,
        host: String,
    },
    /// A host turned a run down, before claiming it, for what it lacks of
    /// what the run asks of it; once for each host and reason while
    /// it stands.
    Declined {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        host: String,
        why: String,
    },
    /// A run whose executor stopped before reporting, or that left checks
    /// not run and failed none on its own result: no outcome
    /// (`a-run-whose-executor-stopped-has-no-outcome`,
    /// `a-check-the-run-did-not-judge-has-no-outcome`). The candidate
    /// runs again.
    Lost {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        not_run: Vec<NotRun>,
    },
    /// Replays no trusted pass proved, so the checks run again with no
    /// replay (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
    /// `keys` names each replay's task, key and why no counted pass proves
    /// it; a line written before it reads with none.
    Unproven {
        combination: Rev,
        tasks: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        keys: Vec<UnprovenKey>,
    },
    /// A required check the gate read as passed by passing over its failed
    /// results, each of whose reports named quarantined tests alone, with
    /// those tests; the results keep their fails
    /// (`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).
    Quarantined {
        combination: Rev,
        task: String,
        tests: Vec<String>,
    },
    /// The gate could not read the repository's list of quarantined tests,
    /// so each failure counted, with why.
    QuarantineUnread {
        combination: Rev,
        why: String,
    },
    /// Checks a host ran whose results its gate does not count, signed with
    /// a key the branch's policy does not list: missing, never failed
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts`). The run is
    /// open again for a host whose results count.
    Uncounted {
        combination: Rev,
        tasks: Vec<String>,
        host: String,
    },
    /// What a run's runner said of it beyond its results, the required
    /// checks it keeps out of its CI mode, and what its executor refused
    /// the run, or why it could not read it. Shown; nothing reads a verdict
    /// from it (`a-runners-own-figures-are-shown-and-never-read`).
    Detail {
        combination: Rev,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        #[serde(default, skip_serializing_if = "RunDetail::is_empty")]
        detail: RunDetail,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kept_out: Vec<String>,
        /// Why the run's executor could not read what it refused the run,
        /// which was then read as refused nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refusals_unread: Option<String>,
        /// What the run's executor reports it refused the run, in the
        /// profile's words, said beside its fails, which stand
        /// (`a-refusal-is-read-from-the-executors-own-report`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refused: Option<String>,
    },
    Result {
        combination: Rev,
        result: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        failed: Vec<String>,
    },
    Blamed {
        id: u64,
        combination: Rev,
    },
    Landing {
        ids: Vec<u64>,
        from: Rev,
        to: Rev,
    },
    Landed {
        ids: Vec<u64>,
        to: Rev,
        /// Landed beside the chain, with no check run.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        beside: bool,
    },
    /// The branch was read at a revision lacking the landing it must
    /// contain; one line for each revision read so.
    Held {
        read: Rev,
        lacks: Rev,
    },
    /// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
    /// the branch held on `check`, whose key in `combination` names `file`,
    /// which the tree does not hold; one line as the hold opens, naming the
    /// entries it holds.
    KeyHeld {
        check: String,
        file: String,
        combination: Rev,
        ids: Vec<u64>,
    },
    /// The hold on a key ended: at `revision`, a revision of the branch
    /// that changes the check's inputs, or with no revision where no entry
    /// is left for it to hold.
    KeyHoldEnded {
        check: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<Rev>,
    },
    /// The branch began to wait on `entries`, checks its own policy requires
    /// and no task of its own tree gives or keys of it that sluice cannot
    /// read, found in `combination`; one line
    /// as the wait begins, naming the submissions that wait.
    GateHeld {
        entries: Vec<HeldEntry>,
        combination: Rev,
        ids: Vec<u64>,
    },
    /// The wait ended: at `revision`, a revision of the branch that no longer
    /// fails for any of `entries`, or with no revision where no submission is
    /// left to wait.
    GateHoldEnded {
        entries: Vec<HeldEntry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<Rev>,
    },
    /// The checks of the branch's gate that `combination`'s own policy drops
    /// with their tasks, of which no result is asked for; one line each time
    /// they are read other than before, with none where it drops none now.
    NotAsked {
        combination: Rev,
        checks: Vec<String>,
    },
    /// The operator accepted the revision a held branch was read at, which
    /// lacked the landing named.
    Accepted {
        revision: Rev,
        lacked: Rev,
    },
    /// A host's copy could not be levelled to the landing; one line for
    /// each distinct value, landing and why.
    /// The copy's value is `copy` on the line, whose `at` is its time.
    #[serde(rename = "copy-behind")]
    CopyBehind {
        host: String,
        #[serde(rename = "copy")]
        at: Option<Rev>,
        lacks: Rev,
        why: String,
    },
    /// A host's copy that was behind holds the landing again.
    #[serde(rename = "copy-levelled")]
    CopyLevelled {
        host: String,
        #[serde(rename = "copy")]
        at: Rev,
    },
    /// A read of the branch's remote a round on `host` could not make, once
    /// per distinct ref asked and words said while it stands
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`). Its
    /// `at` is when it happened, which a line written late keeps.
    #[serde(rename = "read-refused")]
    ReadRefused {
        host: String,
        remote: String,
        asked: String,
        said: String,
        /// A read of the branch's intake, its pull requests on the forge,
        /// rather than of its remote's refs.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        intake: bool,
        /// A read of a pool's jobs, `remote` the pool, rather than of the
        /// branch's remote.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pool: bool,
    },
    /// The first round on `host` that read the remote again: when the
    /// refusal began, how many seconds it stood and how many rounds it
    /// refused.
    #[serde(rename = "read-again")]
    ReadAgain {
        host: String,
        remote: String,
        since: String,
        stood: u64,
        rounds: u64,
        /// The end of a refusal of the branch's intake.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        intake: bool,
        /// The end of a refusal of a pool's reads.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pool: bool,
    },
    /// A run read on `host` kept no proof of a pass, for the reason `why`;
    /// logged as a refused read of a remote is, once per host and reason
    /// while it stands, never once per run.
    #[serde(rename = "proof-missing")]
    ProofMissing {
        host: String,
        why: String,
    },
    /// The first run on `host` that proved its passes and left none without
    /// proof, ending the cause `why`: when it began, how many seconds it
    /// stood and how many of the host's runs it touched.
    #[serde(rename = "proof-kept")]
    ProofKept {
        host: String,
        why: String,
        since: String,
        stood: u64,
        runs: u64,
    },
    /// A run on `host`, a host or `pool/<pool>`, for `system` could not
    /// start, failing at `step` with `words` before any check ran: the
    /// queue's own fault, which blames nobody. Logged once as the failure
    /// begins, and again where its step changes, never once per run
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    #[serde(rename = "start-failed")]
    StartFailed {
        host: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        step: String,
        words: String,
    },
    /// The first run on `host` that started after runs for `system` that
    /// could not, ending that failure: the step that failed last, when the
    /// failure began, how many seconds it stood and how many runs could not
    /// start.
    #[serde(rename = "started-again")]
    StartedAgain {
        host: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<String>,
        step: String,
        since: String,
        stood: u64,
        runs: u64,
    },
    /// A landing that found the branch elsewhere than it expected, and did
    /// not move it
    /// (`a-landing-moves-the-branch-only-from-the-revision-it-expects`).
    Refused {
        ids: Vec<u64>,
        expected: Rev,
        found: Option<Rev>,
    },
    Released {
        place: String,
        /// A session's place released because this, its worktree, no
        /// longer exists.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<String>,
        /// Freed at the operator's accepting that its release failed, with
        /// nothing run: what failed last, if its release ever did.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accepted: Option<String>,
    },
    /// A release that failed, and how many times it has been tried; `held`
    /// on the try that spent its retries.
    ReleaseFailed {
        place: String,
        failed: String,
        tries: u32,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        held: bool,
    },
    /// A place whose working copy was gone, released once from what sluice
    /// held for it and freed whatever that did; for a session's place,
    /// its worktree.
    Gone {
        place: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<String>,
        /// A release command its runs stored was run.
        #[serde(default)]
        ran: bool,
        /// The release failed, and how.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failed: Option<String>,
    },
    /// An update to the branch made by anything but sluice, refused; logged
    /// once for each cause while it stands, the rest counted in the
    /// branch's document
    /// (`a-refused-write-is-logged-once-per-cause-and-counted-in-the-live-records`).
    Protected {
        #[serde(rename = "ref")]
        reference: String,
        from: Rev,
        /// `None` for a deletion.
        to: Option<Rev>,
        /// What wrote and the kind of rule that refused it, as
        /// [`RefusedWrite::command`].
        by: String,
        /// The instance whose ref was tried; `None` on a line written
        /// before it was named.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host: Option<String>,
    },
    /// A cause of refused writes that stood a day with none refused, or
    /// put out by a newer one past the twenty: how many it refused, the
    /// first and the last.
    #[serde(rename = "protected-ended")]
    ProtectedEnded {
        host: String,
        #[serde(rename = "ref")]
        reference: String,
        command: String,
        times: u64,
        first: String,
        last: String,
    },
    /// An outcome a carrier delivered to its session, as an earlier sluice
    /// marked it; kept as written and read as history
    /// (`a-log-line-never-changes-once-written`). Read under `told` too, the
    /// name an older sluice wrote it under.
    #[serde(alias = "told")]
    Delivered {
        id: u64,
        notification: String,
    },
    /// An outcome its driver did not deliver, and why in the carrier's
    /// words; it stays owed, and no round pushes it again.
    Pending {
        id: u64,
        notification: String,
        why: String,
    },
    /// An outcome handed to its reader `by` a way, `notice`,
    /// `pull-request`, `inbox` or `wait`, reaching `to` as the carrier
    /// names it, the pane, the request, the path or the agent; it confirms
    /// nothing by itself (`a-hand-over-confirms-nothing-by-itself`). A line
    /// an earlier sluice wrote, read still; sluice writes none, since a
    /// hand-over is an event of the store of its drive and the host's log
    /// says where it reached (`sluices-outcomes-are-events-of-its-store`).
    Handed {
        id: u64,
        key: String,
        by: String,
        to: String,
    },
    /// An outcome confirmed for `reader`, `by` the way that confirmed it
    /// on receipt, `confirm`, `operator` or `resubmission`
    /// (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
    /// A line an earlier sluice wrote, read still; sluice writes none, since
    /// a confirmation is an event of the store of its drive and the host's
    /// log says who confirmed.
    Confirmed {
        id: u64,
        key: String,
        reader: String,
        by: String,
    },
}

// ---------------------------------------------------------------------------
// The repository's results log
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResultKind {
    Ran,
    Replayed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultLine {
    #[serde(default = "result_schema")]
    pub schema: String,
    pub at: String,
    pub kind: ResultKind,
    pub task: String,
    pub hash: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// What the executor held the run to; a replay was observed by an
    /// earlier run, so it has none
    /// (`a-run-is-recorded-with-what-its-executor-enforced`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executor: Option<Enforced>,
    pub branch: String,
    pub combination: Rev,
    /// The session's worktree a session run was run in; `None` for a
    /// candidate's run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
    /// The system it ran on, by the policy's name; `None` when the policy
    /// named no system for its host, as every line written before systems
    /// is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// The signer whose signature over it verified, as the records seam
    /// read it from the remote; `None` for one host's own results, which
    /// count unsigned on a branch kept in its own files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    /// How long the runner says it took, in milliseconds. Shown, never read
    /// for a verdict (`a-runners-own-figures-are-shown-and-never-read`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    /// How many times the runner tried it; shown, never read for a verdict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempts: Option<u32>,
    /// What the task's test report said of its tests in a run, recorded
    /// with its outcome before the verdict is read; `None` for a replay, a
    /// task with no report, and every line written before tests were
    /// recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<RecordedTests>,
    /// What its processes measured as it ran, its CPU time and its peak
    /// memory, or why they were not: shown, never read for a verdict
    /// (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).
    /// None for a replay, and for every line written before figures were
    /// recorded.
    #[serde(flatten)]
    pub figures: sluice_seams::CheckFigures,
    /// The files that the check made, for a pass that ran and that names some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
    /// Its run was asked for with `--again`. It answers for no key, and
    /// weighs in none: only a landing commit names it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
}

/// The files that a check's pass names, and what became of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Made {
    /// Each file by its name, with the SHA-256 of its bytes, as the signed
    /// result names it.
    pub files: BTreeMap<String, String>,
    /// Whether the run pushed them, as the record of its end says.
    pub pushed: bool,
    /// The name of its signed result: the SHA-256 of its stored form. Empty
    /// until it is signed.
    pub signed: String,
}

/// What a result records of its task's test report: the tests that failed
/// and those that were flaky, never those that passed, so a line stays
/// small; or why the report could not be read
/// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedTests {
    Read {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        failed: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        flaky: Vec<String>,
    },
    Unread {
        why: String,
    },
}

impl RecordedTests {
    /// What a result records of its task's `tests`.
    pub fn of(tests: &sluice_seams::TaskTests) -> RecordedTests {
        match tests {
            sluice_seams::TaskTests::Read { failed, flaky, .. } => RecordedTests::Read {
                failed: failed.clone(),
                flaky: flaky.clone(),
            },
            sluice_seams::TaskTests::Unread { why } => RecordedTests::Unread { why: why.clone() },
        }
    }

    /// The tests it gives as failed; none where the report was unread.
    pub fn failed(&self) -> &[String] {
        match self {
            RecordedTests::Read { failed, .. } => failed,
            RecordedTests::Unread { .. } => &[],
        }
    }

    /// The tests it gives as flaky; none where the report was unread.
    pub fn flaky(&self) -> &[String] {
        match self {
            RecordedTests::Read { flaky, .. } => flaky,
            RecordedTests::Unread { .. } => &[],
        }
    }
}

impl ResultLine {
    /// The record of one result of a run on `combination`, for `branch`:
    /// a run with its host and executor, or a replay with neither
    /// (`an-outcome-is-observed-and-a-replay-says-it-is-one`).
    pub fn of(
        at: &str,
        task: &sluice_seams::TaskResult,
        executor: &Enforced,
        branch: &str,
        combination: &Rev,
        worktree: Option<&str>,
        system: Option<&str>,
    ) -> ResultLine {
        let (kind, host, executor, tests) = match &task.source {
            sluice_seams::Source::Ran { host } => (
                ResultKind::Ran,
                Some(host.clone()),
                Some(executor.clone()),
                task.tests.as_ref().map(RecordedTests::of),
            ),
            // A replay observed nothing, so it records no test.
            sluice_seams::Source::Replayed { .. } => (ResultKind::Replayed, None, None, None),
        };
        ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: at.into(),
            kind,
            task: task.task.clone(),
            hash: task.hash.clone(),
            outcome: task.outcome,
            host,
            executor,
            branch: branch.into(),
            combination: combination.clone(),
            worktree: worktree.map(str::to_string),
            system: system.map(str::to_string),
            signer: None,
            took_ms: task.took_ms,
            attempts: task.attempts,
            tests,
            // A replay measured nothing.
            figures: match kind {
                ResultKind::Ran => task.figures.clone(),
                ResultKind::Replayed => Default::default(),
            },
            made: None,
            again: false,
        }
    }

    /// The system this result is read on, the one reading that a run's end
    /// and a landing both take, so the two never disagree on a replay
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`). A signed
    /// result is on the system its signer claimed, and on none where it
    /// claimed none, whichever host reads it
    /// (`a-claim-counts-only-when-its-signer-may-make-it`). A line of the
    /// host's own files that names none, as every line written before
    /// systems, is on `host`, the reading host's system, the only host that
    /// reads it.
    pub fn system_as_read<'a>(&'a self, host: Option<&'a str>) -> Option<&'a str> {
        match self.signer {
            Some(_) => self.system.as_deref(),
            None => self.system.as_deref().or(host),
        }
    }

    /// Two lines record one observation: a write repeated after a crash.
    pub fn same_as(&self, other: &ResultLine) -> bool {
        self.kind == other.kind
            && self.task == other.task
            && self.hash == other.hash
            && self.outcome == other.outcome
            && self.host == other.host
            && self.branch == other.branch
            && self.combination == other.combination
            && self.system == other.system
    }
}

pub fn parse_lines<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> anyhow::Result<Vec<T>> {
    let text = std::str::from_utf8(bytes)?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| Ok(serde_json::from_str(l)?))
        .collect()
}

pub fn to_line<T: Serialize>(value: &T) -> Vec<u8> {
    let mut v = serde_json::to_vec(value).expect("a record serializes");
    v.push(b'\n');
    v
}

pub fn to_document<T: Serialize>(value: &T) -> Vec<u8> {
    let mut v = serde_json::to_vec_pretty(value).expect("a record serializes");
    v.push(b'\n');
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn submission(subject: Option<&str>) -> Submission {
        let doc = format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":12,\"branch\":\"main\",\
             \"head\":\"h12\",\"from\":{{\"agent\":\"a\",\"worktree\":\"unit/review\"}},\
             \"submitted\":\"t\",\"after\":[],\"priority\":0,\"attempt\":1,\
             \"state\":\"queued\"{}}}",
            subject.map_or(String::new(), |s| format!(",\"subject\":{s:?}"))
        );
        serde_json::from_str(&doc).unwrap()
    }

    /// A `start_failures` entry and its two log lines, as an older sluice
    /// wrote them, read with no system and no wait, and are written back
    /// as they were.
    #[test]
    fn a_start_failure_of_an_older_sluice_reads_with_no_wait() {
        let entry = serde_json::json!({
            "host": "build-1", "step": "equip", "words": "no such file",
            "since": "2026-12-05T10:00:00Z", "runs": 7,
        });
        let read: StartFailure = serde_json::from_value(entry.clone()).unwrap();
        assert_eq!((read.system.as_ref(), read.asked), (None, false));
        assert_eq!((read.wait, read.next_at.as_ref()), (None, None));
        assert_eq!(read.first, None);
        assert_eq!(serde_json::to_value(&read).unwrap(), entry);
        let now = "2026-12-05T10:00:01Z";
        let standing = [read];
        assert_eq!(
            crate::start_failures::waits(&standing, "build-1", None, false, None, now),
            None
        );

        for line in [
            serde_json::json!({
                "event": "start-failed", "host": "build-1", "step": "equip",
                "words": "no such file",
            }),
            serde_json::json!({
                "event": "started-again", "host": "build-1", "step": "equip",
                "since": "2026-12-05T10:00:00Z", "stood": 1800, "runs": 7,
            }),
        ] {
            let read: Event = serde_json::from_value(line.clone()).unwrap();
            let (Event::StartFailed { system, .. } | Event::StartedAgain { system, .. }) = &read
            else {
                panic!("{read:?}");
            };
            assert_eq!(system, &None);
            assert_eq!(serde_json::to_value(&read).unwrap(), line);
        }
    }

    /// A submission is named by its subject, or by the branch it was
    /// submitted from where its submit gave none
    /// (`an-entry-is-shown-by-its-number-and-its-subject`); a record
    /// written before subjects reads as one with none.
    /// `beside` is `true` once landed beside the chain, or the entry it
    /// waits behind and why; a submission read as neither writes none, and
    /// `false` is no reading of it.
    #[test]
    fn beside_reads_as_true_or_the_entry_it_waits_behind() {
        let mut s = submission(None);
        assert!(!String::from_utf8(to_document(&s))
            .unwrap()
            .contains("beside"));
        s.beside = Some(Beside::Landed);
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["beside"], serde_json::json!(true));
        s.beside = Some(Beside::Behind {
            behind: 7,
            why: BesideWhy::Read,
        });
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(
            v["beside"],
            serde_json::json!({ "behind": 7, "why": "read" })
        );
        let back: Submission = serde_json::from_value(v).unwrap();
        assert_eq!(back.beside, s.beside);
        let conflict: Beside = serde_json::from_str(r#"{"behind":3,"why":"conflict"}"#).unwrap();
        assert_eq!(
            conflict,
            Beside::Behind {
                behind: 3,
                why: BesideWhy::Conflict
            }
        );
        assert!(serde_json::from_str::<Beside>("false").is_err());
        s.state = State::Landed;
        s.landed_as = Some(Rev::new("abc"));
        s.beside = Some(Beside::Landed);
        assert_eq!(
            s.decided(),
            Some(Decided::Landed {
                landed_as: Rev::new("abc"),
                beside: true,
                covered_by: None,
            })
        );
    }

    /// A record holding its span, its step with a way back that left it
    /// there, and the way back that sent it back reads back as written, each
    /// in the words the drive's model names; one holding none reads as none
    /// and writes no such key.
    #[test]
    fn a_submission_s_span_step_and_ways_back_read_as_written() {
        let mut s = submission(None);
        assert_eq!((&s.span, &s.step, &s.sent_back), (&None, &None, &None));
        let text = String::from_utf8(to_document(&s)).unwrap();
        for key in ["\"span\"", "\"step\"", "\"sent_back\"", "ways_back"] {
            assert!(!text.contains(key), "{key} in {text}");
        }
        s.span = Some("00-0af7651916cd43dd8448eb211c80319c-00f067aa0ba902b7-01".into());
        s.step = Some(InStep {
            name: QueueStep::Land,
            since: "2026-11-18T12:05:00Z".into(),
            ways_back: vec![KeptWayBack {
                name: WayBack::RefusedPush,
                first: "2026-11-18T12:06:00Z".into(),
                times: 2,
            }],
        });
        s.sent_back = Some(SentBack {
            name: WayBack::Blamed,
            at: "2026-11-18T12:04:00Z".into(),
        });
        let text = String::from_utf8(to_document(&s)).unwrap();
        assert!(
            text.contains(
                r#""step": {
    "name": "land",
    "since": "2026-11-18T12:05:00Z",
    "ways_back": [
      {
        "name": "a refused push",
        "first": "2026-11-18T12:06:00Z",
        "times": 2
      }
    ]
  }"#
            ),
            "{text}"
        );
        assert!(
            text.contains(
                r#""sent_back": {
    "name": "blamed",
    "at": "2026-11-18T12:04:00Z"
  }"#
            ),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<Submission>(&text).unwrap(), s);
        for (way, word) in [
            (WayBack::Blamed, "blamed"),
            (WayBack::Conflicting, "conflicting"),
            (WayBack::RefusedPush, "a refused push"),
            (WayBack::NoOutcome, "a check with no outcome"),
        ] {
            assert_eq!(serde_json::to_value(way).unwrap(), word);
            assert_eq!(way.word(), word);
        }
        for (step, word) in [
            (QueueStep::Intake, "intake"),
            (QueueStep::Combine, "combine"),
            (QueueStep::Gate, "gate"),
            (QueueStep::Land, "land"),
        ] {
            assert_eq!(serde_json::to_value(step).unwrap(), word);
            assert_eq!(step.word(), word);
        }
    }

    #[test]
    fn a_submission_is_named_by_its_subject_or_its_branch() {
        let given = submission(Some("Batch review cards"));
        assert_eq!(given.subject.as_deref(), Some("Batch review cards"));
        assert_eq!(given.name(), "Batch review cards");
        let none = submission(None);
        assert_eq!(none.subject, None);
        assert_eq!(none.name(), "unit/review");
        assert!(!String::from_utf8(to_document(&none))
            .unwrap()
            .contains("subject"));
    }

    /// An index line written before subjects were kept reads with none,
    /// named by its worktree, and writes back as it was.
    #[test]
    fn a_finished_line_without_a_subject_reads_with_none() {
        let old = "{\"id\":1,\"state\":\"landed\",\"worktree\":\"unit/a\"}\n";
        let back: Vec<FinishedLine> = parse_lines(old.as_bytes()).unwrap();
        assert_eq!(back[0].subject, None);
        assert_eq!(back[0].name(), "unit/a");
        assert_eq!(String::from_utf8(to_line(&back[0])).unwrap(), old);
        let given = FinishedLine {
            subject: Some("Batch review cards".into()),
            ..back[0].clone()
        };
        assert_eq!(given.name(), "Batch review cards");
    }

    /// A document written before the hold existed reads as before, with
    /// no revision it must contain and no hold, and writes back unchanged.
    #[test]
    fn a_branch_document_without_the_hold_reads_as_before() {
        let old = r#"{
  "schema": "sluice/branch@1",
  "branch": "bolt/x",
  "log": "sluice/log@1",
  "base": "c43609b",
  "verified": true,
  "window": 4,
  "next_place": 3,
  "next_candidate": 5,
  "candidates": [],
  "landing": null,
  "release": [],
  "outbox": []
}
"#;
        let doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert_eq!(doc.landed, None);
        assert_eq!(doc.held, None);
        assert!(doc.copies.is_empty());
        assert_eq!(String::from_utf8(to_document(&doc)).unwrap(), old);
    }

    /// The asked checks read back as written; records written before them
    /// read as before, and a branch with none writes the same bytes. Only
    /// the last ended entries are kept, and one still running however old.
    #[test]
    fn asked_checks_read_back_and_are_left_out_where_none_are() {
        let old = r#"{
  "schema": "sluice/branch@1",
  "branch": "bolt/x",
  "log": "sluice/log@1",
  "base": "c43609b",
  "verified": true,
  "window": 4,
  "next_place": 3,
  "next_candidate": 5,
  "candidates": [],
  "landing": null,
  "release": [],
  "outbox": []
}
"#;
        let mut doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert!(doc.asked.is_empty());
        assert_eq!(String::from_utf8(to_document(&doc)).unwrap(), old);

        let entry = |n: usize, wanted: bool| AskedChecks {
            id: format!("a{n}"),
            revision: Rev::new(format!("r{n}")),
            again: false,
            checks: vec![AskedCheck {
                check: "#tools".into(),
                tasks: vec!["cli:tools".into()],
                at: "2026-12-22T21:04:11Z".into(),
                by: "deneb".into(),
                wanted,
                listed: false,
                others: false,
            }],
            runs: Vec::new(),
            failed: BTreeMap::new(),
            run_logs: BTreeMap::new(),
            not_run_runs: 0,
            stood_on: Vec::new(),
            error: None,
        };
        doc.asked.push(entry(0, true));
        doc.asked
            .extend((1..=KEPT_ASKED + 2).map(|n| entry(n, false)));
        let read: BranchDoc = serde_json::from_slice(&to_document(&doc)).unwrap();
        assert_eq!(read, doc);

        doc.prune_asked();
        let ids: Vec<&str> = doc.asked.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids.len(), KEPT_ASKED + 1);
        assert_eq!(ids[..2], ["a0", "a3"], "the oldest ended go first");
    }

    /// A document an earlier sluice wrote with the places whose candidate
    /// passed, which it saved caches from, reads; the list is dropped when
    /// it is written back, and its places stay to release.
    #[test]
    fn a_branch_document_with_the_passed_places_reads() {
        let old = r#"{
  "schema": "sluice/branch@1",
  "branch": "bolt/x",
  "log": "sluice/log@1",
  "base": "c43609b",
  "verified": true,
  "window": 4,
  "next_place": 3,
  "next_candidate": 5,
  "candidates": [],
  "landing": null,
  "release": [
    "sluice/try/bolt/x/1"
  ],
  "passed": [
    "sluice/try/bolt/x/1"
  ],
  "outbox": []
}
"#;
        let doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert_eq!(doc.release, ["sluice/try/bolt/x/1"]);
        let back = String::from_utf8(to_document(&doc)).unwrap();
        assert!(!back.contains("passed"), "{back}");
        assert!(
            back.contains("\"release\": [\n    \"sluice/try/bolt/x/1\"\n  ]"),
            "{back}"
        );
    }

    /// Each host's copy left behind round-trips under `copies`, by the
    /// host's name.
    #[test]
    fn a_branch_document_with_a_copy_behind_round_trips() {
        let mut doc = BranchDoc::new("bolt/x");
        doc.landed = Some(Rev::new("c43609b"));
        doc.copies.insert(
            "deneb".into(),
            CopyBehind {
                at: Some(Rev::new("10e4791")),
                lacks: Rev::new("c43609b"),
                why: "git holds the lock on refs/heads/bolt/x".into(),
                since: "2026-10-23T12:00:00Z".into(),
            },
        );
        let bytes = to_document(&doc);
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            v["copies"],
            serde_json::json!({
                "deneb": {
                    "at": "10e4791", "lacks": "c43609b",
                    "why": "git holds the lock on refs/heads/bolt/x",
                    "since": "2026-10-23T12:00:00Z",
                },
            })
        );
        assert_eq!(serde_json::from_slice::<BranchDoc>(&bytes).unwrap(), doc);
    }

    #[test]
    fn a_copy_behind_and_levelled_are_log_lines() {
        let lines = [
            Event::CopyBehind {
                host: "deneb".into(),
                at: Some(Rev::new("10e4791")),
                lacks: Rev::new("c43609b"),
                why: "git holds the lock on refs/heads/bolt/x".into(),
            },
            Event::CopyLevelled {
                host: "deneb".into(),
                at: Rev::new("c43609b"),
            },
        ];
        let text: Vec<String> = lines
            .iter()
            .map(|event| {
                let line = LogLine {
                    schema: LOG_SCHEMA.into(),
                    at: "2026-10-23T12:00:00Z".into(),
                    event: event.clone(),
                };
                String::from_utf8(to_line(&line)).unwrap()
            })
            .collect();
        assert_eq!(
            text,
            [
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-23T12:00:00Z\",\"event\":\"copy-behind\",\"host\":\"deneb\",\"copy\":\"10e4791\",\"lacks\":\"c43609b\",\"why\":\"git holds the lock on refs/heads/bolt/x\"}\n",
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-23T12:00:00Z\",\"event\":\"copy-levelled\",\"host\":\"deneb\",\"copy\":\"c43609b\"}\n",
            ]
        );
        let back: Vec<LogLine> = parse_lines(text.concat().as_bytes()).unwrap();
        assert_eq!(back.into_iter().map(|l| l.event).collect::<Vec<_>>(), lines);
    }

    /// A refused read and its end are written as the log's `read-refused`
    /// and `read-again` lines.
    #[test]
    fn a_refused_read_and_its_end_are_log_lines() {
        let lines = [
            LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-10-26T09:16:40Z".into(),
                event: Event::ReadRefused {
                    host: "build-1".into(),
                    remote: "origin".into(),
                    asked: "refs/heads/main".into(),
                    said: "remote: Repository not found.\n\
                           fatal: repository 'https://github.com/acme/app.git/' not found"
                        .into(),
                    intake: false,
                    pool: false,
                },
            },
            LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-10-26T09:46:40Z".into(),
                event: Event::ReadAgain {
                    host: "build-1".into(),
                    remote: "origin".into(),
                    since: "2026-10-26T09:16:40Z".into(),
                    stood: 1800,
                    rounds: 12,
                    intake: false,
                    pool: false,
                },
            },
        ];
        let text: Vec<String> = lines
            .iter()
            .map(|l| String::from_utf8(to_line(l)).unwrap())
            .collect();
        assert_eq!(
            text,
            [
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-26T09:16:40Z\",\"event\":\"read-refused\",\"host\":\"build-1\",\"remote\":\"origin\",\"asked\":\"refs/heads/main\",\"said\":\"remote: Repository not found.\\nfatal: repository 'https://github.com/acme/app.git/' not found\"}\n",
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-26T09:46:40Z\",\"event\":\"read-again\",\"host\":\"build-1\",\"remote\":\"origin\",\"since\":\"2026-10-26T09:16:40Z\",\"stood\":1800,\"rounds\":12}\n",
            ]
        );
        let back: Vec<LogLine> = parse_lines(text.concat().as_bytes()).unwrap();
        assert_eq!(back, lines);
    }

    /// A missing proof and its end are written as the log's
    /// `proof-missing` and `proof-kept` lines, and a branch's document and
    /// a run written before `proof_missing` and `lost` read with none and
    /// write back without them.
    #[test]
    fn a_missing_proof_and_its_end_are_log_lines() {
        let why = "it passed, but nothing the run kept proves it ran: \
                   moon's manifest of it is not in /repo/.moon/cache";
        let lines = [
            LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-11-09T09:16:40Z".into(),
                event: Event::ProofMissing {
                    host: "build-1".into(),
                    why: why.into(),
                },
            },
            LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-11-09T09:46:40Z".into(),
                event: Event::ProofKept {
                    host: "build-1".into(),
                    why: why.into(),
                    since: "2026-11-09T09:16:40Z".into(),
                    stood: 1800,
                    runs: 3,
                },
            },
        ];
        let text: Vec<String> = lines
            .iter()
            .map(|l| String::from_utf8(to_line(l)).unwrap())
            .collect();
        assert_eq!(
            text,
            [
                format!("{{\"schema\":\"sluice/log@1\",\"at\":\"2026-11-09T09:16:40Z\",\"event\":\"proof-missing\",\"host\":\"build-1\",\"why\":\"{why}\"}}\n"),
                format!("{{\"schema\":\"sluice/log@1\",\"at\":\"2026-11-09T09:46:40Z\",\"event\":\"proof-kept\",\"host\":\"build-1\",\"why\":\"{why}\",\"since\":\"2026-11-09T09:16:40Z\",\"stood\":1800,\"runs\":3}}\n"),
            ]
        );
        let back: Vec<LogLine> = parse_lines(text.concat().as_bytes()).unwrap();
        assert_eq!(back, lines);

        // A branch's document written before `proof_missing`.
        let old = r#"{
  "schema": "sluice/branch@1",
  "branch": "main",
  "log": "sluice/log@1",
  "base": "c43609b",
  "verified": true,
  "window": 4,
  "next_place": 3,
  "next_candidate": 5,
  "candidates": [],
  "landing": null,
  "release": [],
  "outbox": []
}
"#;
        let doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert!(doc.proof_missing.is_empty());
        assert_eq!(String::from_utf8(to_document(&doc)).unwrap(), old);
        let mut standing = doc.clone();
        standing.proof_missing.push(ProofMissing {
            host: "build-1".into(),
            why: why.into(),
            since: "2026-11-09T09:16:40Z".into(),
            runs: 3,
        });
        let v = serde_json::to_value(&standing).unwrap();
        assert_eq!(
            v["proof_missing"],
            serde_json::json!([{
                "host": "build-1",
                "why": why,
                "since": "2026-11-09T09:16:40Z",
                "runs": 3,
            }])
        );
        assert_eq!(serde_json::from_value::<BranchDoc>(v).unwrap(), standing);

        // A run written before `lost`.
        let run = r#"{"checks":["a:test"],"state":"open"}"#;
        let read: SystemRun = serde_json::from_str(run).unwrap();
        assert_eq!(read.lost, None);
        assert_eq!(serde_json::to_string(&read).unwrap(), run);
        let mut lost = read.clone();
        lost.lost = Some(LostRun {
            host: "build-1".into(),
            system: None,
            not_run: vec![NotRun {
                task: "a:test".into(),
                reason: why.into(),
                key: None,
                file: None,
            }],
        });
        let v = serde_json::to_value(&lost).unwrap();
        assert_eq!(
            v["lost"],
            serde_json::json!({
                "host": "build-1",
                "not_run": [{"task": "a:test", "reason": why}],
            })
        );
        assert_eq!(serde_json::from_value::<SystemRun>(v).unwrap(), lost);
    }

    /// A branch's document written before refused writes were counted reads
    /// with none standing and writes back unchanged, and a `protected` line
    /// written before it named its host reads as before.
    #[test]
    fn records_written_before_refused_writes_still_read() {
        let old = r#"{
  "schema": "sluice/branch@1",
  "branch": "main",
  "log": "sluice/log@1",
  "base": "c43609b",
  "verified": true,
  "window": 4,
  "next_place": 3,
  "next_candidate": 5,
  "candidates": [],
  "landing": null,
  "release": [],
  "outbox": []
}
"#;
        let doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert!(doc.refused_writes.is_empty());
        assert_eq!(String::from_utf8(to_document(&doc)).unwrap(), old);
        let line = "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-30T05:50:23Z\",\
                    \"event\":\"protected\",\"ref\":\"refs/heads/main\",\
                    \"from\":\"10e4791\",\"to\":\"8079db3\",\
                    \"by\":\"git update-ref refs/heads/main 8079db3 10e4791\"}\n";
        let read: Vec<LogLine> = parse_lines(line.as_bytes()).unwrap();
        assert_eq!(
            read[0].event,
            Event::Protected {
                reference: "refs/heads/main".into(),
                from: Rev::new("10e4791"),
                to: Some(Rev::new("8079db3")),
                by: "git update-ref refs/heads/main 8079db3 10e4791".into(),
                host: None,
            }
        );
        assert_eq!(String::from_utf8(to_line(&read[0])).unwrap(), line);
    }

    /// A cause in the branch's document, a deletion's `to` written as
    /// `null`, and the `protected` and `protected-ended` lines are written
    /// in their documented form, and read back as written.
    #[test]
    fn a_refused_write_and_its_end_are_the_documents_and_the_logs() {
        let mut doc = BranchDoc::new("main");
        doc.refused_writes.push(RefusedWrite {
            host: "build-1".into(),
            reference: "refs/heads/main".into(),
            command: "git branch -D main".into(),
            times: 3,
            first: "2026-10-30T05:50:23Z".into(),
            last: "2026-11-02T16:01:20Z".into(),
            from: Rev::new("10e4791"),
            to: None,
        });
        let v = serde_json::to_value(&doc).unwrap();
        assert_eq!(
            v["refused_writes"],
            serde_json::json!([{
                "host": "build-1",
                "ref": "refs/heads/main",
                "command": "git branch -D main",
                "times": 3,
                "first": "2026-10-30T05:50:23Z",
                "last": "2026-11-02T16:01:20Z",
                "from": "10e4791",
                "to": null,
            }])
        );
        let back: BranchDoc = serde_json::from_value(v).unwrap();
        assert_eq!(back, doc);
        let lines = [
            LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-10-30T05:50:23Z".into(),
                event: Event::Protected {
                    reference: "refs/heads/main".into(),
                    from: Rev::new("10e4791"),
                    to: None,
                    by: "git branch -D main".into(),
                    host: Some("build-1".into()),
                },
            },
            LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-11-03T16:01:20Z".into(),
                event: Event::ProtectedEnded {
                    host: "build-1".into(),
                    reference: "refs/heads/main".into(),
                    command: "git branch -D main".into(),
                    times: 3,
                    first: "2026-10-30T05:50:23Z".into(),
                    last: "2026-11-02T16:01:20Z".into(),
                },
            },
        ];
        let text: Vec<String> = lines
            .iter()
            .map(|l| String::from_utf8(to_line(l)).unwrap())
            .collect();
        assert_eq!(
            text,
            [
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-30T05:50:23Z\",\"event\":\"protected\",\"ref\":\"refs/heads/main\",\"from\":\"10e4791\",\"to\":null,\"by\":\"git branch -D main\",\"host\":\"build-1\"}\n",
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-11-03T16:01:20Z\",\"event\":\"protected-ended\",\"host\":\"build-1\",\"ref\":\"refs/heads/main\",\"command\":\"git branch -D main\",\"times\":3,\"first\":\"2026-10-30T05:50:23Z\",\"last\":\"2026-11-02T16:01:20Z\"}\n",
            ]
        );
        let back: Vec<LogLine> = parse_lines(text.concat().as_bytes()).unwrap();
        assert_eq!(back, lines);
    }

    #[test]
    fn a_branch_document_with_the_hold_round_trips() {
        let mut doc = BranchDoc::new("bolt/x");
        doc.landed = Some(Rev::new("c43609b"));
        doc.held = Some(BranchHold {
            read: Rev::new("10e4791"),
            lacks: Rev::new("c43609b"),
            since: "2026-10-23T12:00:00Z".into(),
        });
        let bytes = to_document(&doc);
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["landed"], "c43609b");
        assert_eq!(
            v["held"],
            serde_json::json!({
                "read": "10e4791", "lacks": "c43609b", "since": "2026-10-23T12:00:00Z",
            })
        );
        assert_eq!(serde_json::from_slice::<BranchDoc>(&bytes).unwrap(), doc);
    }

    #[test]
    fn the_hold_and_the_acceptance_are_log_lines() {
        let lines = [
            Event::Held {
                read: Rev::new("10e4791"),
                lacks: Rev::new("c43609b"),
            },
            Event::Accepted {
                revision: Rev::new("10e4791"),
                lacked: Rev::new("c43609b"),
            },
        ];
        let text: Vec<String> = lines
            .iter()
            .map(|event| {
                let line = LogLine {
                    schema: LOG_SCHEMA.into(),
                    at: "2026-10-23T12:00:00Z".into(),
                    event: event.clone(),
                };
                String::from_utf8(to_line(&line)).unwrap()
            })
            .collect();
        assert_eq!(
            text,
            [
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-23T12:00:00Z\",\"event\":\"held\",\"read\":\"10e4791\",\"lacks\":\"c43609b\"}\n",
                "{\"schema\":\"sluice/log@1\",\"at\":\"2026-10-23T12:00:00Z\",\"event\":\"accepted\",\"revision\":\"10e4791\",\"lacked\":\"c43609b\"}\n",
            ]
        );
        let back: Vec<LogLine> = parse_lines(text.concat().as_bytes()).unwrap();
        assert_eq!(back.into_iter().map(|l| l.event).collect::<Vec<_>>(), lines);
    }

    /// A branch file written before failed releases reads with none, and
    /// one holding them, and the new events, reads back as written.
    #[test]
    fn failed_releases_read_and_round_trip() {
        let old = r#"{"schema":"sluice/branch@1","branch":"main","log":"sluice/log@1",
            "release":["sluice/try/main/48"],"outbox":[]}"#;
        let doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert!(doc.failed_releases.is_empty());
        assert_eq!(doc.release, ["sluice/try/main/48"]);
        let written = String::from_utf8(to_document(&doc)).unwrap();
        assert!(!written.contains("failed_releases"), "{written}");

        let mut doc = BranchDoc::new("main");
        doc.failed_releases.push(FailedRelease {
            place: "sluice/try/main/48".into(),
            failed: "usage: scripts/preview up".into(),
            tries: 4,
            at: "2026-10-23T09:00:00Z".into(),
            stopped: true,
            host: Some("deneb".into()),
        });
        let back: BranchDoc = serde_json::from_slice(&to_document(&doc)).unwrap();
        assert_eq!(back.failed_releases, doc.failed_releases);

        for event in [
            Event::ReleaseFailed {
                place: "sluice/try/main/48".into(),
                failed: "usage: scripts/preview up".into(),
                tries: 4,
                held: true,
            },
            Event::Gone {
                place: "session//w/a".into(),
                worktree: Some("/w/a".into()),
                ran: true,
                failed: Some("usage: scripts/preview up".into()),
            },
            Event::Released {
                place: "sluice/try/main/48".into(),
                worktree: None,
                accepted: Some("usage: scripts/preview up".into()),
            },
        ] {
            let line = LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-10-23T09:00:00Z".into(),
                event,
            };
            let text = serde_json::to_string(&line).unwrap();
            assert_eq!(
                serde_json::from_str::<LogLine>(&text).unwrap(),
                line,
                "{text}"
            );
        }
        let line: LogLine = serde_json::from_str(
            r#"{"at":"2026-10-23T09:00:00Z","event":"released","place":"sluice/try/main/48"}"#,
        )
        .unwrap();
        assert!(matches!(line.event, Event::Released { accepted: None, .. }));
        let line: LogLine = serde_json::from_str(
            r#"{"at":"2026-10-23T09:00:00Z","event":"gone","place":"session//w/a","worktree":"/w/a"}"#,
        )
        .unwrap();
        assert!(matches!(
            line.event,
            Event::Gone {
                ran: false,
                failed: None,
                ..
            }
        ));
    }

    /// A submitter recorded before sessions were reads with no host and no
    /// session and writes back byte for byte; one with both reads back as
    /// it was written.
    #[test]
    fn a_submitter_recorded_before_sessions_reads_as_it_was() {
        let old = r#"{"agent":"a","worktree":"unit/review","path":"/w/review"}"#;
        let from: Submitter = serde_json::from_str(old).unwrap();
        assert_eq!((&from.host, &from.session), (&None, &None));
        assert_eq!(serde_json::to_string(&from).unwrap(), old);

        let both = Submitter {
            host: Some("deneb".into()),
            session: Some("herdr:w1:p2@/run/herdr.sock".into()),
            ..from
        };
        let text = serde_json::to_string(&both).unwrap();
        assert_eq!(serde_json::from_str::<Submitter>(&text).unwrap(), both);
    }

    /// A submission holds no `delivered` mark; one an earlier sluice wrote,
    /// under that name or `told`, is passed over and written back
    /// without it.
    #[test]
    fn a_submission_holds_no_delivered_mark() {
        let old = submission(None);
        let doc = String::from_utf8(to_document(&old)).unwrap();
        let landed = doc.replacen("\"state\": \"queued\"", "\"state\": \"landed\"", 1);
        for marked in [
            "\"state\": \"landed\",\n  \"delivered\": \"2026-10-27T10:00:00Z\",\n  \"delivered_to\": \"/w/review\"",
            "\"state\": \"landed\",\n  \"told\": \"2026-10-27T10:00:00Z\",\n  \"told_to\": \"/w/review\"",
        ] {
            let earlier = doc.replacen("\"state\": \"queued\"", marked, 1);
            let read: Submission = serde_json::from_str(&earlier).unwrap();
            let written = String::from_utf8(to_document(&read)).unwrap();
            assert_eq!(written, landed);
            assert!(!written.contains("delivered"), "{written}");
            assert!(!written.contains("told"), "{written}");
        }
    }

    /// A `told` line an earlier sluice wrote reads as `Delivered`, which is
    /// written `delivered`; the `pending` line round-trips.
    #[test]
    fn a_told_line_reads_as_delivered() {
        let earlier = r#"{"schema":"sluice/log@1","at":"2026-10-27T10:00:00Z","event":"told","id":5,"notification":"5:landed"}"#
            .to_string();
        let line: LogLine = serde_json::from_str(&earlier).unwrap();
        assert_eq!(
            line.event,
            Event::Delivered {
                id: 5,
                notification: "5:landed".into(),
            }
        );
        let text = serde_json::to_string(&line).unwrap();
        assert!(text.contains("\"event\":\"delivered\""), "{text}");

        let line = LogLine {
            schema: LOG_SCHEMA.into(),
            at: "2026-10-28T09:00:00Z".into(),
            event: Event::Pending {
                id: 15,
                notification: "15:landed".into(),
                why: "agent is blocked".into(),
            },
        };
        let text = serde_json::to_string(&line).unwrap();
        assert!(text.contains("\"event\":\"pending\""), "{text}");
        assert_eq!(serde_json::from_str::<LogLine>(&text).unwrap(), line);
    }

    /// An outbox item keeps its key `told` on disk, which an older sluice
    /// on another host reads, and round-trips through it.
    #[test]
    fn an_outbox_item_keeps_its_told_key() {
        let item = OutboxItem {
            id: "5:landed".into(),
            submission: 5,
            host: None,
            drive: None,
            refused: false,
            outcome: DecidedRecord::Landed {
                landed_as: Rev::new("abc1234"),
                beside: false,
                covered_by: None,
            },
        };
        let text = serde_json::to_string(&item).unwrap();
        assert_eq!(
            text,
            r#"{"id":"5:landed","submission":5,"told":{"outcome":"landed","landed_as":"abc1234"}}"#
        );
        assert_eq!(serde_json::from_str::<OutboxItem>(&text).unwrap(), item);
    }

    /// A branch's document written before the covering verdict was kept,
    /// `verified` and naming none, with a landing intent naming none and a
    /// landed beside outcome in its outbox, reads with none and writes back
    /// unchanged; so does a submission landed beside before it. One that
    /// names it round-trips.
    #[test]
    fn a_branch_and_an_outcome_from_before_covered_by_still_read() {
        let old = r#"{
  "schema": "sluice/branch@1",
  "branch": "main",
  "log": "sluice/log@1",
  "base": "c43609b",
  "verified": true,
  "window": 4,
  "next_place": 3,
  "next_candidate": 5,
  "candidates": [],
  "landing": {
    "ids": [
      5
    ],
    "from": "c43609b",
    "to": "abc1234",
    "commits": [
      {
        "id": 5,
        "commit": "abc1234",
        "tested": "abc1234"
      }
    ],
    "beside": true
  },
  "release": [],
  "outbox": [
    {
      "id": "5:landed",
      "submission": 5,
      "told": {
        "outcome": "landed",
        "landed_as": "abc1234",
        "beside": true
      }
    }
  ]
}
"#;
        let doc: BranchDoc = serde_json::from_str(old).unwrap();
        assert!(doc.verified);
        assert_eq!(doc.covered_by, None);
        assert_eq!(doc.landing.as_ref().unwrap().covering, None);
        assert_eq!(
            doc.outbox[0].outcome.to_decided(),
            Decided::Landed {
                landed_as: Rev::new("abc1234"),
                beside: true,
                covered_by: None,
            }
        );
        assert_eq!(String::from_utf8(to_document(&doc)).unwrap(), old);

        let mut doc = String::from_utf8(to_document(&submission(None))).unwrap();
        doc = doc.replacen(
            "\"state\": \"queued\"",
            "\"state\": \"landed\",\n  \"landed_as\": \"abc1234\",\n  \"beside\": true",
            1,
        );
        let read: Submission = serde_json::from_str(&doc).unwrap();
        assert_eq!(read.covered_by, None);
        assert_eq!(
            read.decided(),
            Some(Decided::Landed {
                landed_as: Rev::new("abc1234"),
                beside: true,
                covered_by: None,
            })
        );
        assert_eq!(String::from_utf8(to_document(&read)).unwrap(), doc);

        let covering = CoveringVerdict {
            at: Rev::new("e25fea4"),
            result: "passed".into(),
            ran: 141,
            replayed: 0,
        };
        let mut named: BranchDoc = serde_json::from_str(old).unwrap();
        named.covered_by = Some(covering.clone());
        named.landing.as_mut().unwrap().covering = Some(covering.clone());
        named.outbox[0].outcome = DecidedRecord::Landed {
            landed_as: Rev::new("abc1234"),
            beside: true,
            covered_by: Some(covering.clone()),
        };
        let text = String::from_utf8(to_document(&named)).unwrap();
        assert!(
            text.contains(
                "\"covered_by\": {\n    \"at\": \"e25fea4\",\n    \"result\": \"passed\",\n    \
                 \"ran\": 141,\n    \"replayed\": 0\n  }"
            ),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<BranchDoc>(&text).unwrap(), named);
        let landed = Submission {
            covered_by: Some(covering.clone()),
            ..read
        };
        let text = String::from_utf8(to_document(&landed)).unwrap();
        assert_eq!(serde_json::from_str::<Submission>(&text).unwrap(), landed);
        assert_eq!(
            landed.decided(),
            Some(Decided::Landed {
                landed_as: Rev::new("abc1234"),
                beside: true,
                covered_by: Some(covering),
            })
        );
    }

    /// A landed, blamed or conflicting submission's record names the
    /// outcome its round's outbox item holds, under the same notification.
    #[test]
    fn a_decided_submission_names_the_outcome_its_round_delivers() {
        let landed = Submission {
            state: State::Landed,
            landed_as: Some(Rev::new("abc1234")),
            ..submission(None)
        };
        assert_eq!(
            landed.decided(),
            Some(Decided::Landed {
                landed_as: Rev::new("abc1234"),
                beside: false,
                covered_by: None,
            })
        );
        assert_eq!(landed.notification().as_deref(), Some("12:landed"));

        let failed = Submission {
            state: State::Failed,
            tested: Some(Tested {
                combination: Rev::new("c1"),
                on: Rev::new("b1"),
                submissions: vec![11, 12],
            }),
            result: Some("failed".into()),
            failed: vec![
                FailedTask {
                    task: "cli:test".into(),
                    hash: "h".into(),
                    log: Some("logs/c1/cli-test.log".into()),
                    flaky: None,
                    system: None,
                    not_run: None,
                    failed_by: Vec::new(),
                    failed_by_left_out: 0,
                    unsigned: None,
                    unsigned_pass: None,
                    settings: Vec::new(),
                },
                FailedTask {
                    task: "core:test".into(),
                    hash: String::new(),
                    log: None,
                    flaky: None,
                    system: None,
                    not_run: None,
                    failed_by: Vec::new(),
                    failed_by_left_out: 0,
                    unsigned: None,
                    unsigned_pass: None,
                    settings: Vec::new(),
                },
            ],
            ..submission(None)
        };
        assert_eq!(
            failed.decided(),
            Some(Decided::Failed {
                failed: vec!["cli:test".into(), "core:test".into()],
                combination: Rev::new("c1"),
                submissions: vec![11, 12],
                timed_out: false,
                logs: vec![TaskLog {
                    task: "cli:test".into(),
                    text: "logs/c1/cli-test.log".into(),
                }],
            })
        );
        assert_eq!(failed.notification().as_deref(), Some("12:failed"));

        let timed_out = Submission {
            result: Some("timed out".into()),
            ..failed
        };
        assert!(matches!(
            timed_out.decided(),
            Some(Decided::Failed {
                timed_out: true,
                ..
            })
        ));

        let with = vec![Contested {
            id: 11,
            from: submission(None).from,
        }];
        let conflict = Submission {
            state: State::Conflict,
            conflict: Some(ConflictRecord {
                paths: vec!["src/lib.rs".into()],
                with: with.clone(),
            }),
            ..submission(None)
        };
        assert_eq!(
            conflict.decided(),
            Some(Decided::Conflict {
                paths: vec!["src/lib.rs".into()],
                with,
            })
        );
        assert_eq!(conflict.notification().as_deref(), Some("12:conflict"));
    }

    /// A submission queued or withdrawn has no outcome a round tells.
    #[test]
    fn a_queued_or_withdrawn_submission_names_no_outcome() {
        let queued = submission(None);
        assert_eq!((queued.decided(), queued.notification()), (None, None));
        let withdrawn = Submission {
            state: State::Withdrawn,
            withdrawn: Some(Withdrawal {
                by: "a".into(),
                at: "t".into(),
                handed_over_to: None,
            }),
            ..submission(None)
        };
        assert_eq!(
            (withdrawn.decided(), withdrawn.notification()),
            (None, None)
        );
    }

    /// A hand-over's withdrawal names the host it handed over to, in the
    /// record and in the log line; one written before it, and any other
    /// withdrawal, names none and is written back as it was read.
    #[test]
    fn a_hand_overs_withdrawal_names_its_host_and_an_older_one_reads_as_it_was() {
        let old = r#"{"by":"b takes main's pull requests in","at":"2026-10-30T16:18:13Z"}"#;
        let w: Withdrawal = serde_json::from_str(old).unwrap();
        assert_eq!(w.handed_over_to, None);
        assert_eq!(serde_json::to_string(&w).unwrap(), old);

        let new = r#"{"by":"b takes main's pull requests in","at":"t","handed_over_to":"b"}"#;
        let w: Withdrawal = serde_json::from_str(new).unwrap();
        assert_eq!(w.handed_over_to.as_deref(), Some("b"));
        assert_eq!(serde_json::to_string(&w).unwrap(), new);

        let old =
            r#"{"schema":"sluice/log@1","at":"t","event":"withdrawn","id":4,"by":"operator"}"#;
        let l: LogLine = serde_json::from_str(old).unwrap();
        assert!(matches!(
            &l.event,
            Event::Withdrawn {
                handed_over_to: None,
                ..
            }
        ));
        assert_eq!(serde_json::to_string(&l).unwrap(), old);
        let new = LogLine {
            schema: "sluice/log@1".into(),
            at: "t".into(),
            event: Event::Withdrawn {
                id: 4,
                by: "b takes main's pull requests in".into(),
                handed_over_to: Some("b".into()),
            },
        };
        let written = serde_json::to_string(&new).unwrap();
        assert!(written.ends_with(r#""handed_over_to":"b"}"#), "{written}");
        assert_eq!(serde_json::from_str::<LogLine>(&written).unwrap(), new);
    }

    /// run-signing's "The end keeps the names": an end written with
    /// `never_cached` reads and writes it, and one an older sluice wrote
    /// reads with none and is written again without it.
    #[test]
    fn an_end_keeps_its_tests_never_cached_and_an_older_one_has_none() {
        let written = r#"{"at":"t","outcomes":{"a:live":"passed"},"never_cached":["a:live"]}"#;
        let ended: Ended = serde_json::from_str(written).unwrap();
        assert_eq!(ended.never_cached, ["a:live"]);
        assert_eq!(serde_json::to_string(&ended).unwrap(), written);

        let older = r#"{"at":"t","outcomes":{"a:live":"passed"}}"#;
        let ended: Ended = serde_json::from_str(older).unwrap();
        assert!(ended.never_cached.is_empty());
        assert_eq!(serde_json::to_string(&ended).unwrap(), older);
    }

    /// A run with every field of its life reads as written and writes back
    /// the same, each outcome in its word and none with why; a run with
    /// none of them writes none; and the log's `opened`, `running`, `ended`,
    /// `closed` and `forge_refused` lines round-trip, each written only
    /// where it holds a value.
    #[test]
    fn a_runs_life_reads_as_written() {
        let written = r#"{
  "system": "macos-arm64",
  "checks": [
    "a:test",
    "b:test",
    "c:test",
    "d:test"
  ],
  "state": "open",
  "place": "sluice/try/main/3",
  "run": "r3",
  "opened": "2026-11-16T09:00:00Z",
  "claim": {
    "by": "box",
    "at": "2026-11-16T09:01:00Z"
  },
  "running": "2026-11-16T09:02:00Z",
  "ended": {
    "at": "2026-11-16T09:10:00Z",
    "outcomes": {
      "a:test": "passed",
      "b:test": "failed",
      "c:test": "unproven",
      "d:test": {
        "none": {
          "why": "the run's report holds no outcome for it"
        }
      }
    },
    "timed_out": true,
    "why": "a check had no outcome"
  },
  "closed": "2026-11-16T09:11:00Z",
  "follows": 0
}"#;
        let run: SystemRun = serde_json::from_str(written).unwrap();
        assert_eq!(run.opened.as_deref(), Some("2026-11-16T09:00:00Z"));
        assert_eq!(run.claim, Some(Claim::new("box", "2026-11-16T09:01:00Z")));
        assert_eq!(run.running.as_deref(), Some("2026-11-16T09:02:00Z"));
        let ended = run.ended.as_ref().expect("ended");
        assert_eq!(ended.outcomes["a:test"], CheckOutcome::Passed);
        assert_eq!(ended.outcomes["b:test"], CheckOutcome::Failed);
        assert_eq!(ended.outcomes["c:test"], CheckOutcome::Unproven);
        assert_eq!(
            ended.outcomes["d:test"],
            CheckOutcome::None {
                why: "the run's report holds no outcome for it".into()
            }
        );
        assert!(ended.timed_out);
        assert_eq!(run.closed.as_deref(), Some("2026-11-16T09:11:00Z"));
        assert_eq!(run.follows, Some(0));
        assert_eq!(serde_json::to_string_pretty(&run).unwrap(), written);

        let bare = r#"{"checks":["a:test"],"state":"open"}"#;
        let run: SystemRun = serde_json::from_str(bare).unwrap();
        assert_eq!(
            (
                &run.opened,
                &run.claim,
                &run.running,
                &run.ended,
                &run.closed,
                run.follows
            ),
            (&None, &None, &None, &None, &None, None)
        );
        assert_eq!(serde_json::to_string(&run).unwrap(), bare);
        let ended = r#"{"at":"t"}"#;
        let e: Ended = serde_json::from_str(ended).unwrap();
        assert!(e.outcomes.is_empty() && !e.timed_out && e.why.is_none());
        assert_eq!(serde_json::to_string(&e).unwrap(), ended);

        let combination = Rev::new("c1");
        let lines = [
            (
                Event::Opened {
                    combination: combination.clone(),
                    system: Some("linux-x64".into()),
                    run: 0,
                },
                r#"{"schema":"sluice/log@1","at":"t","event":"opened","combination":"c1","system":"linux-x64","run":0}"#,
            ),
            (
                Event::Running {
                    combination: combination.clone(),
                    system: None,
                    run: 1,
                },
                r#"{"schema":"sluice/log@1","at":"t","event":"running","combination":"c1","run":1}"#,
            ),
            (
                Event::Ended {
                    combination: combination.clone(),
                    system: None,
                    run: 1,
                    why: Some("box's claim lapsed".into()),
                },
                r#"{"schema":"sluice/log@1","at":"t","event":"ended","combination":"c1","run":1,"why":"box's claim lapsed"}"#,
            ),
            (
                Event::Ended {
                    combination: combination.clone(),
                    system: None,
                    run: 0,
                    why: None,
                },
                r#"{"schema":"sluice/log@1","at":"t","event":"ended","combination":"c1","run":0}"#,
            ),
            (
                Event::Closed {
                    combination: combination.clone(),
                    system: None,
                    run: 0,
                },
                r#"{"schema":"sluice/log@1","at":"t","event":"closed","combination":"c1","run":0}"#,
            ),
            (
                Event::ForgeRefused {
                    ids: vec![4, 5],
                    words: "remote: push declined due to repository rule violations".into(),
                },
                r#"{"schema":"sluice/log@1","at":"t","event":"forge_refused","ids":[4,5],"words":"remote: push declined due to repository rule violations"}"#,
            ),
        ];
        for (event, json) in lines {
            let line = LogLine {
                schema: LOG_SCHEMA.into(),
                at: "t".into(),
                event,
            };
            assert_eq!(serde_json::to_string(&line).unwrap(), json);
            assert_eq!(serde_json::from_str::<LogLine>(json).unwrap(), line);
        }
    }

    /// A flaky failure recorded before its times and hosts reads with
    /// them left out, and is written back without them.
    #[test]
    fn a_flaky_failure_written_before_its_hosts_reads_as_it_was() {
        let old = r#"{"task":"a:test","hash":"h","flaky":{"here":"pass","other":{"outcome":"fail","at":"t","branch":"main","combination":"c"}}}"#;
        let f: FailedTask = serde_json::from_str(old).unwrap();
        let k = f.flaky.as_ref().expect("flaky");
        assert_eq!((&k.at, &k.host, &k.other.host), (&None, &None, &None));
        assert_eq!(serde_json::to_string(&f).unwrap(), old);
    }

    /// An `unproven` line with its keys, and a failed check with why its
    /// key was not borne out, each read back as written; a line and a
    /// submission written before these fields read with none and are
    /// written without them.
    #[test]
    fn an_unproven_line_and_an_unsigned_check_read_back() {
        let line = LogLine {
            schema: LOG_SCHEMA.into(),
            at: "2026-11-11T09:00:00Z".into(),
            event: Event::Unproven {
                combination: Rev::new("c1"),
                tasks: vec!["a:test".into()],
                keys: vec![UnprovenKey {
                    task: "a:test".into(),
                    key: "k1".into(),
                    why: "no result of its key is signed by a signer the branch counts".into(),
                }],
            },
        };
        let json = serde_json::to_string(&line).unwrap();
        assert!(
            json.contains(r#""keys":[{"task":"a:test","key":"k1","why":"#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<LogLine>(&json).unwrap(), line);

        let old = r#"{"schema":"sluice/log@1","at":"2026-11-11T09:00:00Z","event":"unproven","combination":"c1","tasks":["a:test"]}"#;
        let read: LogLine = serde_json::from_str(old).unwrap();
        assert!(
            matches!(&read.event, Event::Unproven { keys, .. } if keys.is_empty()),
            "{read:?}"
        );
        assert_eq!(serde_json::to_string(&read).unwrap(), old);

        let unsigned = FailedTask {
            task: "a:test".into(),
            hash: "k1".into(),
            log: None,
            flaky: None,
            system: None,
            not_run: None,
            failed_by: Vec::new(),
            failed_by_left_out: 0,
            unsigned: Some("a:test: a/x is not in the tree".into()),
            unsigned_pass: None,
            settings: Vec::new(),
        };
        let json = serde_json::to_string(&unsigned).unwrap();
        assert_eq!(
            json,
            r#"{"task":"a:test","hash":"k1","unsigned":"a:test: a/x is not in the tree"}"#
        );
        assert_eq!(serde_json::from_str::<FailedTask>(&json).unwrap(), unsigned);

        let failed = Submission {
            state: State::Failed,
            result: Some("failed".into()),
            failed: vec![FailedTask {
                unsigned: None,
                ..unsigned.clone()
            }],
            ..submission(None)
        };
        let before = serde_json::to_string(&failed).unwrap();
        assert!(!before.contains("unsigned"), "{before}");
        let read: Submission = serde_json::from_str(&before).unwrap();
        assert_eq!(read.failed[0].unsigned, None);
        assert_eq!(serde_json::to_string(&read).unwrap(), before);
    }

    /// A result line whose executor carries a grant reads back with it; one
    /// whose executor names none, written before the grant, reads with
    /// `None` and is written again without the key.
    #[test]
    fn a_result_line_with_no_grant_reads_back() {
        let new = r#"{"schema":"sluice/result@1","at":"t","kind":"ran","task":"a:test","hash":"h","outcome":"pass","host":"h1","executor":{"kind":"sandbox","confined":false,"grant":"sb1:0123456789abcdef0123456789abcdef"},"branch":"main","combination":"c"}"#;
        let read: ResultLine = serde_json::from_str(new).unwrap();
        assert_eq!(
            read.executor.as_ref().and_then(|e| e.grant.as_deref()),
            Some("sb1:0123456789abcdef0123456789abcdef")
        );
        assert_eq!(serde_json::to_string(&read).unwrap(), new);

        let old = r#"{"schema":"sluice/result@1","at":"t","kind":"ran","task":"a:test","hash":"h","outcome":"fail","host":"h1","executor":{"kind":"open","confined":false},"branch":"main","combination":"c"}"#;
        let read: ResultLine = serde_json::from_str(old).unwrap();
        let executor = read.executor.as_ref().expect("a ran line's executor");
        assert_eq!(executor.grant, None);
        let written = serde_json::to_string(&read).unwrap();
        assert!(!written.contains("grant"), "{written}");
        assert_eq!(written, old);
    }

    fn task_result(source: sluice_seams::Source) -> sluice_seams::TaskResult {
        sluice_seams::TaskResult {
            task: "app:test".into(),
            hash: "h1".into(),
            outcome: Outcome::Fail,
            source,
            took_ms: None,
            attempts: None,
            tests: Some(sluice_seams::TaskTests::Read {
                failed: vec!["app::cli::totals_add_up".into()],
                flaky: vec!["app::cli::a_refund_is_refused".into()],
                passed: vec!["app::cli::it_starts".into()],
            }),
            figures: Default::default(),
        }
    }

    fn open_executor() -> Enforced {
        Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        }
    }

    /// A ran result records its failed and flaky tests, never its passed
    /// ones, and reads back with them; an unread report is recorded with
    /// why.
    #[test]
    fn a_result_line_records_its_failed_and_flaky_tests() {
        let ran = sluice_seams::Source::Ran { host: "box".into() };
        let line = ResultLine::of(
            "t",
            &task_result(ran.clone()),
            &open_executor(),
            "main",
            &Rev::new("c1"),
            None,
            None,
        );
        assert_eq!(
            line.tests,
            Some(RecordedTests::Read {
                failed: vec!["app::cli::totals_add_up".into()],
                flaky: vec!["app::cli::a_refund_is_refused".into()],
            })
        );
        let json = serde_json::to_string(&line).unwrap();
        assert!(
            json.ends_with(r#""tests":{"read":{"failed":["app::cli::totals_add_up"],"flaky":["app::cli::a_refund_is_refused"]}}}"#),
            "{json}"
        );
        assert!(!json.contains("it_starts"), "{json}");
        assert_eq!(serde_json::from_str::<ResultLine>(&json).unwrap(), line);
        let unread = sluice_seams::TaskResult {
            tests: Some(sluice_seams::TaskTests::Unread {
                why: "app.xml is not a JUnit report".into(),
            }),
            ..task_result(ran)
        };
        let line = ResultLine::of(
            "t",
            &unread,
            &open_executor(),
            "main",
            &Rev::new("c1"),
            None,
            None,
        );
        assert_eq!(
            line.tests,
            Some(RecordedTests::Unread {
                why: "app.xml is not a JUnit report".into()
            })
        );
        assert!(line.tests.as_ref().unwrap().failed().is_empty());
    }

    /// A replay observed nothing, so it records no test, whatever its
    /// result holds.
    #[test]
    fn a_replay_records_no_test() {
        let replay = task_result(sluice_seams::Source::Replayed { from_run_at: None });
        let line = ResultLine::of(
            "t",
            &replay,
            &open_executor(),
            "main",
            &Rev::new("c1"),
            None,
            None,
        );
        assert_eq!(line.kind, ResultKind::Replayed);
        assert_eq!(line.tests, None);
        assert!(!serde_json::to_string(&line).unwrap().contains("tests"));
    }

    /// A line written before results recorded their tests reads with none,
    /// and is written back as it was.
    #[test]
    fn a_line_written_before_tests_reads_with_none() {
        let old = r#"{"schema":"sluice/result@1","at":"t","kind":"ran","task":"a:test","hash":"h","outcome":"fail","host":"h1","executor":{"kind":"open","confined":false},"branch":"main","combination":"c","took_ms":12,"attempts":1}"#;
        let read: ResultLine = serde_json::from_str(old).unwrap();
        assert_eq!(read.tests, None);
        assert_eq!(serde_json::to_string(&read).unwrap(), old);
    }

    /// A record written before the settings check reads with nothing of it,
    /// and is written back as it was; one written with it reads back.
    #[test]
    fn records_without_the_settings_fields_read_as_before() {
        // Written before the settings check: read with nothing of it, and
        // written again as they were.
        let task = r#"{"task":"a:test","hash":"h"}"#;
        let old: FailedTask = serde_json::from_str(task).unwrap();
        assert_eq!(old.settings, []);
        assert_eq!(serde_json::to_string(&old).unwrap(), task);
        let ended = r#"{"at":"2026-12-22T10:00:00Z","outcomes":{"a:test":"passed"}}"#;
        let old: Ended = serde_json::from_str(ended).unwrap();
        assert_eq!(old.settings, []);
        assert_eq!(serde_json::to_string(&old).unwrap(), ended);
        let candidate = r#"{"id":"c1","on":"base","submissions":[1],"revision":"rev",
            "state":"failed","failed":[{"task":"a:test","hash":"h"}]}"#;
        let old: Candidate = serde_json::from_str(candidate).unwrap();
        assert_eq!(old.not_asked, Vec::<String>::new());
        assert!(!serde_json::to_string(&old).unwrap().contains("not_asked"));

        // Written with them, each reads back.
        let refusal = SettingsRefusal {
            file: ".config/sluice.toml".into(),
            line: Some(12),
            gate: Some("main".into()),
            entry: Some("#nope".into()),
            why: "no task of the tree has the tag nope".into(),
            rule: None,
            sluice: Some("0.9.1".into()),
        };
        let new = Candidate {
            failed: vec![FailedTask::settings_check(vec![refusal.clone()])],
            not_asked: vec!["old:test".into()],
            ..old
        };
        let text = serde_json::to_string(&new).unwrap();
        assert_eq!(serde_json::from_str::<Candidate>(&text).unwrap(), new);
        let task = &serde_json::to_value(&new).unwrap()["failed"][0];
        assert_eq!(task["task"], SETTINGS_CHECK);
        assert_eq!(task["settings"][0]["entry"], "#nope");
        assert!(task.get("hash").is_none(), "under no key: {task}");
        let new = Ended {
            settings: vec![refusal],
            ..serde_json::from_str(ended).unwrap()
        };
        let text = serde_json::to_string(&new).unwrap();
        assert_eq!(serde_json::from_str::<Ended>(&text).unwrap(), new);
    }

    /// A failed check recorded before `failed_by` reads with none, and is
    /// written back as it was; one failed by a task it depends on names it,
    /// with no key of its own.
    #[test]
    fn a_failed_check_written_before_failed_by_reads_as_it_was() {
        for old in [
            r#"{"task":"root:integration"}"#,
            r#"{"task":"a:test","hash":"h","log":"logs/c1/a-test.log"}"#,
            r#"{"task":"site:check","not_run":"exited 77"}"#,
        ] {
            let f: FailedTask = serde_json::from_str(old).unwrap();
            assert!(f.failed_by.is_empty());
            assert_eq!(serde_json::to_string(&f).unwrap(), old);
        }
        let by = FailedTask {
            task: "root:integration".into(),
            hash: String::new(),
            log: None,
            flaky: None,
            system: None,
            not_run: None,
            failed_by: vec!["api:integration".into()],
            failed_by_left_out: 0,
            unsigned: None,
            unsigned_pass: None,
            settings: Vec::new(),
        };
        let json = serde_json::to_string(&by).unwrap();
        assert_eq!(
            json,
            r#"{"task":"root:integration","failed_by":["api:integration"]}"#
        );
        assert_eq!(serde_json::from_str::<FailedTask>(&json).unwrap(), by);
    }

    /// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
    /// a hold keeps the entries told of it, left out while there are none
    /// and read as none from a record without them, and keys each entry's
    /// notice by its start, which a delivery's key in its store reads back.
    #[test]
    fn a_hold_keeps_who_was_told_and_keys_its_notices() {
        let old = r#"{"check":"root:format","file":"src/lib.rs","why":"w","at":"a1",
            "ids":[12],"since":"2026-12-22T10:15:00Z"}"#;
        let mut hold: KeyHold = serde_json::from_str(old).unwrap();
        assert!(hold.told.is_empty());
        assert!(!serde_json::to_string(&hold).unwrap().contains("told"));
        hold.told.push(12);
        let written = serde_json::to_string(&hold).unwrap();
        assert!(written.contains(r#""told":[12]"#), "{written}");
        assert_eq!(serde_json::from_str::<KeyHold>(&written).unwrap(), hold);

        let key = hold.notice_key(12);
        assert_eq!(key, "12:held-20261222T101500Z");
        assert!(KeyHold::is_notice_key(&key) && !KeyHold::is_notice_key("12:failed"));
        let stored = crate::deliveries::StoreKey::of("o/r", "main", &key).unwrap();
        let read = crate::deliveries::StoreKey::read(&stored.to_string());
        assert_eq!(read.map(|k| k.printed()), Some(key.clone()));
        let later = KeyHold {
            since: "2026-12-22T11:00:00Z".into(),
            ..hold.clone()
        };
        assert_ne!(later.notice_key(12), key);

        let item = OutboxItem {
            id: key,
            submission: 12,
            host: None,
            drive: None,
            refused: false,
            outcome: hold.told_as(),
        };
        let doc = serde_json::to_value(&item).unwrap();
        assert_eq!(
            doc["told"],
            serde_json::json!({"outcome": "held", "check": "root:format", "file": "src/lib.rs"})
        );
        assert_eq!(serde_json::from_value::<OutboxItem>(doc).unwrap(), item);
    }
}
