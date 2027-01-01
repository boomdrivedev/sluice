//! The seams of sluice: exactly five, one trait each, and a deployment
//! binds each by naming one profile
//! (`each-seam-is-bound-by-naming-one-profile`).
//!
//! | seam | trait | what it does |
//! |---|---|---|
//! | the place | [`Checkout`] | makes a place at a revision, and releases it |
//! | the check | [`Tests`] | runs a candidate's checks, and reports each |
//! | the branch | [`Branch`] | forms a candidate, and moves the branch |
//! | the driver | [`Driver`] | takes a submission, and tells its outcome |
//! | the records | [`State`] | reads the records, writes them all or nothing |
//!
//! A profile implements one of these traits and nothing of the core. The
//! core reaches every seam through these traits alone, so the types that
//! cross a seam are defined here and nowhere else.
//!
//! Errors are `anyhow::Error`: a seam that cannot do what it was asked fails
//! the step that asked. A refusal a seam's contract names (a conflict, a
//! branch found elsewhere, a records write refused) is a value, never an
//! error, because the core acts on it. One refusal is an error the core
//! finds by its type: a start at the host's bound, [`AtBound`], refused
//! before the check seam runs anything. Another error is told apart,
//! [`Unanswered`]: a remote that could not answer just then, which a waiting
//! command reads again through. A third, [`ReadRefused`], is a read of a
//! branch's remote that could not be made, which a round logs. A fourth,
//! [`StartFailed`], is a start that failed at a step before any check ran,
//! which the core keeps as the queue's own fault, naming the step.

pub mod connected;
pub mod event_refused;
mod remote;
mod spelling;
pub mod too_large;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use sluice_events::Event;
pub use spelling::Spelling;

mod own;

pub use own::{ListRead, Own, Pushing, StoreRefused, Tries, Unfit};
pub use remote::{RemoteSaid, RemoteWaits};

/// A remote's or a forge's 5xx answer to a call, in the profile's words:
/// its server could not answer just then, which says nothing of what it
/// holds.
#[derive(Debug)]
pub struct Unanswered(pub String);

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unanswered {}

/// Whether `e`, or anything that caused it, is an [`Unanswered`].
pub fn unanswered(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.is::<Unanswered>())
}

/// A push that got no answer, of a remote that was not read to hold what the
/// push set: the remote may hold it all the same, or come to. A push that the
/// remote refused is never one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushUnanswered {
    /// What was pushed where, git's words and what the remote was read to
    /// hold.
    pub said: String,
    pub remote: String,
    /// The ref pushed to, by its whole name.
    pub name: String,
    /// The commit that the remote may hold there.
    pub head: Rev,
}

impl fmt::Display for PushUnanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}; {} may hold {} at {} all the same",
            self.said, self.remote, self.name, self.head
        )
    }
}

impl std::error::Error for PushUnanswered {}

/// The push with no answer that `e` is, or that caused it.
pub fn push_unanswered(e: &anyhow::Error) -> Option<&PushUnanswered> {
    e.chain().find_map(|c| c.downcast_ref::<PushUnanswered>())
}

/// The process stopped part way through an act, as a host that stops
/// does: whatever the core does with a seam's error, it reads nothing of
/// this one, and the round ends with what came after the act unwritten. A
/// fake raises it, standing for a host that stopped.
#[derive(Debug)]
pub struct Stopped(pub String);

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Stopped {}

/// Whether `e`, or anything that caused it, is a [`Stopped`].
pub fn stopped(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.is::<Stopped>())
}

/// A release of a session's place refused because another release of it is
/// under way: two would each end what the other started. Nothing of the
/// place was changed, so it is no failure to hold the place with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseUnderWay;

impl fmt::Display for ReleaseUnderWay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("another release of it is under way; ask again once that one has ended")
    }
}

impl std::error::Error for ReleaseUnderWay {}

/// A release of a place that ended before its release command did, since its
/// failure was accepted meanwhile. Who accepted it frees the place, so it is
/// no failure to hold the place with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAccepted;

impl fmt::Display for ReleaseAccepted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "its failure was accepted while it ran, so its release command was ended, and the \
             place is freed without it",
        )
    }
}

impl std::error::Error for ReleaseAccepted {}

/// Whether `e`, or anything that caused it, is a [`ReleaseAccepted`].
pub fn release_accepted(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.is::<ReleaseAccepted>())
}

/// Whether `e`, or anything that caused it, is a [`ReleaseUnderWay`].
pub fn release_under_way(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.is::<ReleaseUnderWay>())
}

/// A read of a branch's remote that could not be made: a fetch that
/// failed for any reason but the remote having no such ref.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadRefused {
    /// The remote's name.
    pub remote: String,
    /// The ref fetched: `refs/heads/<branch>`, or the records' ref.
    pub asked: String,
    /// What git printed of the failure, whole, trailing whitespace trimmed.
    pub said: String,
    /// sluice's own words on the credentials the remote refused, when it
    /// tried more than the host's: never the remote's, so never logged.
    pub note: Option<String>,
}

impl fmt::Display for ReadRefused {
    /// `fetching main from origin failed: …`, a branch named as git's
    /// branch is, then the note on the next line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let asked = self
            .asked
            .strip_prefix("refs/heads/")
            .unwrap_or(&self.asked);
        write!(
            f,
            "fetching {asked} from {} failed: {}",
            self.remote, self.said
        )?;
        if let Some(note) = &self.note {
            write!(f, "\n{note}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ReadRefused {}

/// The [`ReadRefused`] `e` is, or that caused it.
pub fn read_refused(e: &anyhow::Error) -> Option<&ReadRefused> {
    e.chain().find_map(|c| c.downcast_ref::<ReadRefused>())
}

/// A start of a run that failed before any check ran, at the step named: in
/// the check seam [`StartFailed::EQUIP`], [`StartFailed::RUNNER`] or
/// [`StartFailed::EXECUTOR`], and on a pool another of the steps below. Its
/// words are the step's, as a start that failed says them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartFailed {
    pub step: String,
    pub words: String,
}

impl StartFailed {
    /// Equipping the working copy: the toolchain, or the runner's install,
    /// version check or setup.
    pub const EQUIP: &'static str = "equip";
    /// The runner, asked what the run runs.
    pub const RUNNER: &'static str = "runner";
    /// The executor, refusing the run or failing to start it.
    pub const EXECUTOR: &'static str = "executor";
    /// The run's checkout, which a pool's machine could not make.
    pub const CHECKOUT: &'static str = "checkout";
    /// A pool's machine, with no room for the run.
    pub const ROOM: &'static str = "room";
    /// The setup of a pool's machine, which could not be installed.
    pub const SETUP: &'static str = "setup";
    /// The start as a whole, where nothing names the step.
    pub const START: &'static str = "start";
    /// The dispatch of a pool's job, which the pool refused.
    pub const DISPATCH: &'static str = "dispatch";
    /// The steps a pool's run job may hand over.
    pub const OF_A_JOB: [&'static str; 7] = [
        StartFailed::EQUIP,
        StartFailed::RUNNER,
        StartFailed::EXECUTOR,
        StartFailed::CHECKOUT,
        StartFailed::ROOM,
        StartFailed::SETUP,
        StartFailed::START,
    ];

    /// A start that failed at `step` with `e`, its words `e`'s whole chain;
    /// `e` itself where the core reads it by its type, a start refused at
    /// the bound or an error it passes on.
    pub fn at(step: &str, e: anyhow::Error) -> anyhow::Error {
        if e.is::<AtBound>()
            || unanswered(&e)
            || stopped(&e)
            || read_refused(&e).is_some()
            || settings_refused(&e).is_some()
        {
            return e;
        }
        StartFailed {
            step: step.into(),
            words: format!("{e:#}"),
        }
        .into()
    }
}

impl fmt::Display for StartFailed {
    /// Its words alone, which a start that failed has always said.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.words)
    }
}

impl std::error::Error for StartFailed {}

/// The [`StartFailed`] `e` is, or that caused it.
pub fn start_failed(e: &anyhow::Error) -> Option<&StartFailed> {
    e.chain().find_map(|c| c.downcast_ref::<StartFailed>())
}

/// One thing sluice cannot read of its own settings in a tree: the file and
/// line it is written at, the gate and the entry it is of, and why. What a
/// failed settings check is told by.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsRefusal {
    /// The file's path in the tree; empty where the task runner refused to
    /// list the tree's tasks, whose words name what it refused.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// The line of `file` it is written on, where one is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// The `[branches]` pattern whose gate it is of, where it is of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<String>,
    /// The required check, or the key, where it is of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    pub why: String,
    /// The rule of a release it breaks, by the name of the rule's claim,
    /// where it breaks one that sluice owns. The name carries no version,
    /// since a version changes with no change of the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The version of the sluice that judged it, where its package names
    /// one: an older sluice refuses what a newer one knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sluice: Option<String>,
}

/// Where it is, then why, then its rule where it breaks one:
/// `.config/sluice.toml line 12, the gate of main, #nope: no task of the
/// tree has the tag nope`, with the version of the sluice that judged it,
/// where one is known.
impl fmt::Display for SettingsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut at: Vec<String> = Vec::new();
        match (self.file.is_empty(), self.line) {
            (true, _) => {}
            (false, Some(line)) => at.push(format!("{} line {line}", self.file)),
            (false, None) => at.push(self.file.clone()),
        }
        at.extend(self.gate.iter().map(|gate| format!("the gate of {gate}")));
        // A key of the policy, whose words begin with it, is said once.
        at.extend(self.entry.clone().filter(|e| !self.why.starts_with(e)));
        match at.is_empty() {
            true => f.write_str(&self.why)?,
            false => write!(f, "{}: {}", at.join(", "), self.why)?,
        }
        if let Some(version) = &self.sluice {
            write!(f, " (judged by sluice {version})")?;
        }
        match &self.rule {
            Some(rule) => write!(f, " ({rule})"),
            None => Ok(()),
        }
    }
}

/// A run whose tree the settings check refused by the task runner's own
/// list, before any task of it was planned or started
/// ([`RunRequest::listing`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsRefused {
    /// The entries asked about that no task of the tree gives.
    Missing(Vec<String>),
    /// The runner ran and refused to list the tree's tasks, in its words.
    Refused(String),
}

impl fmt::Display for SettingsRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsRefused::Missing(entries) => {
                write!(f, "no task of the tree gives {}", entries.join(", "))
            }
            SettingsRefused::Refused(words) => f.write_str(words),
        }
    }
}

impl std::error::Error for SettingsRefused {}

/// The [`SettingsRefused`] `e` is, or that caused it.
pub fn settings_refused(e: &anyhow::Error) -> Option<&SettingsRefused> {
    e.chain().find_map(|c| c.downcast_ref::<SettingsRefused>())
}

/// What a reader of the results log asks for: keys, a check's task and the
/// hash it ran at, combinations and tasks. A line matching any of them is
/// answered: its task and hash one of the keys, its combination one of the
/// combinations, or its task one of the tasks. Every caller asks for what
/// it reads: a candidate's verdict its checks' keys and its combination, a
/// session run its plan's keys, a verdict view its submission's
/// combination, a landing's second reading the combinations it lands and
/// their keys.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultAsk {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub keys: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub combinations: BTreeSet<Rev>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub tasks: BTreeSet<String>,
    /// Every line: what a test that inspects the whole log asks. No step,
    /// gate or command asks it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    every: bool,
    /// The results of the runs by `--again` alone, which every other ask
    /// leaves out: they answer for no key and weigh in none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    again: bool,
}

/// What a line of the results log is matched by: its task, hash and
/// combination, read alone.
#[derive(Deserialize)]
struct Matched {
    #[serde(default)]
    task: String,
    #[serde(default)]
    hash: String,
    #[serde(default)]
    combination: String,
    #[serde(default)]
    again: bool,
}

impl ResultAsk {
    /// Every line of the log: a test's inspection of it, never a step's,
    /// a gate's or a command's.
    pub fn every() -> ResultAsk {
        ResultAsk {
            every: true,
            ..ResultAsk::default()
        }
    }

    /// Whether it asks for every line.
    pub fn is_every(&self) -> bool {
        self.every
    }

    /// Whether it asks for nothing: a read of it answers no line.
    pub fn is_empty(&self) -> bool {
        !self.every && self.keys.is_empty() && self.combinations.is_empty() && self.tasks.is_empty()
    }

    /// The same, asking for the key `task` ran at `hash` too.
    pub fn key(mut self, task: &str, hash: &str) -> ResultAsk {
        self.keys.insert((task.to_string(), hash.to_string()));
        self
    }

    /// The same, asking for the results of `combination` too.
    pub fn combination(mut self, combination: &Rev) -> ResultAsk {
        self.combinations.insert(combination.clone());
        self
    }

    /// The same, asking for every result of `task` too.
    pub fn task(mut self, task: &str) -> ResultAsk {
        self.tasks.insert(task.to_string());
        self
    }

    /// The same, of the runs by `--again` alone.
    pub fn of_again(mut self) -> ResultAsk {
        self.again = true;
        self
    }

    /// Whether it asks for the results of a run that was asked for with
    /// `--again` or not, as `again` says.
    pub fn takes(&self, again: bool) -> bool {
        self.every || self.again == again
    }

    /// Whether a line of `task` at `hash` on `combination` is asked for.
    pub fn matches(&self, task: &str, hash: &str, combination: &str) -> bool {
        self.every
            || self.tasks.contains(task)
            || self.combinations.iter().any(|c| c.0 == combination)
            || self.keys.iter().any(|(t, h)| t == task && h == hash)
    }

    /// The lines of `log`, one JSON document per line, it asks for, each
    /// whole with its newline. A line that names no task, hash or
    /// combination it reads is answered only where it asks for every line.
    pub fn answer(&self, log: &[u8]) -> Vec<u8> {
        if self.every {
            return log.to_vec();
        }
        let mut out = Vec::new();
        for line in log.split_inclusive(|b| *b == b'\n') {
            let Ok(m) = serde_json::from_slice::<Matched>(line) else {
                continue;
            };
            if self.takes(m.again) && self.matches(&m.task, &m.hash, &m.combination) {
                out.extend_from_slice(line);
                if !line.ends_with(b"\n") {
                    out.push(b'\n');
                }
            }
        }
        out
    }
}

/// A git revision, as the branch seam names it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rev(pub String);

impl Rev {
    pub fn new(s: impl Into<String>) -> Self {
        Rev(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The first seven characters, as the CLI shows a revision.
    pub fn short(&self) -> &str {
        &self.0[..self.0.len().min(7)]
    }
}

impl fmt::Display for Rev {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// ---------------------------------------------------------------------------
// The place
// ---------------------------------------------------------------------------

/// A place sluice made for a candidate. Its name is chosen by the core before
/// the place exists, so a place can be released by name after a crash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    /// A scratch directory of the place's own, given to the checks as
    /// `SLUICE_TMP`: under a short directory of the host user's own, apart
    /// from every repository, at a path that grows with neither the place's
    /// name nor where its checkout or the repository is, as its record
    /// names it (`a-places-scratch-has-a-short-path-that-its-record-names`).
    pub tmp: PathBuf,
    /// What the place gives its checks beyond its paths: its short name,
    /// `SLUICE_PLACE`, and a `SLUICE_PORT_<NAME>` for each port the
    /// policy names, held by no other place alive on the host.
    pub env: BTreeMap<String, String>,
}

/// A session's place sluice equips, as the place seam finds it by its worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adopted {
    pub name: String,
    /// The branch whose policy its runs were held to.
    pub branch: String,
}

/// A session's place the repository holds, as the place seam lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionPlace {
    pub name: String,
    /// The worktree it was adopted for.
    pub worktree: PathBuf,
    /// The branch whose policy its runs were held to.
    pub branch: String,
    /// `SLUICE_PORT_<NAME>` for each port it holds.
    pub ports: BTreeMap<String, String>,
    /// When its last run started, as the core gave it to `adopt`.
    pub last_run: Option<String>,
    /// Its worktree no longer exists: the place is no session's.
    pub gone: bool,
    /// How its last run ended, once one has and none has started since.
    pub last_result: Option<LastResult>,
    /// Its release at its session's or driver's asking failed, and how.
    pub release_failed: Option<ReleaseFailure>,
    /// The early check's last finding of whether its head merges with its
    /// branch, kept until the next check or its release.
    pub base_check: Option<BaseCheck>,
}

/// The early check's finding of a session's place: whether the worktree's
/// head merged onto its branch's revision as the host's copy held it after
/// the interval's fetch, and, where it did not, the files contested and
/// the branch's commits that changed them. It decides nothing: no round,
/// gate, submission, replay or forecast reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseCheck {
    /// When a check found it: a later check that finds the same keeps
    /// it as it was.
    pub at: String,
    /// The branch it checked against, the one the place's last
    /// `sluice exec` named.
    pub branch: String,
    /// The branch's revision the head merged onto.
    pub onto: Rev,
    /// The worktree's head it merged.
    pub head: Rev,
    /// Whether the head merges onto `onto`.
    pub merges: bool,
    /// The files contested, where it does not merge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
    /// The commits of `onto` that `head` lacks and that change one of
    /// `paths`, newest first, [`BASE_CHECK_COMMITS`] at most; none where it
    /// merges, and none read from a finding kept by a sluice before them
    /// (`the-early-checks-finding-names-ten-of-the-branchs-commits-that-contest-it@a9ddb8b1e662`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commits: Vec<ContestingCommit>,
    /// How many more such commits there are than `commits` names.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more_commits: usize,
}

/// How long a merge in the clone, and git's own reading beside it, may take
/// (`a-call-that-can-wait-never-holds-a-queue@86cf773b3995`).
pub const MERGE_WITHIN: Duration = Duration::from_secs(300);

/// The most commits a finding of the early check names:
/// [`BaseCheck::commits`].
pub const BASE_CHECK_COMMITS: usize = 10;

/// Whether `n` is 0, for a count left out of JSON where it is.
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// A release of a preview or of a session's place that failed, kept on
/// the place's record until the place is released or freed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFailure {
    /// What failed, the end of what the release command printed included.
    pub failed: String,
    /// How many times its release was tried, the first included.
    pub tries: u32,
    /// When it last failed.
    pub at: String,
    /// It is tried no more on its own: held until its release is asked
    /// for by name, or its failure accepted.
    #[serde(default)]
    pub stopped: bool,
}

/// How a session's last run ended, kept on its place until the place's
/// release. It decides nothing: no round, gate or replay reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastResult {
    /// When the run ended.
    pub at: String,
    /// The head the run was given.
    pub head: Rev,
    pub kind: SessionRunKind,
    pub outcome: RunOutcome,
    /// Its results are under their keys: only a run of the checks in a
    /// place holding exactly its head that did not hit its time limit.
    pub recorded: bool,
    /// Each task of a run of the checks that reported, as it ended:
    /// passed, failed or replayed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<TaskProgress>,
    /// Whether its passes are what the branch's gate takes when its head is
    /// submitted: recorded, every check passed, and its executor trusted by
    /// the gate read from the branch's revision. Set for a run of the
    /// checks that reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reused: Option<bool>,
}

/// What a session run ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionRunKind {
    Checks,
    Command,
}

/// How a session run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    /// Every check it named reported and passed, or the command exited 0.
    Pass,
    Fail,
    /// Its time limit ended it.
    TimedOut,
    /// Its supervisor stopped before it reported.
    Lost,
    /// Its caller ended it.
    Stopped,
    /// Nothing failed and a check could not run.
    NotRun,
}

/// A worktree of the repository with a branch checked out, as the place
/// seam lists it: none of sluice's places, which are detached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedOut {
    pub worktree: PathBuf,
    pub branch: String,
    /// The revision it holds.
    pub head: Rev,
}

/// The policy a session's place is released under, read from its
/// branch's current revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleasePolicy {
    /// The branch the policy was read from: the one a held place's runs
    /// were held to, or, for a worktree sluice holds nothing for, the
    /// repository's default branch.
    pub branch: String,
    pub tests: Settings,
    pub limits: Limits,
}

