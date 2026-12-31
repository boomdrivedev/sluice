//! The core of sluice: the policy, the records, the chain's order, forming,
//! verdicts, attribution, the window and the landing, as one step
//! function over a branch's records.
//!
//! The core does no I/O but through the five seams of `sluice-seams`
//! (`each-seam-is-bound-by-naming-one-profile`), names no tool, and holds
//! nothing between steps outside the records.

pub mod acts;
pub mod after_merge;
pub mod approvals;
pub mod asked;
pub mod branches;
pub mod costs;
pub mod deliveries;
pub mod equip;
pub mod host_facts;
pub mod life;
pub mod line;
pub mod links;
pub mod machine;
pub mod notice;
pub mod ops;
pub mod order;
pub mod overview;
pub mod owed;
pub mod policy;
pub mod preview;
pub mod proof;
#[cfg(test)]
#[path = "../../sluice-events/tests/published/mod.rs"]
mod published;
mod pushes;
pub mod quarantine;
pub mod records;
pub mod refused;
pub mod refused_writes;
pub mod release;
pub mod session;
pub mod settings;
pub mod start_failures;
pub mod step;
pub mod takes;
pub mod text;
pub mod told;
mod turns;
pub mod unread;
pub mod untrusted;
pub mod verdict;
pub mod verdict_view;
pub mod workflows;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use sluice_seams::event_refused::event_refused;
use sluice_seams::{
    Approvals, Branch, Checkout, Deliveries, Driver, Listed, Listing, Pushing, Quarantine,
    ReadRefused, Rev, State, StoreCommit, Tests, Written,
};

use tracing::debug;

use crate::line::Line;
use crate::machine::log::held;
use crate::policy::{Policy, Rules, POLICY_PATH};
use crate::records::{parse_lines, ResultLine, Submission};
use crate::refused::Refusal;
use crate::turns::OrWaits;

pub use after_merge::{AfterMerge, FailedAfterMerge};
pub use asked::{Answer, AskRefusal, Asked, Cause, CheckAnswer, NoTasks, RunAnswer, Stands};
pub use notice::notice;
pub use ops::{
    Accepted, AmendRefusal, AwaitingApproval, BranchHeld, CopyDiffers, CopyHow, Forecast,
    Forecasted, GroupRequest, KeptOut, LeftOut, Lookup, QuarantineWait, Refused, Requester,
    Several, Status, SubmitHead, SubmitRefusal, SubmitRequest, SubmittedHead, Unread,
    WithdrawRefusal, Withdrew,
};
pub use owed::{
    Collect, ConfirmAs, Confirmation, Confirmations, DeliveryView, OutcomesRead, Owed, OwedOutcome,
    OwedView, ReadOutcome, ReaderView, UnreadStore,
};
pub use step::{
    AnyLands, JobRead, JobStart, Lands, LeadMoved, MayLand, NoHost, Round, SignedResult, Started,
    Step, Unsigned,
};

/// The `tracing` target of a failure's output, one event per failed task
/// with the output as its message: telemetry sends it as its level says,
/// and nothing reads it back. The kept copy is the record.
pub const OUTPUT: &str = "sluice::output";

/// The attributes a metric sluice sends may carry, and nothing else: its
/// repository, its branch and, where it has one, its outcome, so no metric
/// carries a value that grows with each run
/// (`metrics-grow-with-branches-not-submissions`). The round's tests hold
/// every metric event to the list.
pub const METRIC_KEYS: [&str; 3] = ["sluice.repository", "sluice.branch", "sluice.outcome"];

/// The metrics the core gives in seconds, each declared with the unit `s`
/// where it is sent, so a backend shows a time and not a bare number.
pub const SECONDS: [&str; 6] = [
    "sluice.submission.landed_after",
    "sluice.candidate.tested_for",
    "sluice.tasks.time_saved",
    "sluice.submission.waited",
    "sluice.submission.tested",
    "sluice.run.waited_for_room",
];

/// The metrics sluice gives in bytes, each declared with the unit `By`
/// where it is sent, so a backend shows a size and not a bare number.
pub const BYTES: [&str; 2] = ["sluice.host.memory.held", "sluice.host.memory.allocation"];

/// The time, for the records' timestamps. Not a seam: the environment.
pub trait Clock {
    fn now(&self) -> DateTime<Utc>;
}

/// What the claim of a pool's run begins with.
const CLAIM: &str = "pool/";

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// The five seams, each bound by one profile
/// (`each-seam-is-bound-by-naming-one-profile`), the deliveries of the
/// stores the host keeps, where each outcome is an event of its drive's
/// store (`sluices-outcomes-are-events-of-its-store`), and the approvals it
/// reads of them, which a manual branch's gate counts
/// (`an-approval-lets-through-only-the-artifact-it-names@65f106971a42`).
#[derive(Clone, Copy)]
pub struct Seams<'a> {
    pub checkout: &'a dyn Checkout,
    pub tests: &'a dyn Tests,
    pub branch: &'a dyn Branch,
    pub driver: &'a dyn Driver,
    pub state: &'a dyn State,
    pub deliveries: &'a dyn Deliveries,
    pub approvals: &'a dyn Approvals,
    /// The repository's list of quarantined tests, which a branch whose
    /// policy has a `[quarantine]` table reads in its verdicts.
    pub quarantine: &'a dyn Quarantine,
}

/// What a forecast read as the host holds the repository could not form
/// from, since the host process's reading did not bring it to the host. A
/// forecast asks a reading afresh once; where that reading is current and
/// still brings no revision of a branch, the branch is no branch, refused
/// as one; anything else still lacking is said as a read it could not make.
/// Work the host lacks fails no forecast: it leaves a head out, and forms
/// a combination again ([`Forecasted::left_out`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unheld {
    /// The branch named: the host holds no revision of it.
    Branch(String),
}

impl std::fmt::Display for Unheld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self {
            Unheld::Branch(b) => format!("a revision of {b}"),
        };
        write!(
            f,
            "the host process's reading did not bring {what} to this host"
        )
    }
}

impl std::error::Error for Unheld {}

pub struct Sluice<'a> {
    seams: Seams<'a>,
    clock: &'a dyn Clock,
    peer: Peer,
    /// Whether it reads the policy only as far as guarding needs.
    guarding: bool,
    /// Whether it reads every branch as the host holds it since the host
    /// process's last ask, asking no remote: a one-shot read's. A round
    /// never reads held.
    held: bool,
    /// Each policy read, by the revision it was read at.
    policies: Keeping<'a>,
    /// Where it keeps the sign of life its rounds show, which outlives it,
    /// so the host process shows it again between them.
    alive: Option<&'a SignOfLife>,
    /// Whether the host process releases the places nobody can use apart
    /// from this sluice's rounds, so a round releases none of them itself.
    releases_apart: bool,
}

/// This host's sign of life as a round last showed it, kept beside a
/// binding across its passes, so `sluice host` shows it again on a clock
/// of its own, whatever a round or a release takes
/// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`): the
/// system it named, and how many times a round showed it.
#[derive(Default)]
pub struct SignOfLife {
    /// The system the last round's sign of life named, where a round
    /// showed one.
    shown: std::sync::Mutex<Option<Option<String>>>,
    rounds: std::sync::atomic::AtomicU64,
}

