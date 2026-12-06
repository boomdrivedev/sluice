//! The core of sluice: the policy, the records, the chain's order, forming,
//! verdicts, attribution, the window and the landing, as one step
//! function over a branch's records (ADR 0005).
//!
//! The core does no I/O but through the five seams of `sluice-seams`
//! (rule core.2), names no tool (rule core.1), and holds nothing between
//! steps outside the records (rule core.14).

pub mod branches;
pub mod equip;
pub mod home;
pub mod life;
pub mod line;
pub mod links;
pub mod notice;
pub mod ops;
pub mod order;
pub mod overview;
pub mod owed;
pub mod policy;
pub mod preview;
pub mod proof;
pub mod records;
pub mod refused;
pub mod refused_writes;
pub mod release;
pub mod session;
pub mod step;
pub mod text;
pub mod verdict;
pub mod verdict_view;

use anyhow::{anyhow, bail, Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use sluice_seams::{Branch, Checkout, Driver, ReadRefused, Rev, State, Tests, Written};

use crate::line::Line;
use crate::policy::{Policy, Rules, POLICY_PATH};
use crate::records::{parse_lines, ResultLine, Submission};
use crate::refused::Refusal;

pub use notice::notice;
pub use ops::{
    Accepted, AmendRefusal, CopyDiffers, CopyHow, Forecast, Forecasted, GroupRequest, KeptOut,
    Lookup, Refused, Requester, Several, Status, SubmitHead, SubmitRefusal, SubmitRequest,
    SubmittedHead, Unread, WithdrawRefusal, Withdrew,
};
pub use owed::{
    Collect, ConfirmAs, Confirmation, Confirmations, DeliveryView, OutcomesRead, Owed, OwedOutcome,
    OwedView, ReadOutcome, ReaderView,
};
pub use step::{Round, SignedResult, Started, Step};

/// The `tracing` target of a failure's output, one event per failed task
/// with the output as its message: telemetry sends it as its level says,
/// and nothing reads it back (ADR 0022). The kept copy is the record (20).
pub const OUTPUT: &str = "sluice::output";

/// The attributes a metric sluice sends may carry, and nothing else: its
/// repository, its branch and, where it has one, its outcome, so no metric
/// carries a value that grows with each run (rule core.66; record 0014 as
/// amended 2026-11-18; design D2). The round's tests hold every metric
/// event to the list.
pub const METRIC_KEYS: [&str; 3] = ["sluice.repository", "sluice.branch", "sluice.outcome"];

/// The metrics the core gives in seconds, each declared with the unit `s`
/// where it is sent, so a backend shows a time and not a bare number (rule
/// core.66; record 0014 as amended 2026-11-18; design D4).
pub const SECONDS: [&str; 6] = [
    "sluice.submission.landed_after",
    "sluice.candidate.tested_for",
    "sluice.tasks.time_saved",
    "sluice.submission.waited",
    "sluice.submission.tested",
    "sluice.run.waited_for_room",
];

/// The time, for the records' timestamps. Not a seam: the environment.
pub trait Clock {
    fn now(&self) -> DateTime<Utc>;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// The five seams, each bound by one profile (52).
#[derive(Clone, Copy)]
pub struct Seams<'a> {
    pub checkout: &'a dyn Checkout,
    pub tests: &'a dyn Tests,
    pub branch: &'a dyn Branch,
    pub driver: &'a dyn Driver,
    pub state: &'a dyn State,
}

/// 64, 129 (design D16): what a forecast read as the host holds the
/// repository could not form from, since the host process's reading did not
/// bring it to the host. A forecast asks a reading afresh once; where that
/// reading is current and still brings no revision of a branch, the branch
/// is no branch, refused as one (64); anything else still lacking is said
/// as a read it could not make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unheld {
    /// The branch named: the host holds no revision of it.
    Branch(String),
    /// The work queued on the branch named, or a combination formed on it.
    Work(String),
}