/// A preview: a place sluice made at a revision its branch has landed,
/// held until its caller asks for its release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewPlace {
    pub name: String,
    /// The branch it was first asked for through.
    pub branch: String,
    pub revision: Rev,
    /// Its checkout.
    pub path: PathBuf,
    /// `SLUICE_PORT_<NAME>` for each port it holds.
    pub ports: BTreeMap<String, String>,
    /// `SLUICE_NAME_<NAME>` for each port: one DNS label, unique on the host.
    pub names: BTreeMap<String, String>,
    /// Each address the policy names, filled in.
    pub addresses: BTreeMap<String, String>,
    /// When it was made.
    pub made: String,
    /// Its command's run, once started.
    pub run: Option<RunHandle>,
    /// Its checkout no longer exists.
    pub gone: bool,
    /// It was released because its command failed: the end of what the
    /// command printed. Such a preview holds nothing.
    pub failed: Option<String>,
    /// Its release failed, and how.
    pub release_failed: Option<ReleaseFailure>,
    /// The drive it belongs to, as its first asking named it; none where
    /// that named none (`a-previews-drive-is-the-one-its-caller-names`).
    pub drive: Option<String>,
    /// Its id, a UUID of version 4 made with its record; none for a record
    /// an earlier sluice made.
    pub id: Option<String>,
    /// When sluice first read its command ended well; none until then.
    pub up: Option<String>,
    /// The end of its lease, for a preview made for the cloud's ask; none
    /// for one a caller asked for, and for a record an earlier sluice made.
    pub lease: Option<String>,
    /// Why it ends, once its release began; none before, and none after its
    /// release command or the end of its containers failed.
    pub end: Option<PreviewEnd>,
    /// This host process releases it now. A record never says so.
    pub releasing: bool,
}

/// The cloud's ask of a preview, read from its drive's store: the id the
/// preview is made under and the end of its lease
/// (`sluice-starts-a-preview-only-at-the-clouds-asking`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The ask's preview id, a UUID of version 4 the cloud made.
    pub preview: String,
    /// The end of its lease, as the ask gives it.
    pub lease: String,
}

/// Why a preview ends, as its record keeps it until the store holds its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewEnd {
    /// A person lets it go by name, whoever asked for it.
    Released,
    /// The member who asked for it, or another, asked for its stop.
    StopRequested,
    /// Its lease ended.
    Expired,
    /// Its command was lost with the host process that ran it: what is said
    /// of it.
    HostRestarted(String),
    /// Its command failed, was lost while its host process went on, or did
    /// not answer in time.
    CommandFailed {
        /// The end of what it printed, for the person of this computer.
        output: String,
        /// What it said last, as an event may hold it: all that it printed
        /// cleaned of secrets and paths, and only then cut.
        words: Option<String>,
    },
    /// Its checkout was gone.
    CheckoutMissing,
    /// A person accepted that its release failed.
    CleanupWaived,
}

impl PreviewEnd {
    /// What the record of a preview that nobody can use keeps; none for one
    /// that is let go whole.
    pub fn failed(&self) -> Option<&str> {
        match self {
            PreviewEnd::HostRestarted(output) | PreviewEnd::CommandFailed { output, .. } => {
                Some(output)
            }
            _ => None,
        }
    }

    /// Whether the host found it so, and nobody asked for it. A release that
    /// the host stopped in leaves what looks like one of these.
    pub fn found(&self) -> bool {
        self.failed().is_some() || *self == PreviewEnd::CheckoutMissing
    }
}

/// How the release of a place whose working copy was gone went.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoneRelease {
    /// A release command its runs stored was run.
    pub ran: bool,
    /// It failed, and how: the end of what it printed included.
    pub failed: Option<String>,
}

/// How a session's place was released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Released {
    /// Nothing to release: no such place and no policy given, a folder
    /// that is no worktree of the repository, or a policy that names no
    /// release command for a worktree sluice holds nothing for.
    Nothing,
    /// Under the policy given.
    Policy,
    /// With no policy given: the release command its last run carried.
    LastRun,
}

pub trait Checkout {
    /// A place holding exactly `rev`, with the environment the repository
    /// declares, named `name`, made as the policy's `[checkout]` table
    /// says (`a-place-holds-exactly-its-revision`).
    fn materialize(&self, name: &str, rev: &Rev, checkout: &Settings) -> Result<Place>;

    /// The place's removal, with everything started in it ended, what its
    /// checks handed to another process included. The core calls this only with
    /// names it chose; releasing a name that was chosen but never materialized
    /// does nothing (`a-release-ends-everything-started-in-its-place`).
    fn release(&self, name: &str) -> Result<()>;

    /// [`Checkout::release`], and whether a release command ran: none does
    /// where the branch's settings give none, or where it ran before.
    fn release_ran(&self, name: &str) -> Result<bool> {
        self.release(name).map(|()| true)
    }

    /// End what still runs of the candidate's place `name`, waiting for it
    /// `within` at most: whether nothing of it runs, so that the release that
    /// follows waits for no process to end. Asked again it goes on where it
    /// was. A process that stays though it was killed is the release's
    /// failure, and an error. What cannot be ended in parts is ended by the
    /// release itself.
    fn ended_within(&self, name: &str, within: std::time::Duration) -> Result<bool> {
        let _ = (name, within);
        Ok(true)
    }

    /// Each place that [`Checkout::ended_within`] began to end and that
    /// still has something running.
    fn ending(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    /// Whether the working copy of the place `name` is gone: its record
    /// names one, and that path is no directory, or, for a place sluice
    /// made, a combination's checkout or a preview, a folder git no longer
    /// lists as a worktree of the repository, whatever is left in it. A
    /// session's worktree is gone only once it is no directory. A place
    /// with no record, or one recorded before its checkout was made, is
    /// not gone: `release` handles it. A reading that fails is an error,
    /// never gone. A read: nothing is written or released.
    fn gone(&self, name: &str) -> Result<bool>;

    /// The folder of the place `name`'s working copy, as its record names
    /// it; `None` where it has no record, or none names a working copy yet.
    /// A read: nothing is written or released.
    fn path(&self, name: &str) -> Result<Option<PathBuf>>;

    /// Free what sluice itself holds for the place `name`, running nothing
    /// in its name: its runs' groups ended and their directories removed,
    /// the checkout sluice made removed, by git where git lists it, and
    /// otherwise what is left of its folder by sluice, a directory its
    /// owner cannot write made writable first; its scratch directory, its
    /// ports and its record let go, and a preview's names. No release
    /// command runs; a session's worktree is left as it is. Nothing when
    /// there is no such place.
    ///
    /// Where a [`Checkout::release_session`] of the place is under way in this
    /// process, its release command is ended, the release fails with a
    /// [`ReleaseAccepted`], and the place is freed after it.
    fn free(&self, name: &str) -> Result<()>;

    /// Release the place `name`, whose working copy is gone, from what
    /// sluice itself holds for it: the release command its last run stored,
    /// run once with the environment and ports stored with it, in the
    /// place's scratch directory, entering no toolchain and reading no
    /// policy; then free it as [`Checkout::free`] does, whatever the command
    /// did. A place whose gone release has started once is freed with
    /// nothing run, so the command never runs twice. Only a failure to free
    /// is an error; the command's failure is in what is returned.
    fn release_gone(&self, name: &str) -> Result<GoneRelease>;

    /// Remove every scratch directory of the repository that no place's record
    /// names, under the repository's own directory in the user's and under its
    /// former root, and return the paths removed; another repository's scratch
    /// is never weighed. A directory a record names is left, an older record's,
    /// which names its scratch by the place's name, among them; so is one made
    /// while the removal runs, since a place's record names its scratch before
    /// the directory is made. A directory removed meanwhile is no error.
    fn remove_unnamed_scratch(&self) -> Result<Vec<PathBuf>>;

    /// Every candidate's place this host made and has not released, by
    /// name: what a returning host releases before it claims again.
    fn made(&self) -> Result<Vec<String>>;

    /// A session's own place, `worktree`, taken as found for a session
    /// run held to `branch`'s policy: its ports, held from its first run
    /// until its release and the same on every run, and a scratch
    /// directory kept across its runs. Nothing of the worktree is
    /// written, moved or removed. Its name begins `session/`, so it is
    /// never a candidate's. `at` is when the run starts, kept as the
    /// place's last run; the result of the run before is dropped, so a
    /// run that never ends shows none.
    fn adopt(&self, worktree: &str, branch: &str, checkout: &Settings, at: &str) -> Result<Place>;

    /// The session's place sluice equips for `worktree`, if any.
    fn adopted(&self, worktree: &str) -> Result<Option<Adopted>>;

    /// Release the session's place `name` at its session's or driver's
    /// asking: end every run in it, run the release command once, as
    /// `policy` states it or, given none, as its last run carried it,
    /// remove its scratch directory and let its ports go. The worktree is
    /// left as it is. A release that fails keeps the place with what
    /// failed, held: no round releases it.
    ///
    /// A name with no record, given a policy, whose folder is the
    /// repository's main worktree or a linked worktree git lists, detached
    /// or not, is released all the same, by the path a held place's
    /// release takes: a record and a scratch of the release's own, no
    /// ports, the policy's release command run, and the record and scratch
    /// let go once it ends, whether it passed or failed, so nothing is
    /// kept for the worktree. Given no policy, or a folder that is no
    /// worktree of the repository, such a name has nothing to release.
    ///
    /// One release of a session's place at a time, a
    /// [`Checkout::release_gone`] of it among them: another is refused at
    /// once with a [`ReleaseUnderWay`], and changes nothing. A
    /// [`Checkout::free`] ends the one under way.
    fn release_session(&self, name: &str, policy: Option<&ReleasePolicy>) -> Result<Released>;

    /// Every session's place the repository holds, each with whether its
    /// worktree still exists and how its last run ended.
    fn session_places(&self) -> Result<Vec<SessionPlace>>;

    /// Keep `last` as how the session's place `name`'s last run ended,
    /// replacing any, until the place's release. Nothing for a place
    /// already released, whose record a release never sees written again;
    /// an error for a candidate's or a preview's place.
    fn ran(&self, name: &str, last: &LastResult) -> Result<()>;

    /// Keep `check` as the early check's last finding of the session's
    /// place `name`, replacing any; `None` keeps none. Nothing for a place
    /// already released, whose record a release never sees written again;
    /// an error for a candidate's or a preview's place.
    fn checked(&self, name: &str, check: Option<&BaseCheck>) -> Result<()>;

    /// Every worktree of the repository that has a branch checked out,
    /// with the branch and the revision it holds; a detached worktree is
    /// left out. A read: nothing is written, moved or released.
    fn checked_out(&self) -> Result<Vec<CheckedOut>>;

    /// A preview named `name` holding exactly `rev`, made as a candidate's
    /// place is, with its caches and ports, and a name for each port; each of
    /// `addresses` filled in with the names and ports. Its record keeps
    /// `drive`, the drive its caller named, and an id made with it; for
    /// `asked`, the cloud's ask, the ask's id in place of one it makes and
    /// the ask's lease. An address that names a port `checkout` does not
    /// list is refused before anything is made. A preview of that name that
    /// exists already is given back as it is, its drive, its id and its
    /// lease included.
    #[allow(clippy::too_many_arguments)]
    fn preview(
        &self,
        name: &str,
        rev: &Rev,
        branch: &str,
        drive: Option<&str>,
        asked: Option<&Asked>,
        checkout: &Settings,
        addresses: &BTreeMap<String, String>,
        at: &str,
    ) -> Result<(Place, PreviewPlace)>;

    /// The preview `name`'s command has started as `run`.
    fn preview_run(&self, name: &str, run: &RunHandle) -> Result<()>;

    /// Keep `at` as when the preview `name` was first read up, once:
    /// `true` where this kept it, `false` where its record holds an up
    /// already. An error for a name that is no preview's.
    fn preview_up(&self, name: &str, at: &str) -> Result<bool>;

    /// Every preview the repository holds.
    fn previews(&self) -> Result<Vec<PreviewPlace>>;

    /// Note on the record of the preview `name` why it ends, before anything
    /// of it is let go; or with none, that it does not. A preview that is let
    /// go with an end noted leaves its record among
    /// [`Checkout::ended_previews`]. An end that somebody asks for lets a held
    /// release go on. Nothing where there is no such preview.
    fn note_end(&self, name: &str, end: Option<PreviewEnd>) -> Result<()>;

    /// The record of each preview that ended, as it was with its end noted,
    /// until [`Checkout::forget_ended`]. It holds nothing, and is no preview
    /// of [`Checkout::previews`].
    fn ended_previews(&self) -> Result<Vec<PreviewPlace>>;

    /// Remove the record of the ended preview of the id `id`.
    fn forget_ended(&self, id: &str) -> Result<()>;

    /// Whether a record of a preview, standing or ended, says what no event
    /// says yet. A seam that writes no events owes none.
    fn owes_events(&self) -> Result<bool> {
        Ok(false)
    }

    /// Write each event that [`Checkout::owes_events`] finds missing.
    fn write_events(&self) -> Result<()> {
        Ok(())
    }

    /// Release the preview `name`: its command's run ended, the release
    /// command run, its checkout removed, its ports and names let go. Where
    /// `end` says that its command failed, a record of it is kept, holding
    /// nothing, with what its command printed. `false` when there is no such preview. A release
    /// that fails keeps the preview with what failed, and holds it once it
    /// has been tried more than `retries` times, the bound the core read
    /// for its branch.
    fn release_preview(&self, name: &str, end: PreviewEnd, retries: u32) -> Result<bool>;
}

// ---------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------

/// One value of a policy table the core passes to a profile without
/// reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setting {
    Text(String),
    List(Vec<String>),
    /// An array of tables in a profile's table, such as `[[tests.service]]`,
    /// or one table, such as a pool's `github = { workflow = "…" }`.
    Tables(Vec<Settings>),
}

/// A policy table as the core passes it to a profile: the profile's own
/// settings, read from the branch's revision and given no meaning by the core.
pub type Settings = BTreeMap<String, Setting>;

/// How far a run may reach over the network, as a branch's policy states
/// it (`[executor] network = false | "localhost" | true`) and as an
/// executor held it. Read from `false` and `true` as well as by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Network {
    /// No connection at all, local sockets included.
    Denied,
    /// Only localhost (127.0.0.1 and ::1): a check may start a server
    /// there and reach it, and reach nothing else.
    Localhost,
    /// Anywhere.
    Allowed,
}

impl<'de> Deserialize<'de> for Network {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Form {
            Flag(bool),
            Word(String),
        }
        match Form::deserialize(d)? {
            Form::Flag(false) => Ok(Network::Denied),
            Form::Flag(true) => Ok(Network::Allowed),
            Form::Word(w) => match w.as_str() {
                "denied" => Ok(Network::Denied),
                "localhost" => Ok(Network::Localhost),
                "allowed" => Ok(Network::Allowed),
                _ => Err(serde::de::Error::custom(format!(
                    "network = {w:?}: one of false, \"localhost\" or true"
                ))),
            },
        }
    }
}

/// What a run may use and reach, as the branch's policy states it. The
/// cores each run is given are the instance's, not the policy's, so
/// they are the check seam's own.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Limits {
    /// The executor the policy names; `None` names none, so any executor
    /// that can hold the other limits runs it.
    pub executor: Option<String>,
    /// The most memory the run may use, in bytes.
    pub memory: Option<u64>,
    /// How far the run may reach over the network; `None` states nothing.
    pub network: Option<Network>,
    /// Whether the run may reach the host's container engine. A container
    /// it starts may mount any path, so such a run is never confined.
    pub docker: bool,
}

/// What an executor held a run to, recorded with every result it
/// observed, so a gate reads confinement from the record and never from
/// the policy (`a-run-is-recorded-with-what-its-executor-enforced`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enforced {
    /// The executor profile: `open`, `sandbox` or `container`.
    pub kind: String,
    /// No session could reach the run's place or what it wrote.
    pub confined: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processors: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<u64>,
    /// The network the executor held the run to; `None` when it held it
    /// to nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    /// The run could reach the host's container engine.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub docker: bool,
    /// What the executor let the run reach, as one string a key's results
    /// are weighed under. The sandbox's is `sb2:` and a digest of the
    /// profile it wrote with every path named by its role and each host
    /// cache by its path under `~/`, so places and hosts given one profile
    /// give one grant, and a run given another cache or socket another;
    /// an `sb1:` grant, recorded before caches were named, is kept as it
    /// is. The open executor's is `open:1`. sluice's version is no part
    /// of it. `None` on a line recorded before the grant, which is weighed
    /// only with others that carry none
    /// (`a-keys-results-are-weighed-only-under-one-grant`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<String>,
}

/// What the core asks the check seam to run on one candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRequest {
    pub place: Place,
    /// The candidate revision the place holds.
    pub revision: Rev,
    /// The checks the branch's gate requires, as the policy names them.
    pub required: Vec<String>,
    /// The branch's revision the candidate's affected checks are taken
    /// against; `None` when that revision is covered by no verdict, so
    /// every required check is affected.
    pub since: Option<Rev>,
    /// The tasks of its checks that run whether or not anything since
    /// `since` affects them; empty where `since` is `None`.
    pub always: Vec<String>,
    /// The paths a worktree holds beyond `revision`, its uncommitted and
    /// untracked files, which count among what the run changed since
    /// `since`. Empty for a checkout sluice made, which holds nothing beyond
    /// its revision.
    pub beyond: Vec<String>,
    /// The time limit the branch's policy states.
    pub limit: Option<Duration>,
    /// The memory and network the branch's policy states, and the
    /// executor it names.
    pub limits: Limits,
    /// The policy's `[tests]` table: which runner, and its settings.
    pub tests: Settings,
    /// A command the run runs in place of the runner's checks, its
    /// working copy equipped by the runner `tests` names.
    pub command: Option<String>,
    /// Whether a result may be answered from the task runner's cache. A
    /// replay supplies outputs and decides nothing: it counts only through
    /// a trusted pass recorded for its key, and a run whose replays none
    /// proved runs again without it.
    pub replay: bool,
    /// What the settings check asks of the tree's own list of tasks, read in
    /// the run's checkout before any task is planned or started; `None` for
    /// a run that is no combination's.
    pub listing: Option<Listing>,
    /// The system the run is for, by the policy's name; `None` when the
    /// gate names none, or the policy no systems.
    pub system: Option<String>,
    /// Whether the run's results are signed, so that the files of its checks
    /// are signed too and may be pushed: the runner of a run that makes files
    /// keeps them in the checkout alone.
    pub signed: bool,
}

/// A run started on a pool: one job, on the runner its system names,
/// whose start is its claim. The pool's kind and settings are the
/// policy's `[pools.<name>]` table, which the core does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub pool: String,
    pub kind: (String, Setting),
    /// The identity of the signer its jobs sign as: where a forge's job
    /// runs from.
    pub signer: (String, Setting),
    pub runner: String,
    /// The git remote the branch lives on, which the pool's jobs fetch from.
    pub remote: Option<String>,
    pub branch: String,
    /// The branch's revision whose policy and gate decide the run.
    pub base: Rev,
    /// The combination, by its id, whose ref the pool's jobs fetch; `None`
    /// for a revision that the branch holds already.
    pub candidate: Option<String>,
    /// The commit the checks run on.
    pub combination: Rev,
    /// The run's checks, as the gate names them.
    pub checks: Vec<String>,
    /// The revision that the affected checks are taken against; `None` runs
    /// every one.
    pub since: Option<Rev>,
    /// The tasks of its checks that run whether or not anything since
    /// `since` affects them.
    pub always: Vec<String>,
    pub system: Option<String>,
    /// Whether every check runs, with no result replayed.
    pub no_replay: bool,
    /// The claim the job runs under: the host its results are reported as.
    pub claim: String,
}

/// The operating system and processor architecture an executor runs on,
/// as the toolchain names them: `linux`, `macos`; `x86_64`, `aarch64`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Platform {
    pub os: String,
    pub arch: String,
}

/// A run in progress, as the check seam names it. The core keeps it in
/// the records and asks after it in a later step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunHandle(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Pass,
    Fail,
}

/// Whether an outcome was observed in this run or answered from an earlier
/// one (`an-outcome-is-observed-and-a-replay-says-it-is-one`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Observed by an executor on `host`.
    Ran { host: String },
    /// Read from an earlier run; never an observation.
    Replayed { from_run_at: Option<String> },
}