impl SignOfLife {
    /// How many times a round showed it.
    pub fn rounds(&self) -> u64 {
        self.rounds.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A round showed it, naming `home`.
    fn shown(&self, home: Option<&str>) {
        *self
            .shown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(home.map(str::to_string));
        self.rounds
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// The system the last round named, where a round showed it.
    fn last(&self) -> Option<Option<String>> {
        self.shown
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Each policy a reader read, by the revision it was read at and whether it
/// was read whole or only as far as guarding needs: what the policy's bytes
/// decided there, the policy, no policy file, or the words it was refused
/// with. A read that failed, an object missing or git's own I/O, decided
/// nothing and is not kept. Each pass of `sluice run`, each watch tick and
/// each wait's read marks the revisions it used, and
/// [`Policies::next_pass`] drops those the last did not use, so what is
/// kept is at most a policy per branch and worktree in sight. A policy at a
/// revision is a function of that revision's bytes and of this sluice:
/// keeping it holds nothing the core decides between steps.
#[derive(Default)]
pub struct Policies {
    policies: Used<(Rev, bool), Decided>,
    /// What a tree's settings came to, by what they are a function of as a
    /// policy is ([`SettingsKey`]).
    settings: Used<SettingsKey, settings::SettingsRead>,
    /// The entries no task of a revision's tree gives, of those asked, by
    /// the runner's own list there. A list refused, or a runner that could
    /// not be started, is asked again.
    missing: Used<(Rev, Vec<String>), Vec<String>>,
    /// The checks that a change cannot alter, as a pool's start reads them
    /// round after round while the work ahead has not landed. A reading that
    /// failed is asked again.
    unaffected: Used<ChangeKey, machine::checks::Unaffected>,
    /// The tasks of the required checks at a revision, of a branch that
    /// pushes its runs' files, as every round asks which of them make files.
    held: Used<(Rev, Vec<String>), BTreeMap<String, sluice_seams::TasksHeld>>,
    /// Whether a commit's history holds another commit, by the pair, the
    /// newer first.
    contained: Used<(Rev, Rev), bool>,
    /// The outcomes whose delivery is known to be done with.
    delivered: Delivered,
}

/// The outcomes, by their branch and key, whose deliveries a round found
/// done with, so none reads a store for them again. What it forgets, a
/// round reads anew.
#[derive(Default)]
struct Delivered(Mutex<BTreeMap<String, BTreeSet<String>>>);

impl Delivered {
    fn of(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, BTreeSet<String>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn holds(&self, branch: &str, key: &str) -> bool {
        self.of().get(branch).is_some_and(|keys| keys.contains(key))
    }

    fn add(&self, branch: &str, key: &str) {
        let mut of = self.of();
        of.entry(branch.into()).or_default().insert(key.into());
    }

    fn keep_only(&self, branch: &str, kept: impl Fn(&str) -> bool) {
        if let Some(keys) = self.of().get_mut(branch) {
            keys.retain(|key| kept(key));
        }
    }
}

/// What a reading of a tree's settings is a function of: the tree's
/// revision, the branch its work lands on, that branch's own current
/// revision, at a submit the one the head was cut from, and that of the
/// branch it follows.
type SettingsKey = (Rev, String, Option<Rev>, Option<Rev>, Option<Rev>);

/// What a reading of a change is a function of: the branch's revision, whose
/// policy names the tests, the two revisions, and the required checks.
type ChangeKey = (Rev, Rev, Rev, Vec<String>);

/// What a reader keeps, by key, with the keys it used since the last pass.
struct Used<K, V>(std::sync::Mutex<(BTreeMap<K, V>, BTreeSet<K>)>);

impl<K, V> Default for Used<K, V> {
    fn default() -> Self {
        Used(std::sync::Mutex::new((BTreeMap::new(), BTreeSet::new())))
    }
}

impl<K: Ord + Clone, V: Clone> Used<K, V> {
    fn locked(&self) -> std::sync::MutexGuard<'_, (BTreeMap<K, V>, BTreeSet<K>)> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn next_pass(&self) {
        let mut held = self.locked();
        let used = std::mem::take(&mut held.1);
        held.0.retain(|k, _| used.contains(k));
    }

    fn get(&self, key: &K) -> Option<V> {
        let mut held = self.locked();
        let found = held.0.get(key).cloned();
        if found.is_some() {
            held.1.insert(key.clone());
        }
        found
    }

    fn keep(&self, key: K, value: V) {
        let mut held = self.locked();
        held.1.insert(key.clone());
        held.0.insert(key, value);
    }
}

/// What a policy's bytes decided at a revision.
#[derive(Clone)]
enum Decided {
    Read(Option<Policy>),
    /// The words it was refused with, beneath the revision's, and its bytes.
    Refused(String, Vec<u8>),
}

impl Policies {
    /// Start a pass, a tick or a wait's read: forget every policy the last
    /// did not use, and every reading of a tree's settings.
    pub fn next_pass(&self) {
        self.policies.next_pass();
        self.settings.next_pass();
        self.missing.next_pass();
        self.unaffected.next_pass();
        self.held.next_pass();
        self.contained.next_pass();
    }
}

/// The policies a sluice keeps: its own, or a store it was given that
/// outlives it.
enum Keeping<'a> {
    Own(Policies),
    Shared(&'a Policies),
}

impl std::ops::Deref for Keeping<'_> {
    type Target = Policies;

    fn deref(&self) -> &Policies {
        match self {
            Keeping::Own(p) => p,
            Keeping::Shared(p) => p,
        }
    }
}

/// Who this instance is among the hosts that keep a branch whose records
/// are on its remote, and the lease it waits out before it takes one
/// another instance keeps (`a-taker-measures-the-lease-by-its-own-observation`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub name: String,
    /// The repository this sluice acts in, as its metrics name it,
    /// `sluice.repository`: one host process holds every repository of
    /// its user, so a branch alone tells none apart
    /// (`metrics-grow-with-branches-not-submissions`).
    pub repository: String,
    pub lease: std::time::Duration,
    /// How long a host's sign of life may stand before its claims lapse
    /// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
    pub alive: std::time::Duration,
    /// The signer this host's results are signed by, where it has a
    /// signing key; it claims runs only of branches that trust it.
    pub signer: Option<String>,
    /// The systems this host runs, by the policy's names; `None` for
    /// the one system it is.
    pub systems: Option<Vec<String>>,
    /// The span an outcome this host's rounds record is owed before it
    /// expires, the host's `[deliveries] expire_after`.
    pub expire_after: std::time::Duration,
    /// The version of this sluice, as its package names it, by which each
    /// refusal of the settings check says who judged; `None` where its
    /// package names none.
    pub version: Option<String>,
}

/// An outcome's span where the host sets no `[deliveries] expire_after`:
/// a week.
pub const EXPIRE_AFTER: std::time::Duration = std::time::Duration::from_secs(168 * 60 * 60);

impl Default for Peer {
    fn default() -> Self {
        Peer {
            name: "this-host".into(),
            repository: "this-repository".into(),
            lease: std::time::Duration::from_secs(300),
            alive: std::time::Duration::from_secs(120),
            signer: None,
            systems: None,
            expire_after: EXPIRE_AFTER,
            version: None,
        }
    }
}

/// How many times a write refused because the records moved is tried
/// again from a fresh read before the call gives up.
const WRITE_TRIES: usize = 16;

impl<'a> Sluice<'a> {
    pub fn new(seams: Seams<'a>, clock: &'a dyn Clock) -> Self {
        Sluice {
            seams,
            clock,
            peer: Peer::default(),
            guarding: false,
            held: false,
            policies: Keeping::Own(Policies::default()),
            alive: None,
            releases_apart: false,
        }
    }

    /// The same sluice, keeping in `alive` the sign of life its rounds
    /// show, which outlives it: `sluice host` shows it again between its
    /// rounds ([`Sluice::show_alive_again`]).
    pub fn showing(self, alive: &'a SignOfLife) -> Self {
        Sluice {
            alive: Some(alive),
            ..self
        }
    }

    /// The same sluice, its rounds releasing no place whose worktree is
    /// gone and no preview nobody can use: `sluice host` releases them
    /// apart from its passes, so a long release holds no round.
    pub fn releasing_apart(self) -> Self {
        Sluice {
            releases_apart: true,
            ..self
        }
    }

    /// The same sluice, keeping the policies it reads in `policies`, which
    /// outlive it: a reader that makes a sluice per pass keeps them across
    /// its passes.
    pub fn keeping(self, policies: &'a Policies) -> Self {
        Sluice {
            policies: Keeping::Shared(policies),
            ..self
        }
    }

    /// Start a pass of `sluice run`, a watch tick or a wait's read: the
    /// policies the last did not use are forgotten.
    pub fn next_pass(&self) {
        self.policies.next_pass();
    }

    /// The same sluice, as `peer` among the hosts of a branch whose
    /// records are on its remote.
    pub fn as_peer(self, peer: Peer) -> Self {
        Sluice { peer, ..self }
    }

    /// The same sluice, for branch protection: it reads the policy only as
    /// far as guarding needs, [`Policy::guarding`].
    pub fn guarding(self) -> Self {
        Sluice {
            guarding: true,
            ..self
        }
    }

    /// The seams this sluice is bound to, for a reader of the records.
    pub fn seams(&self) -> Seams<'a> {
        self.seams
    }

    fn now(&self) -> String {
        self.clock.now().to_rfc3339_opts(SecondsFormat::Secs, true)
    }

    fn read_line(&self, branch: &str) -> Result<Line> {
        // What waits is read first: one that gets its place between the two
        // reads is one that waits here, and never the other way round.
        let own = self.seams.state.own(branch)?;
        let mut line = Line::load(branch, self.state_read(branch)?)?.with_own(own);
        held::forget_moot(&mut line);
        Ok(line)
    }

    /// The branch as the host holds it since its last ask, asking no remote.
    pub(crate) fn held_line(&self, branch: &str) -> Result<Line> {
        let own = self.seams.state.own(branch)?;
        Ok(Line::load(branch, self.seams.state.read_held(branch)?)?.with_own(own))
    }

    /// The branch's live records: as the host holds them since the last
    /// ask where this sluice reads held, and read afresh otherwise.
    fn state_read(&self, branch: &str) -> Result<sluice_seams::Snapshot> {
        match self.held {
            true => self.seams.state.read_held(branch),
            false => self.seams.state.read(branch),
        }
    }

    /// The branch's revision: as the host holds it, with no fetch, where
    /// this sluice reads held, and read as a round reads it otherwise.
    pub fn branch_read(&self, branch: &str) -> Result<Option<Rev>> {
        match self.held {
            true => self.seams.branch.held(branch),
            false => self.seams.branch.fetch(branch),
        }
    }

    /// Whether it reads every branch as the host holds it.
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// The same sluice, reading every branch as the host holds it since the
    /// host process's last ask, asking no remote: a one-shot read's, once
    /// the host process's reading is current. A round refuses to run under
    /// it, and so does every read that would ask.
    pub fn holding(self) -> Self {
        Sluice { held: true, ..self }
    }

    /// Commit what was decided over `line` since it was read. What this host
    /// could not read of the branch, and no event says yet, goes in the same
    /// commit, each at the time it happened, and once written is marked so.
    fn write(&self, line: &Line) -> Result<Written> {
        self.carry(line, false)
    }

    /// [`Sluice::write`]; with `always`, what this host could not read is
    /// written even when nothing else was decided over `line`.
    fn carry(&self, line: &Line, always: bool) -> Result<Written> {
        let branch = line.branch.as_str();
        let state = self.seams.state;
        // Read again where it is lost, so no event says it, and a write that
        // is refused leaves it true.
        for (submission, (behind, why)) in &line.waits_behind {
            state.keep_wait_behind(branch, *submission, *behind, *why)?;
        }
        if line.pending.is_empty() && line.host_events.is_empty() && !always {
            return Ok(Written::Written(line.version));
        }
        let refusal = self.refusal(branch)?;
        let intake = self.intake_refusal(branch)?;
        let pool = self.pool_refusal(branch)?;
        let unwritten = |r: &Option<Refusal>, of| {
            let facts = r.as_ref().map(|r| r.unwritten(of));
            facts.unwrap_or_default()
        };
        let mut carried = unwritten(&refusal, refused::Of::Remote);
        carried.extend(unwritten(&intake, refused::Of::Intake));
        carried.extend(unwritten(&pool, refused::Of::Pool));
        let mut with = std::borrow::Cow::Borrowed(line);
        let mut said = true;
        for (at, request) in &carried {
            let settled = self.settle(with.to_mut(), at, request.clone());
            said &= settled.or_waits()?.is_some();
        }
        // What the store refused of them is said again by a later write.
        if !said {
            carried.clear();
        }
        if with.pending.is_empty() {
            if self.keep_facts(&with) {
                self.facts_written(branch, refusal, intake, pool);
            }
            return Ok(Written::Written(line.version));
        }
        #[cfg(debug_assertions)]
        with.is_what_its_events_give(&self.client())?;
        // What an event is of is read from the branch as it was before it.
        let before = match line.own.refused.is_empty() {
            true => None,
            false => Some(self.read_line(branch)?),
        };
        let written = state.commit(
            branch,
            StoreCommit {
                read_at: line.version,
                events: with.pending.clone(),
                files: with.brought.clone(),
                submitters: with.submitters.clone(),
                push_out: line.own.push == Pushing::Out,
            },
        );
        let written = match written {
            Ok(written) => written,
            Err(e) => {
                let Some(refused) = event_refused(&e) else {
                    return Err(e);
                };
                // Whoever asked for it is told. Any other is held from now on,
                // and what does not rest on it is decided again.
                let (event, now) = (&with.pending[refused.at], self.now());
                if held::is_asked(event) {
                    return Err(e);
                }
                let before = match before {
                    Some(before) => before,
                    None => self.read_line(branch)?,
                };
                let around = held::Around {
                    before: &before,
                    after: &with,
                    said: &with.pending,
                };
                state.change_own(branch, &mut |own| {
                    held::refuse(own, around, event, &refused.words, &now);
                })?;
                tracing::warn!(sluice.branch = branch, "{branch}: {e:#}");
                return Ok(Written::Refused);
            }
        };
        if let Written::Written(_) = written {
            let around = held::Around {
                before: before.as_ref().unwrap_or(&with),
                after: &with,
                said: &with.pending,
            };
            state.change_own(branch, &mut |own| {
                held::take(own, around, &with.pending);
                with.pending.iter().for_each(|event| own.says(event));
            })?;
            // Each step and each submission this write ended is sent once,
            // by whichever process wrote it (the design of
            // `sluice-traces-each-submission`, decision 4).
            for step in line.steps_ended() {
                if let Some(s) = line.subs.get(&step.submission) {
                    self.send_step(&line.branch, s, step);
                }
            }
            let ended = line.ended();
            if !ended.is_empty() {
                let at = self.now();
                for s in ended {
                    // It ends with its last step, where the write ended one.
                    let steps = line.steps_ended().iter().rev();
                    let last = steps.into_iter().find(|e| e.submission == s.id);
                    let at = last.map_or(at.as_str(), |e| e.ended.as_str());
                    self.send_life(&line.branch, s, at);
                }
            }
            if self.keep_facts(&with) {
                self.facts_written(branch, refusal, intake, pool);
            }
        }
        Ok(written)
    }

    /// Submission `s`'s step `ended`, ended by a write of `branch`, handed to
    /// the step hook beneath the span its record names.
    fn send_step(&self, branch: &str, s: &Submission, ended: &line::EndedStep) {
        life::step_ended(&life::Step {
            repository: self.peer.repository.clone(),
            branch: branch.into(),
            submission: s.id,
            span: s.span.clone(),
            step: ended.step.name.word(),
            since: ended.step.since.clone(),
            ended: ended.ended.clone(),
            ways_back: ended.step.ways_back.clone(),
            next: ended.next,
        });
    }

    /// Submission `s`'s life, ended by a write of `branch` at `at`, handed to
    /// the life hook (`each-entrys-life-is-one-span`), and its end measured
    /// by its repository, its branch and how it ended alone
    /// (`metrics-grow-with-branches-not-submissions`). Its time under test is
    /// its record's; its time waiting the rest of its life up to the way back
    /// that sent it back, where one did ([`Submission::waited_seconds`]).
    fn send_life(&self, branch: &str, s: &Submission, at: &str) {
        let outcome = s.state.word();
        let tested = s.tested_seconds();
        let waited = s.waited_seconds(at);
        life::ended(&life::Life {
            repository: self.peer.repository.clone(),
            branch: branch.into(),
            submission: s.id,
            head: s.head.to_string(),
            work: s.from.worktree.clone(),
            agent: s.from.agent.clone(),
            trace: s.trace.clone(),
            span: s.span.clone(),
            submitted: s.submitted.clone(),
            ended: at.into(),
            outcome,
            sent_back: s.sent_back.as_ref().map(|b| b.name.word()),
            waited_seconds: waited,
            tested_seconds: tested,
            no_outcome: s.runs_with_no_outcome,
        });
        let repository = self.peer.repository.as_str();
        tracing::info!(
            monotonic_counter.sluice.submissions.ended = 1u64,
            sluice.repository = repository,
            sluice.branch = branch,
            sluice.outcome = outcome,
        );
        tracing::info!(
            histogram.sluice.submission.waited = waited,
            sluice.repository = repository,
            sluice.branch = branch,
            sluice.outcome = outcome,
        );
        tracing::info!(
            histogram.sluice.submission.tested = tested,
            sluice.repository = repository,
            sluice.branch = branch,
            sluice.outcome = outcome,
        );
    }

    /// Keep in this computer's own store what `line` says of this computer
    /// alone, once the branch's own events stand; whether it did, in the store
    /// or, where that takes nothing, in memory until it does. One that is kept
    /// nowhere is said once, and the branch's work goes on: nothing rests on
    /// it.
    fn keep_facts(&self, line: &Line) -> bool {
        let state = self.seams.state;
        let said = state.facts_refused();
        let kept = state.keep_facts(&line.branch, line.host_events.clone(), line.facts.tries());
        match kept {
            Ok(()) => true,
            Err(e) => {
                if said.is_none() {
                    tracing::warn!(
                        sluice.branch = line.branch,
                        "this computer's own store did not take what is so of it alone: {e:#}"
                    );
                }
                false
            }
        }
    }

    /// The refusals of `branch` that a write carried are said: a cause that is
    /// not marked so is carried again by the next write, which changes
    /// nothing.
    fn facts_written(
        &self,
        branch: &str,
        remote: Option<Refusal>,
        intake: Option<Refusal>,
        pool: Option<Refusal>,
    ) {
        type Keep<'a> = &'a dyn Fn(Option<&Refusal>) -> Result<()>;
        let kept: [(Option<Refusal>, Keep<'_>); 3] = [
            (remote, &|r| self.keep_refusal(branch, r)),
            (intake, &|r| self.keep_intake_refusal(branch, r)),
            (pool, &|r| self.keep_pool_refusal(branch, r)),
        ];
        for (refusal, keep) in kept {
            let Some(refusal) = refusal else { continue };
            if let Err(e) = keep(refusal.written().as_ref()) {
                tracing::warn!(
                    sluice.branch = branch,
                    "noting a refusal's lines as written failed: {e:#}"
                );
            }
        }
    }

    /// The refusal of `branch` that is of `of`: the one in memory, `kept`, or,
    /// after a start, the problems that were left open. So the next read that
    /// succeeds ends them, and one that fails in the same words says nothing
    /// anew.
    fn refusal_of(
        &self,
        branch: &str,
        of: refused::Of,
        kept: Option<Vec<u8>>,
    ) -> Result<Option<Refusal>> {
        if let Some(kept) = kept {
            return Refusal::parse(&kept).map(Some);
        }
        let facts = self.seams.state.facts(branch)?;
        let facts = facts
            .as_deref()
            .map(host_facts::HostFacts::parse)
            .transpose()?;
        Ok(facts.and_then(|facts| Refusal::left_open(facts.open(of))))
    }

    /// End each open problem that nothing tries any more, since the branch,
    /// its remote or the pool that was asked is gone: at a start, and once
    /// that is seen (rule 44c). A policy that is refused says nothing of what
    /// is gone, and keeps no other branch's from ending.
    pub fn end_untried(&self) -> Result<()> {
        for branch in self.seams.state.with_problems()? {
            let tip = self.seams.branch.held(&branch)?;
            let policy = match &tip {
                Some(tip) => self.policy_at(tip).unwrap_or_else(|e| {
                    tracing::warn!(sluice.branch = %branch, "its policy was not read: {e:#}");
                    None
                }),
                None => None,
            };
            let remote = policy.as_ref().map(|p| p.remote_of(&branch)).transpose()?;
            let remote = remote.flatten();
            let pools = |name: &str| {
                // A run's result is asked for by its claim, `pool/<name>/<n>`.
                let of_claim = name.strip_prefix(CLAIM).and_then(|c| c.rsplit_once('/'));
                let name = of_claim.map_or(name, |(pool, _)| pool);
                policy
                    .as_ref()
                    .is_some_and(|p| p.pools.iter().any(|p| p.name == name))
            };
            let gone = |p: &host_facts::Problem| match (&tip, p.reason.as_str()) {
                (None, _) => true,
                // A tree whose policy is not read says nothing of what is
                // gone.
                (Some(_), _) if policy.is_none() => false,
                (_, "remote_not_read" | "pull_requests_not_read" | "local_branch_not_updated") => {
                    remote.is_none()
                }
                (_, "pool_not_read") => !p.asked_of.as_deref().is_some_and(pools),
                _ => false,
            };
            let facts = self.seams.state.facts(&branch)?;
            let Some(mut facts) = facts
                .as_deref()
                .map(host_facts::HostFacts::parse)
                .transpose()?
            else {
                continue;
            };
            let turn = machine::Turn {
                at: self.now(),
                id: turns::new_id(&self.peer.name, &branch),
                host: self.peer.name.clone(),
                client: String::new(),
                repository: self.peer.repository.clone(),
                outputs: String::new(),
            };
            let events = facts.untried(&turn, &branch, gone);
            if !events.is_empty() {
                self.seams
                    .state
                    .keep_facts(&branch, events, facts.tries())?;
            }
        }
        Ok(())
    }

    /// The lines of this host's refusal of `branch`'s remote not yet in
    /// its log, in a write holding nothing else, read again when the write
    /// is refused.
    fn write_refusal_lines(&self, branch: &str) -> Result<()> {
        for _ in 0..WRITE_TRIES {
            let line = self.read_line(branch)?;
            if let Written::Written(_) = self.carry(&line, true)? {
                return Ok(());
            }
        }
        bail!("{branch}'s records kept moving under {WRITE_TRIES} writes")
    }

    /// This host's refusal of `branch`'s remote, as the records seam keeps
    /// it beside the branch's records
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`).
    fn refusal(&self, branch: &str) -> Result<Option<Refusal>> {
        let kept = self.seams.state.refusal(branch)?;
        self.refusal_of(branch, refused::Of::Remote, kept)
    }

    /// Keep `refusal` as this host's refusal of `branch`'s remote, or, with
    /// `None`, remove it.
    fn keep_refusal(&self, branch: &str, refusal: Option<&Refusal>) -> Result<()> {
        let bytes = refusal.map(Refusal::to_bytes);
        self.seams.state.keep_refusal(branch, bytes.as_deref())
    }

    /// The remote `branch`'s table names, read from its policy at its
    /// revision as the host holds it, whatever the table refuses
    /// (`the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`).
    pub fn remote_of(&self, branch: &str) -> Result<Option<String>> {
        let Some(rev) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        match self.policy_at(&rev)? {
            Some(policy) => policy.remote_of(branch),
            None => Ok(None),
        }
    }

    /// This host's refusal of `branch`'s intake, as the records seam keeps
    /// it beside its refusal of the remote.
    pub fn intake_refusal(&self, branch: &str) -> Result<Option<Refusal>> {
        let kept = self.seams.state.intake_refusal(branch)?;
        self.refusal_of(branch, refused::Of::Intake, kept)
    }

    /// Keep `refusal` as this host's refusal of `branch`'s intake, or, with
    /// `None`, remove it.
    fn keep_intake_refusal(&self, branch: &str, refusal: Option<&Refusal>) -> Result<()> {
        let bytes = refusal.map(Refusal::to_bytes);
        self.seams
            .state
            .keep_intake_refusal(branch, bytes.as_deref())
    }

    /// This host's refusal of the reads of `branch`'s pools' jobs, as the
    /// records seam keeps it.
    pub fn pool_refusal(&self, branch: &str) -> Result<Option<Refusal>> {
        let kept = self.seams.state.pool_refusal(branch)?;
        self.refusal_of(branch, refused::Of::Pool, kept)
    }

    /// Keep `refusal` as this host's refusal of `branch`'s pools' reads, or,
    /// with `None`, remove it.
    fn keep_pool_refusal(&self, branch: &str, refusal: Option<&Refusal>) -> Result<()> {
        let bytes = refusal.map(Refusal::to_bytes);
        self.seams.state.keep_pool_refusal(branch, bytes.as_deref())
    }

    /// A round's read of the job of `pool` failed, `said` the service's
    /// words: counted in this host's refusal of the branch's pools' reads,
    /// its cause added and a `read-refused` line marked `pool` owed where
    /// no read of the refusal met it before, which the round writes once it
    /// ends ([`Sluice::write_pool_lines`]), so each cause is logged once
    /// per host (`a-refused-remote-read-is-logged-once-per-cause-and-host`).
    /// The round reads the run as it stood whatever this does.
    pub(crate) fn note_pool_refused(&self, branch: &str, pool: &str, said: &str) {
        let noted = (|| -> Result<()> {
            let read = ReadRefused {
                remote: pool.into(),
                asked: format!("pool {pool}'s jobs"),
                said: said.trim_end().into(),
                note: None,
            };
            let r = Refusal::refused(self.pool_refusal(branch)?, &read, &self.now());
            self.keep_pool_refusal(branch, Some(&r))
        })();
        if let Err(e) = noted {
            tracing::warn!(
                sluice.branch = branch,
                "keeping the refused read of pool {pool} in the log failed: {e:#}"
            );
        }
    }

    /// A round read a job of `pool` for `branch`: this host's refusal of that
    /// pool's reads, where one stands, ends, its `read-again` line marked
    /// `pool` owed as the refusal's are. What stands of another pool goes on,
    /// since each pool is a problem of its own.
    pub fn note_read_of_pool(&self, branch: &str, pool: &str) {
        self.pool_read(branch, |c| c.remote == pool);
    }

    /// The signed result of the run of `branch` under `claim` could not be
    /// read from its pool, `said` why: kept and shown as a refused read of the
    /// pool's jobs is ([`Sluice::note_pool_refused`]), as a problem of the
    /// claim's own, which no read of a job ends. `gone` says that the pool
    /// answered that it has none any more. Whether it has said nothing else for
    /// `limit`.
    pub fn note_result_unread(
        &self,
        branch: &str,
        claim: &str,
        said: &str,
        gone: bool,
        limit: std::time::Duration,
    ) -> Result<bool> {
        let asked = match gone {
            true => format!("the signed result of {claim}, which is gone"),
            false => format!("the signed result of {claim}"),
        };
        let now = self.now();
        let of_this = |c: &refused::Cause| c.remote == claim && c.asked == asked;
        let standing = self.pool_refusal(branch)?.map(|r| match r.ended {
            None => r.ends(|c| c.remote == claim && c.asked != asked, &now),
            Some(_) => r,
        });
        let read = ReadRefused {
            remote: claim.into(),
            asked: asked.clone(),
            said: said.trim_end().into(),
            note: None,
        };
        let r = Refusal::refused(standing, &read, &now);
        self.keep_pool_refusal(branch, Some(&r))?;
        let since = r.causes.iter().filter(|c| of_this(c)).map(|c| &c.at).min();
        Ok(gone && since.is_some_and(|at| machine::checks::is_over(at, limit.as_secs_f64(), &now)))
    }

    /// What stands of the signed results of `branch`'s runs ends, but for
    /// those of the claims that `waits` picks.
    pub fn note_results_read(&self, branch: &str, waits: impl Fn(&str) -> bool) {
        self.pool_read(branch, |c| c.remote.starts_with(CLAIM) && !waits(&c.remote));
    }

    fn pool_read(&self, branch: &str, which: impl Fn(&refused::Cause) -> bool) {
        let noted = (|| -> Result<()> {
            let Some(r) = self.pool_refusal(branch)? else {
                return Ok(());
            };
            if r.ended.is_none() && r.causes.iter().any(&which) {
                let r = r.ends(which, &self.now());
                self.keep_pool_refusal(branch, Some(&r))?;
            }
            Ok(())
        })();
        if let Err(e) = noted {
            tracing::warn!(
                sluice.branch = branch,
                "keeping the end of a refused pool read in the log failed: {e:#}"
            );
        }
    }

    /// The lines this host's refusal of `branch`'s pools' reads owes the
    /// log, in a write holding nothing else, once its round's own writes are
    /// done; a write that fails leaves them for the next.
    pub(crate) fn write_pool_lines(&self, branch: &str) {
        let written = (|| -> Result<()> {
            let owed = self
                .pool_refusal(branch)?
                .is_some_and(|r| !r.unwritten(refused::Of::Pool).is_empty());
            if !owed || self.seams.state.stale(branch).is_some() {
                return Ok(());
            }
            self.write_refusal_lines(branch)
        })();
        if let Err(e) = written {
            tracing::warn!(
                sluice.branch = branch,
                "writing the pool refusal's lines failed: {e:#}"
            );
        }
    }

    /// An intake pass of `branch` met `causes`, each a read of the forge it
    /// could not make, which is logged once per cause and host
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`): counted
    /// in this host's refusal of the branch's intake, each cause no pass of
    /// the refusal met before added, and a `read-refused` line marked
    /// `intake` written for each, in a write of its own where the branch's
    /// lock is free, or the next write of the branch's log otherwise. The
    /// causes whose lines this note wrote, which a pass says in the host
    /// process's log; none it met before, and none a restarted process, a
    /// step or a submit meets again.
    pub fn note_intake_refused(
        &self,
        branch: &str,
        causes: &[ReadRefused],
    ) -> Result<Vec<ReadRefused>> {
        let Some(first) = causes.first() else {
            return Ok(Vec::new());
        };
        let now = self.now();
        let standing = self.intake_refusal(branch)?.filter(|r| r.ended.is_none());
        let rounds = standing.as_ref().map_or(0, |r| r.rounds);
        let mut r = Refusal::refused(self.intake_refusal(branch)?, first, &now);
        for c in &causes[1..] {
            r = Refusal::refused(Some(r), c, &now);
        }
        r.rounds = rounds + 1;
        let unlogged = |r: &Refusal| -> Vec<(String, String)> {
            r.causes
                .iter()
                .filter(|c| !c.logged)
                .map(|c| (c.asked.clone(), c.said.clone()))
                .collect()
        };
        let before = unlogged(&r);
        self.keep_intake_refusal(branch, Some(&r))?;
        // A write that fails leaves the lines for the next write.
        if let Err(e) = self.write_intake_lines(branch) {
            tracing::warn!(
                sluice.branch = branch,
                "writing the intake refusal's lines failed: {e:#}"
            );
        }
        let after = self
            .intake_refusal(branch)?
            .map(|r| unlogged(&r))
            .unwrap_or_default();
        Ok(causes
            .iter()
            .filter(|c| {
                let key = (c.asked.clone(), c.said.clone());
                before.contains(&key) && !after.contains(&key)
            })
            .cloned()
            .collect())
    }

    /// An intake pass of `branch` met no failure: this host's refusal of
    /// its intake, where one stands, ends, its `read-again` line marked
    /// `intake` written as the refusal's are.
    pub fn note_intake_read(&self, branch: &str) -> Result<()> {
        let Some(mut r) = self.intake_refusal(branch)? else {
            return Ok(());
        };
        if r.ended.is_none() {
            r.read_again(&self.now());
            self.keep_intake_refusal(branch, Some(&r))?;
        }
        self.write_intake_lines(branch)
    }

    /// The lines of this host's refusals of `branch` not yet in its log, in
    /// a write holding nothing else, where the branch's lock is free;
    /// otherwise the next write carries them.
    fn write_intake_lines(&self, branch: &str) -> Result<()> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(());
        };
        self.write_refusal_lines(branch)
    }

    /// Read, change and write a branch's records, reading again when the
    /// write is refused. `f` must be safe to apply to a fresh read.
    fn update<T>(&self, branch: &str, mut f: impl FnMut(&mut Line) -> Result<T>) -> Result<T> {
        for _ in 0..WRITE_TRIES {
            let mut line = self.read_line(branch)?;
            let out = match f(&mut line) {
                Err(e) if e.downcast_ref() == Some(&turns::Unsettled::Moved) => continue,
                out => out?,
            };
            if let Written::Written(_) = self.write(&line)? {
                return Ok(out);
            }
        }
        bail!("{branch}'s records kept moving under {WRITE_TRIES} writes")
    }

    /// The policy, read from a revision of the branch; for guarding, only
    /// as far as guarding needs. A policy it refuses names the revision,
    /// which is the one a push fixes.
    ///
    /// Read from git once per revision while the reader keeps it, its
    /// refusal included, in the same words; a read that failed is made
    /// again.
    pub fn policy_at(&self, rev: &Rev) -> Result<Option<Policy>> {
        let key = (rev.clone(), self.guarding);
        let decided = match self.policies.policies.get(&key) {
            Some(d) => d,
            None => {
                let decided = match self.seams.branch.read_file(rev, POLICY_PATH)? {
                    None => Decided::Read(None),
                    Some(bytes) => {
                        let read = match self.guarding {
                            true => std::str::from_utf8(&bytes)
                                .map_err(Into::into)
                                .and_then(Policy::guarding),
                            false => Policy::read(&bytes),
                        };
                        match read {
                            Ok(p) => Decided::Read(Some(p)),
                            Err(e) => Decided::Refused(format!("{e:#}"), bytes),
                        }
                    }
                };
                self.policies.policies.keep(key, decided.clone());
                decided
            }
        };
        match decided {
            Decided::Read(p) => Ok(p),
            Decided::Refused(words, _) => {
                Err(anyhow!(words).context(format!("{POLICY_PATH} at {rev}")))
            }
        }
    }

    /// What the settings of the tree `rev` holds come to, for work that
    /// lands on `branch`, whose current revision is `own`, `None` where it
    /// has none: beside that revision, that of the branch it follows, and
    /// `cut_from`, the branch's revision that a submitted head was cut from,
    /// `None` but at a submit. Read once per revision while the reader keeps
    /// it, and again beside any other landed revision; a read that failed is
    /// made again.
    pub(crate) fn settings_at(
        &self,
        branch: &str,
        rev: &Rev,
        own: Option<&Rev>,
        cut_from: Option<&Rev>,
    ) -> Result<settings::SettingsRead> {
        let followed = self.followed_revision(branch);
        let key = (
            rev.clone(),
            branch.to_string(),
            own.cloned(),
            cut_from.cloned(),
            followed.clone(),
        );
        if let Some(read) = self.policies.settings.get(&key) {
            return Ok(read);
        }
        let at = |rev| TreeAt {
            branch: self.seams.branch,
            rev,
        };
        let (tree, own, cut_from) = (at(rev), own.map(at), cut_from.map(at));
        let followed = followed.as_ref().map(at);
        let landed = settings::Landed {
            own: own.as_ref().map(|t| t as &dyn sluice_seams::Tree),
            cut_from: cut_from.as_ref().map(|t| t as &dyn sluice_seams::Tree),
            followed: followed.as_ref().map(|t| t as &dyn sluice_seams::Tree),
        };
        let version = self.peer.version.as_deref();
        let read = settings::read(branch, &tree, landed, self.seams.tests)?.by(version);
        self.policies.settings.keep(key, read.clone());
        Ok(read)
    }

    /// The current revision of the branch that `branch` follows, as this
    /// host holds it, asking no remote; `None` where it follows none, and
    /// where that branch cannot be read here, which then counts for nothing.
    fn followed_revision(&self, branch: &str) -> Option<Rev> {
        let read = || -> Result<Option<Rev>> {
            let Some(base) = self.follows(branch)? else {
                return Ok(None);
            };
            let Some(rev) = self.seams.branch.held(&base)? else {
                debug!(
                    sluice.branch = branch,
                    "{branch} follows {base}, of which this host holds no revision"
                );
                return Ok(None);
            };
            let held = self.seams.branch.holds(&rev)?;
            Ok(held.then_some(rev))
        };
        read().unwrap_or_else(|e| {
            debug!(
                sluice.branch = branch,
                "the branch that {branch} follows could not be read: {e:#}"
            );
            None
        })
    }

    /// What the task runner's own list at `rev` says of `listing`, a list
    /// it gave read once while the reader keeps it, since an ask equips a
    /// checkout.
    pub(crate) fn listed_at(&self, rev: &Rev, listing: &Listing) -> Result<Listed> {
        let key = (rev.clone(), listing.entries.clone());
        if let Some(missing) = self.policies.missing.get(&key) {
            return Ok(Listed::Given { missing });
        }
        let listed = self.seams.tests.listed(rev, listing)?;
        if let Listed::Given { missing } = &listed {
            self.policies.missing.keep(key, missing.clone());
        }
        Ok(listed)
    }

    /// The setups that the tree at `rev` names for the pool `pool`, or why
    /// they cannot be read, with the revision: a tree with no policy file,
    /// one that names no such pool, or a setup sluice does not know. A
    /// machine's setup comes from the tree under test, and every other part
    /// of the pool, and the gate, from the branch's current revision
    /// (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
    /// `a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`). A
    /// read that failed is an error, and says nothing of the tree.
    pub fn setup_at(
        &self,
        rev: &Rev,
        pool: &str,
    ) -> Result<std::result::Result<Vec<&'static sluice_setup::Setup>, String>> {
        let Some(bytes) = self.seams.branch.read_file(rev, POLICY_PATH)? else {
            return Ok(Err(format!("the tree at {rev} holds no {POLICY_PATH}")));
        };
        let read = std::str::from_utf8(&bytes)
            .context("is no UTF-8")
            .and_then(|text| policy::setup_in(text, pool));
        Ok(read.map_err(|e| format!("the policy at {rev} {e:#}")))
    }

    /// The policy of `branch` at its own revision `rev`: one that does not
    /// parse is refused with the way that its mend lands.
    pub(crate) fn policy_of(&self, branch: &str, rev: &Rev) -> Result<Option<Policy>> {
        self.policy_at(rev).map_err(|e| {
            let kept = self.policies.policies.get(&(rev.clone(), self.guarding));
            let way = match &kept {
                Some(Decided::Refused(_, bytes)) => settings::way_out(branch, bytes),
                _ => None,
            };
            match way {
                Some(way) => anyhow::anyhow!("{}\n{way}", format!("{e:#}").trim_end()),
                None => e,
            }
        })
    }

    /// The gate of `branch`, read from its revision `rev`
    /// (`a-branchs-gate-is-read-from-its-current-revision`); a policy
    /// refused there names the branch and the revision. A fault the gate
    /// holds without ([`policy::Fault`]) refuses nothing: the settings check
    /// keeps it out of the branch, and one already there is mended by work
    /// that lands.
    pub fn rules_in_force(&self, branch: &str, rev: &Rev) -> Result<Option<Rules>> {
        let rules = || -> Result<Option<Rules>> {
            Ok(match self.policy_of(branch, rev)? {
                None => None,
                Some(p) => p.rules_for(branch)?.cloned(),
            })
        };
        rules().with_context(|| format!("{branch}'s policy"))
    }

    /// [`Sluice::rules_in_force`], refused for any fault of the policy: what
    /// a branch is cut by.
    pub fn rules_at(&self, branch: &str, rev: &Rev) -> Result<Option<Rules>> {
        let policy = self.policy_at(rev);
        if let Some(fault) = policy
            .ok()
            .flatten()
            .and_then(|p| p.faults.into_iter().next())
        {
            return Err(anyhow!(fault.why)
                .context(format!("{POLICY_PATH} at {rev}"))
                .context(format!("{branch}'s policy")));
        }
        self.rules_in_force(branch, rev)
    }

    fn gate(&self, branch: &str, rev: &Rev) -> Result<Rules> {
        self.rules_in_force(branch, rev)?.ok_or_else(|| {
            anyhow!(
                "no [branches] table in {POLICY_PATH} at {branch}'s revision {rev} names {branch}"
            )
        })
    }

    /// The results `ask` names, as `branch`'s gate reads them, its signed
    /// runs verified with the signers `branch`'s own policy names
    /// (`a-result-belongs-to-its-key-and-its-system`,
    /// `a-run-counts-only-through-a-signer-the-gate-trusts`). Every one is
    /// read: none is set aside. An ask for nothing reads nothing.
    fn results_for(&self, branch: &str, ask: &sluice_seams::ResultAsk) -> Result<Vec<ResultLine>> {
        if ask.is_empty() {
            return Ok(Vec::new());
        }
        parse_lines(&self.seams.state.results_for(branch, ask)?)
    }

    /// [`Sluice::results_for`] of `line`'s branch, with those that the
    /// events decided over it record: a run that ends in a round is judged
    /// and lands in that round.
    fn results_over(&self, line: &Line, ask: &sluice_seams::ResultAsk) -> Result<Vec<ResultLine>> {
        let mut found = self.results_for(&line.branch, ask)?;
        if !ask.is_empty() {
            found.extend(parse_lines(&ask.answer(&line.counted))?);
        }
        Ok(found)
    }

    /// The branch that holds submission `id`, live or finished. With no
    /// branch named, every branch with records is read, in the records'
    /// order, and none stops the reading: one whose records cannot be read,
    /// or whose finished record of `id` cannot be, is passed by into the
    /// unread list with the words it was refused with. A number one branch
    /// holds is found on it; one that more than one holds names none of
    /// them alone, and is answered with each, and each branch that could
    /// not be read (`a-number-two-branches-hold-names-neither-alone`). With
    /// `on` named, that branch alone is read, so no other is ever named.
    pub fn find(&self, id: u64, on: Option<&str>) -> Result<Found> {
        let branches = match on {
            Some(b) => vec![b.to_string()],
            None => self.seams.state.branches()?,
        };
        let mut held = Vec::new();
        let mut unread = Vec::new();
        for b in branches {
            let holds = self.reach(&b, id).map(|s| s.is_some());
            match holds {
                Ok(true) => held.push(b),
                Ok(false) => {}
                Err(e) => unread.push(Unread::of(&b, &e)),
            }
        }
        Ok(match held.len() {
            0 => Found::Unfound(unread),
            1 => Found::On(held.remove(0)),
            _ => Found::Several(Several {
                branches: held,
                unread,
            }),
        })
    }
}