impl std::fmt::Display for Unheld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self {
            Unheld::Branch(b) => format!("a revision of {b}"),
            Unheld::Work(b) => format!("the work queued on {b} or a combination formed on it"),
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
    /// 124: whether it reads the policy only as far as guarding needs.
    guarding: bool,
    /// 129 (design D16): whether it reads every branch as the host holds
    /// it since the host process's last ask, asking no remote: a one-shot
    /// read's. A round never reads held.
    held: bool,
    /// 129: each policy read, by the revision it was read at.
    policies: Keeping<'a>,
    /// 77: where it keeps the sign of life its rounds show, which outlives
    /// it, so the host process shows it again between them.
    alive: Option<&'a SignOfLife>,
    /// 97, previews-1 101: whether the host process releases the places
    /// nobody can use apart from this sluice's rounds, so a round releases
    /// none of them itself.
    releases_apart: bool,
}

/// 77, 107: this host's sign of life as a round last showed it, kept
/// beside a binding across its passes, so `sluice host` shows it again
/// on a clock of its own, whatever a round or a release takes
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

/// 129: each policy a reader read, by the revision it was read at and
/// whether it was read whole or only as far as guarding needs: what the
/// policy's bytes decided there, the policy, no policy file, or the words
/// it was refused with. A read that failed, an object missing or git's own
/// I/O, decided nothing and is not kept. Each pass of `sluice run`, each
/// watch tick and each wait's read marks the revisions it used, and
/// [`Policies::next_pass`] drops those the last did not use, so what is
/// kept is at most a policy per branch and worktree in sight. A policy at
/// a revision is a function of that revision's bytes and of this sluice:
/// keeping it holds nothing the core decides between steps (rule core.14).
#[derive(Default)]
pub struct Policies {
    kept: std::sync::Mutex<std::collections::BTreeMap<(Rev, bool), Decided>>,
    used: std::sync::Mutex<std::collections::BTreeSet<(Rev, bool)>>,
}

/// What a policy's bytes decided at a revision.
#[derive(Clone)]
enum Decided {
    Read(Option<Policy>),
    /// The words it was refused with, beneath the revision's.
    Refused(String),
}

impl Policies {
    /// Start a pass, a tick or a wait's read: forget every policy the last
    /// did not use.
    pub fn next_pass(&self) {
        let used = std::mem::take(
            &mut *self
                .used
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        self.kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|k, _| used.contains(k));
    }

    fn get(&self, key: &(Rev, bool)) -> Option<Decided> {
        let found = self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(key)
            .cloned();
        if found.is_some() {
            self.used
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(key.clone());
        }
        found
    }

    fn keep(&self, key: (Rev, bool), decided: Decided) {
        self.used
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.clone());
        self.kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, decided);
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

/// 72 to 74: who this instance is among the hosts that keep a branch
/// whose records are on its remote, and the lease it waits out before it
/// takes one another instance keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub name: String,
    /// The repository this sluice acts in, as its metrics name it,
    /// `sluice.repository`: one host process holds every repository of
    /// its user (135), so a branch alone tells none apart (rule core.66;
    /// record 0014 as amended 2026-11-18).
    pub repository: String,
    pub lease: std::time::Duration,
    /// 77: how long a host's sign of life may stand before its claims
    /// lapse.
    pub alive: std::time::Duration,
    /// 78: the signer this host's results are signed by, where it has a
    /// signing key; it claims runs only of branches that trust it.
    pub signer: Option<String>,
    /// 87: the systems this host runs, by the policy's names; `None` for
    /// the one system it is.
    pub systems: Option<Vec<String>>,
    /// 51: the span an outcome this host's rounds record is owed before it
    /// expires, the host's `[deliveries] expire_after` (weir 104; record
    /// 0102; design D9).
    pub expire_after: std::time::Duration,
}