/// One check's result in a run: its key, as the term `key` has it, is
/// `(task, hash)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskResult {
    pub task: String,
    pub hash: String,
    pub outcome: Outcome,
    pub source: Source,
    /// How long the runner says the task took, in milliseconds; a
    /// replay's is what restoring it took. Shown, never read as an
    /// outcome, a replay or a flake.
    pub took_ms: Option<u64>,
    /// How many times the runner tried it.
    pub attempts: Option<u32>,
    /// What the task's test report says of its tests, where the task
    /// declares one and it was read in this run; `None` where it has none,
    /// and for every replay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<TaskTests>,
    /// What its processes measured while it ran, or why they were not;
    /// nothing for a replay.
    #[serde(flatten)]
    pub figures: CheckFigures,
}

/// What a check's processes measured while it ran: their CPU time and
/// their peak memory, or why it has neither. Shown, and never read by a
/// round, a start, the room, a claim, a gate, a verdict, a blame or a
/// replay: a run's cost is what its policy declares
/// (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckFigures {
    /// Its processes' CPU time, with that of the children they waited
    /// for, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_ms: Option<u64>,
    /// The most resident memory its processes held at once, in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_memory: Option<u64>,
    /// Why it has no figures, where they are absent for a reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmeasured: Option<String>,
    /// Where it has no figures because its host hid its processes'
    /// environments, the run's CPU time, every process of the run counted,
    /// in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_cpu_ms: Option<u64>,
    /// Where it has no figures because its host hid its processes'
    /// environments, the run's peak memory, every process of the run
    /// counted, in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_peak_memory: Option<u64>,
}

/// What a task's JUnit report says of its tests: the one thing sluice reads
/// inside a task, for the quarantine of a flaky test
/// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
/// A test is named `<classname>::<name>`, or `<name>` where it has no
/// class. A skipped test is in no list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskTests {
    /// The report was read.
    Read {
        /// Each test that failed every try.
        failed: Vec<String>,
        /// Each test that failed and then passed on a retry.
        flaky: Vec<String>,
        /// Each test that passed on its first try.
        passed: Vec<String>,
    },
    /// The report could not be read, with why; it names no test.
    Unread { why: String },
}

/// What a runner says of a whole run beyond its results. Recorded with the
/// run's result and shown; nothing reads a verdict from it
/// (`a-runners-own-figures-are-shown-and-never-read`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunDetail {
    /// How long the run took, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    /// How long the runner estimates it would have taken with nothing
    /// replayed, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate_ms: Option<u64>,
    /// The files the runner took as changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
}

impl RunDetail {
    /// The time the runner estimates the run saved, never below zero.
    pub fn saved_ms(&self) -> Option<u64> {
        Some(self.estimate_ms?.saturating_sub(self.took_ms?))
    }

    pub fn is_empty(&self) -> bool {
        self == &RunDetail::default()
    }
}

/// A check a run did not judge: its program could not be started, or it
/// exited as the policy's `not_run` names. It has no outcome: no result
/// under its key, and it is run again
/// (`a-check-the-run-did-not-judge-has-no-outcome`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotRun {
    pub task: String,
    /// Why, for the person told of it.
    pub reason: String,
    /// For a pass the run kept no proof of, the key of the task runner's
    /// record that is missing, the task's own or, as its reason names, a
    /// task's it depends on. Set only where the check profile names one;
    /// the reason carries no key, so its cause is logged once for each host
    /// and reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The file that the check's key names and that the combination's tree
    /// does not hold, where that is why. It holds the branch and blames no
    /// one (`a-key-the-tree-does-not-bear-out-holds-the-branch`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// What a finished run's place proves of it. `proven` holds the tasks
/// whose keys the candidate's tree bears out, its checks and the tasks a
/// check was failed by alike. `unkept` holds each ran check that passed
/// whose proof the run kept none of, with why: it has no outcome, never a
/// fail. `unkept_replays` holds each replayed check whose proof the run
/// kept none of, with why: it is a replay as any other, and what stands for
/// it is read from the signed results. A task in no list is no pass.
/// `refused` holds, with why,
/// each ran task the check profile read a record of and found its key not
/// borne out by the tree for any cause but a missing record: it is in
/// neither other list, and the submission blamed for it says why.
/// `makes_files` holds each proven check whose task declares outputs, read
/// from the record that its key is the hash of; a pass of one that ran and
/// left no file is in `unkept`, not in `proven`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proof {
    pub proven: Vec<String>,
    pub makes_files: Vec<String>,
    pub unkept: Vec<NotRun>,
    pub unkept_replays: Vec<NotRun>,
    pub refused: Vec<Refused>,
}

/// A ran task whose key the candidate's tree does not bear out, for a
/// cause other than a missing record. `why` is the check profile's words
/// for it, naming the task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub task: String,
    pub key: String,
    pub why: String,
    /// The file the key names that the combination's tree does not hold, as a
    /// path of the tree, where that is why: a file the tree lacks, or holds
    /// with other content. Such a key holds the branch and blames no one (the
    /// decision `a-key-the-tree-does-not-bear-out-holds-the-branch`); any
    /// other refusal is blamed with `why`.
    pub file: Option<String>,
}

/// A required check the runner skipped because the tasks `by` it
/// depends on ran and failed; its outcome is theirs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedBy {
    pub task: String,
    pub by: Vec<String>,
}

/// What a pool's run job hands its sign job is this, as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunReport {
    pub tasks: Vec<TaskResult>,
    /// What the executor held the run to.
    pub executor: Enforced,
    /// Required checks the run was to run that it left without a result,
    /// and no task they depend on failed or could not run: skipped for
    /// another reason, never reached, or, in a run its time limit ended,
    /// cut off by it. None of them passes.
    pub missing: Vec<String>,
    /// Checks the run did not judge: in neither `tasks` nor `missing`.
    pub not_run: Vec<NotRun>,
    /// The result of each task a check of `failed_by` was failed by that is
    /// no check of the run, recorded under its own key as any result is;
    /// never a replay, since a runner answers no failed task from its cache.
    pub dependencies: Vec<TaskResult>,
    /// Required checks the runner skipped for a task they depend on that
    /// ran and failed, in neither `tasks`, `missing` nor `not_run`.
    pub failed_by: Vec<FailedBy>,
    /// The run hit its time limit and was ended with everything it started.
    pub timed_out: bool,
    /// What the runner says of the run.
    pub detail: Option<RunDetail>,
    /// Required checks the runner keeps out of its CI mode, so never runs
    /// (moon's `runInCI: false`); each is also in `missing`.
    pub kept_out: Vec<String>,
    /// The run's checks, and the tasks they depend on, that the runner never
    /// caches (moon's `cache: false`, the command runner's one check): a
    /// result of one counts for the commit it ran on alone
    /// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub never_cached: Vec<String>,
    /// Why the executor could not read its own report of what it refused
    /// the run, in the words of what failed; the run is read as one refused
    /// nothing. `None` where it read it, and wherever it was not asked.
    pub refusals_unread: Option<String>,
    /// What the executor reports it refused the run, in the profile's words,
    /// read after a run in which a check did not pass. It is said beside the
    /// run's fails, which stand. `None` where it refused nothing, and
    /// wherever it was not asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// What the executor reports it refused a finished run, read from its
/// own report alone, never from what a check printed, its exit or how
/// it failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusals {
    /// It refused nothing, or keeps no report of what it refuses: the open
    /// executor, and a run an older sluice started.
    None,
    /// What it refused, in the profile's words.
    Refused(String),
    /// It could not read its own report, in the words of what failed; the
    /// run is read as one refused nothing, and says so.
    Unread(String),
}

impl RunReport {
    /// A check failed on its own result, was failed by a task it depends
    /// on, or was left without a result; a check not run is none of
    /// them. Every reader of a run reads it, so none counts a check
    /// failed by a dependency as passed.
    pub fn failed(&self) -> bool {
        !self.missing.is_empty()
            || !self.failed_by.is_empty()
            || self.tasks.iter().any(|t| t.outcome == Outcome::Fail)
    }
}

/// A task a branch's gate requires that the runner keeps out of its CI
/// mode, so never runs, as the submitting worktree has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptOutTask {
    /// The task, as the runner names it.
    pub task: String,
    /// The gate's required entry that names it, as the policy writes it:
    /// the task itself, or a tag it carries.
    pub entry: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Running,
    Finished(RunReport),
    /// The run's executor stopped before reporting: no outcome.
    Lost,
}

/// Where a pool's job of a claim stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Job {
    /// No run of the pool bears the claim.
    None,
    /// Its run waits for a runner, or its run job has not started.
    Queued,
    /// Its run job runs, since its own start.
    Running { since: String },
    /// The pool took its start and started no job, for `why`, in the pool's
    /// words: a run that could not start.
    Unstarted { why: String },
    /// Its run is over: `recorded` where the host that leads the branch
    /// records its end from the signed result that the sign job left in the
    /// registry, and otherwise not, a lapsed claim, with why where the pool
    /// says, which the lapse writes in place of its own words.
    Ended { recorded: bool, why: Option<String> },
}

/// A run found started in a checkout, by the supervisor's own files:
/// its handle, and its own start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub run: RunHandle,
    pub since: String,
}

/// Where one task of a run still going has got, as its runner tells it.
/// No run and no result: no verdict, gate, blame or result reads it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskProgress {
    /// The task, as the runner names it.
    pub target: String,
    pub state: TaskState,
    /// When it started, RFC 3339, where the runner says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    /// When it ended, RFC 3339, once it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// Its exit code, once it has ended and was run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskState {
    Waiting,
    Running,
    Passed,
    Failed,
    /// Answered from the runner's cache, as the runner says.
    Replayed,
}

impl TaskState {
    /// Whether the task has ended, however.
    pub fn ended(self) -> bool {
        matches!(self, Self::Passed | Self::Failed | Self::Replayed)
    }
}

/// A combination's run that goes last on its host: it holds only takes that
/// sluice made, on a branch where nobody waits
/// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoesLast {
    /// The base whose landing it takes in.
    pub base: String,
    /// When the first landing of the base that the branch lacks was made,
    /// RFC 3339: its hour counts from here.
    pub since: String,
}

pub trait Tests {
    /// Start the required checks the candidate affects since `request.since`,
    /// in a place, as one process group under the time limit and the request's
    /// limits. A limit the executor cannot hold is an error naming it, and
    /// nothing runs (`a-run-runs-the-checks-its-candidate-affects`).
    ///
    /// The run takes `part`, its room in the host's bound that
    /// [`Tests::hold`] gave, and keeps it until it ends; a start that
    /// fails gives it back as the part is dropped. A part the host's room
    /// no longer honours is refused with [`AtBound`] and nothing runs. A
    /// start that failed at a step it can name, equipping the working
    /// copy, the runner's plan or the executor, is a [`StartFailed`]. One
    /// whose tree does not pass `request.listing` is a [`SettingsRefused`],
    /// with nothing planned or started.
    fn start(&self, request: &RunRequest, part: Part) -> Result<RunHandle>;

    /// A run's room in the host's allocation, counted and held in one step
    /// against every repository's runs, before the decision to start the
    /// run is written: `cost`, what the run's checks declare, resolved on
    /// the host's allocation and even share, held where it fits what the
    /// host's runs leave: a combination's where it is owed to no waiting
    /// session and to no repository with fewer runs under test; a
    /// session's or a preview's where it fits less the cores kept for
    /// combinations and is owed to no one. `None` where it does not: the
    /// run's wait and its cost are recorded for the host, and nothing is
    /// held. The part answers the cost it held ([`Part::cost`]), and is
    /// held until [`Tests::start`] takes it, or is dropped, which gives it
    /// back at once. The profile names its own repository to the host's
    /// room, so the core names none; the round names the branch the run is
    /// for, which the room holds it for
    /// (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).
    fn hold(&self, kind: RunKind, branch: &str, cost: &DeclaredCost) -> Result<Option<Part>>;

    /// [`Tests::hold`], for a combination's run that goes last: held only
    /// in room that no other run that waits on the host could start in, and,
    /// once the hour that `goes_last` counts is over, in each second part
    /// that frees. Its part is of the kind [`RunKind::Queue`]
    /// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
    fn hold_take(
        &self,
        branch: &str,
        goes_last: &GoesLast,
        cost: &DeclaredCost,
    ) -> Result<Option<Part>>;

    /// A started run's progress; once finished, every check's key,
    /// outcome, executor and whether it was replayed.
    fn progress(&self, run: &RunHandle) -> Result<Progress>;

    /// Whether a run was started in the checkout `place`, and its own
    /// start, read from the supervisor's own files, running nothing: the
    /// proof a reader checks before it starts one, so a start found done
    /// is not done again. `None` where none was.
    fn found(&self, place: &str) -> Result<Option<Found>>;

    /// Whether one of `clones`, the other clones of the repository on this
    /// computer, has the run or the checkout of `place` among its files. One
    /// that can not be looked at has it, since its run may go on.
    fn held_in(&self, _place: &str, _clones: &[std::path::PathBuf]) -> Result<bool> {
        Ok(false)
    }

    /// Whether `run`, which reads as lost, started under a host process
    /// before this one, and so was lost with it.
    fn lost_with_its_host(&self, _: &RunHandle) -> Result<bool> {
        Ok(false)
    }

    /// What of `limits` this host cannot meet, in words. First what its
    /// executor cannot hold, the executor kind, memory or network, as
    /// [`Tests::start`] would refuse it, which looks at nothing of the
    /// host; then whether it can keep its credentials from a run at all,
    /// which every run asks of it; then, where `limits.docker` asks for one,
    /// a container engine that answers: the places it looked and what each said. `None` when
    /// it meets them all, with no engine looked for where none is asked. It
    /// reads only what the executor can see on the host for itself, where
    /// the run would reach it, and runs nothing of the repository's.
    ///
    /// The core asks it before it claims a run, and claims none while it
    /// answers a reason; before it starts a run claimed without that
    /// look; and after a run in which a check did not pass, last of the
    /// three, once [`Tests::switched`] and [`Tests::refused`] answered
    /// nothing, so that an engine gone during the run leaves those checks
    /// with no outcome, never a fail.
    fn unmet(&self, limits: &Limits) -> Result<Option<String>>;

    /// Whether the host's system moved since `run` began, in the profile's
    /// words, else `None`. It reads only what the executor can see on the
    /// host for itself, as the run began and now, and runs nothing; a host
    /// whose system it cannot read, or a run that noted none as it began,
    /// answers `None`, read as before.
    ///
    /// The core asks it only after a run in which a check did not pass and
    /// the time limit did not end it, whatever the policy asks of the host,
    /// first of the three, before [`Tests::refused`] and the engine: where
    /// it answers, those checks have no outcome, for the reason it gives,
    /// and neither is asked.
    fn switched(&self, run: &RunHandle) -> Result<Option<String>>;

    /// What the executor reports it refused `run`, read from its own report
    /// of the run alone, never from what a check printed, its exit or how
    /// it failed. It runs nothing, so reading a run again reads the same
    /// answer (`a-refusal-is-read-from-the-executors-own-report`).
    ///
    /// The core asks it only after a run in which a check did not pass and
    /// the time limit did not end it, after [`Tests::switched`] and before
    /// it looks at the engine. What it answers decides no outcome: a fail
    /// stands, and the run says what was refused beside it, or, where it
    /// answers `Unread`, that it could not be read.
    fn refused(&self, run: &RunHandle) -> Result<Refusals>;

    /// The most checks running on the host at once, whatever
    /// repositories and branches they serve and whatever their windows.
    /// `running` counts them.
    fn bound(&self) -> Result<usize>;

    /// The system this instance's executor runs on, so a run is taken only
    /// where its system is
    /// (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
    fn platform(&self) -> Result<Platform>;

    /// Start one job on a pool for a run no standing host can take; its start
    /// is its claim (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).
    fn launch(&self, launch: &Launch) -> Result<()> {
        anyhow::bail!("no pool is bound for {}", launch.pool)
    }

    /// The branch that the workflow of a pool whose signer is `signer` runs
    /// from, or whose policy its signing build reads, for a branch of `remote`;
    /// none for a pool with neither, and where it is not known.
    fn workflow_branch(
        &self,
        _signer: &(String, Setting),
        _remote: Option<&str>,
    ) -> Option<String> {
        None
    }

    /// Why this host can ask the pool `pool` of `kind` nothing for a branch of
    /// `remote`; none where it can. Such a pool is given no run by this host.
    fn cannot_ask(&self, _kind: &str, _pool: &str, _remote: Option<&str>) -> Option<String> {
        None
    }

    /// Where the job under `claim` that pool `kind`, running each system on
    /// `runners`, was given stands, read from the pool: none of its title,
    /// queued, its run job running since its own start, or ended, with whether
    /// its run was recorded. One that ended with no record is a lapsed claim,
    /// and so is none past the sign-of-life bound since the claim.
    fn job(
        &self,
        _kind: &(String, Setting),
        _runners: &BTreeMap<String, String>,
        _claim: &str,
        _remote: Option<&str>,
    ) -> Result<Job> {
        Ok(Job::None)
    }

    /// Ask a pool to advance `branch`, when work is written that no live
    /// instance will take. A wake that is lost loses nothing.
    fn wake(&self, _kind: &(String, Setting), _branch: &str, _remote: Option<&str>) -> Result<()> {
        Ok(())
    }

    /// The checks running on this host, by kind, every repository's,
    /// each counting against the bound. A running check is the host's,
    /// never a branch's, so the check seam counts it beside the bound
    /// and the records never hold the count.
    fn running(&self) -> Result<Running>;

    /// This host's room as its count holds it: the gate's allocation, the
    /// cores and memory the checks running on it and the parts held hold,
    /// every repository's of both kinds, and its even share. What a lead
    /// reads of its own room, and what its sign of life carries.
    fn host_room(&self) -> Result<HostRoom>;

    /// What a finished run's place proves of it, read while its place still
    /// exists, running nothing, in one walk of what the run kept. `proven`
    /// names the tasks whose keys the candidate's tree bears out, its
    /// checks and the tasks a check was failed by alike; a signer signs
    /// only these, so no check signs a pass under a key it does not hold.
    /// `unkept` names each ran check that passed whose proof the run kept
    /// none of, with why read from that fact, in the profile's words: it
    /// has no outcome. `unkept_replays` names each replayed check it kept
    /// none of alike. A fail and a task a check was failed by are in neither,
    /// and a task in no list is no pass.
    fn proven(&self, run: &RunHandle, report: &RunReport) -> Result<Proof>;

    /// Keep in `dir` what proves the keys of `report`, run `run`'s, in the
    /// profile's own form, as a pool's run job hands it to its sign job,
    /// which holds the run's place nowhere; nothing is recorded. A profile
    /// whose keys need no proof keeps nothing.
    fn keep_proof(&self, _run: &RunHandle, _report: &RunReport, _dir: &Path) -> Result<()> {
        Ok(())
    }

    /// Keep in `dir` the files that the checks of `report`, run `run`'s,
    /// made, each check that ran and passed, each file named by its check's
    /// key, alone or followed by `.` and an ending, as a pool's run job hands
    /// them to its sign job, which pushes them
    /// (`a-run-ends-with-the-push-of-its-cache-entries@62a8b66bb680`). A
    /// check whose task declares no outputs makes no file, whatever the
    /// runner archives of it, and a profile whose runner makes no such file
    /// keeps nothing. Each check whose files are there and cannot be taken is
    /// answered with why, and has no outcome.
    fn keep_files(
        &self,
        _run: &RunHandle,
        _report: &RunReport,
        _dir: &Path,
    ) -> Result<Vec<NotRun>> {
        Ok(Vec::new())
    }