impl Sluice<'_> {
    /// `branch`'s submission `id`, live or finished; `None` where it holds
    /// none.
    pub(crate) fn reach(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        let mut line = self.read_line(branch)?;
        if let Some(s) = line.subs.remove(&id) {
            return Ok(Some(s));
        }
        if !line.finished.contains_key(&id) {
            return Ok(None);
        }
        self.finished_sub(branch, id)
    }
}

/// Where a lookup by number found a submission
/// (`a-number-two-branches-hold-names-neither-alone`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// On this branch, the one of those read that holds it.
    On(String),
    /// On none of the branches read; the branches that could not be read,
    /// none when every branch was.
    Unfound(Vec<Unread>),
    /// On more than one branch, so it names none of them alone.
    Several(Several),
}

/// The tree a revision holds, read through the branch seam.
struct TreeAt<'a> {
    branch: &'a dyn sluice_seams::Branch,
    rev: &'a Rev,
}

impl sluice_seams::Tree for TreeAt<'_> {
    fn file(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.branch.read_file(self.rev, path)
    }
}

/// Writes `change` into `branch`'s documents with no decision, for a case
/// that starts from a state which is long to reach.
#[cfg(test)]
pub(crate) fn rewrite(
    f: &sluice_fakes::Fakes,
    s: &Sluice<'_>,
    branch: &str,
    change: impl FnOnce(&mut Line),
) {
    let mut line = s.read_line(branch).unwrap();
    change(&mut line);
    f.world.rewrite(branch, line.version, line.changes());
}