/// 51: an outcome's span where the host sets no `[deliveries]
/// expire_after`: a week (design D9).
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
        }
    }
}

/// How many times a write refused because the records moved is tried
/// again from a fresh read before the call gives up (62).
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
    /// rounds ([`Sluice::show_alive_again`]; 77).
    pub fn showing(self, alive: &'a SignOfLife) -> Self {
        Sluice {
            alive: Some(alive),
            ..self
        }
    }

    /// The same sluice, its rounds releasing no place whose worktree is
    /// gone and no preview nobody can use: `sluice host` releases them
    /// apart from its passes, so a long release holds no round (97,
    /// previews-1 101).
    pub fn releasing_apart(self) -> Self {
        Sluice {
            releases_apart: true,
            ..self
        }
    }

    /// The same sluice, keeping the policies it reads in `policies`, which
    /// outlive it: a reader that makes a sluice per pass keeps them across
    /// its passes (129).
    pub fn keeping(self, policies: &'a Policies) -> Self {
        Sluice {
            policies: Keeping::Shared(policies),
            ..self
        }
    }

    /// 129: start a pass of `sluice run`, a watch tick or a wait's read:
    /// the policies the last did not use are forgotten.
    pub fn next_pass(&self) {
        self.policies.next_pass();
    }

    /// The same sluice, as `peer` among the hosts of a branch whose
    /// records are on its remote (72 to 74).
    pub fn as_peer(self, peer: Peer) -> Self {
        Sluice { peer, ..self }
    }

    /// The same sluice, for branch protection: it reads the policy only as
    /// far as guarding needs, [`Policy::guarding`] (124).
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
        let line = Line::load(branch, self.state_read(branch)?)?;
        let finished = self.finished_read(branch, records::FINISHED_DELIVERIES)?;
        line.with_finished(finished.as_deref())
    }

    /// One file of the branch's finished records, by its name: as the host
    /// holds it since the last ask where this sluice reads held, and read
    /// as a round reads it otherwise (129, 131; design D16).
    fn finished_read(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        match self.held {
            true => self.seams.state.read_finished_held(branch, name),
            false => self.seams.state.read_finished(branch, name),
        }
    }

    /// The branch's live records: as the host holds them since the last
    /// ask where this sluice reads held, and read afresh otherwise (129;
    /// design D16).
    fn state_read(&self, branch: &str) -> Result<sluice_seams::Snapshot> {
        match self.held {
            true => self.seams.state.read_held(branch),
            false => self.seams.state.read(branch),
        }
    }

    /// The branch's revision: as the host holds it, with no fetch, where
    /// this sluice reads held, and read as a round reads it otherwise (129;
    /// design D16).
    pub fn branch_read(&self, branch: &str) -> Result<Option<Rev>> {
        match self.held {
            true => self.seams.branch.held(branch),
            false => self.seams.branch.read(branch),
        }
    }

    /// Whether it reads every branch as the host holds it (129; design
    /// D16).
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// The same sluice, reading every branch as the host holds it since the
    /// host process's last ask, asking no remote: a one-shot read's, once
    /// the host process's reading is current (129; design D16). A round
    /// refuses to run under it, and its binding asks no remote from here
    /// on.
    pub fn holding(self) -> Self {
        self.seams.state.hold();
        Sluice { held: true, ..self }
    }

    /// Write `line`'s changes. 133: the lines of this host's refusal of
    /// the branch's remote not yet in its log go in the same write, each at
    /// the time it happened, and once written are marked so (design D5).
    /// 148: a write that changes something ends the causes of refused
    /// writes past their day, logging each end (design D4).
    fn write(&self, line: &Line) -> Result<Written> {
        self.carry(line, false)
    }

    /// [`Sluice::write`]; with `always`, the refusal's lines are written
    /// even when `line` changes nothing else, and no cause of refused
    /// writes is ended unless it does.
    fn carry(&self, line: &Line, always: bool) -> Result<Written> {
        // The write's time, asked of the clock once and only where the
        // write needs one.
        let at = std::cell::OnceCell::new();
        let now = || at.get_or_init(|| self.now()).clone();
        let mut kept: Option<Line> = None;
        // 154 (design D2 of `each-submission-shows-its-wait-and-its-test`):
        // every write keeps each submission's time under test, where it
        // moved, before the line's changes are read.
        if line.under_test_moved() {
            let mut l = line.clone();
            l.keep_under_test(&now());
            kept = Some(l);
        }
        // 72, record 0122 (design D9): every write the lead makes sets
        // `kept`, its own time of its last write.
        let leads = {
            let read = kept.as_ref().unwrap_or(line);
            read.doc.lead.as_deref() == Some(self.peer.name.as_str()) && !read.changes().is_empty()
        };
        if leads {
            let mut l = kept.take().unwrap_or_else(|| line.clone());
            l.doc.kept = Some(now());
            kept = Some(l);
        }
        let line = kept.as_ref().unwrap_or(line);
        let own = line.changes();
        if own.is_empty() && !always {
            return Ok(Written::Written(line.version));
        }
        // The time is asked only where a cause could end, so a write of a
        // branch with none reads no clock.
        let ending = match own.is_empty() || line.doc.refused_writes.is_empty() {
            true => None,
            false => Some(now()).filter(|now| {
                line.doc
                    .refused_writes
                    .iter()
                    .any(|c| !refused_writes::stands(c, now))
            }),
        };
        let refusal = self.refusal(&line.branch)?;
        // 133 (design D27): this host's refusal of the branch's intake, its
        // lines marked so, written beside the round's.
        let intake = self.intake_refusal(&line.branch)?;
        // 77, 133 (design D5 of the change
        // `a-codebuild-fleet-runs-a-queues-checks`): its refusal of the
        // reads of the branch's pools' jobs, its lines marked so.
        let pool = self.pool_refusal(&line.branch)?;
        let carried: Vec<(String, crate::records::Event)> = refusal
            .as_ref()
            .map(|r| r.unwritten(&self.peer.name))
            .unwrap_or_default()
            .into_iter()
            .chain(
                intake
                    .as_ref()
                    .map(|r| r.unwritten_as(&self.peer.name, refused::Of::Intake))
                    .unwrap_or_default(),
            )
            .chain(
                pool.as_ref()
                    .map(|r| r.unwritten_as(&self.peer.name, refused::Of::Pool))
                    .unwrap_or_default(),
            )
            .collect();
        let changes = if carried.is_empty() && ending.is_none() {
            own
        } else {
            let mut with = line.clone();
            for (at, event) in carried.iter().cloned() {
                with.log(&at, event);
            }
            if let Some(now) = &ending {
                with.end_refused_writes(now);
            }
            with.changes()
        };
        if changes.is_empty() {
            return Ok(Written::Written(line.version));
        }
        let written = self
            .seams
            .state
            .write(&line.branch, line.version, changes)?;
        if let Written::Written(_) = written {
            // 154 (design D1, D4 of
            // `each-submission-shows-its-wait-and-its-test`): each submission
            // this write ended is sent once, by whichever process wrote it.
            let ended = line.ended();
            if !ended.is_empty() {
                let at = now();
                for s in ended {
                    self.send_life(&line.branch, s, &at);
                }
            }
            // The write stands whatever this does: a line not marked is
            // written again by the next write, which decides nothing.
            if let Some(r) = refusal.filter(|_| !carried.is_empty()) {
                if let Err(e) = self.keep_refusal(&line.branch, r.written().as_ref()) {
                    tracing::warn!(
                        sluice.branch = line.branch,
                        "noting the refusal's lines as written failed: {e:#}"
                    );
                }
            }
            if let Some(r) = intake.filter(|_| !carried.is_empty()) {
                if let Err(e) = self.keep_intake_refusal(&line.branch, r.written().as_ref()) {
                    tracing::warn!(
                        sluice.branch = line.branch,
                        "noting the intake refusal's lines as written failed: {e:#}"
                    );
                }
            }
            if let Some(r) = pool.filter(|_| !carried.is_empty()) {
                if let Err(e) = self.keep_pool_refusal(&line.branch, r.written().as_ref()) {
                    tracing::warn!(
                        sluice.branch = line.branch,
                        "noting the pool refusal's lines as written failed: {e:#}"
                    );
                }
            }
        }
        Ok(written)
    }

    /// 154 (design D4, D9 of `each-submission-shows-its-wait-and-its-test`;
    /// rules core.53, core.66): submission `s`'s life, ended by a write of
    /// `branch` at `at`, handed to the life hook, and its end measured by
    /// its repository, its branch and how it ended alone. Its time under
    /// test is its record's; its time waiting the rest of its life, never
    /// below zero.
    fn send_life(&self, branch: &str, s: &Submission, at: &str) {
        let outcome = s.state.word();
        let tested = s.under_test_ms as f64 / 1000.0;
        let life_seconds = chrono::DateTime::parse_from_rfc3339(&s.submitted)
            .ok()
            .zip(chrono::DateTime::parse_from_rfc3339(at).ok())
            .map_or(0.0, |(from, to)| {
                (to - from).num_milliseconds() as f64 / 1000.0
            });
        let waited = (life_seconds - tested).max(0.0);
        life::ended(&life::Life {
            repository: self.peer.repository.clone(),
            branch: branch.into(),
            submission: s.id,
            head: s.head.to_string(),
            work: s.from.worktree.clone(),
            agent: s.from.agent.clone(),
            trace: s.trace.clone(),
            submitted: s.submitted.clone(),
            ended: at.into(),
            outcome,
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

    /// 133: the lines of this host's refusal of `branch`'s remote not yet in
    /// its log, in a write holding nothing else, read again when the write
    /// is refused (62).
    fn write_refusal_lines(&self, branch: &str) -> Result<()> {
        for _ in 0..WRITE_TRIES {
            let line = self.read_line(branch)?;
            if let Written::Written(_) = self.carry(&line, true)? {
                return Ok(());
            }
        }
        bail!("{branch}'s records kept moving under {WRITE_TRIES} writes")
    }

    /// 133: this host's refusal of `branch`'s remote, as the records seam
    /// keeps it beside the branch's records.
    fn refusal(&self, branch: &str) -> Result<Option<Refusal>> {
        self.seams
            .state
            .refusal(branch)?
            .map(|b| Refusal::parse(&b))
            .transpose()
    }

    /// Keep `refusal` as this host's refusal of `branch`'s remote, or, with
    /// `None`, remove it.
    fn keep_refusal(&self, branch: &str, refusal: Option<&Refusal>) -> Result<()> {
        let bytes = refusal.map(Refusal::to_bytes);
        self.seams.state.keep_refusal(branch, bytes.as_deref())
    }

    /// The remote `branch`'s table names, read from its policy at its
    /// revision as the host holds it, whatever the table refuses (core.27).
    pub fn remote_of(&self, branch: &str) -> Result<Option<String>> {
        let Some(rev) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        match self.policy_at(&rev)? {
            Some(policy) => policy.remote_of(branch),
            None => Ok(None),
        }
    }

    /// 133 (design D27): this host's refusal of `branch`'s intake, as the
    /// records seam keeps it beside its refusal of the remote.
    pub fn intake_refusal(&self, branch: &str) -> Result<Option<Refusal>> {
        self.seams
            .state
            .intake_refusal(branch)?
            .map(|b| Refusal::parse(&b))
            .transpose()
    }

    /// Keep `refusal` as this host's refusal of `branch`'s intake, or, with
    /// `None`, remove it.
    fn keep_intake_refusal(&self, branch: &str, refusal: Option<&Refusal>) -> Result<()> {
        let bytes = refusal.map(Refusal::to_bytes);
        self.seams
            .state
            .keep_intake_refusal(branch, bytes.as_deref())
    }

    /// 77, 133 (design D5 of the change
    /// `a-codebuild-fleet-runs-a-queues-checks`): this host's refusal of the
    /// reads of `branch`'s pools' jobs, as the records seam keeps it.
    pub fn pool_refusal(&self, branch: &str) -> Result<Option<Refusal>> {
        self.seams
            .state
            .pool_refusal(branch)?
            .map(|b| Refusal::parse(&b))
            .transpose()
    }

    /// Keep `refusal` as this host's refusal of `branch`'s pools' reads, or,
    /// with `None`, remove it.
    fn keep_pool_refusal(&self, branch: &str, refusal: Option<&Refusal>) -> Result<()> {
        let bytes = refusal.map(Refusal::to_bytes);
        self.seams.state.keep_pool_refusal(branch, bytes.as_deref())
    }

    /// 77, 133, rule core.28 (design D5 of the change
    /// `a-codebuild-fleet-runs-a-queues-checks`): a round's read of the job
    /// of `pool` failed, `said` the service's words: counted in this host's
    /// refusal of the branch's pools' reads, its cause added and a
    /// `read-refused` line marked `pool` owed where no read of the refusal
    /// met it before, which the round writes once it ends
    /// ([`Sluice::write_pool_lines`]). The round reads the run as it stood
    /// whatever this does.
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

    /// 133 (design D5 of the change `a-codebuild-fleet-runs-a-queues-checks`):
    /// a round read a pool's job of `branch`: this host's refusal of its
    /// pools' reads, where one stands, ends, its `read-again` line marked
    /// `pool` owed as the refusal's are.
    pub(crate) fn note_pool_read(&self, branch: &str) {
        let noted = (|| -> Result<()> {
            let Some(mut r) = self.pool_refusal(branch)? else {
                return Ok(());
            };
            if r.ended.is_none() {
                r.read_again(&self.now());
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

    /// 133 (design D5 of the change `a-codebuild-fleet-runs-a-queues-checks`):
    /// the lines this host's refusal of `branch`'s pools' reads owes the
    /// log, in a write holding nothing else, once its round's own writes are
    /// done; a write that fails leaves them for the next.
    pub(crate) fn write_pool_lines(&self, branch: &str) {
        let written = (|| -> Result<()> {
            let owed = self.pool_refusal(branch)?.is_some_and(|r| {
                !r.unwritten_as(&self.peer.name, refused::Of::Pool)
                    .is_empty()
            });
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

    /// 133, rule core.28 (design D27): an intake pass of `branch` met
    /// `causes`, each a read of the forge it could not make: counted in this
    /// host's refusal of the branch's intake, each cause no pass of the
    /// refusal met before added, and a `read-refused` line marked `intake`
    /// written for each, in a write of its own where the branch's lock is
    /// free, or the next write of the branch's log otherwise. The causes
    /// whose lines this note wrote, which a pass says in the host process's
    /// log; none it met before, and none a restarted process, a step or a
    /// submit meets again.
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
        // A write that fails leaves the lines for the next write (73).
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

    /// 133 (design D27): an intake pass of `branch` met no failure: this
    /// host's refusal of its intake, where one stands, ends, its
    /// `read-again` line marked `intake` written as the refusal's are.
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
    /// otherwise the next write carries them (rule core.14).
    fn write_intake_lines(&self, branch: &str) -> Result<()> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            return Ok(());
        };
        self.write_refusal_lines(branch)
    }

    /// Read, change and write a branch's records, reading again when the
    /// write is refused (62). `f` must be safe to apply to a fresh read.
    fn update<T>(&self, branch: &str, mut f: impl FnMut(&mut Line) -> Result<T>) -> Result<T> {
        for _ in 0..WRITE_TRIES {
            let mut line = self.read_line(branch)?;
            let out = f(&mut line)?;
            if let Written::Written(_) = self.write(&line)? {
                return Ok(out);
            }
        }
        bail!("{branch}'s records kept moving under {WRITE_TRIES} writes")
    }

    /// 56: the policy, read from a revision of the branch; for guarding,
    /// only as far as guarding needs (124). A policy it refuses names the
    /// revision, which is the one a push fixes (record 0069).
    ///
    /// 129: read from git once per revision while the reader keeps it,
    /// its refusal included, in the same words; a read that failed is made
    /// again.
    pub fn policy_at(&self, rev: &Rev) -> Result<Option<Policy>> {
        let key = (rev.clone(), self.guarding);
        let decided = match self.policies.get(&key) {
            Some(d) => d,
            None => {
                let decided = match self.seams.branch.read_file(rev, POLICY_PATH)? {
                    None => Decided::Read(None),
                    Some(bytes) => {
                        let read = || -> Result<Policy> {
                            let text = std::str::from_utf8(&bytes)?;
                            match self.guarding {
                                true => Policy::guarding(text),
                                false => Policy::parse(text),
                            }
                        };
                        match read() {
                            Ok(p) => Decided::Read(Some(p)),
                            Err(e) => Decided::Refused(format!("{e:#}")),
                        }
                    }
                };
                self.policies.keep(key, decided.clone());
                decided
            }
        };
        match decided {
            Decided::Read(p) => Ok(p),
            Decided::Refused(words) => {
                Err(anyhow!(words).context(format!("{POLICY_PATH} at {rev}")))
            }
        }
    }

    /// 27, 56: the gate of `branch`, read from its revision `rev`; a policy
    /// refused there names the branch and the revision (record 0069).
    pub fn rules_at(&self, branch: &str, rev: &Rev) -> Result<Option<Rules>> {
        let rules = || -> Result<Option<Rules>> {
            Ok(match self.policy_at(rev)? {
                None => None,
                Some(p) => p.rules_for(branch)?.cloned(),
            })
        };
        rules().with_context(|| format!("{branch}'s policy"))
    }

    fn gate(&self, branch: &str, rev: &Rev) -> Result<Rules> {
        self.rules_at(branch, rev)?.ok_or_else(|| {
            anyhow!(
                "no [branches] table in {POLICY_PATH} at {branch}'s revision {rev} names {branch}"
            )
        })
    }

    /// 69 (design D17): the results `ask` names, as `branch`'s gate reads
    /// them, its signed runs verified with the signers `branch`'s own
    /// policy names (78; rule core.22). Every one is read: none is set
    /// aside (the change `sluice-host-makes-each-change`, design D4). An
    /// ask for nothing reads nothing.
    fn results_for(&self, branch: &str, ask: &sluice_seams::ResultAsk) -> Result<Vec<ResultLine>> {
        if ask.is_empty() {
            return Ok(Vec::new());
        }
        parse_lines(&self.seams.state.results_for(branch, ask)?)
    }

    /// The branch that holds submission `id`, live or finished. With no
    /// branch named, every branch with records is read, in the records'
    /// order, and none stops the reading: one whose records cannot be
    /// read, or whose finished record of `id` cannot be, is passed by into
    /// the unread list with the words it was refused with. A number one
    /// branch holds is found on it; one that more than one holds names
    /// none of them alone, and is answered with each, and each branch that
    /// could not be read (26; record 0114; rule core.11). With `on`
    /// named, that branch alone is read, so no other is ever named.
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
    /// Record 0122 (design D6, D7): `branch`'s submission `id` as this host
    /// reaches it. A closed home this host reached the branch through whose
    /// pointer names `id` decides first: the submission is the one it is
    /// now in the open home, under the number the pointer gives it, since
    /// the number it had there may be another's; one the pointer took to
    /// another host's own files is not here. Otherwise the open home's,
    /// live or finished; otherwise a closed home's, live, as one left for
    /// its host, or finished there before the move. `None` where none
    /// holds it.
    pub(crate) fn reach(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        let closed = self.closed_lines(branch)?;
        for (_, line) in &closed {
            let pointed = line
                .home
                .as_ref()
                .and_then(|h| h.closed.as_ref())
                .and_then(|c| c.carried.get(&id));
            if let Some(to) = pointed {
                if to.host.as_deref().is_some_and(|h| h != self.peer.name) {
                    return Ok(None);
                }
                return self.open_sub(branch, to.number);
            }
        }
        if let Some(s) = self.open_sub(branch, id)? {
            return Ok(Some(s));
        }
        for (home, line) in closed {
            if let Some(s) = line.subs.get(&id) {
                return Ok(Some(s.clone()));
            }
            if line.finished.contains_key(&id) {
                let name = records::finished_name(id);
                if let Some(bytes) = self.seams.state.read_finished_in(branch, &home, &name)? {
                    return Ok(Some(serde_json::from_slice(&bytes).with_context(|| {
                        format!("reading {branch}'s finished submission {id} in {home}")
                    })?));
                }
            }
        }
        Ok(None)
    }

    /// Submission `id` as `branch`'s open home holds it, live or finished.
    fn open_sub(&self, branch: &str, id: u64) -> Result<Option<Submission>> {
        let mut line = self.read_line(branch)?;
        if let Some(s) = line.subs.remove(&id) {
            return Ok(Some(s));
        }
        if !line.finished.contains_key(&id) {
            return Ok(None);
        }
        self.finished_sub(branch, id)
    }

    /// Record 0122 (design D6): each closed home of `branch` this host
    /// reaches it through, with its records as last read there.
    fn closed_lines(&self, branch: &str) -> Result<Vec<(String, Line)>> {
        let mut out = Vec::new();
        for home in self.seams.state.closed_homes(branch)? {
            let line = Line::load(branch, self.seams.state.read_in(branch, &home)?)?;
            out.push((home, line));
        }
        Ok(out)
    }

    /// Record 0122 (design D4): where `branch`'s submission `id` waits, live
    /// in a remote home closed toward the hosts' own files, for the host
    /// that made it to take it home: that home and the host, `None` for a
    /// submission naming none. `None` where it waits in no such home.
    pub fn left_for_host(&self, branch: &str, id: u64) -> Result<Option<(String, Option<String>)>> {
        for (home, line) in self.closed_lines(branch)? {
            let toward_here = line
                .home
                .as_ref()
                .is_some_and(|h| h.closed_to() == Some(records::HERE));
            if home == records::HERE || !toward_here {
                continue;
            }
            if let Some(s) = line.subs.get(&id) {
                return Ok(Some((home, s.from.host.clone())));
            }
        }
        Ok(None)
    }
}

/// Where a lookup by number found a submission (26; record 0114).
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
        }
    }

    /// 129, reader-tick "A branch's policy is read once per revision": six
    /// passes at one revision read the policy from git once; a second
    /// revision is read once more; a revision a whole pass left unused is
    /// forgotten, and read again when asked.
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

    /// 129, reader-tick "A refused policy stays refused at its revision":
    /// the refusal is kept, in the same words, and read from git once.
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

    /// 129: a read that failed decided nothing, and is made again.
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

    /// 129: a sluice made per pass keeps the policies it reads in a store
    /// that outlives it.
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

    /// 133, rule core.28 (design D27): an intake pass's causes are kept in
    /// this host's refusal of the branch's intake, apart from the round's
    /// refusal of its remote, and logged once for each cause, marked
    /// `intake`: a pass that meets them again logs nothing and says
    /// nothing, a new cause is logged alone, and a pass that meets none
    /// ends the refusal with a `read-again` so marked.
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