    /// The files that the checks of `report`, run `run`'s, made, by each
    /// check's key, as [`Tests::keep_files`] names them, each with the
    /// SHA-256 of its bytes. Nothing is copied.
    fn files(
        &self,
        _run: &RunHandle,
        _report: &RunReport,
    ) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
        Ok(BTreeMap::new())
    }

    /// How far the end of run `run`, finished, is, on a branch that pushes
    /// each run's files. The first ask starts it, and returns at once: its
    /// files taken as [`Tests::keep_files`] takes them, its results signed
    /// and each file named in them, and the push run once. Each later ask
    /// reads how far that is. An end that this host stopped at is done from
    /// its start again, since the signature that it made is on no record. An
    /// error is a [`too_large::ResultTooLarge`], or an end that could not
    /// start.
    fn end(&self, run: &RunHandle, _ending: &RunEnding<'_>) -> Result<Ending> {
        anyhow::bail!("this check profile pushes no file of {}", run.0)
    }

    /// Which keys of `report`, a pool's run job's, the tree of `revision`
    /// bears out by what the run job kept in `dir`
    /// ([`Tests::keep_proof`]), read as [`Tests::proven`] reads a run's
    /// own, the runner taken from `tests`, the policy's `[tests]` at the
    /// branch's revision, never from the run job: nothing of the
    /// combination runs. `files` is what it kept of the checks' files
    /// ([`Tests::keep_files`]), and a pass that makes files and has none
    /// there is unkept. A profile that proves nothing so handed over proves
    /// none.
    fn proven_from(
        &self,
        _dir: &Path,
        _files: &Path,
        _revision: &Rev,
        _tests: &Settings,
        _report: &RunReport,
    ) -> Result<Proof> {
        Ok(Proof::default())
    }

    /// The session runs running on this host, as `running` counts
    /// them, each with what its `sluice exec` kept of it: for a person
    /// to read, never a run or a result.
    fn session_runs(&self) -> Result<Vec<HostRun>>;

    /// What a run that has ended printed, while its directory still
    /// exists: its own output, and that of each of `tasks` that printed
    /// something of its own, only the end of a long output
    /// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`).
    /// A task of `tasks` with nothing of its own is left out, as what the
    /// run printed names it. A run whose directory is gone answers nothing,
    /// never an error.
    fn logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs>;

    /// [`Tests::logs`], each output whole: what is cleaned of secrets has to
    /// be, since a cut can leave a part of one that nothing knows it by.
    fn whole_logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs>;

    /// Where each task of a run still going has got, for a person to
    /// read; empty when the runner says nothing until the run ends.
    /// Never a result.
    fn tasks(&self, run: &RunHandle) -> Result<Vec<TaskProgress>>;

    /// Each check of a run that has ended, as its runner timed it,
    /// while the run's directory stands, for telemetry to show; nothing
    /// for a run still going. Never a result.
    fn timed(&self, run: &RunHandle) -> Result<Vec<TaskProgress>>;

    /// Which of `required`, the branch's required checks as its policy names
    /// them, the runner keeps out of its CI mode in `worktree`, by the
    /// runner's settings in `tests`: each such task with the required entry
    /// that names it. A query, run in the worktree outside any executor; it
    /// runs no check. A runner with no CI mode keeps nothing out.
    fn kept_out(
        &self,
        _worktree: &Path,
        _tests: &Settings,
        _required: &[String],
    ) -> Result<Vec<KeptOutTask>> {
        Ok(Vec::new())
    }

    /// The check's affected reading, asked outside any run: for each of
    /// `reading.pairs`, which of the required checks the change from its
    /// first revision to its second reads, in pairs' order. A change to
    /// what the runner names as its own setting (its configuration, the
    /// toolchain) reads [`Reads::Every`]. A query: it takes no place,
    /// runs no check and counts nothing against the host's bound. A
    /// runner that cannot say reads every check, so nothing it serves
    /// lands beside the chain.
    fn reads(&self, reading: &Reading) -> Result<Vec<Reads>> {
        Ok(vec![Reads::Every; reading.pairs.len()])
    }

    /// Whether the suite `tests`, the policy's `[tests]` table, names is one
    /// command, its one check whatever a gate requires, so a run of it that
    /// passed names that check. A runner with tasks answers `false`: a run
    /// of it may plan none. Read from the table alone, asking nothing of a
    /// tree or the host.
    fn one_command(&self, tests: &Settings) -> Result<bool>;

    /// The tasks each of `of.required` holds at `of.at`, by the runner's
    /// names, asked outside any run: a task is its own one task, and a tag
    /// holds each task the runner tags with it. A query, as
    /// [`Tests::reads`] is: it takes no place, runs no check and counts
    /// nothing against the host's bound. A runner that cannot say gives
    /// each check as its own one task. An ask for what a run runs
    /// ([`TasksOf::run_alone`]) reads a name no task has as none.
    fn tasks_of(&self, of: &TasksOf) -> Result<BTreeMap<String, TasksHeld>> {
        Ok(of
            .required
            .iter()
            .map(|c| (c.clone(), TasksHeld::itself(c)))
            .collect())
    }

    /// What sluice refuses of the workflows of the tree `of.tree`: what a
    /// round relies on and cannot read, and each rule of a release they
    /// break, but for what has landed already, as `of` gives it. It needs no checkout, runner, key or network. A profile that
    /// relies on no file of the tree refuses nothing.
    fn workflows(&self, _of: &WorkflowsOf) -> Result<Vec<SettingsRefusal>> {
        Ok(Vec::new())
    }

    /// Which of `listing.entries` no task gives at the revision `at`, by the
    /// runner's own list of the tasks there. A query, as [`Tests::tasks_of`]
    /// is: it takes no place, runs no check and counts nothing against the
    /// host's bound. An error is a runner that could not be started, which
    /// says nothing of the tree.
    fn listed(&self, _at: &Rev, _listing: &Listing) -> Result<Listed> {
        Ok(Listed::NotAsked)
    }

    /// [`Tests::listed`], in `worktree` as it stands, as
    /// [`Tests::kept_out`] asks there.
    fn listed_in(&self, _worktree: &Path, _listing: &Listing) -> Result<Listed> {
        Ok(Listed::NotAsked)
    }

    /// Equip `equip.working_copy` by the runner `equip.tests` names,
    /// through `equip.through`, as the check profile equips every working
    /// copy before it runs anything there: each step run outside any
    /// executor, with a run's environment, and the sequence stopped at
    /// the first that fails. It takes no place, admits nothing against
    /// the host's bound, and keeps nothing once it answers. A step that
    /// failed is answered as a step, the last of [`Equipped`]'s, never as
    /// an `Err`, which is sluice's own failure. A check profile with
    /// nothing to equip answers no steps.
    fn equip(&self, _equip: &Equip) -> Result<Equipped> {
        Ok(Equipped::default())
    }
}

/// What ends a run on a branch that pushes each run's files
/// (`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`).
pub struct RunEnding<'a> {
    pub branch: &'a str,
    /// The run's report, whose passes made the files.
    pub report: &'a RunReport,
    /// The results to sign, one JSON document per line, none of which names
    /// a file yet.
    pub lines: &'a [u8],
    /// The policy's push, as written.
    pub push: &'a str,
    /// Makes the checkout of the branch's current revision that the push
    /// runs in. Asked once, as the end starts.
    pub checkout: &'a dyn Fn() -> Result<Place>,
}

/// How far the end of a run is ([`Tests::end`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Its files are being taken, signed or pushed.
    Going,
    /// Its files are pushed, with these signed results, of which the first
    /// names them.
    Pushed(Vec<SignedRun>),
    /// The push failed, in its words, and nothing is signed.
    Failed(String),
}

/// How far a working copy is equipped. A working copy sluice only reads
/// in, to ask the runner a question, is equipped through `Reading`; one
/// a check or a command runs in, through `Running`, which holds every
/// step of `Reading` and then the runner's setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Through {
    /// Up to the runner's version check.
    Reading,
    /// Through the runner's setup.
    Running,
}

/// What [`Tests::equip`] is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equip {
    /// The working copy equipped: the top of its worktree.
    pub working_copy: PathBuf,
    /// The policy's `[tests]` table, whose toolchain and runner equip it.
    pub tests: Settings,
    /// How far it is equipped.
    pub through: Through,
    /// The network the branch's policy lets its runs reach, its
    /// `[executor] network`; `None` where it names none.
    pub network: Option<Network>,
}

/// One step of equipping a working copy, as it ran.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EquipStep {
    /// The step's name, as sluice runs it: `toolchain`, or the runner's.
    pub step: String,
    /// Whether it passed.
    pub passed: bool,
    /// What it printed, its output then its error stream; for one that
    /// failed, sluice's reason before them.
    pub words: String,
}

/// The steps an equip ran, in order; the last failed where any did, and
/// none ran after it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Equipped {
    /// Each step run.
    pub steps: Vec<EquipStep>,
}

impl Equipped {
    /// The step that failed, where one did.
    pub fn failed(&self) -> Option<&EquipStep> {
        self.steps.iter().find(|s| !s.passed)
    }
}

/// What the core asks of the check's affected reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    /// The checks the branch's gate requires, as the policy names them,
    /// read at the branch's current revision.
    pub required: Vec<String>,
    /// The policy's `[tests]` table at the branch's current revision.
    pub tests: Settings,
    /// Each change asked of: from a revision to that revision extended
    /// by the work.
    pub pairs: Vec<(Rev, Rev)>,
    /// What the settings check asks of the list of tasks at the first
    /// pair's second revision, read in the same checkout; a tree that does
    /// not pass fails the reading with [`SettingsRefused`].
    pub listing: Option<Listing>,
}

/// What the settings check asks of a tree's own list of tasks: the entries
/// each gate of its policy requires, and the policy's `[tests]` table, whose
/// runner lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<String>,
    pub tests: Settings,
}

/// What a tree's own list of tasks says of a [`Listing`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listed {
    /// The runner listed the tasks; these entries, in the order asked, no
    /// task of them gives.
    Given { missing: Vec<String> },
    /// The runner ran and refused to list them, in its words.
    Refused(String),
    /// The runner names no checks, so it was not asked: one command.
    NotAsked,
}

impl Listed {
    /// Why the tree does not pass, or `None` where it does.
    pub fn refused(self) -> Option<SettingsRefused> {
        match self {
            Listed::Given { missing } if !missing.is_empty() => {
                Some(SettingsRefused::Missing(missing))
            }
            Listed::Refused(words) => Some(SettingsRefused::Refused(words)),
            Listed::Given { .. } | Listed::NotAsked => None,
        }
    }
}

/// A pool of a tree's policy, as [`Tests::workflows`] is asked of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolRead {
    /// Its name, in `[pools.<name>]`.
    pub name: String,
    /// Its kind and settings, as [`Launch::kind`] gives them.
    pub kind: (String, Setting),
    /// The runner it names for each system, by the system's name.
    pub runners: BTreeMap<String, String>,
}

/// What [`Tests::workflows`] is asked: the tree, beside what has landed
/// where it is to land.
#[derive(Clone)]
pub struct WorkflowsOf<'a> {
    pub tree: TreeRead<'a>,
    /// The branch's own current revision, where it has one.
    pub own: Option<TreeRead<'a>>,
    /// The branch's own revision that a submitted head was cut from.
    pub cut_from: Option<TreeRead<'a>>,
    /// That of the branch it follows, where the host can read it.
    pub followed: Option<TreeRead<'a>>,
}

impl<'a> WorkflowsOf<'a> {
    /// The landed trees of the branch's own: its current one, then the one
    /// a submitted head was cut from.
    pub fn branchs_own(&self) -> impl Iterator<Item = &TreeRead<'a>> {
        self.own.iter().chain(&self.cut_from)
    }

    /// What has landed: the branch's own trees, then the followed branch's.
    pub fn landed(&self) -> impl Iterator<Item = &TreeRead<'a>> {
        self.branchs_own().chain(&self.followed)
    }
}

/// A tree and the pools of its policy: none where it holds no policy, or
/// one sluice cannot read.
#[derive(Clone)]
pub struct TreeRead<'a> {
    pub pools: Vec<PoolRead>,
    pub tree: &'a dyn Tree,
}

/// A tree whose settings are read, by its files alone. An error is a tree
/// that could not be read, which says nothing of what it holds.
pub trait Tree {
    /// The file at `path`, or `None` where the tree lacks it.
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>>;
}

/// What [`Tests::tasks_of`] is asked: checks, as a policy names them, and
/// the policy's `[tests]` table, at the revision `at`, where the runner
/// reads its tasks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TasksOf {
    pub required: Vec<String>,
    pub tests: Settings,
    pub at: Rev,
    /// Only what a run of the checks would run is wanted: a name that no
    /// task has holds none, and a task the runner keeps out of its CI mode
    /// is told apart. Where it is not set, a plain name is its own one task
    /// and a tag holds every task tagged with it.
    pub run_alone: bool,
}

/// The tasks a check holds at a revision ([`Tests::tasks_of`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TasksHeld {
    pub tasks: Vec<String>,
    /// The tasks it names that the runner keeps out of its CI mode, which
    /// no run runs; empty unless the ask was for what a run runs alone.
    pub kept_out: Vec<String>,
    /// The tasks among `tasks` that declare outputs, so that a pass of one
    /// makes files, whatever the runner archives of the others. A runner
    /// that lists no outputs names none.
    pub makes_files: Vec<String>,
}

impl TasksHeld {
    /// `check` as its own one task, which makes no file.
    pub fn itself(check: &str) -> TasksHeld {
        TasksHeld {
            tasks: vec![check.to_string()],
            kept_out: Vec::new(),
            makes_files: Vec::new(),
        }
    }
}

/// Which required checks one change reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reads {
    /// These, by the runner's names; none when empty.
    Checks(Vec<String>),
    /// Every required check: the runner cannot narrow this change.
    Every,
}

impl Reads {
    /// Whether no required check reads the change.
    pub fn none(&self) -> bool {
        matches!(self, Reads::Checks(c) if c.is_empty())
    }
}

/// The checks running on the host, every repository's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Running {
    /// Submissions' runs: combinations under test.
    pub queue: usize,
    /// Session runs (`sluice exec`), previews' commands and checks asked
    /// for at a landed revision: every run but a combination's.
    pub sessions: usize,
}

impl Running {
    /// Every check running on the host.
    pub fn total(&self) -> usize {
        self.queue + self.sessions
    }
}

/// Cores and memory: what a run counts against a host's allocation, and
/// the allocation itself, the cores and memory the gate may use on the
/// host (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).
/// Memory is in bytes, and none where a check declares none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cost {
    pub cores: usize,
    #[serde(default)]
    pub memory: u64,
}

impl Cost {
    /// Whether this cost fits in `room`, in cores and in memory.
    pub fn fits(&self, room: &Cost) -> bool {
        self.cores <= room.cores && self.memory <= room.memory
    }

    /// This cost and `other` together.
    pub fn plus(&self, other: &Cost) -> Cost {
        Cost {
            cores: self.cores.saturating_add(other.cores),
            memory: self.memory.saturating_add(other.memory),
        }
    }

    /// What is left of this once `other` is taken, none below nothing.
    pub fn less(&self, other: &Cost) -> Cost {
        Cost {
            cores: self.cores.saturating_sub(other.cores),
            memory: self.memory.saturating_sub(other.memory),
        }
    }
}

/// A host's room: the gate's allocation, the cores and memory its runs
/// hold, and its even share, the cores a check with no declared cost
/// takes there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostRoom {
    pub allocation: Cost,
    pub holds: Cost,
    pub share: usize,
    /// Of `holds`, what the submissions' runs hold, every repository's.
    #[serde(default)]
    pub queue: Cost,
    /// Of `holds`, what the session runs, previews' commands and checks
    /// asked for at a landed revision hold.
    #[serde(default)]
    pub sessions: Cost,
    /// Whether the host is drained: it starts no run
    /// (`a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`).
    #[serde(default)]
    pub drained: bool,
}

impl HostRoom {
    /// What the allocation leaves free: nothing while the host is drained.
    pub fn free(&self) -> Cost {
        if self.drained {
            return Cost::default();
        }
        self.allocation.less(&self.holds)
    }
}

/// The part of a run's cost its policy declares, worked out from its
/// checks as the run holds them: the largest cores and the largest memory
/// the policy's `[costs]` give them, and whether a check of the run takes
/// no declared cost, and so the even share of whichever host holds it. A
/// host resolves it to a [`Cost`] on its own allocation
/// (`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`). Its default, a
/// run that declares nothing, takes the even share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeclaredCost {
    /// The largest cores a check of the run declares; 0 where none does.
    pub cores: usize,
    /// The largest memory a check of the run declares, in bytes.
    #[serde(default)]
    pub memory: u64,
    /// Whether a check of the run declares no cost.
    pub undeclared: bool,
}

impl DeclaredCost {
    /// A run none of whose checks declares a cost: the even share.
    pub const EVEN_SHARE: DeclaredCost = DeclaredCost {
        cores: 0,
        memory: 0,
        undeclared: true,
    };
}

impl Default for DeclaredCost {
    fn default() -> DeclaredCost {
        DeclaredCost::EVEN_SHARE
    }
}

/// What a part of the host's bound is held for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunKind {
    /// A submission's combination.
    Queue,
    /// A session's run (`sluice exec`) or a preview's command.
    Session,
    /// A check asked for at a landed revision, which takes only the room
    /// that the queue and the sessions leave
    /// (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
    Asked,
}

/// A run's room in the host's bound, held from the count that chose it to
/// its start. It is opaque to the core: the check profile that held it
/// reads what it holds back when the run starts. Dropped unstarted, by a
/// start that failed, a decision whose write was refused or a round that
/// stopped, it gives its room back at once, whatever it holds doing so as
/// it drops.
pub struct Part {
    kind: RunKind,
    cost: Cost,
    held: Box<dyn std::any::Any + Send>,
}

impl Part {
    /// A part of `kind` holding `cost` of the host's allocation, holding
    /// `held`, whose drop gives the room back.
    pub fn new(kind: RunKind, cost: Cost, held: impl std::any::Any + Send) -> Part {
        Part {
            kind,
            cost,
            held: Box::new(held),
        }
    }

    pub fn kind(&self) -> RunKind {
        self.kind
    }

    /// The cores and memory the part holds: what its run is given.
    pub fn cost(&self) -> Cost {
        self.cost
    }

    /// What the part holds, as the profile that held it made it; the part
    /// back where it holds something else.
    pub fn take<T: 'static>(self) -> std::result::Result<T, Part> {
        match self.held.downcast::<T>() {
            Ok(held) => Ok(*held),
            Err(held) => Err(Part {
                kind: self.kind,
                cost: self.cost,
                held,
            }),
        }
    }
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Part")
            .field("kind", &self.kind)
            .field("cost", &self.cost)
            .finish()
    }
}

/// A start refused because the host's count of running checks has
/// reached its bound; nothing of the run ran. The core finds it by
/// downcasting `start`'s error, and the run waits for a later round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtBound;

impl fmt::Display for AtBound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the host is at its bound")
    }
}

impl std::error::Error for AtBound {}

/// An address of `[preview] addresses` names a port that `[checkout]
/// ports` does not list: the preview is refused before anything is made.
/// The core finds it by downcasting `preview`'s error; its words name the
/// address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnlistedPort(pub String);

impl fmt::Display for UnlistedPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UnlistedPort {}

/// A session run going on the host, as the host's state keeps it beside
/// its count. It decides nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostRun {
    /// The session's place, as its canonical path.
    pub worktree: String,
    /// The branch whose policy the run is held to.
    pub branch: String,
    /// When it started, RFC 3339.
    pub started: String,
    /// The command of a run of a command; `None` for a run of the checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Where each task has got, as its runner says; empty when it says
    /// nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<TaskProgress>,
}

/// What one task printed in a run, or where it is kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskLog {
    pub task: String,
    /// The output itself, from the check seam; where it is kept, from the
    /// records seam.
    pub text: String,
}

/// What a run printed, or where it is kept
/// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`):
/// the run's own output beside each task's. A failed task with nothing of
/// its own is named by the run's output, never given a copy of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunLogs {
    /// The end of the run's own output, at most `LOG_LIMIT`, from the check
    /// seam; where it is kept, from the records seam. `None` where the
    /// run's directory was gone before it was read.
    pub run: Option<String>,
    /// Only the tasks that printed something of their own.
    pub tasks: Vec<TaskLog>,
}

/// How many failed candidates of a branch keep their logs.
pub const KEPT_LOGS: usize = 20;

/// What kind of run the name `under`, by which its output is kept, is of:
/// the letter before its number, `c` for a combination and `a` for a check
/// asked for at a landed revision. Each kind keeps its own [`KEPT_LOGS`],
/// so no ask drops a combination's.
pub fn log_kind(under: &str) -> Option<char> {
    under.chars().next().filter(char::is_ascii_alphabetic)
}