/// Whether `a` and `b` are one submission, told by its work, its head and
/// when it was submitted, whatever number each read gives it.
pub fn same_work(a: &Submission, b: &Submission) -> bool {
    a.head == b.head
        && a.submitted == b.submitted
        && a.from.worktree == b.from.worktree
        && a.from.host == b.from.host
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use sluice_fakes::Fakes;

    use super::*;

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 10, 29, 12, 0, 0).unwrap()
        }
    }

    fn seams(f: &Fakes) -> Seams<'_> {
        Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        }
    }

    /// A branch's policy is read once per revision: six passes at one
    /// revision read the policy from git once; a second revision is read
    /// once more; a revision a whole pass left unused is forgotten, and
    /// read again when asked.
    #[test]
    fn a_policy_is_read_once_per_revision() {
        let f = Fakes::new();
        let at = f.world.init("main", &[(POLICY_PATH, "[branches.main]\n")]);
        let s = Sluice::new(seams(&f), &Noon);
        let reads = f.world.file_reads();
        for _ in 0..6 {
            s.next_pass();
            assert!(s.policy_at(&at).unwrap().is_some());
            assert!(s.rules_at("main", &at).unwrap().is_some());
        }
        assert_eq!(f.world.file_reads(), reads + 1);
        let moved = f.world.hand_commit("main", &[("a", Some("1"))]);
        s.next_pass();
        assert!(s.policy_at(&moved).unwrap().is_some());
        assert!(s.policy_at(&moved).unwrap().is_some());
        assert_eq!(f.world.file_reads(), reads + 2);
        s.next_pass();
        s.next_pass();
        assert!(s.policy_at(&at).unwrap().is_some());
        assert_eq!(f.world.file_reads(), reads + 3);
    }

    /// A refused policy stays refused at its revision: the refusal is kept,
    /// in the same words, and read from git once.
    #[test]
    fn a_refused_policy_is_kept_with_its_words() {
        let f = Fakes::new();
        let at = f.world.init("main", &[(POLICY_PATH, "[branches.main\n")]);
        let s = Sluice::new(seams(&f), &Noon);
        let reads = f.world.file_reads();
        let first = format!("{:#}", s.rules_at("main", &at).unwrap_err());
        assert!(
            first.starts_with(&format!("main's policy: {POLICY_PATH} at {at}: ")),
            "{first}"
        );
        for _ in 0..3 {
            s.next_pass();
            assert_eq!(format!("{:#}", s.rules_at("main", &at).unwrap_err()), first);
        }
        assert_eq!(f.world.file_reads(), reads + 1);
    }

    /// A read that failed decided nothing, and is made again.
    #[test]
    fn a_failed_read_is_made_again() {
        let f = Fakes::new();
        f.world.init("main", &[(POLICY_PATH, "[branches.main]\n")]);
        let s = Sluice::new(seams(&f), &Noon);
        let reads = f.world.file_reads();
        let missing = Rev::new("missing");
        assert!(s.policy_at(&missing).is_err());
        assert!(s.policy_at(&missing).is_err());
        assert_eq!(f.world.file_reads(), reads + 2);
    }

    /// A policy whose one pool is `pool`, by which an ask names its tree.
    fn naming(pool: &str) -> String {
        format!(
            "[branches.main]\n[branches.\"bolt/*\"]\n\
             [signers.ci]\n\
             github = {{ workflow = \"w.yml\", ref = \"refs/heads/main\" }}\n\
             [pools.{pool}]\ngithub = {{ workflow = \"w.yml\" }}\nsigner = \"ci\"\n\
             runners = {{ linux-x64 = \"ubuntu-24.04\" }}\n\
             [systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n"
        )
    }

    /// satisfies: settings-check, "The branch moves" and "The followed branch
    /// cannot be read": a tree is read beside its branch's current revision
    /// and that of the branch it follows, once while both stand, and again
    /// once either moves; a branch that follows none, and one whose followed
    /// branch this host holds no revision of, is read beside its own alone.
    #[test]
    fn a_reading_is_made_again_once_a_landed_revision_moves() {
        let f = Fakes::new();
        let main = f.world.init("main", &[(POLICY_PATH, &naming("one"))]);
        let s = Sluice::new(seams(&f), &Noon);
        assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main.clone()));
        let tree = f.world.work(&main, &[(POLICY_PATH, Some(&naming("work")))]);
        // The pools of the landed trees the tree is read beside, and how
        // many readings were made since the last.
        let read = |branch: &str, own: &Rev| {
            let before = f.world.workflow_asks().len();
            for _ in 0..3 {
                s.settings_at(branch, &tree, Some(own), None).unwrap();
            }
            let asks = f.world.workflow_asks();
            let [_, own, _, followed] = asks.last().expect("an ask").clone();
            let one = |pools: Option<Vec<String>>| pools.map(|p| p.concat());
            (asks.len() - before, one(own), one(followed))
        };
        let one = Some("one".to_string());
        let two = Some("two".to_string());

        assert_eq!(read("bolt/x", &main), (1, one.clone(), one.clone()));
        // `main` follows none.
        assert_eq!(read("main", &main), (1, one.clone(), None));

        // The followed branch moves, then the branch's own.
        let moved = f
            .world
            .hand_commit("main", &[(POLICY_PATH, Some(&naming("two")))]);
        assert_eq!(read("bolt/x", &main), (1, one.clone(), two.clone()));
        assert_eq!(read("bolt/x", &main).0, 0, "neither has moved");
        assert_eq!(read("bolt/x", &moved), (1, two.clone(), two));

        // This host holds no revision of the followed branch.
        f.world.delete_branch("main");
        assert_eq!(read("bolt/x", &main), (1, one, None));
    }

    /// satisfies: settings-check, "Work cut before the workflows were written
    /// again", "No commit in common" and "A combination": a submit reads its
    /// head beside the branch's revision it was cut from too, and passes what
    /// that one holds; a head on the branch's current revision, one that
    /// shares no commit with the branch and one whose merge base cannot be
    /// read are read beside the current revisions alone, and so is the same
    /// revision in a round, anew.
    #[test]
    fn a_submit_is_read_beside_the_revision_its_head_was_cut_from() {
        const AT: &str = ".github/workflows/w.yml";
        const BRANCH: &str = "bolt/x";
        let f = Fakes::new();
        let refusal = sluice_seams::SettingsRefusal {
            file: AT.into(),
            why: "another form".into(),
            ..sluice_seams::SettingsRefusal::default()
        };
        f.world.refuses_workflow(refusal, "old");
        let main = f
            .world
            .init("main", &[(POLICY_PATH, &naming("base")), (AT, "new")]);
        let s = Sluice::new(seams(&f), &Noon);
        assert!(s.make_branch(BRANCH, "main").unwrap().is_ok());
        let cut = f.world.hand_commit(
            BRANCH,
            &[(POLICY_PATH, Some(&naming("cut"))), (AT, Some("old"))],
        );
        let tip = f.world.hand_commit(
            BRANCH,
            &[(POLICY_PATH, Some(&naming("tip"))), (AT, Some("new"))],
        );
        assert_ne!(main, cut);
        let given = |pools: [Option<&str>; 4]| pools.map(|p| p.map(|p| vec![p.to_string()]));
        // Whether the submit of `head` is taken, with no warning, and the
        // trees its one reading was given, by their pools.
        let submit = |head: &Rev| {
            let before = f.world.workflow_asks().len();
            let session = sluice_seams::Session {
                head: head.clone(),
                from: sluice_seams::Submitter {
                    agent: "agent".into(),
                    worktree: "unit/a".into(),
                    path: None,
                    head: None,
                    host: None,
                    session: None,
                },
                dirty: Vec::new(),
                detached: false,
            };
            let taken = match s.check_settings(&session, head, BRANCH, &tip).unwrap() {
                Ok(warnings) => {
                    assert_eq!(warnings, Vec::<String>::new());
                    true
                }
                Err(ops::SubmitRefusal::Settings { refusals, .. }) => {
                    assert_eq!(refusals.len(), 1, "{refusals:?}");
                    assert_eq!(refusals[0].file, AT);
                    false
                }
                Err(other) => panic!("refused for another reason: {other:?}"),
            };
            let mut asks = f.world.workflow_asks().split_off(before);
            assert_eq!(asks.len(), 1, "{asks:?}");
            (taken, asks.remove(0))
        };
        let work = [(POLICY_PATH, naming("work"))];
        let work = [(work[0].0, Some(work[0].1.as_str()))];

        // Cut from the older revision, whose old file it left alone.
        let older = f.world.work(&cut, &work);
        let beside = [Some("work"), Some("tip"), Some("cut"), Some("base")];
        assert_eq!(submit(&older), (true, given(beside)));
        // A round reads the same revision without it, anew.
        let asks = f.world.workflow_asks().len();
        let read = s.settings_at(BRANCH, &older, Some(&tip), None).unwrap();
        assert!(matches!(read, settings::SettingsRead::Refused(_)));
        let alone = [Some("work"), Some("tip"), None, Some("base")];
        assert_eq!(f.world.workflow_asks()[asks..], [given(alone)]);

        // On the branch's current revision, the old file written back.
        let back = f.world.work(&tip, &[work[0], (AT, Some("old"))]);
        assert_eq!(submit(&back), (false, given(alone)));
        // No commit in common.
        let apart = f
            .world
            .orphan(&tip, &[(POLICY_PATH, &naming("work")), (AT, "old")]);
        assert_eq!(submit(&apart), (false, given(alone)));
        // A merge base that cannot be read.
        f.world.merge_base_fails(Some("the history is cut short"));
        let more = f.world.work(&older, &[("a", Some("1"))]);
        assert_eq!(submit(&more), (false, given(alone)));
    }

    /// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
    /// point 12: a tree's setup is the one its own revision names, whatever
    /// the branch's current revision names, or why it cannot be read, with
    /// the revision; a read that failed is an error.
    #[test]
    fn a_trees_setup_is_read_at_its_own_revision() {
        let f = Fakes::new();
        let naming = |setup: &str| format!("[pools.github]\n{setup}");
        let base = f.world.init(
            "main",
            &[(POLICY_PATH, naming("setup = \"proto\"\n").as_str())],
        );
        let tree = |text: Option<&str>| f.world.work(&base, &[(POLICY_PATH, text)]);
        let s = Sluice::new(seams(&f), &Noon);
        let read = |rev: &Rev| -> std::result::Result<Vec<&str>, String> {
            s.setup_at(rev, "github")
                .unwrap()
                .map(|setup| setup.iter().map(|s| s.name).collect())
        };
        assert_eq!(read(&base), Ok(vec!["proto"]));
        let brings = tree(Some(&naming("setup = [\"nix\", \"proto\"]\n")));
        assert_eq!(read(&brings), Ok(vec!["nix", "proto"]));
        assert_eq!(read(&tree(Some(&naming("")))), Ok(vec![]));

        let bun = tree(Some(&naming("setup = \"bun\"\n")));
        let why = read(&bun).unwrap_err();
        assert!(
            why.starts_with(&format!(
                "the policy at {bun} is refused: [pools.github] setup names bun, "
            )),
            "{why}"
        );
        let renamed = tree(Some("[pools.actions]\nsetup = \"proto\"\n"));
        assert_eq!(
            read(&renamed).unwrap_err(),
            format!("the policy at {renamed} names no pool github")
        );
        let bare = tree(None);
        assert_eq!(
            read(&bare).unwrap_err(),
            format!("the tree at {bare} holds no {POLICY_PATH}")
        );

        assert!(s.setup_at(&Rev::new("missing"), "github").is_err());
    }

    /// A sluice made per pass keeps the policies it reads in a store that
    /// outlives it.
    #[test]
    fn a_kept_store_outlives_the_sluice() {
        let f = Fakes::new();
        let at = f.world.init("main", &[(POLICY_PATH, "[branches.main]\n")]);
        let kept = Policies::default();
        let reads = f.world.file_reads();
        for _ in 0..3 {
            kept.next_pass();
            let s = Sluice::new(seams(&f), &Noon).keeping(&kept);
            assert!(s.policy_at(&at).unwrap().is_some());
        }
        assert_eq!(f.world.file_reads(), reads + 1);
    }
}