/// The file a failed run's own output is kept as, beside each task's
/// `<task>.log`, a name no task's can take.
pub const RUN_LOG: &str = "run.out";

/// The most of one task's output, or of a run's, kept: its end.
pub const LOG_LIMIT: usize = 64 * 1024;

/// The end of `bytes`, at most `LOG_LIMIT` of them, as text.
pub fn log_tail(bytes: &[u8]) -> String {
    let start = bytes.len().saturating_sub(LOG_LIMIT);
    String::from_utf8_lossy(&bytes[start..]).into_owned()
}

// ---------------------------------------------------------------------------
// The branch
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Formed {
    Revision(Rev),
    /// The content contested.
    Conflict {
        paths: Vec<String>,
    },
}

/// Whether a head merges onto a revision, as [`Branch::form`] would merge
/// them, with no commit made: [`Branch::merges`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merges {
    Clean {
        /// Whether the merge changes a file of the revision merged onto.
        changes: bool,
    },
    /// The content contested.
    Conflict { paths: Vec<String> },
}

/// A commit of a branch that changed a file a worktree's head contests
/// with it: [`Branch::contesting`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestingCommit {
    /// The commit's full revision.
    pub revision: Rev,
    /// The first line of its message.
    pub subject: String,
}

/// One landing commit. Its tree is the tree of `tree_of`, the candidate that
/// was tested; its parents are `parent` and `head`
/// (`a-landing-commit-holds-the-tested-tree`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandingCommit {
    pub tree_of: Rev,
    pub parent: Rev,
    pub head: Rev,
    /// The subject and the `Sluice-*` trailers naming the entry's work,
    /// its verdict and the revision whose gate judged it.
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moved {
    Moved,
    /// Refused, the branch was elsewhere.
    Elsewhere(Option<Rev>),
    /// The forge refused the move with the branch where it was expected,
    /// in the forge's words, whole: a refusal of the move itself, never
    /// pushed again by itself.
    Refused(String),
}

/// Who leads a branch, as its lead ref on the remote names it
/// (`a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    /// The client id of the lead's own copy of the store.
    pub client: String,
    /// The lead's host, by the name that its peers know it by.
    pub host: String,
    /// How many times the lead of the branch was taken, this take counted.
    pub take: u64,
}

/// Whose lead a change of lead may write over. A count that is not lower
/// than the taker's own is never written over, whoever holds it.
#[derive(Clone, Copy, Debug)]
pub enum Over<'a> {
    /// A lead of the taker's own store: one of these client ids, which the
    /// store's events of the branch's lead name, or the taker's own. The
    /// counts of two stores say nothing of each other.
    Store(&'a [String]),
    /// The one holder that a person was shown and moves the lead from,
    /// whatever its store.
    Shown(&'a Holder),
}

impl Over<'_> {
    /// Whether `by` may write over `held`, its count apart.
    pub fn allows(&self, held: &Holder, by: &Holder) -> bool {
        match self {
            Over::Store(clients) => held.client == by.client || clients.contains(&held.client),
            Over::Shown(shown) => held == *shown,
        }
    }
}

/// How a change of lead came out at the lead ref.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// The ref names the taker.
    Named,
    /// The ref names another holder, which the taker may not write over or
    /// which took it meanwhile.
    Held(Holder),
    /// The forge refused the write, in its words.
    Refused(String),
    /// The push's answer was not read, and the ref does not name the taker.
    Unanswered(String),
}

/// How a move or a removal of a branch by its lead came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    /// It moved, and its lead ref with it.
    Moved,
    /// Nothing moved: the branch was elsewhere, or absent.
    Elsewhere(Option<Rev>),
    /// Nothing moved: the lead is lost, to the holder that the lead ref
    /// names, or to nobody where there is no such ref. It is no refusal of
    /// the work.
    Lost(Option<Holder>),
    /// Nothing moved: the forge refused the branch's move, with the branch
    /// where it was expected, in the forge's words whole: a refusal of the
    /// move itself, never pushed again by itself.
    Refused(String),
    /// The push's answer was not read, and the refs do not show the move,
    /// or could not be read either. The branch says at the next step which
    /// it was, and nothing is pushed before it is read.
    Unanswered(String),
}

impl From<Moved> for Landed {
    /// The move of a branch in the host's own refs, which has no lead ref.
    fn from(moved: Moved) -> Landed {
        match moved {
            Moved::Moved => Landed::Moved,
            Moved::Elsewhere(at) => Landed::Elsewhere(at),
            Moved::Refused(words) => Landed::Refused(words),
        }
    }
}

/// The folder whose files are GitHub's workflows.
pub const WORKFLOWS: &str = ".github/workflows";

/// Whether `words`, a remote's refusal of a push, say that who pushes may not
/// change workflows. GitHub says so of an app, a token and an OAuth app alike:
/// "refusing to allow a GitHub App to create or update workflow
/// `.github/workflows/ci.yml` without `workflows` permission".
pub fn bars_workflows(words: &str) -> bool {
    let said = ["refusing to allow", "create or update workflow", WORKFLOWS];
    said.iter().all(|part| words.contains(part))
}

/// What a revision that a person named is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    /// A commit, whole or shortened, or the commit of a tag.
    Commit(Rev),
    /// A branch, which names another commit tomorrow.
    Branch,
    /// A shortened commit that more than one commit begins with.
    NotUnique,
    /// No commit this host holds and no tag.
    Nothing,
}

/// What this host holds of a branch apart from the branch itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostCopy {
    /// The host's ref is the branch: there is no copy apart from it.
    Itself,
    /// The branch is kept elsewhere; this is the host's ref of it, sluice's
    /// copy, and its value, `None` when the host has none.
    At(Option<Rev>),
}

pub trait Branch {
    /// Fetch the branch for an act: its remote asked first, as
    /// [`Branch::ask`] asks, and its revision as that ask left it, or
    /// `None` when it does not exist. A branch in the host's own refs is
    /// read as it stands, with nothing to ask. A submit and a command
    /// that acts read the branch with it.
    fn fetch(&self, branch: &str) -> Result<Option<Rev>>;

    /// Ask the remote the branch is on for an act that needs what it
    /// holds now: one call for every branch on it and sluice's records
    /// there, which an ask within the floor of the last call joins
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).
    /// A branch in the host's own refs needs no asking. A refusal is a
    /// [`ReadRefused`], and the branch reads as last fetched.
    fn ask(&self, _branch: &str) -> Result<()> {
        Ok(())
    }

    /// The ask of a round that waits on another host or system: the remote
    /// asked as [`Branch::ask`] asks it, but only where its last answered
    /// call began `age` or more ago; otherwise nothing is done, save that
    /// a refusal whose wait stands answers it
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
    fn ask_older(&self, branch: &str, _age: std::time::Duration) -> Result<()> {
        self.ask(branch)
    }

    /// Ask each of the repository's remotes, as [`Branch::ask`] asks one,
    /// for an act on a machine that may hold nothing of them yet, and so
    /// no revision of a branch whose policy names its remote: a pool's job
    /// in the checkout its machine made, which reads the run its claim
    /// holds from what the ask brought
    /// (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`).
    /// One call for each remote, whatever another of them refuses; a refusal
    /// is a [`ReadRefused`], told once each was asked. A
    /// repository with no remote needs no asking.
    fn ask_every_remote(&self) -> Result<()> {
        Ok(())
    }

    /// The branch's revision as the host's own files hold it, with no
    /// fetch: a branch in the host's own refs as it stands, and a branch
    /// on a remote at its revision as the last ask fetched
    /// it. What every read and every round reads; a round that acts asks
    /// first. A reader names it beside the records it read, so a forecast
    /// forms on what that read found.
    fn held(&self, branch: &str) -> Result<Option<Rev>>;

    /// Whether this host has `rev`'s objects, so a merge can be formed
    /// on it here with nothing fetched.
    fn holds(&self, _rev: &Rev) -> Result<bool> {
        Ok(true)
    }

    /// The commit that `revision` names, for an act on `branch`: a whole
    /// commit; else a tag, asked of the branch's remote by its own ref,
    /// since a fetch brings none and a host's own may be old, or read from
    /// the host's refs for a branch kept there; else a shortened commit.
    /// Commits are read as this host holds them.
    fn named(&self, branch: &str, revision: &str) -> Result<Named>;

    /// The commit that `revision` names, as [`Branch::named`] reads it, with
    /// no fetch: a tag is read from the host's own tags, and one that only
    /// the branch's remote holds is [`Named::Nothing`]. A read's, which asks
    /// no remote (`a-read-of-sluice-changes-nothing`).
    fn named_here(&self, branch: &str, revision: &str) -> Result<Named>;

    /// The commit that begins with `short`, of those that this host holds,
    /// with no fetch: [`Named::Commit`], [`Named::NotUnique`] or
    /// [`Named::Nothing`]. A tag and a branch of that name are no answer.
    fn shortened(&self, short: &str) -> Result<Named>;

    /// What this host holds of the branch apart from it, read on the host
    /// alone, with no fetch.
    fn copy(&self, branch: &str) -> Result<HostCopy>;

    /// Set the host's copy of the branch to `to`, only while it holds
    /// `expected`, or is absent when `expected` is `None`; a copy found
    /// elsewhere is reported, never forced. Called only for a branch whose copy
    /// is [`HostCopy::At`]
    /// (`a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`).
    fn level(&self, branch: &str, expected: Option<&Rev>, to: &Rev) -> Result<Moved>;

    /// A file of a revision's tree, for the policy read from the
    /// branch's revision.
    fn read_file(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>>;

    /// `head` merged onto `onto`, or the conflict
    /// (`a-candidate-is-its-head-merged-onto-its-revision`).
    fn form(&self, onto: &Rev, head: &Rev) -> Result<Formed>;

    /// Whether `head` merges onto `onto`, and the paths in conflict where
    /// it does not, merged as [`Branch::form`] merges them, with no commit
    /// made and no ref moved: the early check's question of a worktree
    /// with work.
    fn merges(&self, onto: &Rev, head: &Rev) -> Result<Merges>;

    /// The commits of `onto` that `head` lacks and that change one of
    /// `paths`, newest first, at most `most` of them, and the count of the
    /// rest: the commits the early check names for a head that does not
    /// merge onto `onto`, as `git log <onto> ^<head> -- <paths>` lists them.
    /// None where `paths` is empty.
    fn contesting(
        &self,
        onto: &Rev,
        head: &Rev,
        paths: &[String],
        most: usize,
    ) -> Result<(Vec<ContestingCommit>, usize)>;

    /// Write one landing commit for `branch`, the branch it lands on, which
    /// a profile that writes as whoever pushes the branch reads it by.
    fn commit(&self, branch: &str, commit: &LandingCommit) -> Result<Rev>;

    /// The message of the commit `rev`, whole, read on the host alone.
    fn message(&self, rev: &Rev) -> Result<String>;

    /// Whether `rev` is `tip` or in its history: a landing found under a
    /// branch moved again since.
    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool>;

    /// The commits of `head`'s history that `onto`'s lacks, as `git rev-list
    /// <head> ^<onto>` lists them, read on the host alone.
    fn lacked(&self, onto: &Rev, head: &Rev) -> Result<Vec<Rev>>;

    /// Where `a` and `b` part: their best common ancestor, `None` where
    /// they share no commit. A worktree's own changes are read from where
    /// its head left the branch.
    fn merge_base(&self, a: &Rev, b: &Rev) -> Result<Option<Rev>>;

    /// The files under the folder `folder` that differ between the trees of
    /// `from` and `to`, each added, changed or removed, in order, read on the
    /// host alone.
    fn changed_in(&self, from: &Rev, to: &Rev, folder: &str) -> Result<Vec<String>>;

    /// Whether what this host pushes `branch` with may change the files under
    /// [`WORKFLOWS`], as the forge that gave it says; `None` where nothing
    /// says.
    fn may_write_workflows(&self, branch: &str) -> Result<Option<bool>>;

    /// The commit that landed `rev` on a branch at `tip`: the oldest of
    /// `tip`'s first-parent line that holds it, `rev` itself where it is on
    /// that line; `None` when `tip` does not hold it. A profile that cannot
    /// walk the line answers `tip`, which holds it all the same.
    fn landed_by(&self, tip: &Rev, rev: &Rev) -> Result<Option<Rev>> {
        Ok(self.contains(tip, rev)?.then(|| tip.clone()))
    }

    /// The remote that the branch is kept on, read with no fetch; `None` for
    /// a branch in the host's own refs.
    fn remote(&self, branch: &str) -> Result<Option<String>>;

    /// Who the branch's lead ref names, as the last ask of its remote left
    /// it, with no fetch; `None` where it has none, and for a branch in the
    /// host's own refs, which no other host can move
    /// (`a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332`).
    fn lead(&self, branch: &str) -> Result<Option<Holder>>;

    /// Name `by` the lead of the branch in its lead ref, once the event of
    /// the take stands and before anything else is done on it: the ref is
    /// read on the remote, and written only over a lower count of a holder
    /// that `over` allows. The same take again is done, so one that stopped
    /// is finished by asking again. A branch in the host's own refs has no
    /// such ref, and answers [`Taken::Named`].
    fn take_lead(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<Taken>;

    /// Move the branch from exactly `expected` to `to` as `by`, its lead,
    /// all or nothing, and its lead ref with it in one push
    /// (`a-branch-moves-only-from-the-revision-it-expects`). A branch in the
    /// host's own refs has no lead ref, and reads nothing of `by`.
    fn move_to(&self, branch: &str, by: &Holder, expected: &Rev, to: &Rev) -> Result<Landed>;

    /// Make the branch at `at`, only while it is absent; refused with
    /// what it holds when present.
    fn make(&self, branch: &str, at: &Rev) -> Result<Moved>;

    /// Remove the branch as `by`, its lead, only while it is at `expected`,
    /// and its lead ref with it in one push. A branch that nobody leads goes
    /// for any host.
    fn remove(&self, branch: &str, by: &Holder, expected: &Rev) -> Result<Landed>;

    /// Each revision that a branch of this name is at in the host's own refs
    /// and on each remote as last asked, with no fetch; none where the name
    /// is free.
    fn revisions_of(&self, name: &str) -> Result<Vec<Rev>> {
        Ok(self.held(name)?.into_iter().collect())
    }

    /// Which spellings of a branch's name are one ref on this host, as the
    /// host itself finds it in the file system that keeps its refs, never by a
    /// setting that whoever writes a ref can change.
    fn spelling(&self) -> Result<Spelling> {
        Ok(Spelling::Exact)
    }

    /// Every branch in the host's own refs, by the name that it is kept
    /// under; asked only where [`Branch::spelling`] joins names.
    fn names(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    /// The branch that this host holds, in its own refs or as a remote's last
    /// fetched, that `branch` is in another spelling; `None` where one is held
    /// under the name `branch` itself, and where names are exact.
    fn spelled(&self, _branch: &str) -> Result<Option<String>> {
        Ok(None)
    }

    /// Move the branch aside to the free name `to` as `by`, its lead, only
    /// while it is at `expected`: one push makes `to` there and removes the
    /// branch and its lead ref, all or nothing. The host's own copy moves
    /// with it, at the commit that it holds. A branch that nobody leads
    /// moves for any host.
    fn set_aside(&self, branch: &str, to: &str, by: &Holder, expected: &Rev) -> Result<Landed>;
}

// ---------------------------------------------------------------------------
// The driver
// ---------------------------------------------------------------------------

/// Who submitted: the agent and its worktree.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Submitter {
    pub agent: String,
    /// The session's work, as its driver names it: a branch, or a pull
    /// request's `pull/<n>`.
    pub worktree: String,
    /// The absolute path of the worktree it was submitted from, for a
    /// reader to match a submission to a session; `None` where the driver
    /// has no worktree on this host, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The branch a pull request was opened from, for a reader to match it
    /// to the worktree that pushed that branch; `None` for a worktree's
    /// own submission, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The host the submit ran on, as its peers name it, so a round on
    /// another host pushes nothing into a session it cannot reach; `None`
    /// in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// The session that submitted, as the driver names it, for the round
    /// that decides the outcome to push it there; the core shows it and
    /// never reads into it. `None` for a submit run in no session the
    /// driver can reach, and in records written before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

impl Submitter {
    /// A submission that named a branch sluice lands on as its head, from
    /// no worktree: its head is its work, the branch. A worktree's own
    /// submission names no head, and a pull request's work is its
    /// `pull/<n>`, so nothing else has both equal.
    pub fn by_name(&self) -> bool {
        self.head.as_deref() == Some(self.worktree.as_str())
    }
}

/// A session's place as its driver sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub head: Rev,
    pub from: Submitter,
    /// Everything the place holds beyond its commits: a submission
    /// from a place holding anything here is refused.
    pub dirty: Vec<String>,
    /// The place is on no branch, so it names no session's work: a
    /// submission from it is refused.
    pub detached: bool,
}

/// One entry contested in a conflict, with what it submitted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contested {
    pub id: u64,
    pub from: Submitter,
}

/// The verdict that covers a branch's revision: the revision of the
/// branch whose landing named it, and its words. A combination that
/// lands is the same combination on the revision it lands as, so that
/// revision is where the verdict stands on the branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoveringVerdict {
    /// The branch's revision that landed on it.
    pub at: Rev,
    /// Its result word, `passed`.
    pub result: String,
    pub ran: u64,
    pub replayed: u64,
}

/// A submission's decided outcome, which a notification carries to its session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decided {
    Landed {
        landed_as: Rev,
        /// Landed beside the chain, with no check run.
        beside: bool,
        /// For a landing beside, the verdict that covers the revision it
        /// landed on; `None` for a landing through the chain and in
        /// outcomes recorded before it.
        covered_by: Option<CoveringVerdict>,
    },
    Failed {
        failed: Vec<String>,
        combination: Rev,
        submissions: Vec<u64>,
        timed_out: bool,
        /// Where each failed task's output is kept.
        logs: Vec<TaskLog>,
    },
    Conflict {
        paths: Vec<String>,
        with: Vec<Contested>,
    },
    /// The forge refused its landing, with the branch where the landing
    /// expected it, in the forge's words: no outcome, a hold its
    /// submitter is owed word of.
    Refused { words: String },
    /// The branch holds on `check`, whose key names `file`, which its
    /// combination does not have as the check read it, and the submission
    /// waits on the hold: no outcome, and nobody is blamed
    /// (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).
    Held { check: String, file: String },
}

impl Decided {
    pub fn word(&self) -> &'static str {
        match self {
            Decided::Landed { .. } => "landed",
            Decided::Failed { .. } => "failed",
            Decided::Conflict { .. } => "conflict",
            Decided::Refused { .. } => "refused",
            Decided::Held { .. } => "held",
        }
    }
}

// ---------------------------------------------------------------------------
// A submission's report
// ---------------------------------------------------------------------------

/// What a submission's report says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerdictView {
    pub branch: String,
    pub id: u64,
    pub standing: Standing,
    /// The combination its rows are of, and the branch revision it
    /// extends; `None` when it shows none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combination: Option<Rev>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<Rev>,
    /// The submissions tested in it, in chain order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub submissions: Vec<u64>,
    /// What the task runner said of each run, by system.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<RunShown>,
    /// One per required check on each system: failed, flaky, could not
    /// run, missing and timed out first, then by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Row>,
    /// While its combination is under test, its tasks as last kept on
    /// the host that runs it; no result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<TaskProgress>,
    /// While its combination is under test, the checks of its runs not
    /// yet finished, each on its system.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<(String, Option<String>)>,
    /// Why the gate could not read the list of quarantined tests when it
    /// read the combination, where a check failed: each failure counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarantine_unread: Option<String>,
}

/// Where the submission stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Standing {
    /// In the queue, behind `ahead` (live submissions before it).
    Queued {
        ahead: Vec<u64>,
    },
    /// Waiting on an `after` submission.
    Waiting,
    /// In a combination under test.
    Testing,
    /// Its combination passed; the combinations ahead have yet to.
    Passed,
    Landing,
    /// Its combination passed and the forge refused its landing, with the
    /// branch where the landing expected it: held, with the forge's words.
    Refused {
        words: String,
    },
    Landed {
        landed_as: Rev,
        /// Landed beside the chain, with no check run.
        beside: bool,
        /// For a landing beside, the verdict that covers the revision it
        /// landed on, which its report names as its landing commit does;
        /// `None` otherwise, and in records written before it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        covered_by: Option<CoveringVerdict>,
    },
    /// Blamed for the failure its rows show.
    Blamed {
        timed_out: bool,
    },
    Conflict {
        paths: Vec<String>,
        with: Vec<Contested>,
    },
    /// Tested with a submission blamed for the failure: its combination is
    /// formed again, and nothing of the failed one is shown
    /// (`only-the-culprits-session-is-told-of-a-failure`).
    FormedAgain,
    Withdrawn,
}

/// What a run's runner said of it, on one system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunShown {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub detail: RunDetail,
}

fn none_more(n: &usize) -> bool {
    *n == 0
}

/// One required check on one system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub task: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// Its key's hash; `None` for a check left with no result, or failed
    /// by a task it depends on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub result: RowResult,
    /// Answered from an earlier pass, not run.
    pub replayed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// The signer whose signature counted it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    /// What its executor enforced; none for a replay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executor: Option<Enforced>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempts: Option<u32>,
    /// The result a flaky reading contradicts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flaky: Option<Contradicted>,
    /// Why it could not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_run: Option<String>,
    /// The tasks it depends on that ran and failed, which its runner
    /// skipped it for; each has a row of its own with its key. Empty for a
    /// check that ran, or was left without a result, on its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_by: Vec<String>,
    /// How many more tasks failed it than `failed_by` names.
    #[serde(default, skip_serializing_if = "none_more")]
    pub failed_by_left_out: usize,
    /// For a check failed under a key the combination's tree does not
    /// bear out, the check profile's words for why, as its record
    /// keeps them under `unsigned`; `None` for any other row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsigned: Option<String>,
    /// For a check whose pass no signed result the gate counts bears out,
    /// why, as its record keeps it under `unsigned_pass`; `None` for any
    /// other row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsigned_pass: Option<String>,
    /// For the settings check, each thing it refused of the combination's
    /// tree, as its record keeps them; empty for any other row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingsRefusal>,
    /// Where what it printed is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// For a check the gate read as passed over a failed result whose
    /// report named quarantined tests alone, each of those tests; its
    /// result failed. Empty for any other row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quarantined: Vec<String>,
    /// What its processes measured as it ran, or why they were not; none
    /// for a replay, and for a check with no result.
    #[serde(flatten)]
    pub figures: CheckFigures,
}

impl Row {
    /// The row of `task`, of which no result was asked for.
    pub fn not_asked(task: &str) -> Row {
        Row {
            task: task.into(),
            system: None,
            key: None,
            result: RowResult::NotAsked,
            replayed: false,
            host: None,
            signer: None,
            executor: None,
            took_ms: None,
            attempts: None,
            flaky: None,
            not_run: None,
            failed_by: Vec::new(),
            failed_by_left_out: 0,
            unsigned: None,
            unsigned_pass: None,
            settings: Vec::new(),
            log: None,
            quarantined: Vec::new(),
            figures: CheckFigures::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RowResult {
    Failed,
    Flaky,
    NotRun,
    Missing,
    TimedOut,
    Passed,
    /// Required by the branch's gate, and dropped by the combination's own
    /// policy with its task: no result of it was asked for.
    NotAsked,
}

/// The recorded result a flaky reading contradicts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contradicted {
    pub outcome: Outcome,
    pub at: String,
    pub combination: Rev,
    /// The session's worktree, for a session run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

/// An outcome for one entry's session. `id` names the entry and the
/// outcome, so a repeat after a crash is known as one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub submission: u64,
    pub branch: String,
    pub to: Submitter,
    pub decided: Decided,
    /// The entry's report as its records hold it when decided, for a
    /// driver that shows one; `None` when it could not be read.
    pub report: Option<VerdictView>,
}

/// Whether a notify handed its outcome to its reader, which alone is
/// recorded as a hand-over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Handed to the reader by `way`, reaching `to`, as the carrier names
    /// it; `confirms` where its reader confirms on receipt.
    Handed {
        way: String,
        to: String,
        confirms: bool,
    },
    /// Not handed over, and why, in the carrier's words.
    Undelivered { why: String },
}

pub trait Driver {
    /// The head of a session's place, who holds it, and anything the
    /// place holds beyond its commits.
    fn session(&self, worktree: &str) -> Result<Session>;

    /// Who collects outcomes in `folder`: the submitter a submit there would
    /// record, read from neither the folder's files nor its `HEAD`'s commit,
    /// so a folder with no files checked out, or whose branch has no commit
    /// yet, is read as the worktree on the branch its `HEAD` names with no
    /// path; `None` where `HEAD` names no branch, a place that submitted
    /// nothing. A driver whose `session` reads no commit keeps this one.
    fn recipient(&self, folder: &str) -> Result<Option<Submitter>> {
        let s = self.session(folder)?;
        Ok((!s.detached).then_some(s.from))
    }

    /// Who submits `branch` by name: the agent the session's harness names,
    /// else the branch; the branch as its work and its head; this host; no
    /// worktree and no session, wherever the command runs, so nothing of the
    /// folder it runs in is read
    /// (`a-submission-by-name-is-the-branchs-own-work`).
    fn named(&self, branch: &str) -> Result<Submitter>;

    /// Hand an outcome to that entry's session and no other, and say
    /// whether it was, by what way and whether its reader confirms on
    /// receipt. A carrier asked that answered no is `Undelivered`, which no
    /// round tries again; `Err` is sluice's own failure, such as a forge
    /// write the retry policy gave up on, and leaves the outcome for the
    /// next round (`a-notice-goes-to-the-submitting-session-alone`).
    fn notify(&self, notification: &Notification) -> Result<Delivery>;
}

// ---------------------------------------------------------------------------
// A drive's deliveries
// ---------------------------------------------------------------------------

/// One delivery event of a drive's store: its name there without its
/// version, `Delivery`, `Handover`, `Confirmation` or `Known`, and its
/// arguments as JSON, weir-delivery's fields with `format` first
/// (`weir-delivery-alone-spells-a-deliverys-records`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreEvent {
    pub name: String,
    pub args: serde_json::Value,
}

/// A delivery event as its store gives it: its number in the store's
/// order, from 1 and rising, and the event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberedEvent {
    pub number: u64,
    /// The computer's copy of the store that wrote it, by its client id.
    pub client: String,
    /// The store's order up to it is settled: no event of another computer
    /// takes a place before it any more.
    pub settled: bool,
    pub event: StoreEvent,
}

/// The deliveries of each drive's store that `sluice host` keeps: each
/// outcome, hand-over, confirmation and known name is an event of the store
/// of its submission's drive, numbered by the store's order
/// (`sluices-outcomes-are-events-of-its-store`). Not a sixth seam that a
/// profile binds: the host's stores, or none, beside the five, so the core
/// reaches a store through this trait and keeps its direction of
/// dependency. It speaks JSON, not weir's types; the core spells each
/// event through `weir-delivery`.
pub trait Deliveries {
    /// The drives whose stores the host keeps, by id: `local` and each
    /// named drive.
    fn kept(&self) -> Result<Vec<String>>;

    /// The delivery events of `drive`'s store, in its order, each with its
    /// number there; none for a drive whose store the host does not keep.
    /// Those that are not settled come last.
    /// It fails naming the store where the store cannot be read.
    fn read(&self, drive: &str) -> Result<Vec<NumberedEvent>>;

    /// Commit `events` to `drive`'s store after every event it holds, in
    /// the order given: all or none, failing naming the store.
    fn add(&self, drive: &str, events: &[StoreEvent]) -> Result<()>;

    /// `drive`'s deliveries, held for one act until the guard drops: no
    /// other read and add of an act on that drive's deliveries runs under
    /// it, so each act decides on the store as it writes to it. A round
    /// holds it to decide a push and again to record what became of it, and
    /// never while its carrier pushes: no command waits for a push, and an
    /// inbox that runs during one hands the outcome over too
    /// (`the-round-pushes-an-outcome-at-most-once`,
    /// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`).
    fn hold<'a>(&'a self, drive: &str) -> Box<dyn Guard + 'a>;

    /// Say `line` on the host's log: where a hand-over reached, who
    /// confirmed, and a commit that failed.
    fn say(&self, line: &str);

    /// When this host last tried to record the delivery `key` in `drive`'s
    /// store and could not; none where it did not fail since the host's
    /// process started, which alone keeps it.
    fn failed_at(&self, drive: &str, key: &str) -> Option<String>;

    /// Keep that a try of `key` failed at `at`, or, with none, that the
    /// delivery stands.
    fn note_failed(&self, drive: &str, key: &str, at: Option<&str>);
}

/// A reference to deliveries is deliveries, so the core's adapter of one
/// drive takes the binding's by reference and a test's by value.
impl<T: Deliveries + ?Sized> Deliveries for &T {
    fn kept(&self) -> Result<Vec<String>> {
        (**self).kept()
    }

    fn read(&self, drive: &str) -> Result<Vec<NumberedEvent>> {
        (**self).read(drive)
    }

    fn add(&self, drive: &str, events: &[StoreEvent]) -> Result<()> {
        (**self).add(drive, events)
    }

    fn hold<'a>(&'a self, drive: &str) -> Box<dyn Guard + 'a> {
        (**self).hold(drive)
    }

    fn say(&self, line: &str) {
        (**self).say(line)
    }

    fn failed_at(&self, drive: &str, key: &str) -> Option<String> {
        (**self).failed_at(drive, key)
    }

    fn note_failed(&self, drive: &str, key: &str, at: Option<&str>) {
        (**self).note_failed(drive, key, at)
    }
}

/// The deliveries of a binding that keeps no store: a process other than
/// `sluice host`, which alone opens a drive's store
/// (`a-tool-opens-its-store-for-a-drive-through-weir-resident`). It keeps
/// no drive, reads every drive as empty, refuses every add, and says each
/// line on stderr.
pub struct NoStores;

/// A hold of a binding that keeps no store, which holds nothing.
struct Unheld;

impl Guard for Unheld {}

impl Deliveries for NoStores {
    fn kept(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    fn read(&self, _drive: &str) -> Result<Vec<NumberedEvent>> {
        Ok(Vec::new())
    }

    fn add(&self, drive: &str, _events: &[StoreEvent]) -> Result<()> {
        anyhow::bail!(
            "sluice_{drive} is kept by sluice host alone, and this process keeps no store"
        )
    }

    fn hold<'a>(&'a self, _drive: &str) -> Box<dyn Guard + 'a> {
        Box::new(Unheld)
    }

    fn say(&self, line: &str) {
        eprintln!("{line}");
    }

    fn failed_at(&self, _drive: &str, _key: &str) -> Option<String> {
        None
    }

    fn note_failed(&self, _drive: &str, _key: &str, _at: Option<&str>) {}
}

/// The approvals that the host reads of its drives' stores: who approved an
/// artifact, a head that a submission names, for a branch whose policy is
/// manual (`an-approval-lets-through-only-the-artifact-it-names@65f106971a42`).
/// An approval is Rollway's record, never sluice's: the reader reads it in
/// the drive's store and verifies each signature against the host's copy of
/// its account's ledger
/// (`every-approval-is-signed-with-its-approvers-passkey@8ba47b4df9b2`,
/// `each-account-has-one-ledger-of-its-keys-and-its-stores-heads@89231d1144ef`).
/// Not a sixth seam that a profile binds, as [`Deliveries`] is none: what
/// the host reads of its drives' stores, beside the five, so the core
/// reaches the approvals through this trait and keeps its direction of
/// dependency. The core checks each approver against the branch's
/// `approvers`.
pub trait Approvals {
    /// The approvals of `artifact`, a full commit id or a list's entry, in
    /// `drive`'s store that the reader verified: each signed with a key that
    /// the host's copy of the ledger holds for its approver. Fails, saying
    /// why, where it cannot read them.
    fn approvals(&self, drive: &str, artifact: &str) -> Result<Vec<Approval>>;

    /// Whether anything reads approvals here at all. Where nothing does, no
    /// approval can ever come, and work that asks for one is refused.
    fn reads(&self) -> bool;
}

/// One approval that a reader verified, as its own record holds it: the
/// artifact it names, its approver by their member id, when it was
/// approved, and its armored SSH signature. A gate that counts it keeps it
/// whole, so no record of the gate carries an approver's name alone
/// (`every-approval-is-signed-with-its-approvers-passkey@8ba47b4df9b2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub artifact: String,
    pub approver: String,
    pub at: String,
    pub signature: String,
}

/// A reference to approvals is approvals, so the core takes the binding's
/// by reference and a test's by value.
impl<T: Approvals + ?Sized> Approvals for &T {
    fn approvals(&self, drive: &str, artifact: &str) -> Result<Vec<Approval>> {
        (**self).approvals(drive, artifact)
    }

    fn reads(&self) -> bool {
        (**self).reads()
    }
}

/// The approvals of a host that reads none. Each read fails, saying so,
/// so a manual branch's round on it holds and `sluice status` says why,
/// where reading no approver would hold every submission with no word of
/// why.
pub struct NoApprovals;

/// What [`NoApprovals`] says of each read.
pub const NO_APPROVALS: &str = "this host reads no approvals";

impl Approvals for NoApprovals {
    fn approvals(&self, _drive: &str, _artifact: &str) -> Result<Vec<Approval>> {
        anyhow::bail!(NO_APPROVALS)
    }

    fn reads(&self) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// A repository's list of quarantined tests
// ---------------------------------------------------------------------------

/// The state of a test on a repository's list: found flaky and waiting for
/// its quarantine, quarantined, or released.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuarantineState {
    Flaky,
    Quarantined,
    Released,
}

/// One row of a repository's list, as its store keeps it, by its task and
/// its test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineRow {
    pub task: String,
    pub test: String,
    pub state: QuarantineState,
    /// The branch and the combination, by its id, whose run found it; `None`
    /// where a person asked for its quarantine.
    pub branch: Option<String>,
    pub combination: Option<String>,
    /// When it was found, or its quarantine asked for.
    pub found_at: String,
    /// When it was quarantined, and by which approvers, none under an auto
    /// gate; `None` until then, and again once it is found again.
    pub quarantined_at: Option<String>,
    pub approvers: Vec<String>,
    /// Its passes in a row toward its release, in runs of the default
    /// branch.
    pub passes: u64,
    pub released_at: Option<String>,
    /// It was quarantined under another default branch than today's, whose
    /// runs give it no pass, so the lead of today's quarantines it anew.
    #[serde(skip)]
    pub moved: bool,
    /// The event that the next decision on it follows: the one that put it on
    /// the list, or the last end of a run that counted.
    #[serde(skip)]
    pub cause: Option<String>,
}

/// One event of a repository's list, the repository the binding's; each
/// names the task and the test, and `cause`, the event that it follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuarantineEvent {
    /// A counted run of `branch`'s `combination`, by its id, gave the test
    /// as flaky at `revision`.
    Flaky {
        task: String,
        test: String,
        branch: String,
        revision: String,
        combination: String,
        found_at: String,
        cause: Option<String>,
    },
    /// This host found the test flaky in a counted run of `branch`'s
    /// `combination` at `revision` and does not lead the default branch, so it asks the
    /// host that does for the test's quarantine.
    Requested {
        task: String,
        test: String,
        branch: String,
        revision: String,
        combination: String,
        requested_at: String,
        cause: Option<String>,
    },
    /// The test is quarantined on `approvals`, those of its entry that the
    /// list's gate counted, none under an auto gate.
    Quarantined {
        task: String,
        test: String,
        approvals: Vec<Approval>,
        quarantined_at: String,
        cause: Option<String>,
    },
    /// The test passed `passes` runs of the default branch in a row, and
    /// its entry closes.
    Released {
        task: String,
        test: String,
        passes: u64,
        released_at: String,
        cause: Option<String>,
    },
}

/// A repository's list of flaky and quarantined tests, kept in sluice's
/// store of the drive that registers the repository
/// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
/// Not a sixth seam that a profile binds, as [`Deliveries`] and
/// [`Approvals`] are none: what the host keeps in its drives' stores,
/// beside the five, bound for one repository, so the core reaches the list
/// through this trait and keeps its direction of dependency.
pub trait Quarantine {
    /// The repository whose list this is, as sluice names it: an entry, the
    /// artifact a quarantine's approval names, is made from it.
    fn repository(&self) -> String;

    /// The drive whose store keeps the list, which an approval of an entry
    /// is read in. Fails, saying why, where the host's attachments cannot
    /// be read.
    fn drive(&self) -> Result<String>;

    /// The repository's default branch, its HEAD, whose policy gives the
    /// list's gate; `None` where it has none.
    fn default_branch(&self) -> Option<String>;

    /// Whether this host leads the default branch, whose lead alone decides
    /// on the list. Fails, saying why, where the store cannot be read.
    fn leads(&self) -> Result<bool>;

    /// Each row of the repository's list. Fails, saying why, where its store
    /// cannot be read: a gate that cannot read the list lets each failure
    /// count.
    fn list(&self) -> Result<Vec<QuarantineRow>>;

    /// Commit `events` to the list's store, in order, all or none, failing
    /// naming the store.
    fn add(&self, events: &[QuarantineEvent]) -> Result<()>;
}

/// A reference to a list is a list, so the core takes the binding's by
/// reference and a test's by value.
impl<T: Quarantine + ?Sized> Quarantine for &T {
    fn repository(&self) -> String {
        (**self).repository()
    }

    fn drive(&self) -> Result<String> {
        (**self).drive()
    }

    fn default_branch(&self) -> Option<String> {
        (**self).default_branch()
    }

    fn leads(&self) -> Result<bool> {
        (**self).leads()
    }

    fn list(&self) -> Result<Vec<QuarantineRow>> {
        (**self).list()
    }

    fn add(&self, events: &[QuarantineEvent]) -> Result<()> {
        (**self).add(events)
    }
}

/// The list of a process that keeps no store: any but `sluice host`, which
/// alone opens a drive's store
/// (`a-tool-opens-its-store-for-a-drive-through-weir-resident`). Each read
/// of it fails, saying so, so a branch whose policy has a `[quarantine]`
/// table lets each failure count and says why, where reading an empty list
/// would say nothing; and it refuses every add.
pub struct NoQuarantine;

/// What [`NoQuarantine`] says of each read and each add.
pub const NO_QUARANTINE: &str = "this process keeps no store";

impl Quarantine for NoQuarantine {
    fn repository(&self) -> String {
        String::new()
    }

    fn drive(&self) -> Result<String> {
        anyhow::bail!(NO_QUARANTINE)
    }

    fn default_branch(&self) -> Option<String> {
        None
    }

    fn leads(&self) -> Result<bool> {
        anyhow::bail!(NO_QUARANTINE)
    }

    fn list(&self) -> Result<Vec<QuarantineRow>> {
        anyhow::bail!(NO_QUARANTINE)
    }

    fn add(&self, _events: &[QuarantineEvent]) -> Result<()> {
        anyhow::bail!(NO_QUARANTINE)
    }
}

// ---------------------------------------------------------------------------
// The records
// ---------------------------------------------------------------------------

/// A branch's records as last written, and the version they were read at.
/// Files are named by path relative to the branch's record directory; their
/// bytes are the records' real format.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub version: u64,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Where a branch's finished records are kept, beside its live ones and
/// never in a `read` of them: a directory whose name no branch's can take,
/// since a git branch's components never start with a dot.
pub const FINISHED: &str = ".finished";

/// What a run printed, as the one file of its end holds it; or, as
/// [`Printed::located`] gives it, where each part of it is read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Printed {
    /// What the run printed itself; none where nothing of it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// What each check printed of its own, by the check.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, String>,
    /// What the settings check refused of the run's tree.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<SettingsRefusal>,
}

impl Printed {
    /// Whether the run printed nothing that is kept.
    pub fn nothing(&self) -> bool {
        self.run.is_none() && self.checks.is_empty()
    }

    /// Where what `check` printed is read: its own, or else the run's, which
    /// names it.
    pub fn of(&self, check: &str) -> Option<String> {
        self.checks.get(check).or(self.run.as_ref()).cloned()
    }