#[cfg(test)]
mod intake_refusals {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;

    use super::*;
    use crate::records::Event;

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 11, 13, 12, 0, 0).unwrap()
        }
    }

    fn cause(asked: &str, said: &str) -> ReadRefused {
        ReadRefused {
            remote: "origin".into(),
            asked: asked.into(),
            said: said.into(),
            note: None,
        }
    }

    /// The branch's `read-refused` and `read-again` lines: whether each is
    /// of its intake, its event and what it asked.
    fn lines(s: &Sluice<'_>) -> Vec<(bool, &'static str, String)> {
        let snapshot = s.seams.state.read("main").unwrap();
        Line::read_log(&snapshot)
            .unwrap()
            .into_iter()
            .filter_map(|l| match l.event {
                Event::ReadRefused { intake, asked, .. } => Some((intake, "read-refused", asked)),
                Event::ReadAgain { intake, .. } => Some((intake, "read-again", String::new())),
                _ => None,
            })
            .collect()
    }

    /// An intake pass's causes are kept in this host's refusal of the
    /// branch's intake, apart from the round's refusal of its remote, and
    /// logged once for each cause, marked `intake`
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`): a pass
    /// that meets them again logs nothing and says nothing, a new cause is
    /// logged alone, and a pass that meets none ends the refusal with a
    /// `read-again` so marked.
    #[test]
    fn an_intake_refusal_is_logged_once_per_cause_apart_from_the_rounds() {
        let f = Fakes::new();
        f.world
            .init("main", &[(crate::policy::POLICY_PATH, "[branches.main]\n")]);
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let s = Sluice::new(seams, &Noon);
        let listed = cause("main's pull requests", "GitHub said 401 Bad credentials");
        let headless = cause("pull/12", "pull/12 has no head");
        let noted = s
            .note_intake_refused("main", &[listed.clone(), headless.clone()])
            .unwrap();
        assert_eq!(noted, [listed.clone(), headless.clone()]);
        let two = vec![
            (true, "read-refused", "main's pull requests".to_string()),
            (true, "read-refused", "pull/12".to_string()),
        ];
        assert_eq!(lines(&s), two);
        // Met again: nothing logged, nothing to say.
        let noted = s
            .note_intake_refused("main", &[listed.clone(), headless.clone()])
            .unwrap();
        assert!(noted.is_empty(), "{noted:?}");
        assert_eq!(lines(&s), two);
        // A new cause alone.
        let other = cause("pull/13", "GitHub said 502");
        let noted = s
            .note_intake_refused("main", &[listed.clone(), other.clone()])
            .unwrap();
        assert_eq!(noted, [other]);
        assert_eq!(lines(&s).len(), 3);
        let kept = s.intake_refusal("main").unwrap().unwrap();
        assert_eq!(kept.rounds, 3);
        // The round's own refusal of the remote is apart.
        assert_eq!(s.refusal("main").unwrap(), None);
        // A pass that met none ends it.
        s.note_intake_read("main").unwrap();
        let all = lines(&s);
        assert_eq!(
            all.last(),
            Some(&(true, "read-again", String::new())),
            "{all:?}"
        );
        assert_eq!(s.intake_refusal("main").unwrap(), None);
        s.note_intake_read("main").unwrap();
        assert_eq!(lines(&s).len(), 4, "ended once");
    }
}