    /// Where each part of it is read once `folder` keeps it under `digest`:
    /// a file for the run and one for each check, in a folder of its own.
    /// What the settings check refused stays in its words.
    pub fn located(&self, folder: &str, digest: &str) -> Printed {
        let at = |name: &str| format!("{folder}/{digest}.d/{name}");
        Printed {
            run: self.run.as_ref().map(|_| at(RUN_LOG)),
            checks: (0..)
                .zip(self.checks.keys())
                .map(|(n, check)| (check.clone(), at(&log_name(n, check))))
                .collect(),
            settings: self.settings.clone(),
        }
    }

    /// Each part of it by the name of its file, as [`Printed::located`]
    /// names them.
    pub fn parts(&self) -> Vec<(String, &str)> {
        let run = self.run.as_deref().map(|text| (RUN_LOG.to_string(), text));
        let checks = (0..).zip(&self.checks);
        let checks = checks.map(|(n, (check, text))| (log_name(n, check), text.as_str()));
        run.into_iter().chain(checks).collect()
    }
}

/// The most characters of a check's name that its file's name holds: a file
/// system takes 255 bytes.
const LOG_NAME: usize = 60;

/// The name of the file of what `check`, the `n`th of its run's, printed.
/// One whose name does not fit is told from the others by its place, and so
/// is one with a capital, since a Mac's disk holds two names that differ only
/// in their case as one.
fn log_name(n: usize, check: &str) -> String {
    let flat = check.replace('/', "_");
    let one = flat == check && !check.chars().any(char::is_uppercase);
    if one && flat.chars().count() <= LOG_NAME {
        return format!("{flat}.log");
    }
    let first: String = flat.chars().take(LOG_NAME).collect();
    format!("{first}.{n}.log")
}

/// A host's sign of life: who it signs as, what it runs, and the room that it
/// has.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alive {
    pub host: String,
    pub signer: Option<String>,
    /// The system that it is, where the policy names it.
    pub system: Option<String>,
    /// Each system that it can run.
    pub systems: Vec<String>,
    /// How many runs it holds, and how many it may.
    pub held: u64,
    pub bound: u64,
    /// The gate's allocation, the cores and memory that its runs hold, and
    /// its even share; none of them where it is drained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allocation: Option<Cost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<Cost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<usize>,
    /// It starts no run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drained: bool,
    /// When it showed it.
    pub at: Option<String>,
}

impl Alive {
    /// Its room; none where it shows none.
    pub fn room(&self) -> Option<HostRoom> {
        Some(HostRoom {
            allocation: self.allocation?,
            holds: self.holds?,
            share: self.share?,
            ..HostRoom::default()
        })
    }
}

/// The files that decisions bring with them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    /// The bytes of each small file, by its digest.
    pub small: BTreeMap<String, Vec<u8>>,
    /// What each run printed, by its digest.
    pub outputs: BTreeMap<String, Printed>,
    /// The folder of this computer that keeps the outputs
    /// ([`State::outputs`]).
    pub folder: String,
}

/// The signed results of one run, as a DSSE envelope, for the event that
/// records them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRun {
    /// The signer, by the name that the policy gives it.
    pub signer: String,
    pub payload_type: String,
    /// The statement's bytes, as base64.
    pub payload: String,
    /// Each signature, with the key that made it where the signer names it.
    pub signatures: Vec<(Option<String>, String)>,
    /// What proves the signature of a workflow, Sigstore's bundle without
    /// its envelope: `mediaType` and `verificationMaterial`; `None` for a key's.
    pub material: Option<serde_json::Value>,
}

/// A decision that waits for the order of its store, which the cloud gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waits {
    /// When the first that waits was decided.
    pub since: String,
    /// What waits: `#4's landing`.
    pub what: String,
}

/// What a branch's gate makes of results that this computer signed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signed {
    /// The signed results, for the event that records them.
    pub runs: Vec<SignedRun>,
    /// The results as the branch's gate reads them back, one JSON document
    /// per line: each that verifies with a key that its policy lists.
    pub counted: Vec<u8>,
}

/// Where one computer tells the outcome of a submission that was made on it,
/// and what telemetry follows the submission by. No other computer reads it
/// (`v1.SubmitterRecorded`), and it counts only for the submission's own head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSubmitter {
    pub submission: u64,
    /// The commit that was submitted.
    pub head: Rev,
    /// Whether a branch was submitted by its name, and no worktree's work.
    pub by_name: bool,
    /// The session to tell.
    pub session: Option<String>,
    /// The worktree that it was submitted from.
    pub path: Option<String>,
    pub trace: Option<String>,
    pub span: Option<String>,
}

/// Why work no check reads at the branch's revision takes the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BesideWhy {
    /// A formed candidate's checks would read it.
    Read,
    /// It does not merge cleanly with the work of the entry ahead.
    Conflict,
}

/// What one computer alone keeps of a branch, by the submission's number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptHere {
    /// The submitter of each submission that was made on it.
    pub submitters: BTreeMap<u64, KeptSubmitter>,
    /// The submission that work which no check reads waits behind, and why.
    /// It is read again where it is lost.
    pub waits_behind: BTreeMap<u64, (u64, BesideWhy)>,
}

/// What an act outside the queue does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActKind {
    /// Moves a branch on its remote.
    PushRef,
    /// Asks a pool for a job.
    Dispatch,
    /// Posts a check to a commit on the forge.
    CheckRun,
    /// Writes a comment on a pull request.
    Comment,
    /// Reports to another tool.
    Report,
}

/// How an act ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActResult {
    /// It was done.
    Done,
    /// It was not.
    Failed,
    /// It took longer than its limit, so it may have been done.
    TimedOut,
    /// Nothing could tell whether it was done.
    Unknown,
}

/// An act outside the branch's queue that began and has no recorded end
/// (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAct {
    /// Its id. An act that is tried again has a new one.
    pub id: String,
    /// What it does.
    pub kind: ActKind,
    /// What it acts on, whole, so that it can be looked at and made again
    /// from this alone.
    pub target: String,
}

/// What an act came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActCame {
    /// How it ended.
    pub result: ActResult,
    /// Why, where it was not done.
    pub why: Option<String>,
    /// The id that the forge gave it.
    pub forge_id: Option<String>,
}

impl ActCame {
    /// It was done.
    pub fn done() -> ActCame {
        ActCame {
            result: ActResult::Done,
            why: None,
            forge_id: None,
        }
    }

    /// It was not done, for `why`.
    pub fn failed(why: impl Into<String>) -> ActCame {
        ActCame {
            result: ActResult::Failed,
            why: Some(why.into()),
            forge_id: None,
        }
    }

    /// It may have been done, and nothing could tell, for `why`.
    pub fn unknown(why: impl Into<String>) -> ActCame {
        ActCame {
            result: ActResult::Unknown,
            why: Some(why.into()),
            forge_id: None,
        }
    }
}

/// What a look at an act that may have happened found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Looked {
    /// It happened, and came to this.
    Happened(ActCame),
    /// It did not.
    NotDone,
    /// Nothing can tell, for this reason.
    Unknown(String),
}

/// What makes an act: whoever does the work that it belongs to
/// ([`State::work`]).
pub trait Hand {
    /// Makes `act`. A failure is a call whose answer was not read, or a stop.
    fn run(&self, act: &OpenAct) -> Result<ActCame>;

    /// Looks, at what `act` changes, whether it happened. It changes nothing.
    fn look(&self, act: &OpenAct) -> Result<Looked>;
}

/// The number that the next submission gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextNumber {
    pub number: u64,
    /// The store holds no number of the repository, so its count starts with
    /// this one.
    pub starts: bool,
}

/// The decisions of one write, as the branch's one store takes them.
#[derive(Clone, Debug, Default)]
pub struct StoreCommit {
    /// The version of the branch that they were made on.
    pub read_at: u64,
    /// The events that they give, in order.
    pub events: Vec<Event>,
    /// The files that the decisions name by their digest.
    pub files: Brought,
    /// The submitters that this computer alone keeps.
    pub submitters: Vec<KeptSubmitter>,
    /// They were decided while a push of the open landing was out. Any other
    /// write that cancels the landing is refused while one is.
    pub push_out: bool,
}

/// One write: whole files replaced, bytes appended to logs, and files
/// removed, all or nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub put: BTreeMap<String, Vec<u8>>,
    pub append: BTreeMap<String, Vec<u8>>,
    /// Files the write takes away: a finished submission's live document,
    /// as the same write puts it among the finished records.
    pub remove: BTreeSet<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.put.is_empty() && self.append.is_empty() && self.remove.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// The write, and the version it left.
    Written(u64),
    /// Refused, the records were written since.
    Refused,
}

/// The branch's lock, held until dropped.
pub trait Guard {}

pub trait State {
    /// The branch's lock, or `None` when another step holds it.
    fn lock<'a>(&'a self, branch: &str) -> Result<Option<Box<dyn Guard + 'a>>>;

    /// The branch's lock, once whatever holds it lets go: for a write
    /// outside a step (a submission, an amendment, a withdrawal), which
    /// waits out a round rather than leave.
    fn wait_lock<'a>(&'a self, branch: &str) -> Result<Box<dyn Guard + 'a>>;

    /// The branch's live records, and the version they were read at:
    /// nothing under [`FINISHED`]. Records a remote keeps are read as the
    /// last ask of it fetched them, or as this host last wrote them, and
    /// kept for a write; nothing is fetched.
    fn read(&self, branch: &str) -> Result<Snapshot>;

    /// The branch's records as the host's own files hold them, as the
    /// last ask fetched them, with no fetch: what a reader's tick that
    /// decides nothing reads. A round reads with [`State::read`].
    fn read_held(&self, branch: &str) -> Result<Snapshot>;

    /// Since when a decision of the branch waits for the order of the store
    /// that it is in, and which; `None` where none waits. What a reader is
    /// shown of the branch meanwhile holds nothing of it
    /// ([`State::read_held`]).
    fn waits(&self, _branch: &str) -> Result<Option<Waits>> {
        Ok(None)
    }

    /// Why the records the branch keeps elsewhere are read as last
    /// fetched: the refusal of the last ask of their remote, while it
    /// stands; `None` where that ask was answered.
    fn stale(&self, _branch: &str) -> Option<ReadRefused> {
        None
    }

    /// This host's document of a standing refusal of `branch`'s remote,
    /// as last kept; kept on this host alone, beside the branch's records
    /// and never in them, so it decides nothing.
    fn refusal(&self, _branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    /// Keep `doc` as this host's document of a refusal of `branch`'s
    /// remote, in place of the one kept before, or, with `None`, remove it.
    fn keep_refusal(&self, _branch: &str, _doc: Option<&[u8]>) -> Result<()> {
        Ok(())
    }

    /// This host's document of a standing refusal of `branch`'s intake, its
    /// pull requests on the forge, beside its refusal of the remote and in
    /// the same form; kept on this host alone, so it decides nothing.
    fn intake_refusal(&self, _branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    /// Keep `doc` as this host's document of a refusal of `branch`'s
    /// intake, or, with `None`, remove it.
    fn keep_intake_refusal(&self, _branch: &str, _doc: Option<&[u8]>) -> Result<()> {
        Ok(())
    }

    /// This host's document of a standing refusal of the reads of
    /// `branch`'s pools' jobs, beside its refusal of the remote and in the
    /// same form; kept on this host alone, so it decides nothing.
    fn pool_refusal(&self, _branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    /// Keep `doc` as this host's document of a refusal of `branch`'s pools'
    /// reads, or, with `None`, remove it.
    fn keep_pool_refusal(&self, _branch: &str, _doc: Option<&[u8]>) -> Result<()> {
        Ok(())
    }

    /// The client id of this computer's copy of the store that holds the
    /// repository's branches, by which each event and each lead ref that it
    /// writes name it; empty where the store does not open, whose reads and
    /// commits then fail.
    fn client(&self) -> String;

    /// Commit facts that rest on nothing, an agent's own run among them, with the files that they name. Nobody can have
    /// changed what they read, so they stand at once, and no lock is held.
    fn note(&self, facts: Vec<Event>, files: Brought) -> Result<()>;

    /// What this process knows of its own lead of the branch, with those of
    /// the branch's events that wait for their place in the store's order.
    fn own(&self, branch: &str) -> Result<Own>;

    /// Change what this process knows of its lead of the branch, whole: no
    /// other change comes between. The events that wait are the store's to
    /// know. Once this returns for a push that goes out, each write that was
    /// decided before it stands or is refused, so whoever reads the branch
    /// now sees all that the push can rest on.
    fn change_own(&self, branch: &str, change: &mut dyn FnMut(&mut Own)) -> Result<()>;

    /// The number of the submission of the branch's repository that has the
    /// unique id `id`; none for one that the store does not hold.
    fn number_of(&self, branch: &str, id: &str) -> Result<Option<u64>>;

    /// Who is connected to the store that holds the branch's events. A
    /// store that cannot be reached is an answer, never an error.
    fn connected(&self, branch: &str) -> Result<connected::Connected>;

    /// [`State::connected`], from what the store's cloud answers now: asked
    /// right before this host takes a branch from another, or says that
    /// another's run is lost. Where the cloud does not answer, nobody is known
    /// to be gone, whatever its last answer said.
    fn connected_anew(&self, branch: &str) -> Result<connected::Connected> {
        self.connected(branch)
    }

    /// Whether `host` was not seen for `bound`, so that a run that it holds
    /// is lost. It says so only where the host is still absent as the cloud
    /// answers now. A host that is connected and can not lead is there: its
    /// claims and its runs go on.
    fn gone(&self, branch: &str, host: &str, bound: Duration) -> Result<bool> {
        let absent = |now: connected::Connected| match now.of(host) {
            connected::Presence::NotConnected { unseen } => unseen >= bound,
            _ => false,
        };
        Ok(absent(self.connected(branch)?) && absent(self.connected_anew(branch)?))
    }

    /// A person makes `branch` at `at`, whose policy says where it is to be:
    /// until it is there, no ref of it says that.
    fn makes(&self, _branch: &str, _at: &Rev) -> Result<()> {
        Ok(())
    }

    /// Something waits for a lead on the branch, which another host leads, or
    /// nothing does any more. The outcomes that nobody told and the landing of
    /// its base that the branch lacks are among it, which its events alone do
    /// not say. While something waits, who is there is watched.
    fn waits_for_a_lead(&self, _branch: &str, _waits: bool) -> Result<()> {
        Ok(())
    }

    /// Note what the branch's remote said to a push of this host from this
    /// clone, a push that changes nothing among them. The other hosts are
    /// told of a repository to which no clone of it here can push.
    fn remote_said(&self, _branch: &str, _said: RemoteSaid) -> Result<()> {
        Ok(())
    }

    /// Whether this host's waits after what the branch's remote refused it
    /// have ended. Each refusal in a row waits longer, up to `lease`.
    fn remote_waits(&self, _branch: &str, _lease: Duration) -> Result<RemoteWaits> {
        Ok(RemoteWaits::default())
    }

    /// Show `alive`, this host's sign of life, to every host of the
    /// repository. No event says it.
    fn shows(&self, alive: Alive) -> Result<()>;

    /// Every host's last sign of life, by host: something that changes
    /// with every one, and what it says.
    fn beats(&self) -> Result<BTreeMap<String, (String, Alive)>> {
        Ok(BTreeMap::new())
    }

    /// The beat of `host` this host last saw, and when it first saw it,
    /// by its own clock.
    fn observed_beat(&self, _host: &str) -> Result<Option<(String, String)>> {
        Ok(None)
    }

    /// Note that this host first saw `host`'s beat `marker` at `at`.
    fn observe_beat(&self, _host: &str, _marker: &str, _at: &str) -> Result<()> {
        Ok(())
    }

    /// The version of the branch's records this host last saw, and when it
    /// first saw it, by its own clock; kept on this host alone, so it decides
    /// nothing but when to try taking the branch
    /// (`a-taker-measures-the-lease-by-its-own-observation`).
    fn observed(&self, _branch: &str) -> Result<Option<(u64, String)>> {
        Ok(None)
    }

    /// Note that this host first saw `version` of the branch's records at
    /// `at`.
    fn observe(&self, _branch: &str, _version: u64, _at: &str) -> Result<()> {
        Ok(())
    }

    /// When this host last pushed `branch`'s landing that the forge refused,
    /// by its own clock; kept on this host alone, beside what it observed of
    /// the branch and never in its records, since a refusal in the same
    /// words writes nothing
    /// (`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
    fn held_pushed(&self, _branch: &str) -> Result<Option<String>> {
        Ok(None)
    }

    /// Note that this host pushed `branch`'s held landing at `at`.
    fn note_held_pushed(&self, _branch: &str, _at: &str) -> Result<()> {
        Ok(())
    }

    /// When this host, leading `branch`, last found room for each of its
    /// open runs that a live host could take, or first saw it open, by its
    /// own clock, by the run's `<candidate>/<run>`: what its wait before a
    /// pool is measured from. Kept on this host alone, beside what it
    /// observed of the branch and never in its records, so a host process
    /// that starts again keeps the measure and a new lead measures afresh
    /// (`a-taker-measures-the-lease-by-its-own-observation@3553d3e332cd`).
    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>>;

    /// Keep `waits` as `branch`'s [`State::pool_waits`], in place of what
    /// it kept.
    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()>;

    /// Make a submitted head fetchable by another machine that forms its
    /// combinations
    /// (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`):
    /// the core calls it only where another host leads the branch or this
    /// host may not. A profile with a remote pushes the head only where its
    /// copy of the remote's refs lacks it, and a push the remote took
    /// writes that copy, so a call made again costs nothing. Whether the
    /// remote took a push now.
    fn publish_head(&self, _branch: &str, _head: &Rev) -> Result<bool> {
        Ok(false)
    }

    /// A head whose submission has left the queue. A profile with a remote
    /// calls it only where its copy of the remote's refs holds the head, by
    /// this host's push or its last ask, and clears the copy after: a head
    /// never pushed costs no call.
    fn unpublish_head(&self, _branch: &str, _head: &Rev) -> Result<()> {
        Ok(())
    }

    /// Make a candidate fetchable by another machine that may run it: the
    /// core calls it only before a run of it is open to another live
    /// host's claim or is claimed for a pool. A profile with a remote
    /// pushes the candidate only where its copy of the remote's refs lacks
    /// it at `rev`, and a push the remote took writes that copy, so a call
    /// made again costs nothing. Whether the remote took a push now.
    fn publish_candidate(&self, _branch: &str, _id: &str, _rev: &Rev) -> Result<bool> {
        Ok(false)
    }

    /// A candidate no longer open to claims. A profile with a remote calls
    /// it only where its copy of the remote's refs holds the candidate, by
    /// this host's push or its last ask, and clears the copy after: a
    /// candidate never pushed costs no call.
    fn unpublish_candidate(&self, _branch: &str, _id: &str) -> Result<()> {
        Ok(())
    }

    /// Fetch the branch's work that other hosts made, every head submitted
    /// to it and every candidate open to claims, so combinations of them
    /// can be formed and runs claimed here: an act's ask of the remote,
    /// made only where a head or a candidate is lacking here.
    fn fetch_work(&self, _branch: &str) -> Result<()> {
        Ok(())
    }

    /// Fetch the one candidate `id` of the branch, by its own ref, so
    /// a place can be made at its revision here, however the run's
    /// claim reached this host.
    fn fetch_candidate(&self, _branch: &str, _id: &str) -> Result<()> {
        Ok(())
    }

    /// One file of the branch's finished records, by its name under
    /// [`FINISHED`], as last written.
    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>>;

    /// One file of the branch's finished records, by its name under
    /// [`FINISHED`], as the host holds it since its last ask of a remote,
    /// with no fetch, as [`State::read_held`] reads the live ones.
    fn read_finished_held(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.read_finished(branch, name)
    }

    /// Every file of the branch's finished records, by its name under
    /// [`FINISHED`], for a reader that asks for the branch's history.
    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>>;

    /// Commit each decision of `commit`, all or none, only where nothing that
    /// they read has changed since the version that they were made on
    /// (`a-decision-stands-only-if-nothing-that-it-read-has-changed@9321e3199972`),
    /// and only where each new submission has the number after the last. The
    /// files that they name, and the submitters, are kept before them.
    fn commit(&self, branch: &str, commit: StoreCommit) -> Result<Written>;

    /// Has `hand` make `act` of `branch`, which began and has no recorded
    /// end, on this thread, and gives back once its end is recorded. One
    /// that this process did not begin is looked at first, and made only
    /// where it did not happen. Another thread that works at it already goes
    /// on alone. The branch's queue goes on meanwhile
    /// (`a-call-that-can-wait-never-holds-a-queue@86cf773b3995`).
    fn work(&self, branch: &str, act: &OpenAct, hand: &dyn Hand) -> Result<()>;

    /// What this computer alone knows of `branch`, as the document that the
    /// core reads it as; none where it keeps nothing of it.
    fn facts(&self, _branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }

    /// Keep `events` of `branch` in this computer's own store, in one commit,
    /// and in memory how many tries met each problem that is open, by its id.
    /// Nothing of a branch rests on them. Events that the store does not take
    /// are kept in memory too, where [`State::facts`] and [`State::read`] have
    /// them, and are written with the next ones.
    fn keep_facts(
        &self,
        _branch: &str,
        _events: Vec<sluice_events::host::Event>,
        _tries: BTreeMap<String, u64>,
    ) -> Result<()> {
        Ok(())
    }

    /// Each branch that this computer keeps an open problem of.
    fn with_problems(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    /// Why this computer's own store took no event, while it takes none, for
    /// `sluice status`.
    fn facts_refused(&self) -> Option<String> {
        None
    }

    /// Keep what the work of `submission`, of `branch`, waits behind. It is
    /// kept on this computer alone, and [`State::read`] gives it back in the
    /// submission's document.
    fn keep_wait_behind(
        &self,
        _branch: &str,
        _submission: u64,
        _behind: u64,
        _why: BesideWhy,
    ) -> Result<()> {
        Ok(())
    }

    /// Every branch with records.
    fn branches(&self) -> Result<Vec<String>>;

    /// The number that the next submission to `branch` has: the one after
    /// the last of the count that the branch is in, which is the
    /// repository's. It is taken by the commit that uses it.
    fn next_number(&self, branch: &str) -> Result<NextNumber>;

    /// The lines of the repository's results log that `ask` names, one
    /// JSON document per line, as `branch`'s gate reads them: the branch
    /// is the one whose gate, session run or verdict reads them, and a
    /// profile that reads signed runs verifies them with the signers and
    /// keys that branch's own policy names, never another branch's. A
    /// line matching any of what `ask` names is answered; nothing else
    /// is (`a-run-counts-only-through-a-signer-the-gate-trusts`).
    fn results_for(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>>;

    /// Of the results that `ask` names, those that this computer recorded,
    /// signed or not: what its own tasks measured is read from them.
    fn own_results(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        self.results_for(branch, ask)
    }

    /// The open submissions of `branch` in the store whose copy has the
    /// client id `client`, by number: what stays behind in it where the lead
    /// moves to another store. None where this computer keeps no such store.
    fn open_in(&self, branch: &str, client: &str) -> Result<Option<Vec<u64>>>;

    /// The fingerprint of the key that this host signs with; none where it
    /// signs nothing.
    fn own_key(&self) -> Result<Option<String>>;

    /// The public half of the key that this host signs with, its algorithm
    /// and its base64 as a line of allowed signers holds them, with no
    /// comment of the key's file; none where it signs nothing.
    fn own_public(&self) -> Result<Option<String>>;

    /// Whether `branch`'s gate at `at` would count a run that `who` signs:
    /// the branch's own policy there names the signer, with a key that it
    /// lists for it, as [`State::results_for`] verifies the branch's runs.
    /// The signer's name alone, which another branch may give another key,
    /// is not enough (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
    fn lists(&self, branch: &str, at: &Rev, who: &connected::Signs) -> Result<bool>;

    /// Whether this computer holds another clone of the repository, in which
    /// the next step of a branch can run.
    fn has_another_clone(&self) -> Result<bool>;

    /// Each other clone of the repository that this computer still holds, by
    /// its common git directory.
    fn other_clones(&self) -> Result<Vec<std::path::PathBuf>> {
        Ok(Vec::new())
    }

    /// `lines`, results of `branch` that its gate reads only signed, one
    /// JSON document per line, signed with this computer's key, a statement
    /// for each run. Nothing is written: the event that records the results
    /// holds what this gives. A computer with no key fails, and one result
    /// that no statement can hold is a [`too_large::ResultTooLarge`].
    fn signed(&self, branch: &str, lines: &[u8]) -> Result<Signed>;

    /// `runs`, signed results of `branch` that this computer signed, with
    /// what the branch's gate reads of them, as [`State::signed`] gives it.
    fn counted(&self, branch: &str, runs: Vec<SignedRun>) -> Result<Signed>;

    /// The folder of this computer that keeps what failed runs printed, each
    /// under its digest ([`Printed::located`]), readable with no sluice
    /// running. A commit keeps them ([`StoreCommit::files`]), and only the
    /// last `KEPT_LOGS` combinations of a branch, and as many asks of it
    /// ([`log_kind`]), keep theirs
    /// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`).
    fn outputs(&self) -> String;

    /// The tasks of each of the branch's candidates under test, as last
    /// kept, by candidate. Beside the branch's records, never in a `read`
    /// of them, and kept on the host that runs the candidate.
    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>>;

    /// Keep a candidate's tasks in place of those kept before, or, with
    /// `None`, remove them. Moves no version.
    fn put_progress(
        &self,
        branch: &str,
        candidate: &str,
        tasks: Option<&[TaskProgress]>,
    ) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GitHub's refusals of a push for its workflows, by who pushes, and none
    /// of its others.
    #[test]
    fn a_refusal_for_a_workflow_is_told_from_any_other() {
        for (who, lacks) in [
            ("a GitHub App", "`workflows` permission"),
            ("an OAuth App", "`workflow` scope"),
            ("a Personal Access Token", "`workflow` scope"),
        ] {
            assert!(bars_workflows(&format!(
                "! [remote rejected] main -> main (refusing to allow {who} to create or update \
                 workflow `.github/workflows/ci.yml` without {lacks})"
            )));
        }
        for other in [
            "push declined due to repository rule violations",
            "remote: - .github/workflows/ci.yml holds a secret",
            "Permission to o/r.git denied to app[bot].",
        ] {
            assert!(!bars_workflows(other), "{other}");
        }
    }

    /// Two checks whose names differ only in their case have a file each, on a
    /// disk that tells no case apart too.
    #[test]
    fn checks_that_differ_only_in_case_have_a_file_each() {
        let printed = Printed {
            checks: ["App:test", "app:test"]
                .map(|check| (check.to_string(), check.to_string()))
                .into(),
            ..Printed::default()
        };
        let names = printed.parts().into_iter().map(|(name, _)| name);
        let names: std::collections::BTreeSet<_> = names.map(|n| n.to_lowercase()).collect();
        assert_eq!(names.len(), 2, "{names:?}");
    }

    /// A host that reads no approvals fails each read, saying so, for an
    /// artifact in any drive, and through a reference as by value.
    #[test]
    fn no_approvals_reads_none_and_says_so() {
        for drive in ["local", "acme"] {
            let said = NoApprovals.approvals(drive, &"a".repeat(40)).unwrap_err();
            assert_eq!(said.to_string(), "this host reads no approvals");
        }
        let by_ref: &dyn Approvals = &NoApprovals;
        assert!(!(&by_ref).reads());
        assert_eq!(
            (&by_ref).approvals("local", "abc").unwrap_err().to_string(),
            NO_APPROVALS
        );
    }

    /// A process that keeps no store reads no list and adds to none, saying
    /// so, through a reference as by value.
    #[test]
    fn no_quarantine_reads_no_list() {
        assert_eq!(NoQuarantine.list().unwrap_err().to_string(), NO_QUARANTINE);
        let by_ref: &dyn Quarantine = &NoQuarantine;
        assert_eq!(
            (&by_ref).list().unwrap_err().to_string(),
            "this process keeps no store"
        );
        let flaky = QuarantineEvent::Flaky {
            task: "app:test".into(),
            test: "app::cli::a_refund_is_refused".into(),
            branch: "main".into(),
            revision: "r1".into(),
            combination: "c1".into(),
            found_at: "2026-12-14T10:00:00Z".into(),
            cause: None,
        };
        assert_eq!(
            NoQuarantine.add(&[flaky]).unwrap_err().to_string(),
            NO_QUARANTINE
        );
        assert_eq!(NoQuarantine.leads().unwrap_err().to_string(), NO_QUARANTINE);
        assert_eq!(NoQuarantine.default_branch(), None);
    }

    fn refused(note: Option<&str>) -> ReadRefused {
        ReadRefused {
            remote: "origin".into(),
            asked: "refs/heads/main".into(),
            said: "remote: Repository not found.\nfatal: repository 'https://github.com/acme/app.git/' not found".into(),
            note: note.map(str::to_string),
        }
    }

    /// The round's word to whoever ran it is today's: the branch as git
    /// names it, git's words, and the note on the next line.
    #[test]
    fn a_refused_read_says_what_it_said_before() {
        assert_eq!(
            refused(None).to_string(),
            "fetching main from origin failed: remote: Repository not found.\n\
             fatal: repository 'https://github.com/acme/app.git/' not found"
        );
        assert_eq!(
            refused(Some("origin refused a token made 5s ago")).to_string(),
            "fetching main from origin failed: remote: Repository not found.\n\
             fatal: repository 'https://github.com/acme/app.git/' not found\n\
             origin refused a token made 5s ago"
        );
        let state = ReadRefused {
            asked: "refs/sluice/state/main".into(),
            ..refused(None)
        };
        assert!(state
            .to_string()
            .starts_with("fetching refs/sluice/state/main from origin failed: "));
    }

    fn report() -> RunReport {
        RunReport {
            tasks: vec![TaskResult {
                task: "app:test".into(),
                hash: "h1".into(),
                outcome: Outcome::Pass,
                source: Source::Ran { host: "box".into() },
                took_ms: None,
                attempts: None,
                tests: None,
                figures: Default::default(),
            }],
            executor: Enforced {
                kind: "open".into(),
                confined: false,
                processors: None,
                memory: None,
                network: None,
                docker: false,
                grant: None,
            },
            missing: vec![],
            not_run: vec![],
            dependencies: vec![],
            failed_by: vec![],
            timed_out: false,
            detail: None,
            kept_out: vec![],
            never_cached: Vec::new(),
            refusals_unread: None,
            refused: None,
        }
    }

    /// A fail, a check failed by a task it depends on and a check left
    /// without a result each fail a run; a check not run alone does not.
    #[test]
    fn a_run_fails_on_a_fail_a_failed_dependency_or_a_missing_check() {
        assert!(!report().failed());
        let mut fail = report();
        fail.tasks[0].outcome = Outcome::Fail;
        assert!(fail.failed());
        let by = RunReport {
            failed_by: vec![FailedBy {
                task: "root:all".into(),
                by: vec!["app:test".into()],
            }],
            ..report()
        };
        assert!(by.failed());
        let missing = RunReport {
            missing: vec!["root:all".into()],
            ..report()
        };
        assert!(missing.failed());
        let not_run = RunReport {
            not_run: vec![NotRun {
                task: "root:all".into(),
                reason: "exited 77".into(),
                key: None,
                file: None,
            }],
            ..report()
        };
        assert!(!not_run.failed());
    }

    /// A result written before results carried their tests reads with
    /// none, and one with none is written with no `tests` key.
    #[test]
    fn a_task_result_written_before_tests_reads_with_none() {
        let before = r#"{"task":"app:test","hash":"h1","outcome":"fail","source":{"ran":{"host":"box"}},"took_ms":12,"attempts":1}"#;
        let read: TaskResult = serde_json::from_str(before).unwrap();
        assert_eq!(read.tests, None);
        let written = serde_json::to_value(&read).unwrap();
        assert!(written.get("tests").is_none(), "{written}");
        assert_eq!(
            written,
            serde_json::from_str::<serde_json::Value>(before).unwrap()
        );
        let unread = TaskResult {
            tests: Some(TaskTests::Unread {
                why: "not JUnit".into(),
            }),
            ..read
        };
        let back: TaskResult =
            serde_json::from_str(&serde_json::to_string(&unread).unwrap()).unwrap();
        assert_eq!(back, unread);
    }

    /// The core finds a refused read under whatever context a caller
    /// added, and finds none in an error that holds none.
    #[test]
    fn a_refused_read_is_found_under_added_context() {
        let e = anyhow::Error::new(refused(None))
            .context("reading main")
            .context("a round of main");
        assert_eq!(read_refused(&e), Some(&refused(None)));
        assert!(format!("{e:#}").ends_with("not found"), "{e:#}");
        assert_eq!(read_refused(&anyhow::anyhow!("main does not exist")), None);
    }

    /// A submission by name is told by its form alone, its head its work; a
    /// worktree's own names no head, and a request's work is its `pull/<n>`.
    #[test]
    fn a_submission_by_name_is_its_head_as_its_work() {
        let from = |worktree: &str, head: Option<&str>| Submitter {
            agent: "agent".into(),
            worktree: worktree.into(),
            path: None,
            head: head.map(str::to_string),
            host: None,
            session: None,
        };
        assert!(from("bolt/x", Some("bolt/x")).by_name());
        assert!(!from("bolt/x", None).by_name());
        assert!(!from("pull/7", Some("bolt/x")).by_name());
        assert!(!from("unit/a", Some("bolt/x")).by_name());
    }

    /// A line matching any of what is asked is answered whole, and
    /// nothing else; an ask for every line answers the log.
    #[test]
    fn a_result_ask_answers_the_lines_it_names() {
        let log = b"{\"task\":\"a:test\",\"hash\":\"h1\",\"combination\":\"c1\"}\n\
                    {\"task\":\"b:test\",\"hash\":\"h2\",\"combination\":\"c2\"}\n\
                    {\"task\":\"c:test\",\"hash\":\"h3\",\"combination\":\"c3\"}\n\
                    not a line\n";
        let lines = |ask: &ResultAsk| String::from_utf8(ask.answer(log)).unwrap();
        assert_eq!(lines(&ResultAsk::default()), "");
        let by_key = lines(&ResultAsk::default().key("a:test", "h1"));
        assert!(
            by_key.contains("a:test") && by_key.lines().count() == 1,
            "{by_key}"
        );
        assert_eq!(lines(&ResultAsk::default().key("a:test", "h2")), "");
        let any = ResultAsk::default()
            .combination(&Rev("c2".into()))
            .task("c:test");
        assert_eq!(lines(&any).lines().count(), 2, "{}", lines(&any));
        assert_eq!(ResultAsk::every().answer(log), log.to_vec());
        assert!(ResultAsk::default().is_empty() && !ResultAsk::every().is_empty());
    }

    /// A check seam that takes every default: what a profile with no list of
    /// tasks and no workflow answers.
    struct Silent;

    impl Tests for Silent {
        fn one_command(&self, _: &Settings) -> Result<bool> {
            unreachable!()
        }
        fn start(&self, _: &RunRequest, _: Part) -> Result<RunHandle> {
            unreachable!()
        }
        fn hold(&self, _: RunKind, _: &str, _: &DeclaredCost) -> Result<Option<Part>> {
            unreachable!()
        }
        fn hold_take(&self, _: &str, _: &GoesLast, _: &DeclaredCost) -> Result<Option<Part>> {
            unreachable!()
        }
        fn progress(&self, _: &RunHandle) -> Result<Progress> {
            unreachable!()
        }
        fn found(&self, _: &str) -> Result<Option<Found>> {
            unreachable!()
        }
        fn unmet(&self, _: &Limits) -> Result<Option<String>> {
            unreachable!()
        }
        fn switched(&self, _: &RunHandle) -> Result<Option<String>> {
            unreachable!()
        }
        fn refused(&self, _: &RunHandle) -> Result<Refusals> {
            unreachable!()
        }
        fn bound(&self) -> Result<usize> {
            unreachable!()
        }
        fn platform(&self) -> Result<Platform> {
            unreachable!()
        }
        fn running(&self) -> Result<Running> {
            unreachable!()
        }
        fn host_room(&self) -> Result<HostRoom> {
            unreachable!()
        }
        fn proven(&self, _: &RunHandle, _: &RunReport) -> Result<Proof> {
            unreachable!()
        }
        fn session_runs(&self) -> Result<Vec<HostRun>> {
            unreachable!()
        }
        fn logs(&self, _: &RunHandle, _: &[String]) -> Result<RunLogs> {
            unreachable!()
        }
        fn whole_logs(&self, _: &RunHandle, _: &[String]) -> Result<RunLogs> {
            unreachable!()
        }
        fn tasks(&self, _: &RunHandle) -> Result<Vec<TaskProgress>> {
            unreachable!()
        }
        fn timed(&self, _: &RunHandle) -> Result<Vec<TaskProgress>> {
            unreachable!()
        }
    }

    /// A check seam with no list of tasks refuses no workflow and is asked
    /// for no list, so nothing it serves fails the settings check by one;
    /// and a refused list is found by its type under a start's error.
    #[test]
    fn a_check_seam_with_no_list_refuses_nothing() {
        let pools = [PoolRead {
            name: "forge".into(),
            kind: ("github".into(), Setting::Tables(vec![Settings::new()])),
            runners: BTreeMap::new(),
        }];
        struct Unread;
        impl Tree for Unread {
            fn file(&self, _: &str) -> Result<Option<Vec<u8>>> {
                panic!("a file was read")
            }
        }
        let of = WorkflowsOf {
            tree: TreeRead {
                pools: pools.into(),
                tree: &Unread,
            },
            own: None,
            cut_from: None,
            followed: None,
        };
        assert_eq!(Silent.workflows(&of).unwrap(), []);
        let listing = Listing {
            entries: vec!["#nope".into()],
            tests: Settings::new(),
        };
        let at = Rev::new("abc");
        assert_eq!(Silent.listed(&at, &listing).unwrap(), Listed::NotAsked);
        let there = Silent.listed_in(Path::new("/w"), &listing).unwrap();
        assert_eq!(there, Listed::NotAsked);
        assert_eq!(there.refused(), None);

        let given = |missing: &[&str]| {
            Listed::Given {
                missing: missing.iter().map(|m| m.to_string()).collect(),
            }
            .refused()
        };
        assert_eq!(given(&[]), None);
        let refused = given(&["#nope"]).expect("a refusal");
        let e = StartFailed::at(StartFailed::RUNNER, refused.clone().into()).context("starting");
        assert_eq!(settings_refused(&e), Some(&refused));
        assert_eq!(start_failed(&e), None);
    }

    /// A refusal of a rule of a release ends with the rule's name, in its
    /// words and in its record; any other names none; and a record an older
    /// sluice wrote, with no rule, reads as it did.
    #[test]
    fn a_refusal_ends_with_its_rule() {
        let older = r#"{"file":"ci.yml","line":3,"why":"it is not YAML"}"#;
        let mut refusal: SettingsRefusal = serde_json::from_str(older).unwrap();
        assert_eq!(refusal.rule, None);
        assert_eq!(refusal.to_string(), "ci.yml line 3: it is not YAML");
        assert_eq!(serde_json::to_string(&refusal).unwrap(), older);

        refusal.rule = Some("a-rule".into());
        assert_eq!(
            refusal.to_string(),
            "ci.yml line 3: it is not YAML (a-rule)"
        );
        let written = serde_json::to_string(&refusal).unwrap();
        assert!(written.ends_with(r#","rule":"a-rule"}"#), "{written}");
        assert_eq!(
            serde_json::from_str::<SettingsRefusal>(&written).unwrap(),
            refusal
        );
        // The version that judged it stands before the rule.
        refusal.sluice = Some("0.9.1".into());
        assert_eq!(
            refusal.to_string(),
            "ci.yml line 3: it is not YAML (judged by sluice 0.9.1) (a-rule)"
        );
        let nowhere = SettingsRefusal {
            why: "refused".into(),
            rule: Some("a-rule".into()),
            ..SettingsRefusal::default()
        };
        assert_eq!(nowhere.to_string(), "refused (a-rule)");
    }
}
