//! The step function: one round of a branch's work.
//!
//! A step takes the branch's lock, then:
//!
//! 1. **recover**: finishes what the records say was decided and not
//!    confirmed done: a place decided and maybe not started, places to
//!    release, a landing intent, outcomes to tell;
//! 2. **decide**: reads the branch, the gate at its revision and every
//!    run that finished; orders, forms, attributes, chooses a landing and
//!    the candidates to start; and writes all of it to the records in one
//!    write, before any of it is done;
//! 3. **perform**: does what was decided, confirming each effect in the
//!    records once done.
//!
//! A crash anywhere leaves records from which the next step finishes the
//! work correctly (`a-stopped-lead-loses-no-entry`).
//!
//! Each round is a `tracing` span, with its parts beneath it, and what a
//! reader counts is a `tracing` event: the binary exports them when asked
//! to. Nothing here reads them back: the records alone decide.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, Context as _, Result};
use sluice_events::Event as NamedEvent;
use sluice_seams::connected::{Connected, Here, Host, Presence, Signs};
use sluice_seams::too_large::result_too_large;
use sluice_seams::{
    bars_workflows, read_refused, ActCame, ActKind, AtBound, Contested, DeclaredCost, Delivery,
    Ending, FailedBy, Formed, Holder, HostCopy, Job, Landed, LandingCommit, Limits, Moved, NotRun,
    Notification, Outcome, Over, Own, Part, Progress, Pushing, ReadRefused, Reading, Reads,
    Refusals, Rev, RunEnding, RunHandle, RunKind, RunReport, RunRequest, SettingsRefusal,
    SignedRun, Source, StartFailed, Submitter, Taken, TasksHeld, TasksOf, Tries, Unfit, Written,
};
use tracing::{info, info_span, warn};
use weir_decide::{Act, Message};

use crate::deliveries::{
    confirmed_line, handed_line, store_name, unhanded_line, DriveStore, StoreKey, StoreReader,
};
use crate::line::{HoldsRuns, Line, RunOwner};
use crate::machine::act::Begin;
use crate::machine::checks::{
    empty, gate_of, given_checks, is_over, lost, open_runs, placed_checks, seconds_between,
    still_waits, takes_alone, to_open, waits_there, Unaffected, EVERY_CHECK, NOT_STARTED,
    UNNAMED_TESTS,
};
use crate::machine::facts::Copied;
use crate::machine::forming::{self, Gate};
use crate::machine::holds::{self, Tree};
use crate::machine::landing::signed::{
    asked_of, copied, missing, names, Asked, LandingOf, Names, Repair, Trailers,
};
use crate::machine::landing::{self, Came, Ready};
use crate::machine::lead::{Cloud, Lead, Next, Sight, Waited};
use crate::machine::log::held::claim_waits;
use crate::machine::report::{JobEnd, Kept, Report};
use crate::machine::runs::{self, By, Claimer, End, Hold, How};
use crate::machine::signed;
use crate::machine::things;
use crate::machine::{self, Change, Gates, GatesChanged, Request, RunRead, RunRef};
use crate::overview::Room;
use crate::policy::{Policy, Rules, POLICY_PATH};
use crate::records::{
    BesideWhy, BranchHold, Candidate, Ended, Event, FailedTask, FlakyKey, LandingIntent, Made,
    OutboxItem, Recorded, ResultKind, ResultLine, RunState, Submission, SystemRun,
};
use crate::refused::Refusal;
use crate::turns::OrWaits;
use crate::turns::{new_id, not_its_own, Unsettled};
use settings_check::GateRead;

use crate::release::{ReleaseOutcome, Releasing, RELEASING_FOR};
use crate::settings::SettingsRead;
use crate::text::{beside_message, landing_message, signed_results_of};
use crate::told::Words;
use crate::untrusted::{Entry, Untrusted};
use crate::{start_failures, verdict, SignOfLife, Sluice, OUTPUT};

pub use crate::machine::checks::{key_held_why, NOT_RUN_BOUND};
pub use crate::machine::report::{SignedResult, Unsigned};
pub use no_host::NoHost;

mod after_merge;
mod asked_checks;
mod no_host;
mod settings_check;

/// What a round's landing chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chose {
    /// A landing, written before the branch moves.
    Landing,
    /// Nothing lands this round.
    Nothing,
    /// A pass the signed results do not bear out, read failed; the chain
    /// is arranged again before anything else is chosen.
    Unsigned,
}

/// How many more times a checkout's release that failed is tried when the
/// branch's policy names no `release_retries`.
pub const RELEASE_RETRIES: u32 = 3;

/// How long after its time limit a run that is in another clone of this
/// computer is left to that clone, whose own round then had time to write its
/// end.
const LEFT_TO_ITS_CLONE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// The time limit of a run whose policy does not read: what a policy that
/// names none gives.
const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// A round: how its step went, the session places it released because
/// their worktrees no longer exist, the previews it released because
/// nobody can use them, and the combinations' checkouts whose release
/// failed, was held or found their working copy gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    pub step: Step,
    pub released: Vec<crate::session::Abandoned>,
    pub previews: Vec<crate::preview::Dropped>,
    pub releases: Vec<ReleaseOutcome>,
    /// The hold, as the records keep it, of a round that held the branch.
    pub held: Option<BranchHold>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Another step holds the branch's lock.
    Busy,
    /// Another instance keeps the branch, and its lease has not passed;
    /// `sluice step` says `elsewhere`: another host runs the
    /// branch's queue.
    Led,
    /// The records were written between this step's read and its write;
    /// nothing was done.
    Contended,
    /// The branch was read at a revision lacking the landing it must
    /// contain; nothing was formed, started or landed.
    Held,
    Stepped,
}

/// What a levelling found of this host's copy of a branch.
enum Levelled {
    /// The branch has no copy apart from it on this host.
    Itself,
    /// The copy holds the landing.
    Holds,
    /// The copy is left at `at`, for `why`.
    Behind { at: Option<Rev>, why: String },
}

/// What this host lacks of what a branch's runs ask of it, looked at once
/// a round, the first time one of them would be claimed, and kept for that
/// round alone.
struct Unmet {
    limits: Limits,
    looked: std::cell::OnceCell<Option<String>>,
}

impl Unmet {
    fn of(limits: Limits) -> Unmet {
        Unmet {
            limits,
            looked: std::cell::OnceCell::new(),
        }
    }

    /// What the round's look found the host lacks; `None` where it has
    /// not looked or found nothing lacking.
    fn found(&self) -> Option<&str> {
        self.looked.get().and_then(|w| w.as_deref())
    }
}

/// What starting a claimed run came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Started {
    /// Its tests are running under this handle.
    Running(RunHandle),
    /// The host had no room for it: it is open again, counting
    /// toward nothing.
    AtBound,
    /// Its tests did not run, for `why`: the run is recorded as one whose
    /// tests could not run. `failed` is the step its start failed at, with
    /// that step's words.
    NotRun { why: String, failed: StartFailed },
    /// Its tree fails the settings check for these: no task of it started,
    /// and the run is ended by that check. It is no start that failed.
    Refused(Vec<SettingsRefusal>),
    /// Its place could not be made, for this reason: the run never began,
    /// so it is open again with no outcome, its record saying why, and it
    /// counts toward no runs in a row.
    Unmade(String),
    /// A pull request's head was given to a pool that the branch's gate asks
    /// no check of, as these words say: nothing ran, nothing failed, and
    /// nothing passed. Only [`Sluice::start_head`] answers it.
    NothingAsked(String),
}

/// What starting a branch's claimed runs reads of it, once.
struct StartFrom {
    base: Rev,
    /// Whether `base` is covered by a verdict under its gate.
    verified: bool,
    policy: crate::policy::Policy,
    rules: Rules,
    /// The claim a pool's job starts its run under, where it is not this
    /// instance's own.
    claim: Option<String>,
    /// The context each submission of the live records kept, by its
    /// number, which a start links to.
    traces: BTreeMap<u64, String>,
}

/// `span`, which tests a combination holding `submissions`, linked to the
/// context each kept, as `kept` reads it by number; a submission that kept
/// none gets no link (`a-round-links-to-each-submissions-trace-context`).
fn link_kept(span: &tracing::Span, submissions: &[u64], kept: impl Fn(u64) -> Option<String>) {
    for &id in submissions {
        if let Some(trace) = kept(id) {
            crate::links::link(span, &trace, id);
        }
    }
}

/// How a queued entry's work was read beside the chain.
enum Read {
    /// Some required check reads it at the branch's revision, or it
    /// cannot be read: it takes the chain as any submission.
    Chain,
    /// It takes the chain, waiting behind that entry, for that.
    Behind(u64, BesideWhy),
    /// It lands beside the chain: `formed` is the branch's revision with
    /// it, `merged` each formed candidate as it would land with it.
    Beside { formed: Rev, merged: Vec<Rev> },
}

/// The parts of the host's bound a round holds for the runs it marked
/// starting, by each run's place, from the count that chose them to their
/// starts. A part left when the round ends, or dropped with it, gives its
/// room back.
type Parts = BTreeMap<String, Part>;

/// Whether `run` is held by a claim a lead gave a pool's job, which the
/// lead marked starting with no room of its own host's, the job's to hold
/// at its start.
fn given_out(run: &SystemRun) -> bool {
    run.holder().is_some_and(|h| h.starts_with("pool/"))
}

/// What a pool's run job handed over beside what its sign job signed. A
/// combination is read by what was signed, and by the report only for which
/// tasks failed its checks and which its runner never caches; an asked run
/// by the whole of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct JobRead<'a> {
    /// The run's report, where it kept one.
    pub report: Option<&'a RunReport>,
    /// Where the pool keeps the job's log.
    pub at: Option<&'a str>,
    /// What it says of its run's start.
    pub start: JobStart<'a>,
    /// Its results as its sign job signed them, which the run's end records
    /// for each later read to verify again.
    pub signature: Option<&'a SignedRun>,
    /// Whether its sign job pushed the files that its results name, by the
    /// policy of its workflow's own commit; `None` where they name none.
    pub files_pushed: Option<bool>,
}

/// How a move of a branch's lead to this host came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeadMoved {
    /// This host leads it.
    Here {
        /// The count of the take, which each change of lead raises.
        take: u64,
        /// The open submissions that stay behind in the store of the host
        /// that led it; none where this computer keeps no copy of it.
        left: Option<Vec<u64>>,
    },
    /// The lead ref names another holder than the one shown, or nobody.
    Held(Option<Holder>),
    /// The branch's policy does not accept this host's signature.
    NotAccepted,
}

/// What a pool's run job says of its run's start, by which the pool's fault
/// begins, goes on or ends (`a-run-whose-gate-never-started-blames-no-one`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JobStart<'a> {
    /// Nothing says: a job that handed over no report and no why, a lapsed
    /// claim. No fault begins or ends.
    #[default]
    Unsaid,
    /// The run started, whatever it came to.
    Started,
    /// The run could not start.
    Failed(&'a StartFailed),
}

/// How many seconds a delivery that could not be recorded waits for its next
/// try.
const RETRY_DELIVERY: f64 = 60.0;

/// Whoever asked for `sub`'s outcome, as weir names a reader, each once: its
/// submitter first, to whom the round pushes the notice.
fn askers(repository: &str, sub: &Submission) -> Vec<String> {
    vec![StoreReader::of(repository, &sub.from.worktree).to_string()]
}

/// Run `i` of `owner`, a combination or an ask, by its id.
fn run_ref(owner: &str, i: usize) -> RunRef {
    RunRef {
        owner: owner.into(),
        run: i,
    }
}

/// How `run`, whose report this host reads, is held.
fn running(run: &SystemRun) -> Hold {
    Hold::Running(run.holder().unwrap_or_default().to_string())
}

/// The place that run `i` of `owner`, which this host just claimed, is made in.
fn place_in(line: &Line, owner: &str, i: usize) -> Option<String> {
    line.owner(owner)?.runs.get(i)?.place.clone()
}

/// Each run of `c` that is open and unclaimed, by its index.
fn unclaimed(c: RunOwner) -> Vec<(RunOwner, usize)> {
    (0..c.runs.len())
        .filter(|i| c.runs[*i].state == RunState::Open && c.runs[*i].claim.is_none())
        .map(|i| (c.clone(), i))
        .collect()
}

/// Whether `run` waits for its holder to start it: claimed, or a pool's run
/// the lead wrote running from its run job's start, which the job's
/// `sluice job run` reads after it.
fn waits_for_its_job(run: &SystemRun) -> bool {
    run.state == RunState::Claimed || (run.state == RunState::Running && given_out(run))
}

/// Whose releases a [`Releases`] holds, which says what its release step
/// gathers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReleasedBy {
    /// A round, which releases every checkout that its host made and that
    /// no run of its own holds.
    Round,
    /// A pool's job, which is no round: it releases the one checkout its
    /// start left, at once.
    Job,
}

/// A round's releases of checkouts: one release step, with one time and
/// one write ([`Sluice::release_round`])
/// (`a-long-release-keeps-no-ask-waiting-past-one-round@8c5938363245`).
struct Releases {
    by: ReleasedBy,
    /// What the round reports: each release that was not plain.
    outcomes: Vec<ReleaseOutcome>,
    /// The step has run: it tried a checkout or closed a run. One that
    /// found nothing to do has used none of the round's time and has not
    /// run.
    ran: bool,
    /// Each checkout the step tried.
    tried: BTreeSet<String>,
    /// A checkout that no round has tried stood when the round last
    /// looked: it starts and claims nothing meanwhile
    /// (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    left: bool,
    /// The step asked what runs in a checkout to end, and it goes on: no
    /// landing waits for it, and nothing is started or claimed meanwhile. One
    /// whose release failed before bars nothing.
    ending: bool,
}

impl Releases {
    fn of(by: ReleasedBy) -> Releases {
        Releases {
            by,
            outcomes: Vec::new(),
            ran: false,
            tried: BTreeSet::new(),
            left: false,
            ending: false,
        }
    }

    /// Whether a checkout that stands bars each start and claim
    /// (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    fn bars(&self) -> bool {
        self.left || self.ending
    }
}

/// What a round's decide step did.
enum Decided {
    /// Its write was made; what the round looked at of the host, and the
    /// parts it holds for the runs it marked starting, go on to its starts.
    Written(Unmet, Parts),
    /// The branch is gone, and nothing waits on it.
    Gone,
    /// It wrote the hold and nothing else.
    Held,
    /// Its write was refused.
    Contended,
    /// The branch's landing the forge refused is held: nothing was formed,
    /// started or landed.
    Refused,
    /// The approvals of a manual branch's queued heads could not be read, or
    /// what a landing would land may not land now: nothing was started,
    /// dropped, landed or written (design.md D4).
    Unapproved,
    /// Its ask before writing a combination or a landing brought a
    /// revision or records other than those it decided on: nothing was
    /// written, and the round decides again on what the ask brought.
    Again,
}

/// How long a round that waits on another host or system takes its copy of
/// the remote to stand: it asks the remote only where the last answered
/// call began this long ago or more
/// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
pub const MINUTE: std::time::Duration = std::time::Duration::from_secs(60);

/// What a round waits on that only the branch's remote can tell it, read
/// from the records as the host holds them ([`Sluice::waits_on`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// A verdict of a run another host holds, a pool's job, or a run open
    /// only to systems this host does not run: asked once a minute.
    Verdict,
    /// A claim of another host whose sign of life this host first read a
    /// bound or more ago: asked once, before the claim lapses.
    Claim,
}

/// Which submissions may land. A round asks it of a landing right before it
/// writes that, and again before each push of it that a later round makes.
/// One that may not land sits out, and with it the rest of the act it was
/// submitted in: the round goes on with the others.
pub trait Lands {
    /// Those of `subs`, a landing's, that may not land now, each with why.
    fn withheld(&self, subs: &[&Submission]) -> BTreeMap<u64, String>;

    /// Those of `subs`, the queue's, that an earlier ask withheld and that
    /// nothing has let land since, with nothing asked.
    fn sitting_out(&self, subs: &[&Submission]) -> BTreeSet<u64>;
}

/// Every submission may land.
pub struct AnyLands;

impl Lands for AnyLands {
    fn withheld(&self, _: &[&Submission]) -> BTreeMap<u64, String> {
        BTreeMap::new()
    }

    fn sitting_out(&self, _: &[&Submission]) -> BTreeSet<u64> {
        BTreeSet::new()
    }
}

/// [`Lands`], as a round is given it.
pub type MayLand<'o> = &'o dyn Lands;

/// What a round's asks of the branch's remote came to.
#[derive(Clone, Debug, Default)]
struct Asks {
    /// The submissions that a landing of the round was withheld for.
    withheld: BTreeSet<u64>,
    /// The commit of the landing that the round asked for and wrote.
    lands: Option<Rev>,
    /// The round asked, and the remote answered: what it read is what the
    /// remote holds, and its decision asks no more.
    asked: bool,
    /// An ask of the round was refused: no claim of another host lapses
    /// in it.
    refused: bool,
}

/// The checkout a pull request's head is run in by a pool's job.
pub fn head_place(head: &Rev) -> String {
    format!("sluice/head/{head}")
}

/// What became of a finished run's results as they were signed
/// ([`Sluice::seal`]).
enum Sealed {
    /// They are signed, and `pushed` says of the files that they name whether
    /// they were pushed; `None` where they name none.
    Signed {
        of: sluice_seams::Signed,
        pushed: Option<bool>,
    },
    /// Its files are being pushed: a later round reads how that ended.
    Going,
    /// Its files' push failed, in its words, and nothing of it is signed.
    PushFailed(String),
}

/// The checkout that the files of the run in the checkout `place` are pushed
/// in, of the branch's current revision. It is one of the run's own: the host
/// that holds the run keeps it, and releases it once the run has ended.
pub fn push_place(place: &str) -> String {
    format!("{place}.push")
}

/// The checkout that a claimed run is run in by a pool's job, which reads no
/// record that names a place.
pub fn given_place(claim: &str) -> String {
    format!("sluice/{claim}")
}

/// What `run`, one of those `c` holds, is given in a pool: its checks, and the
/// revision that the affected ones are taken against, as `start_run` reads it
/// for a host's own run.
fn given_in_pool(
    line: &Line,
    c: &RunOwner,
    run: &SystemRun,
    base: &Rev,
    rules: &Rules,
) -> (Vec<String>, Option<Rev>) {
    let since = (line.doc.verified && takes_affected(c, run))
        .then(|| c.on.clone())
        .flatten()
        .filter(|on| on == base);
    (given_checks(c, run, rules), since)
}

/// Whether `run`, one of those `c` holds, may run the affected checks alone.
fn takes_affected(c: &RunOwner, run: &SystemRun) -> bool {
    !c.every_check && (run.follows.is_none() || run.checks.is_empty())
}

/// What a pool's run is given, as its signed result has to say it.
#[derive(Clone, Debug)]
pub struct Gives {
    pub checks: Vec<String>,
    /// The revisions by whose policy it may have run.
    pub bases: Vec<Rev>,
    /// The verified ones that its affected checks may be taken against; none
    /// for a run of every check.
    pub sinces: Vec<Rev>,
}

/// A claimed run as the inputs of its pool's job state it.
#[derive(Clone, Copy, Debug)]
pub struct GivenRun<'a> {
    pub claim: &'a str,
    pub branch: &'a str,
    /// The branch's revision whose policy and gate decide the run.
    pub base: &'a Rev,
    /// The combination, by its id; `None` for a revision that the branch
    /// holds already.
    pub combination: Option<&'a str>,
    /// The commit the checks run on.
    pub revision: &'a Rev,
    pub checks: &'a [String],
    /// The revision that the affected checks are taken against.
    pub since: Option<&'a Rev>,
    /// The tasks of its checks that run whether or not the change since
    /// `since` affects them.
    pub always: &'a [String],
    pub system: Option<&'a str>,
    pub no_replay: bool,
}

impl Sluice<'_> {
    /// What the pool's run `run`, one of those `c` holds in `line`, is given,
    /// now or on a revision that `c` stood on before. A signed result of
    /// anything less is none of it.
    pub fn gives(&self, line: &Line, c: &RunOwner, run: &SystemRun) -> Result<Gives> {
        let base = line.doc.base.as_ref().context("the branch has no base")?;
        let rules = self.gate(&line.branch, base)?;
        let (checks, since) = given_in_pool(line, c, run, base, &rules);
        let mut gives = Gives {
            checks,
            bases: vec![base.clone()],
            sinces: since.into_iter().collect(),
        };
        let affected = takes_affected(c, run);
        for on in &c.stood_on {
            gives.bases.push(on.at.clone());
            if affected && on.verified {
                gives.sinces.push(on.at.clone());
            }
        }
        Ok(gives)
    }

    /// One round of `branch`'s work that a person or an agent asked for,
    /// as `sluice step` asks it ([`Sluice::asked_round`]).
    pub fn step(&self, branch: &str) -> Result<Step> {
        Ok(self.asked_round(branch)?.step)
    }

    /// One round of `branch`'s work that a person or an agent asked for:
    /// an act, which asks the branch's remote first whatever the round
    /// finds to do, and decides on what the ask brought
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
    pub fn asked_round(&self, branch: &str) -> Result<Round> {
        self.round_of(branch, true, &AnyLands)
    }

    /// [`Sluice::round`], or [`Sluice::asked_round`] where `asked`, landing
    /// only what `may_land` lets land.
    pub fn round_landing(&self, branch: &str, asked: bool, may_land: MayLand<'_>) -> Result<Round> {
        self.round_of(branch, asked, may_land)
    }

    /// One round of `branch`'s work, first releasing every session place
    /// on the host whose worktree no longer exists and every preview nobody
    /// can use, before the branch's lock is taken: each release takes the
    /// lock of its own place's branch. A sluice that releases them apart
    /// ([`Sluice::releasing_apart`]) releases none of them here. It asks the
    /// branch's remote only where it writes a combination the records lack
    /// or a landing, pushes a landing, or waits on another host or system
    /// ([`Sluice::waits_on`]).
    pub fn round(&self, branch: &str) -> Result<Round> {
        self.round_of(branch, false, &AnyLands)
    }

    /// [`Sluice::round`], asking the branch's remote first where `asked`.
    fn round_of(&self, branch: &str, asked: bool, may_land: MayLand<'_>) -> Result<Round> {
        // A round reads afresh, never as the host holds the branch since
        // another process's ask.
        if self.held {
            bail!("a round of {branch} never reads its records as held");
        }
        // A round is a trace of its own wherever it runs, nested under no
        // command's span; it reaches the work's callers by links alone
        // (`a-round-links-to-each-submissions-trace-context`).
        let round = info_span!(
            parent: None,
            "sluice.round",
            sluice.branch = branch,
            sluice.step = ""
        );
        let _round = round.enter();
        let (released, previews) = match self.releases_apart {
            true => (Vec::new(), Vec::new()),
            false => (
                info_span!("sluice.abandoned").in_scope(|| self.release_abandoned())?,
                info_span!("sluice.previews").in_scope(|| self.release_unusable_previews())?,
            ),
        };
        let mut releases = Releases::of(ReleasedBy::Round);
        let step = self.step_locked(branch, asked, may_land, &round, &mut releases)?;
        let held = match step {
            Step::Held => self.read_line(branch)?.doc.held,
            _ => None,
        };
        Ok(Round {
            step,
            released,
            previews,
            releases: releases.outcomes,
            held,
        })
    }

    /// The round under the branch's lock; `releases` holds its one release
    /// step, and each release it tried that was not plainly released.
    ///
    /// What the round met of the branch's remote is counted here, once a
    /// round. A round that never took the lock never reached the remote,
    /// and counts as nothing. A round whose error holds a read of the
    /// remote it could not make is refused, and returns that error
    /// unchanged; one that ended well read the branch and its records, and
    /// ends a standing refusal; any other error counts as nothing.
    fn step_locked(
        &self,
        branch: &str,
        asked: bool,
        may_land: MayLand<'_>,
        round: &tracing::Span,
        releases: &mut Releases,
    ) -> Result<Step> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            round.record("sluice.step", "busy");
            return Ok(Step::Busy);
        };
        let mut met = None;
        let stepped = match self.step_held(branch, asked, may_land, round, releases, &mut met) {
            Err(e) if e.is::<Unsettled>() => {
                round.record("sluice.step", "contended");
                Ok(Step::Contended)
            }
            stepped => stepped,
        };
        // What the round met of its pools' reads, once its own writes
        // are done.
        self.write_pool_lines(branch);
        match &stepped {
            // A round whose wait's ask was refused went on as a round that
            // does not act, and counts as refused; one that asked nothing
            // while a refusal stands ends nothing.
            Ok(_) => match met.as_ref().and_then(read_refused) {
                Some(refused) => self.note_refused(branch, refused),
                None if self.seams.state.stale(branch).is_none() => self.note_read_again(branch),
                None => {}
            },
            Err(e) => {
                if let Some(refused) = read_refused(e) {
                    round.record("sluice.step", "refused");
                    self.note_refused(branch, refused);
                }
            }
        }
        stepped
    }

    /// The round's work, under the branch's lock. A round that a person or
    /// an agent `asked` for asks the branch's remote first, and one the
    /// remote refuses fails as a read that could not be made. Any other
    /// round asks at its start only for what it waits on of another host
    /// or system ([`Sluice::waits_on`]); a refusal of that ask, kept in
    /// `met`, lapses no claim, and the round goes on as one that does not
    /// act. Every round reads the branch and its records as the host holds
    /// them, and asks again before it writes a combination or a landing
    /// ([`Sluice::decide`])
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
    fn step_held(
        &self,
        branch: &str,
        asked: bool,
        may_land: MayLand<'_>,
        round: &tracing::Span,
        releases: &mut Releases,
        met: &mut Option<anyhow::Error>,
    ) -> Result<Step> {
        let mut asks = Asks::default();
        if asked {
            self.seams.branch.ask(branch)?;
            asks.asked = true;
        } else {
            let line = self.read_line(branch)?;
            if line.doc.landing.is_none() && !self.has_acts(&line)? {
                // Whoever leads, telling what is owed moves nothing, so it
                // asks the remote nothing and takes no lead.
                self.perform_outbox(branch)?;
                round.record("sluice.step", "told");
                return Ok(Step::Stepped);
            }
            *met = self.ask_for_wait(branch, &mut asks)?;
        }
        if !self.keeps_held(branch)? {
            // Another instance keeps the branch; this one takes, runs and
            // reports runs of its own.
            info_span!("sluice.claim").in_scope(|| self.execute(branch, releases))?;
            self.perform_outbox(branch)?;
            round.record("sluice.step", "elsewhere");
            return Ok(Step::Led);
        }
        // The lead shows its sign of life each round, as every claim
        // holder does.
        self.alive_on(branch)?;
        self.finish_acts(branch)?;
        // A round whose release step left a checkout no round has tried
        // decides nothing: it claims no run while one stands
        // (`a-host-claims-no-run-while-a-place-it-left-stands`), and the
        // next round goes on releasing.
        if info_span!("sluice.recover").in_scope(|| self.recover(branch, releases, may_land))? {
            round.record("sluice.step", "releasing");
            return Ok(Step::Stepped);
        }
        // Its push of an open landing found that another host leads.
        if !self.seams.state.own(branch)?.moved {
            round.record("sluice.step", "elsewhere");
            return Ok(Step::Led);
        }
        // It ended a landing that took its own signer out of the policy, and
        // begins nothing more.
        if !self.begins(branch)? {
            round.record("sluice.step", "elsewhere");
            return Ok(Step::Led);
        }
        self.answer_asked(branch)?;
        if self.seams.quarantine.default_branch().as_deref() == Some(branch) {
            self.decide_list();
        }
        // A landing of the base that this branch follows is taken in before
        // anything is decided
        // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
        info_span!("sluice.takes").in_scope(|| self.take_base(branch))?;
        let decided = loop {
            match info_span!("sluice.decide")
                .in_scope(|| self.decide(branch, &mut asks, releases, may_land))?
            {
                // Asked now, it decides once more on what the ask brought,
                // and asks no more; and once more without each submission
                // that sits out of the landing it chose.
                Decided::Again => continue,
                decided => break decided,
            }
        };
        let (unmet, parts) = match decided {
            Decided::Written(unmet, parts) => (unmet, parts),
            Decided::Contended => {
                round.record("sluice.step", "contended");
                return Ok(Step::Contended);
            }
            Decided::Held => {
                // Nothing new to start or land; an earlier round's outcomes
                // are still pushed and its places released.
                info_span!("sluice.perform").in_scope(|| {
                    // What it leaves, the next round releases.
                    self.release_round(branch, releases)?;
                    self.perform_outbox(branch)
                })?;
                self.asked_step(branch, !asks.refused, releases)?;
                round.record("sluice.step", "held");
                return Ok(Step::Held);
            }
            Decided::Unapproved => {
                // An approval that cannot be read is no approval: the round
                // writes nothing on the branch, and the next reads the
                // approvals again. So where everything queued sits out of
                // its landing, whose passes then stand. The checks asked
                // for wait for none.
                self.asked_step(branch, !asks.refused, releases)?;
                round.record("sluice.step", "unapproved");
                return Ok(Step::Stepped);
            }
            Decided::Refused | Decided::Gone => {
                // The held landing pushes nothing; outcomes are still pushed
                // and places released.
                info_span!("sluice.perform").in_scope(|| {
                    // What it leaves, the next round releases.
                    self.release_round(branch, releases)?;
                    self.perform_outbox(branch)
                })?;
                self.asked_step(branch, !asks.refused, releases)?;
                round.record("sluice.step", "refused");
                return Ok(Step::Stepped);
            }
            Decided::Again => unreachable!("a round decides again until it decides"),
        };
        info_span!("sluice.perform").in_scope(|| {
            let asked = asks.lands.as_ref();
            self.perform(branch, Some(&unmet), parts, releases, may_land, asked)
        })?;
        if !self.begins(branch)? {
            round.record("sluice.step", "elsewhere");
            return Ok(Step::Led);
        }
        self.asked_step(branch, !asks.refused, releases)?;
        round.record("sluice.step", "stepped");
        Ok(Step::Stepped)
    }

    /// The lead's answer to each request to change the order of a submission
    /// or to accept the branch where it is, which any computer writes and the
    /// lead alone answers. It comes before the round forms anything.
    fn answer_asked(&self, branch: &str) -> Result<()> {
        let named = self.read_line(branch)?.doc.named;
        let reorders = named.waiting.values().any(|w| !w.reorder.is_empty());
        if reorders || named.accepts.is_some() {
            self.update(branch, |line| {
                let answered = self.settle(line, &self.now(), Request::Answer);
                Ok(answered.or_waits()?.is_some())
            })?;
        }
        Ok(())
    }

    /// What a round of `branch` waits on that only its remote can tell,
    /// read from its records as the host holds them: on records the remote
    /// keeps, a run under test that is not done and that another host
    /// holds, a pool's job, or one open only to systems this host does not
    /// run, waits on a [`Wait::Verdict`]; where this host leads the branch,
    /// whose rounds alone lapse a claim, a run another host holds whose
    /// holder's sign of life this host first read a bound or more ago
    /// ([`Sluice::lapsed`]) waits on a [`Wait::Claim`], which outweighs a
    /// verdict. A round that waits on this host's own runs, a hold or
    /// another combination waits on nothing of the remote's, and `None`
    /// (`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).
    pub fn waits_on(&self, branch: &str) -> Result<Option<Wait>> {
        let line = self.held_line(branch)?;
        if self.seams.branch.remote(branch)?.is_none() {
            return Ok(None);
        }
        let home = match self.seams.branch.held(branch)? {
            Some(tip) => self.home_system(&tip)?,
            None => None,
        };
        let now = self.now();
        let leads = self.leads_now(&line);
        let mut wait = None;
        for r in line.runs_at_work().filter(|r| !r.state.done()) {
            match r.holder() {
                Some(by) if by == self.peer.name => {}
                Some(by) if by.starts_with("pool/") => wait = Some(Wait::Verdict),
                Some(by) => {
                    let claimed = r.claim.as_ref().map(|k| k.at.as_str());
                    if leads
                        && r.state.held()
                        && self.lapsed(branch, by, &now, &[], None, claimed)?
                    {
                        return Ok(Some(Wait::Claim));
                    }
                    wait = Some(Wait::Verdict);
                }
                None if !self.claimer(home.as_deref(), true).runs_system(r) => {
                    wait = Some(Wait::Verdict)
                }
                None => {}
            }
        }
        Ok(wait)
    }

    /// The ask of a round for what it waits on ([`Sluice::waits_on`]): a
    /// verdict asks where the copy is [`MINUTE`] old or more, a claim asks
    /// now, and an answer to it is the round's ask. A refusal marks the
    /// round so no claim of another host lapses in it, and is returned for
    /// the round to count; any other failure fails the round.
    fn ask_for_wait(&self, branch: &str, asks: &mut Asks) -> Result<Option<anyhow::Error>> {
        let asked = match self.waits_on(branch)? {
            None => return Ok(None),
            Some(Wait::Verdict) => self.seams.branch.ask_older(branch, MINUTE),
            Some(Wait::Claim) => self.seams.branch.ask(branch).map(|()| asks.asked = true),
        };
        match asked {
            Ok(()) => Ok(None),
            Err(e) if read_refused(&e).is_some() => {
                asks.refused = true;
                Ok(Some(e))
            }
            Err(e) => Err(e),
        }
    }

    /// The instance `branch`'s records name as keeping it, as read, taking
    /// nothing; `None` where none does yet, or where its records are this
    /// host's own.
    pub fn lead_of(&self, branch: &str) -> Result<Option<String>> {
        Ok(self.read_line(branch)?.doc.lead)
    }

    /// Whether this instance keeps `branch`, taking it when no one does, or
    /// when the instance that does has written nothing for the lease by
    /// this host's own observation and there is work to do
    /// (`a-taker-measures-the-lease-by-its-own-observation`). Taking is a
    /// write, after which the former lead's next write is refused. Intake
    /// asks it too, to take a branch's pull requests in only where this
    /// instance keeps the branch.
    ///
    /// A branch on no remote has no lead: no other host moves it. One on a
    /// remote is taken or kept only by an instance the rules at the
    /// branch's revision accept: where they name signers, it signs as one
    /// they trust, and the records say they list the key it signs with. An
    /// instance they do not accept never writes itself as lead, and a lead
    /// they no longer accept keeps nothing from its next round, so an
    /// accepted one takes the branch once the lease passes.
    ///
    /// It holds the branch's lock, waited for, as every other write of the
    /// records does outside a round. Intake asks it before the round takes
    /// the lock, and a lead it takes is a write.
    ///
    /// Intake is an act, so while the refusal of the records' remote
    /// stands it is refused here; a round reads its copy all the same
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
    pub fn keeps(&self, branch: &str) -> Result<bool> {
        let _lock = self.seams.state.wait_lock(branch)?;
        if let Some(refused) = self.seams.state.stale(branch) {
            return Err(refused.into());
        }
        self.keeps_held(branch)
    }

    /// [`Sluice::keeps`], under the branch's lock its caller holds, read
    /// from the records as the host holds them, a refusal standing or not.
    fn keeps_held(&self, branch: &str) -> Result<bool> {
        let line = self.read_line(branch)?;
        // The policy at the branch's revision is read before anything is
        // decided, wherever its home is, so a policy refused there refuses
        // the round before it levels this host's copy, lands or
        // runs anything.
        let mut held = self.seams.branch.held(branch)?;
        let waits = || line.doc.landing.is_some() || self.has_open(&line);
        if held.is_none() && line.own.on_remote && waits() {
            // This clone may never have had a ref of it.
            let asked = self.seams.branch.ask_every_remote();
            held = self.seams.branch.held(branch)?;
            // A remote that refused may be the one that has it.
            if held.is_none() {
                asked?;
            }
        }
        match held {
            Some(tip) if !self.may_lead(&line, &tip, self.signs()?.as_ref())? => return Ok(false),
            Some(_) => {}
            // What waits on a branch that is gone is ended by its lead, as any
            // decision is, and what is owed for a drive is told by it.
            None if waits() || self.owes_a_drive(&line) => {}
            None => return Ok(true),
        }
        if self.leads_now(&line) {
            return self.leads(branch, line);
        }
        let another = line.doc.lead.as_ref().is_some_and(|l| *l != self.peer.name);
        // One that can not be read is no word that nothing waits, and fails
        // the round only where this host is to take the branch.
        let work = match another {
            true => self.has_work(&line),
            false => Ok(true),
        };
        if another {
            let waits = !matches!(work, Ok(false));
            self.seams.state.waits_for_a_lead(branch, waits)?;
            self.leave_list(&line, self.owed_list(&line).ok().flatten())?;
        }
        if self.sight(&line)?.next() != Next::Takes || !work? {
            return Ok(false);
        }
        match self.may_take(branch)? {
            Some(line) => self.leads(branch, line),
            None => Ok(false),
        }
    }

    /// `branch` as its remote holds it right before this host takes its lead,
    /// where this host and its lead, judged again by what is there, still let
    /// it.
    pub(crate) fn may_take(&self, branch: &str) -> Result<Option<Line>> {
        self.seams.branch.ask(branch)?;
        let line = self.read_line(branch)?;
        // A remote that this host can not push to is asked again after a while.
        let state = self.seams.state;
        if state.remote_waits(branch, self.peer.lease)?.remote {
            return Ok(None);
        }
        let own = self.signs()?;
        let may = match self.seams.branch.held(branch)? {
            Some(tip) => self.may_lead(&line, &tip, own.as_ref())?,
            None => true,
        };
        if !may || self.leads_now(&line) {
            return Ok(may.then_some(line));
        }
        // Who is there is asked anew, so a lead that came back keeps it.
        let sight = self.sight_by(&line, self.seams.state.connected_anew(branch)?)?;
        Ok((sight.next() == Next::Takes).then_some(line))
    }

    /// How this host signs; none where it signs nothing.
    pub(crate) fn signs(&self) -> Result<Option<Signs>> {
        let Some(signer) = self.peer.signer.clone() else {
            return Ok(None);
        };
        let key = self.seams.state.own_key()?;
        Ok(key.map(|key| Signs {
            signer,
            key: Some(key),
        }))
    }

    /// Whether the policy at `rev` lets the host that signs as `who` lead
    /// `branch`: it names no signers, or this one with its key.
    pub(crate) fn accepts(&self, branch: &str, rev: &Rev, who: Option<&Signs>) -> Result<bool> {
        match self.rules_in_force(branch, rev)? {
            Some(rules) if rules.signed => self.trusts(branch, rev, &rules, who),
            _ => Ok(true),
        }
    }

    /// Whether the host that signs as `who` may lead the branch of `line`,
    /// whose newest commit is `tip`. A lead whose own landing took its signer
    /// out of the policy still ends that landing, by the policy that it began
    /// under, and does nothing else.
    pub(crate) fn may_lead(&self, line: &Line, tip: &Rev, who: Option<&Signs>) -> Result<bool> {
        if self.accepts(&line.branch, tip, who)? {
            return Ok(true);
        }
        match &line.doc.landing {
            Some(landing) => self.accepts(&line.branch, &landing.from, who),
            None => Ok(false),
        }
    }

    /// Whether this host may begin anything new as the lead of `branch`.
    fn begins(&self, branch: &str) -> Result<bool> {
        match self.seams.branch.held(branch)? {
            Some(tip) => self.accepts(branch, &tip, self.signs()?.as_ref()),
            None => Ok(true),
        }
    }

    /// How long this host has seen that the lead of `line`'s branch, which is
    /// `there`, may not lead it; none where it may.
    fn unfit(&self, line: &Line, here: &Here, there: &Host) -> Result<Option<std::time::Duration>> {
        let term = line.doc.take;
        let may = match self.seams.branch.held(&line.branch)? {
            Some(tip) => self.may_lead(line, &tip, there.facts.signs().as_ref())?,
            None => true,
        };
        let now = here.connected_for;
        let before = line.own.unfit;
        // This computer's own reconnect starts the count again.
        let goes_on = before.filter(|unfit| unfit.term == term && unfit.since <= now);
        let unfit = (!may).then(|| goes_on.unwrap_or(Unfit { term, since: now }));
        if unfit != before {
            let state = self.seams.state;
            state.change_own(&line.branch, &mut |own| own.unfit = unfit)?;
        }
        Ok(unfit.map(|unfit| (now - unfit.since).min(there.connected_for)))
    }

    /// Whether this process leads `line`'s branch, in a term that it took
    /// itself.
    pub(crate) fn leads_now(&self, line: &Line) -> bool {
        let term = line.own.term;
        term.is_some_and(|term| line.doc.named.leads(&self.client(), term))
    }

    /// What this host sees of the lead of `line`'s branch, which it does not
    /// lead itself.
    pub(crate) fn sight(&self, line: &Line) -> Result<Sight> {
        self.sight_by(line, self.seams.state.connected(&line.branch)?)
    }

    /// [`Sluice::sight`], where `connected` says who is connected.
    fn sight_by(&self, line: &Line, connected: Connected) -> Result<Sight> {
        let cloud = match &connected {
            Connected::Alone => Cloud::None,
            Connected::Here(_) => Cloud::Here,
            Connected::Refused(_) | Connected::Unknown => Cloud::Away,
        };
        let waits = self
            .seams
            .state
            .remote_waits(&line.branch, self.peer.lease)?;
        // With no cloud, the lead ref alone tells of another computer.
        let named = self.seams.branch.lead(&line.branch)?;
        let other = named.filter(|h| cloud == Cloud::None && h.client != self.client());
        let recorded = line.doc.lead.as_ref();
        let lead = match (other, recorded) {
            (Some(other), _) => Lead::Computer(other.host),
            (None, Some(host)) if *host != self.peer.name => match connected.of(host) {
                Presence::Connected(there) => Lead::Other {
                    unseen: None,
                    barred: there.barred.get(&self.peer.repository).copied(),
                    unfit: match &connected {
                        Connected::Here(here) => self.unfit(line, here, there)?,
                        _ => None,
                    },
                },
                Presence::NotConnected { unseen } => Lead::Other {
                    unseen: Some(unseen),
                    barred: None,
                    unfit: None,
                },
                Presence::Refused(_) | Presence::NotKnown => Lead::Other {
                    unseen: None,
                    barred: None,
                    unfit: None,
                },
            },
            // This computer led it in a process that ended, or nobody did.
            _ => Lead::Nobody,
        };
        Ok(Sight {
            cloud,
            lead,
            refused: waits.lead_ref.map(|ended| match ended {
                true => Waited::Ended,
                false => Waited::NotYet,
            }),
            lease: self.peer.lease,
        })
    }

    /// This host as the lead of the take that `line` holds, as the branch's
    /// lead ref names it.
    pub(crate) fn holder(&self, line: &Line) -> Holder {
        Holder {
            client: self.client(),
            host: self.peer.name.clone(),
            take: line.own.term.unwrap_or_default(),
        }
    }

    /// Lead the branch, whose records `line` lets this host lead, in this
    /// order: the event of the take stands, the lead ref names it, the
    /// branch is read, and only then does the caller act
    /// (`a-ref-on-the-remote-names-a-branchs-lead@0b2ac5d04332`). A take
    /// that stopped on the way goes on from where it stopped. False where
    /// the ref names a lead that this host may not write over.
    pub(crate) fn leads(&self, branch: &str, mut line: Line) -> Result<bool> {
        let client = self.client();
        let named = self.seams.branch.lead(branch)?;
        // A round makes its push while it holds the branch's lock, so one that
        // is out here has an end that nobody read, and it can still arrive.
        let stray = line.own.push == Pushing::Out;
        if stray || !self.leads_now(&line) {
            let above = match &named {
                _ if stray => line.doc.take,
                // This copy of the store led it by a count that these records
                // do not hold.
                Some(h) if h.client == client => h.take,
                // Another store's lead, or a take whose event is not here yet.
                Some(h) if !line.doc.clients.contains(&h.client) || h.take > line.doc.take => {
                    info!(
                        sluice.branch = branch,
                        "{} leads {branch}, by its lead ref on the remote", h.host
                    );
                    return Ok(false);
                }
                _ => 0,
            };
            let take = Request::TakeLead { above };
            let Some(taken) = self.settle(&mut line, &self.now(), take).or_waits()? else {
                return Ok(false);
            };
            if taken.is_empty() || !matches!(self.write(&line)?, Written::Written(_)) {
                return Ok(false);
            }
            if stray {
                self.note_unanswered(branch)?;
            }
            line = self.read_line(branch)?;
        }
        // The take decides nothing before it has its place in the order, and
        // the branch has news once it has it.
        let took = |event: &NamedEvent| matches!(event, NamedEvent::LeadAcquired(_));
        if !self.leads_now(&line) || line.own.waiting.iter().any(took) {
            return Ok(false);
        }
        let by = self.holder(&line);
        if line.own.moved && (!line.own.on_remote || named.as_ref() == Some(&by)) {
            return Ok(true);
        }
        // No push moves a branch that is gone, and it has no lead ref.
        if self.seams.branch.held(branch)?.is_none() {
            self.moved(&mut line)?;
            return Ok(true);
        }
        let over = Over::Store(&line.doc.clients);
        // The remote refused the last move, or was not reached, and is asked
        // again only after a while.
        let waits = self.seams.state.remote_waits(branch, self.peer.lease)?;
        if waits.remote || waits.lead_ref == Some(false) {
            return Ok(false);
        }
        match self.push_lead(branch, &by, over)? {
            Taken::Named => {
                // Nothing is decided on what was read in an earlier term.
                self.seams.branch.ask(branch)?;
                self.moved(&mut line)?;
                Ok(true)
            }
            Taken::Held(_) => Ok(false),
            Taken::Refused(words) => bail!("the forge refused {branch}'s lead ref: {words}"),
            Taken::Unanswered(words) => bail!("naming the lead of {branch}: {words}"),
        }
    }

    /// The lead ref of `line`'s branch names this process's term.
    fn moved(&self, line: &mut Line) -> Result<()> {
        let term = line.own.term;
        line.own.moved = true;
        self.seams.state.change_own(&line.branch, &mut |own| {
            own.moved |= own.term == term;
        })
    }

    /// Who leads `line`'s branch where that lead's store does not sync with
    /// this host's, by the lead ref as last asked for.
    pub(crate) fn led_elsewhere(&self, line: &Line) -> Result<Option<Holder>> {
        let own = self.client();
        let known = |h: &Holder| h.client == own || line.doc.clients.contains(&h.client);
        let named = self.seams.branch.lead(&line.branch)?;
        Ok(named.filter(|h| !known(h)))
    }

    /// Who the lead ref of `branch` names, asked of its remote now; none
    /// where nobody leads it, and for a branch with no remote.
    pub fn named_lead(&self, branch: &str) -> Result<Option<Holder>> {
        self.seams.branch.ask(branch)?;
        self.seams.branch.lead(branch)
    }

    /// Move the lead of `branch` to this host from `shown`, the holder that
    /// a person was shown, whatever its store: the event of the take stands,
    /// then the lead ref names it. Where it stops between the two, the ref
    /// still names the other store's holder, and the same call goes on.
    pub fn move_lead(&self, branch: &str, shown: &Holder) -> Result<LeadMoved> {
        let _lock = self.seams.state.wait_lock(branch)?;
        match self.named_lead(branch)? {
            Some(now) if now == *shown => {}
            now => return Ok(LeadMoved::Held(now)),
        }
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(LeadMoved::NotAccepted);
        };
        let mut line = self.read_line(branch)?;
        let named = self.rules_in_force(branch, &tip)?.is_some();
        if !named || !self.may_lead(&line, &tip, self.signs()?.as_ref())? {
            return Ok(LeadMoved::NotAccepted);
        }
        let above = Request::TakeLead { above: shown.take };
        let changes = self.settle(&mut line, &self.now(), above)?;
        if !changes.is_empty() && !matches!(self.write(&line)?, Written::Written(_)) {
            bail!("{branch} changed while its lead was moved; ask again");
        }
        line = self.read_line(branch)?;
        let by = self.holder(&line);
        match self.push_lead(branch, &by, Over::Shown(shown))? {
            Taken::Named => {
                self.seams.branch.ask(branch)?;
                self.moved(&mut line)?;
                Ok(LeadMoved::Here {
                    take: by.take,
                    left: self.seams.state.open_in(branch, &shown.client)?,
                })
            }
            Taken::Held(now) => Ok(LeadMoved::Held(Some(now))),
            Taken::Refused(words) => bail!("the forge refused {branch}'s lead ref: {words}"),
            Taken::Unanswered(words) => bail!("naming the lead of {branch}: {words}"),
        }
    }

    /// Whether another machine forms the combinations of a head this host
    /// submits to the branch `line` reads, so the submit pushes the head
    /// before it writes: the records name another host as the branch's
    /// lead, or the rules at `tip` do not accept this host as one
    /// ([`Sluice::accepts`]), or this computer has another clone of the
    /// repository, in which the lead's next step can run. It reads the lead
    /// as written, and measures no lease. A branch whose records are this
    /// host's own pushes no head
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks`, item 16).
    pub(crate) fn another_forms(&self, line: &Line, tip: &Rev) -> Result<bool> {
        if self.seams.branch.remote(&line.branch)?.is_none() {
            return Ok(false);
        }
        let lead = line.doc.lead.as_deref();
        Ok(lead.is_some_and(|lead| lead != self.peer.name)
            || self.seams.state.has_another_clone()?
            || !self.accepts(&line.branch, tip, self.signs()?.as_ref())?)
    }

    /// Whether the rules at `tip`, a branch whose records are on its
    /// remote, accept this instance: it signs as a signer they trust, and
    /// the records say they list the key it signs with
    /// ([`Sluice::key_listed`]).
    pub(crate) fn accepted(&self, branch: &str, tip: &Rev, rules: Option<&Rules>) -> Result<bool> {
        let Some(rules) = rules else {
            return Ok(false);
        };
        self.trusts(branch, tip, rules, self.signs()?.as_ref())
    }

    /// Whether `rules`, the branch's at `rev`, trust the signer of `who`, and
    /// the policy there lists its key.
    fn trusts(&self, branch: &str, rev: &Rev, rules: &Rules, who: Option<&Signs>) -> Result<bool> {
        match who.filter(|who| rules.claims.contains_key(&who.signer)) {
            // Its signer's name alone judges a host whose key was not said.
            Some(who) if rules.signed && who.key.is_none() => Ok(true),
            Some(who) if rules.signed => self.seams.state.lists(branch, rev, who),
            _ => Ok(false),
        }
    }

    /// What `line`'s branch lacks to trust this computer ([`Sluice::trusts`]),
    /// while no computer that it trusts leads it; `None` where it trusts this
    /// one, where another leads, and for a branch that asks for no signer or
    /// is gone. It fetches and writes nothing
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts@0a385e899361`).
    pub(crate) fn untrusted_on(&self, line: &Line) -> Result<Option<Untrusted>> {
        let branch = &line.branch;
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        let Some(rules) = self.rules_in_force(branch, &tip)?.filter(|r| r.signed) else {
            return Ok(None);
        };
        let who = self.signs()?;
        if self.trusts(branch, &tip, &rules, who.as_ref())? || self.another_leads(line, &tip)? {
            return Ok(None);
        }
        let Some(policy) = self.policy_of(branch, &tip)? else {
            return Ok(None);
        };
        let table = policy.table_for(branch)?;
        let signer = self.peer.signer.clone();
        let entry = match signer.as_ref().and_then(|name| policy.signers.get(name)) {
            None => Entry::Absent,
            Some(signer) => {
                let listed = match &who {
                    Some(who) => self.seams.state.lists(branch, &tip, who)?,
                    None => false,
                };
                Entry::of(&signer.identity, listed)
            }
        };
        let signs = |name: &&String| {
            let signer = policy.signers.get(*name);
            signer.is_some_and(|s| s.identity.0 == "ssh")
        };
        Ok(Some(Untrusted {
            branch: branch.clone(),
            remote: rules.remote.clone().unwrap_or_default(),
            signer,
            public: self.seams.state.own_public()?,
            entry,
            table: table.map_or(branch.clone(), |i| policy.branches[i].0.clone()),
            computers: rules.trust.iter().filter(signs).cloned().collect(),
            trust: rules.trust,
        }))
    }

    /// [`Sluice::untrusted_on`], of `branch` as its records are held.
    pub fn untrusted(&self, branch: &str) -> Result<Option<Untrusted>> {
        self.untrusted_on(&self.read_line(branch)?)
    }

    /// Whether another computer leads `line`'s branch, whose newest commit is
    /// `tip`, as far as this one knows: one that it missed for the lease, or
    /// that the policy does not let lead, leads no more. It writes nothing,
    /// where [`Sluice::sight`] keeps its counts.
    fn another_leads(&self, line: &Line, tip: &Rev) -> Result<bool> {
        let Some(host) = line.doc.lead.as_ref().filter(|l| **l != self.peer.name) else {
            let named = self.seams.branch.lead(&line.branch)?;
            return Ok(named.is_some_and(|h| h.client != self.client()));
        };
        match self.seams.state.connected(&line.branch)?.of(host) {
            Presence::Connected(there) => self.may_lead(line, tip, there.facts.signs().as_ref()),
            Presence::NotConnected { unseen } => Ok(unseen < self.peer.lease),
            Presence::Refused(_) | Presence::NotKnown => Ok(true),
        }
    }

    // -----------------------------------------------------------------------
    // 1. Recover
    // -----------------------------------------------------------------------

    /// What was written and not yet done is done from what is written, each
    /// act checked against its proof first: a claimed run whose checks a
    /// stopped step started is written running from their own start, and
    /// one whose checkout it made is started in it
    /// ([`Sluice::perform_starts`]); nothing of a claimed run is released or
    /// opened again. It runs the round's release step only where a checkout
    /// stands that no round has tried: one whose release failed before is
    /// tried again after the round's decision. Whether the step ran and
    /// left one so, when nothing is started or decided.
    fn recover(
        &self,
        branch: &str,
        releases: &mut Releases,
        may_land: MayLand<'_>,
    ) -> Result<bool> {
        if self.untried(&self.read_line(branch)?, releases)? {
            self.release_round(branch, releases)?;
        }
        self.perform_rest(branch, None, Parts::new(), releases, may_land, None)?;
        Ok(releases.ran && releases.left)
    }

    // -----------------------------------------------------------------------
    // 3. Perform
    // -----------------------------------------------------------------------

    /// What the round decided, done: its release step, where it has not run,
    /// then the rest ([`Sluice::perform_rest`]). `asked` is the commit of
    /// the landing that it asked `may_land` for as it wrote that.
    fn perform(
        &self,
        branch: &str,
        unmet: Option<&Unmet>,
        parts: Parts,
        releases: &mut Releases,
        may_land: MayLand<'_>,
        asked: Option<&Rev>,
    ) -> Result<()> {
        self.release_round(branch, releases)?;
        self.perform_rest(branch, unmet, parts, releases, may_land, asked)
    }

    /// A round's landing, outcomes, starts and dispatches, after its
    /// releases. A landing is pushed only as `may_land` lets it, which is not
    /// asked again for the one at `asked`. `unmet`, where the round has it, is
    /// what it looked at of the host before its claims. `parts`, the room it holds for the runs
    /// it marked starting, is kept through its landing and outcomes, and
    /// handed to their starts. While a checkout that no round has tried
    /// stands, one its landing listed among them, the round starts nothing
    /// and gives the room back: its runs claimed wait for the round that
    /// has tried them all
    /// (`a-host-claims-no-run-while-a-place-it-left-stands`).
    fn perform_rest(
        &self,
        branch: &str,
        unmet: Option<&Unmet>,
        parts: Parts,
        releases: &mut Releases,
        may_land: MayLand<'_>,
        asked: Option<&Rev>,
    ) -> Result<()> {
        // An ended run's checkout is released, and the run closed, before
        // its combination's landing takes its record out of the branch's.
        if !self.closes_before_landing(&self.read_line(branch)?, releases)? {
            // A landing whose end waits stays open, and the rest goes on.
            if self.perform_landing(branch, may_land, asked).or_waits()? == Some(false) {
                return Ok(());
            }
        }
        releases.left = self.untried(&self.read_line(branch)?, releases)?;
        self.perform_outbox(branch)?;
        if !releases.bars() {
            self.perform_starts(branch, RunKind::Queue, unmet, parts, releases)?;
        }
        self.perform_dispatches(branch, false)
    }

    /// Whether the landing `line` holds waits for a round to close a run of
    /// its own combination first: one of this host's that ended, whose
    /// checkout no round has tried. A run whose checkout's release failed
    /// holds no landing (`a-failed-release-holds-its-place-and-never-its-branch`).
    fn closes_before_landing(&self, line: &Line, releases: &Releases) -> Result<bool> {
        let Some(intent) = &line.doc.landing else {
            return Ok(false);
        };
        let lands = line.doc.candidates.iter();
        let lands = lands.filter(|c| c.on == intent.from && c.submissions == intent.ids);
        self.any_to_close(line, lands.flat_map(|c| &c.runs), releases)
    }

    /// Whether `run` of `line`, claimed by this computer's name, is one of
    /// another clone of the repository here, which is still there and has its
    /// files. Two clones share a branch on a remote, and the claim names the
    /// computer alone, so a round leaves such a run to that clone's own.
    ///
    /// It does so until the run's time limit and [`LEFT_TO_ITS_CLONE`] have
    /// passed since its start, or since its claim where it has none. A clone
    /// that can not read its branch any more never writes the end of its run,
    /// so any other then does.
    fn elsewhere(&self, line: &Line, run: &SystemRun) -> Result<bool> {
        let Some(place) = run.place.as_deref() else {
            return Ok(false);
        };
        let clones = self.seams.state.other_clones()?;
        if clones.is_empty() {
            return Ok(false);
        }
        let tests = self.seams.tests;
        let own =
            tests.found(place)?.is_some() || self.seams.checkout.made()?.iter().any(|p| p == place);
        if own || !tests.held_in(place, &clones)? {
            return Ok(false);
        }
        let claimed = run.claim.as_ref().map(|c| &c.at);
        let Some(since) = run.running.as_ref().or(claimed) else {
            return Ok(true);
        };
        let left = self.time_limit(line, place) + LEFT_TO_ITS_CLONE;
        let gone = seconds_between(since, &self.now());
        Ok(gone.is_some_and(|secs| secs < left.as_secs_f64()))
    }

    /// The time limit of the run at `place` of `line`: the longest that a
    /// policy it can have started under names, since a landing can change it
    /// while the run goes. [`TIME_LIMIT`] where none reads.
    fn time_limit(&self, line: &Line, place: &str) -> std::time::Duration {
        let mut candidates = line.doc.candidates.iter();
        let of = candidates.find(|c| c.runs.iter().any(|r| r.place.as_deref() == Some(place)));
        let held = self.seams.branch.held(&line.branch).ok().flatten();
        let at = [held, line.doc.base.clone(), of.map(|c| c.on.clone())];
        let rules = at
            .iter()
            .flatten()
            .filter_map(|rev| self.rules_in_force(&line.branch, rev).ok().flatten());
        rules
            .filter_map(|rules| rules.timeout)
            .max()
            .unwrap_or(TIME_LIMIT)
    }

    /// Whether `run` is this host's, ended, and waits for a first try at
    /// its checkout's release, or, having made none, only to be closed.
    fn to_close(&self, line: &Line, run: &SystemRun, releases: &Releases) -> Result<bool> {
        if run.state != RunState::Ended || !self.mine(run) {
            return Ok(false);
        }
        Ok(match run.place.as_deref() {
            Some(place) => never_tried(line, place, releases) && !self.elsewhere(line, run)?,
            None => true,
        })
    }

    /// Whether one of `runs` waits so ([`Sluice::to_close`]).
    fn any_to_close<'r>(
        &self,
        line: &Line,
        mut runs: impl Iterator<Item = &'r SystemRun>,
        releases: &Releases,
    ) -> Result<bool> {
        runs.try_fold(false, |any, r| Ok(any || self.to_close(line, r, releases)?))
    }

    /// Whether a checkout stands that no round has tried to release, as
    /// `line` holds the branch's records: an ended run's, or one this host
    /// made that no claim of its own holds. One whose release failed before is
    /// none of them, and bars nothing
    /// (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    fn untried(&self, line: &Line, releases: &Releases) -> Result<bool> {
        let ended = self.any_to_close(line, line.runs().map(|(_, _, r)| r), releases)?;
        Ok(ended
            || self
                .left_places(line)?
                .iter()
                .any(|p| never_tried(line, p, releases)))
    }

    /// Whether a checkout this host left waits in `line`'s branch for a
    /// first try at its release, so the branch has work in play: an ended
    /// run's, read from the records alone, or, where the branch's records
    /// are on its remote, one this host made that no claim of its own
    /// holds, which only this host's own places name.
    pub(crate) fn left_in_play(&self, line: &Line) -> Result<bool> {
        let none = Releases::of(ReleasedBy::Round);
        let ended = self.any_to_close(line, line.runs().map(|(_, _, r)| r), &none)?;
        // A release that failed is tried again by the next round, until it is
        // held.
        let again = line.doc.failed_releases.iter().any(|f| !f.stopped);
        // One that a round began to end goes on in the next, though its
        // combination landed and left the records.
        let prefix = format!("sluice/try/{}/", line.branch);
        let ending = self.seams.checkout.ending()?;
        let ending = ending.iter().any(|p| p.starts_with(&prefix));
        Ok(ended || again || ending || (line.doc.lead.is_some() && self.untried(line, &none)?))
    }

    /// The round's one release step: this host's checkouts to release on
    /// `branch`, each once, tried for [`RELEASING_FOR`] at most from the
    /// first, and what became of those tried written with the runs closed
    /// in one write of the branch's records
    /// (`a-long-release-keeps-no-ask-waiting-past-one-round@8c5938363245`).
    /// Asked again in the round it tries nothing. Either way it says in
    /// `releases` whether a checkout that no round has tried stands.
    ///
    /// Ended runs' checkouts come first, since a landing waits for its runs
    /// to close; then each this host made that no claim of its own holds
    /// ([`Sluice::left_places`]). Only places sluice made
    /// (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
    /// A place held, or made by another host, is passed over. A release
    /// that fails holds its place, never the round, and is tried once a
    /// round (`a-failed-release-holds-its-place-and-never-its-branch`); it
    /// leaves its run ended. An ended run whose checkout the place profile
    /// no longer lists is closed with no release command run, and one that
    /// made none is closed as it is. A run whose checkout was left untried,
    /// or still has something running, stays ended for the next round.
    fn release_round(&self, branch: &str, releases: &mut Releases) -> Result<()> {
        let line = self.read_line(branch)?;
        if releases.ran {
            releases.left = self.untried(&line, releases)?;
            return Ok(());
        }
        let failures = &line.doc.failed_releases;
        let mut ended: Vec<(String, usize, Option<String>)> = Vec::new();
        for (id, i, r) in line.runs() {
            if r.state == RunState::Ended && self.mine(r) && !self.elsewhere(&line, r)? {
                ended.push((id.to_string(), i, r.place.clone()));
            }
        }
        let made: BTreeSet<String> = match ended.iter().any(|(_, _, p)| p.is_some()) {
            true => self.seams.checkout.made()?.into_iter().collect(),
            false => BTreeSet::new(),
        };
        // Each run to close, and every checkout to free, each once.
        let mut closing = Vec::new();
        let mut places: Vec<String> = Vec::new();
        for (cand, i, place) in ended {
            if let Some(p) = &place {
                if failures
                    .iter()
                    .any(|f| f.place == *p && f.stopped && !self.held_gone(p))
                {
                    continue;
                }
                if made.contains(p) {
                    places.push(p.clone());
                }
            }
            closing.push((cand, i, place));
        }
        // An ended run's checkout is gathered above, or passed over there.
        let mut seen: BTreeSet<String> = places.iter().cloned().collect();
        for place in self.left_places(&line)? {
            if seen.insert(place.clone()) {
                places.push(place);
            }
        }
        let tries = self.try_releases(&places, Some(RELEASING_FOR));
        releases.tried = tries.tried.iter().map(|(p, _)| p.clone()).collect();
        releases.tried.extend(tries.ending.iter().cloned());
        let new = |p: &String| !failures.iter().any(|f| f.place == *p);
        releases.ending = tries.ending.iter().any(new);
        // A run closes once its checkout is freed, and at once where it
        // made none the place profile lists; one whose checkout was left
        // untried, or failed, stays ended.
        let closes = |place: &Option<String>, outcomes: &[ReleaseOutcome]| match place {
            Some(p) if made.contains(p) => outcomes.iter().any(|o| o.place == *p && o.how.freed()),
            _ => true,
        };
        let writes = !tries.tried.is_empty() || closing.iter().any(|(_, _, p)| closes(p, &[]));
        releases.ran = writes || !tries.ending.is_empty();
        if writes {
            let now = self.now();
            let outcomes = self.write_releases(branch, &tries.tried, |l, outcomes| {
                for (cand, i, place) in &closing {
                    if closes(place, outcomes) {
                        self.close(l, cand, *i, place.as_deref(), &now)?;
                    }
                }
                Ok(())
            })?;
            releases.outcomes.extend(
                outcomes
                    .into_iter()
                    .filter(|o| o.how != Releasing::Released),
            );
        }
        if let Some(stopped) = tries.stopped {
            return Err(stopped);
        }
        releases.left = match writes {
            true => self.untried(&self.read_line(branch)?, releases)?,
            false => self.untried(&line, releases)?,
        };
        Ok(())
    }

    /// On every round of this host, the lead's and any other's, before it
    /// claims: each place it made for the branch of `line`, the branch's
    /// records as the round read them, that no claim of its own holds, its
    /// candidate's verdict read, the candidate obsolete or the claim
    /// lapsed, is to be released. A place whose release stopped is held and
    /// passed over while its working copy is there: a held place bars no
    /// claim
    /// (`a-host-claims-no-run-while-a-place-it-left-stands`).
    fn left_places(&self, line: &Line) -> Result<Vec<String>> {
        let branch = &line.branch;
        let held: BTreeSet<&str> = line
            .runs()
            .map(|(_, _, r)| r)
            .filter(|r| self.mine(r) && r.state != RunState::Open && r.state != RunState::Closed)
            .filter_map(|r| r.place.as_deref())
            .collect();
        let pushing: BTreeSet<String> = held.iter().map(|p| push_place(p)).collect();
        let prefix = format!("sluice/try/{branch}/");
        let mut places = Vec::new();
        for p in self.seams.checkout.made()? {
            if !p.starts_with(&prefix) || held.contains(p.as_str()) || pushing.contains(&p) {
                continue;
            }
            let stopped = line
                .doc
                .failed_releases
                .iter()
                .any(|f| f.place == p && f.stopped);
            if stopped && !self.held_gone(&p) {
                continue;
            }
            places.push(p);
        }
        Ok(places)
    }

    /// Whether the working copy of the held place `place` is gone, so it is
    /// released once more; a place whose state cannot be read is
    /// left held.
    fn held_gone(&self, place: &str) -> bool {
        self.seams.checkout.gone(place).unwrap_or(false)
    }

    /// The submissions of the landing that `line` holds, if one, that may not
    /// land now, as `may_land` says; each is said in the host's log.
    fn withheld(&self, line: &Line, may_land: MayLand<'_>) -> BTreeSet<u64> {
        let Some(landing) = &line.doc.landing else {
            return BTreeSet::new();
        };
        let subs: Vec<&Submission> = landing
            .ids
            .iter()
            .filter_map(|id| line.subs.get(id))
            .collect();
        let withheld = may_land.withheld(&subs);
        for (id, why) in &withheld {
            warn!(
                sluice.branch = %line.branch,
                sluice.submission = id,
                "submission {id} sits out of this landing: {why}"
            );
        }
        withheld.into_keys().collect()
    }

    /// Move the branch from exactly the revision the landing was formed on;
    /// a branch found elsewhere refuses the landing, which is reported and
    /// never retried
    /// (`a-landing-moves-the-branch-only-from-the-revision-it-expects`).
    ///
    /// A landing the forge refused is pushed again by a round, as the same
    /// landing, before the round forms anything, once a minute at most by
    /// the round's clock since this host last pushed it, which it keeps on
    /// its own ([`State::held_pushed`]), so a branch with work waiting
    /// behind it pushes it no more often
    /// (`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
    /// Taken, its submissions land as the landing it formed, with no run;
    /// refused again in the words it was held with, nothing is written;
    /// refused in other words, they are written on the held landing and
    /// logged once more. One of whose submissions has left the queue is
    /// dropped first, pushing nothing, the rest back in the queue. So is one,
    /// refused or never pushed, of which `may_land` says that a submission may
    /// not land any more. That is asked before each push, but for the landing
    /// at `asked`, which this round asked for as it wrote it.
    ///
    /// False where this host was found to lead the branch no more, so that
    /// its round ends there.
    ///
    /// [`State::held_pushed`]: sluice_seams::State::held_pushed
    fn perform_landing(
        &self,
        branch: &str,
        may_land: MayLand<'_>,
        asked: Option<&Rev>,
    ) -> Result<bool> {
        let mut line = self.read_line(branch)?;
        let Some(intent) = line.doc.landing.clone() else {
            return Ok(true);
        };
        if line.left_landing().is_some() {
            return self.drop_landing(branch).map(|()| true);
        }
        let due = match intent.refused {
            None => true,
            // Its push writes no event that would wait for the cloud, so while
            // that is away nobody knows whether its work was withdrawn.
            Some(_) => {
                let last = self.seams.state.held_pushed(branch)?;
                let now = self.now();
                last.is_none_or(|at| !still_waits(&at, MINUTE.as_secs_f64(), &now))
                    && !matches!(
                        self.seams.state.connected(branch)?,
                        Connected::Refused(_) | Connected::Unknown
                    )
            }
        };
        // One that this process did not read the branch for is read at once:
        // only then can a submission leave it.
        if !due && line.own.push != Pushing::Unread {
            return Ok(true);
        }
        let span = info_span!(
            "sluice.land",
            sluice.branch = branch,
            sluice.submissions = ?intent.ids,
            sluice.from = %intent.from,
            sluice.to = %intent.to,
            sluice.outcome = "",
        );
        let _span = span.enter();
        // The landing's push is an act: the branch as its remote holds it
        // now, asked within the floor, so a push leased on a revision the
        // remote moved from is seldom made. A landing of takes alone is
        // pushed with no ask, leased on the revision it was formed on, the
        // branch as the host holds it
        // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
        let takes = takes_alone(
            &line,
            self.follows_by(branch, &line.doc)?.as_deref(),
            &intent.ids,
        );
        if !takes {
            self.seams.branch.ask(branch)?;
            // Another host can have written while the remote was asked, as a
            // withdrawal: only the landing that still stands, whole, is pushed.
            line = self.read_line(branch)?;
            let same = |l: &LandingIntent| l.from == intent.from && l.to == intent.to;
            if !line.doc.landing.as_ref().is_some_and(same) {
                return Ok(true);
            }
            if line.left_landing().is_some() {
                return self.drop_landing(branch).map(|()| true);
            }
        }
        let found = self.seams.branch.held(branch)?;
        // The push that this round makes, where it makes one.
        let mut out = None;
        let moved = match &found {
            // Moved by a step that stopped before recording it.
            Some(f) if *f == intent.to => Landed::Moved,
            Some(f) if *f == intent.from => {
                // Decided by a lead that stopped before it pushed it: its
                // commit is in that host's clone alone, so the landing is
                // formed again from the same combination.
                if !self.seams.branch.holds(&intent.to)? {
                    self.update(branch, |l| {
                        let pushed = landing::Pushed {
                            from: intent.from.clone(),
                            to: intent.to.clone(),
                            came: Came::Lost,
                        };
                        self.settle(l, &self.now(), Request::Pushed(pushed))?;
                        Ok(())
                    })?;
                    return Ok(true);
                }
                // An earlier term's push can change nothing any more.
                if line.own.push == Pushing::Unread {
                    self.set_push(&line, Pushing::Free, true)?;
                }
                if !due {
                    return Ok(true);
                }
                // The branch does not hold it, and no push of it is on its
                // way: until one is, it can still be taken back.
                if asked != Some(&intent.to) && !self.withheld(&line, may_land).is_empty() {
                    self.update(branch, |l| {
                        let pushed = landing::Pushed {
                            from: intent.from.clone(),
                            to: intent.to.clone(),
                            came: Came::Withheld,
                        };
                        self.settle(l, &self.now(), Request::Pushed(pushed))?;
                        Ok(())
                    })?;
                    return Ok(true);
                }
                let Some(act) = self.push_begins(branch)? else {
                    return Ok(true);
                };
                out = Some(act);
                let by = self.holder(&line);
                let refs = self.seams.branch;
                let answer = refs.move_to(branch, &by, &intent.from, &intent.to);
                self.push_moved(branch, answer)?
            }
            // Moved, then moved again before the landing was recorded: it
            // is in the branch's history all the same.
            Some(f) if self.seams.branch.contains(f, &intent.to)? => Landed::Moved,
            _ => Landed::Elsewhere(found.clone()),
        };
        let now = self.now();
        // A push the forge refused is held; the next is a minute on.
        if matches!(moved, Landed::Refused(_)) {
            if let Err(e) = self.seams.state.note_held_pushed(branch, &now) {
                warn!(
                    sluice.branch = branch,
                    "keeping when the held landing was pushed failed: {e:#}"
                );
            }
        }
        let write = |came: Came| {
            let ended = match &out {
                Some(act) => Message::Ended {
                    act: act.clone(),
                    end: weir_decide::End::Done(machine::Outcome::Pushed(came.clone())),
                },
                None => {
                    let (from, to) = (intent.from.clone(), intent.to.clone());
                    let came = came.clone();
                    self.asked(branch, Request::Pushed(landing::Pushed { from, to, came }))
                }
            };
            // One that the store refused is an error here, so the push does
            // not read as free, and nothing cancels work that landed.
            let written = self.update(branch, |l| {
                Ok(!self.decided(l, &now, &ended)?.changes.is_empty())
            });
            if written.is_ok() && !matches!(came, Came::LeadLost) {
                let mut known = |own: &mut Own| own.unanswered = None;
                self.seams.state.change_own(branch, &mut known)?;
            }
            if out.is_some() {
                // The branch is read again where the end is not written, and
                // where another host leads.
                let push = match (&written, &came) {
                    (Err(_), _) | (_, Came::LeadLost) => Pushing::Unread,
                    _ => Pushing::Free,
                };
                self.set_push(&line, push, !matches!(came, Came::LeadLost))?;
            }
            written
        };
        match moved {
            Landed::Moved => {
                let confirmed = write(Came::Holds {
                    changed: self.gates_changed(&line, &intent.to),
                })?;
                span.record("sluice.outcome", "landed");
                if !confirmed {
                    return Ok(true);
                }
                // Each branch that follows this one takes the landing in at a
                // round of its own lead ([`Sluice::take_base`]).
                let landed: Vec<&Submission> = intent
                    .ids
                    .iter()
                    .filter_map(|id| line.subs.get(id))
                    .collect();
                // The copy follows the landing; one left behind is recorded
                // beside it and never fails it.
                match self.level_copy(branch, &intent.to) {
                    Ok(levelled) => self.record_copy(branch, &intent.to, &levelled)?,
                    Err(e) => warn!(
                        sluice.branch = branch,
                        "reading this host's copy after a landing failed: {e:#}"
                    ),
                }
                for s in landed {
                    info!(
                        monotonic_counter.sluice.landed = 1u64,
                        sluice.repository = self.peer.repository.as_str(),
                        sluice.branch = branch,
                    );
                    if let Some(secs) = seconds_between(&s.submitted, &now) {
                        info!(
                            histogram.sluice.submission.landed_after = secs,
                            sluice.repository = self.peer.repository.as_str(),
                            sluice.branch = branch,
                        );
                    }
                }
                Ok(true)
            }
            // Held with the forge's words, its submissions refused, logged
            // once for each of its words, and pushed again at the next round
            // (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
            Landed::Refused(words) => {
                span.record("sluice.outcome", "forge_refused");
                if bars_workflows(&words) && !takes {
                    let changes = self.changes_workflows(&line, &intent.from, &intent.ids)?;
                    if let Some((id, files)) = changes {
                        info!(
                            sluice.branch = branch,
                            sluice.submission = id,
                            "the forge lets this computer change no workflow, so #{id} is sent \
                             back: {words}"
                        );
                        write(Came::Withheld)?;
                        return self.sends_back_landed(branch, id, &files).map(|()| true);
                    }
                }
                write(Came::Refused(Words::of(&words)))?;
                Ok(true)
            }
            Landed::Elsewhere(found) => {
                span.record("sluice.outcome", "refused");
                info!(
                    monotonic_counter.sluice.refused = 1u64,
                    sluice.repository = self.peer.repository.as_str(),
                    sluice.branch = branch
                );
                write(Came::Elsewhere(found))?;
                // A landing of takes alone was pushed with no ask: the
                // remote is asked once now, so the next round forms the
                // takes again on the branch as the ask brought it, and a
                // revision lacking the last landing holds the branch as any
                // read does
                // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
                if takes {
                    self.seams.branch.ask(branch)?;
                }
                Ok(true)
            }
            // Another host leads, or none is named: this one acts no more
            // until it takes the lead again, and nobody is blamed.
            Landed::Lost(holder) => {
                span.record("sluice.outcome", "lead_lost");
                info!(
                    sluice.branch = branch,
                    "lost the lead of {branch} to {}",
                    holder.as_ref().map_or("nobody", |h| h.host.as_str())
                );
                write(Came::LeadLost)?;
                Ok(false)
            }
            // It can still arrive, so this process leads on in a new term, in
            // which the next round reads the branch.
            Landed::Unanswered(words) => {
                span.record("sluice.outcome", "unanswered");
                self.push_unanswered(branch, &words)?;
                bail!("landing on {branch}: {words}")
            }
        }
    }

    /// Submission `id`, whose landing the forge refused for `files`, the
    /// workflows that it changes, is sent back once that landing is gone, and
    /// the others of it go on. One that landed beside the queue is in no
    /// combination yet, and is sent back from its own.
    fn sends_back_landed(&self, branch: &str, id: u64, files: &[String]) -> Result<()> {
        self.update(branch, |l| {
            let Some(base) = l.doc.base.clone() else {
                return Ok(());
            };
            let rules = self.gate(branch, &base)?;
            let home = self.home_system(&base)?;
            let gate = self.gate_at(l, &rules, home.as_deref())?;
            self.send_back_workflows(l, &gate, id, files, &self.now())?;
            Ok(())
        })
    }

    /// What this process knows of its push of the open landing is `push` from
    /// now on, in the term that `line` was read in; `leads` where the
    /// remote did not say that another host does, else the lead ref is read before anything is decided.
    fn set_push(&self, line: &Line, push: Pushing, leads: bool) -> Result<()> {
        let term = line.own.term;
        self.seams.state.change_own(&line.branch, &mut |own| {
            if own.term == term {
                own.push = push;
                own.moved &= leads;
            }
        })
    }

    /// Ask for the push of the branch's open landing: from here until its end
    /// nothing cancels the landing, and who asks to leave it waits. None where
    /// it is not pushed now, as where somebody left it first.
    fn push_begins(&self, branch: &str) -> Result<Option<Act<machine::Job>>> {
        let mut asked = None;
        self.update(branch, |l| {
            let push = self.asked(branch, Request::Push);
            let acts = self.decided(l, &self.now(), &push)?.acts;
            asked = acts
                .into_iter()
                .find(|act| matches!(act.job(), machine::Job::Push(_)));
            Ok(())
        })?;
        let Some(act) = asked else {
            return Ok(None);
        };
        let before = self.read_line(branch)?;
        self.seams.state.change_own(branch, &mut |own| {
            if own.term == before.own.term {
                own.push = Pushing::Out;
            }
        })?;
        // What was decided before that stands by now.
        let line = self.read_line(branch)?;
        let same = landing::push_of(&line).map(machine::Job::Push);
        let cancels = |e: &NamedEvent| matches!(e, NamedEvent::LandingCancelled(_));
        if self.leads_now(&line)
            && same.as_ref() == Some(act.job())
            && !line.own.waiting.iter().any(cancels)
        {
            return Ok(Some(act));
        }
        self.set_push(&before, Pushing::Free, true)?;
        Ok(None)
    }

    /// The push of the branch's open landing has no end that is known: this
    /// process takes a new term, and once the lead ref names that, the push
    /// can change nothing.
    fn push_unanswered(&self, branch: &str, words: &str) -> Result<()> {
        let now = self.now();
        self.update(branch, |l| {
            let Some(push) = landing::push_of(l) else {
                return Ok(());
            };
            let id = new_id(&self.peer.name, branch);
            let within = machine::act::within(ActKind::PushRef);
            let ended = Message::Ended {
                act: Act::new(id, within, machine::Job::Push(push)),
                end: weir_decide::End::Unknown(words.into()),
            };
            self.decided(l, &now, &ended)?;
            Ok(())
        })?;
        self.note_unanswered(branch)
    }

    /// One more push of `branch` in a row had no end that is known.
    fn note_unanswered(&self, branch: &str) -> Result<()> {
        let now = self.now();
        self.seams.state.change_own(branch, &mut |own| {
            own.unanswered = Some(Tries::again(own.unanswered.take(), &now));
        })
    }

    /// Drop the landing of `branch` that one of its submissions left: the
    /// rest go back to the queue, and nothing is pushed.
    fn drop_landing(&self, branch: &str) -> Result<()> {
        self.update(branch, |l| {
            let clear = landing::Clear::default();
            self.settle(l, &self.now(), Request::Clear(clear))?;
            Ok(())
        })
    }

    /// Record each outcome the round decided as a delivery in the store of
    /// its submission's drive, then push its notice to its submission's
    /// session alone, at most once (`a-notice-goes-to-the-submitting-session-alone`,
    /// `the-round-pushes-an-outcome-at-most-once`), with that drive's
    /// deliveries let go while the push runs, so no inbox waits for it
    /// ([`Sluice::deliver_outcome`]). An item stays in the branch's records
    /// until its delivery stands in the store, so a commit that failed is
    /// tried again by the branch's next round, and the round goes on.
    fn perform_outbox(&self, branch: &str) -> Result<()> {
        let line = self.read_line(branch)?;
        for item in self.undelivered(&line) {
            // One that this branch no longer knows was submitted to a branch
            // that had its name before.
            let sub = match line.subs.get(&item.submission) {
                Some(sub) => Some(sub.clone()),
                None => self.finished_sub(branch, item.submission)?,
            };
            if let Some(sub) = sub {
                self.deliver_outcome(branch, &item, &sub)?;
            }
        }
        Ok(())
    }

    /// The outcomes of `line` that this host is to deliver and that nobody
    /// was handed, but for one whose push the carrier refused. An outcome of
    /// a submission that names a drive is the lead's to deliver, into the
    /// store of that drive. Any other is delivered on the host that the
    /// submission was made on, whose own store and sessions alone reach
    /// whoever asked.
    pub fn undelivered(&self, line: &Line) -> Vec<OutboxItem> {
        let me = self.peer.name.as_str();
        self.undelivered_as(line, line.doc.lead.as_deref().is_none_or(|lead| lead == me))
    }

    /// [`Sluice::undelivered`], as the branch's lead or not.
    pub(crate) fn undelivered_as(&self, line: &Line, leads: bool) -> Vec<OutboxItem> {
        let me = self.peer.name.as_str();
        let here = |o: &&OutboxItem| match (&o.drive, &o.host) {
            (None, Some(host)) => host == me,
            _ => leads,
        };
        let branch = line.branch.as_str();
        let delivered = &self.policies.delivered;
        delivered.keep_only(branch, |key| line.doc.outbox.iter().any(|o| o.id == key));
        let mut read = BTreeMap::new();
        let mut left = Vec::new();
        // An outcome is told once it stands, so none is while an end waits for
        // its place in the store's order.
        if line.own.waiting.iter().any(is_told) {
            return Vec::new();
        }
        for item in line.doc.outbox.iter().filter(here) {
            if delivered.holds(branch, &item.id) {
                continue;
            }
            let drive = item.drive.as_deref().unwrap_or(crate::deliveries::LOCAL);
            let store = read
                .entry(drive)
                .or_insert_with(|| self.handed_in(drive).ok());
            let key = StoreKey::of(&self.peer.repository, branch, &item.id);
            // A store that cannot be read says so as its outcome is recorded.
            let done = match (store, key.map(|k| k.folded())) {
                (Some(store), Some(key)) => match store.get(&key) {
                    Some(handed) => *handed || line.own.unhanded.contains(&item.id),
                    None => false,
                },
                _ => false,
            };
            match done {
                true => delivered.add(branch, &item.id),
                false => left.push(item.clone()),
            }
        }
        left
    }

    /// Whether the delivery of `item` failed so lately that it is not tried
    /// again yet.
    pub(crate) fn delivery_waits(&self, line: &Line, item: &OutboxItem) -> bool {
        let drive = item.drive.as_deref().unwrap_or(crate::deliveries::LOCAL);
        let key = StoreKey::of(&self.peer.repository, &line.branch, &item.id);
        key.is_some_and(|key| self.failed_lately(drive, &key.to_string()))
    }

    /// Whether the delivery `key` to `drive` failed less than a minute ago.
    fn failed_lately(&self, drive: &str, key: &str) -> bool {
        let at = self.seams.deliveries.failed_at(drive, key);
        let since = at.and_then(|at| seconds_between(&at, &self.now()));
        since.is_some_and(|s| (0.0..RETRY_DELIVERY).contains(&s))
    }

    /// Each delivery that `drive`'s store holds, by its folded key, and whether its
    /// reader was handed it or confirmed it.
    fn handed_in(&self, drive: &str) -> Result<BTreeMap<String, bool>> {
        let events = DriveStore::new(self.seams.deliveries, drive).events()?;
        let folded = |key: String| StoreKey::read(&key).map_or(key, |k| k.folded());
        let mut handed: BTreeMap<String, bool> = events
            .iter()
            .filter_map(|n| match &n.event {
                weir_delivery::Event::Delivery(d) => Some((folded(d.key().to_string()), true)),
                _ => None,
            })
            .collect();
        let owed = weir_delivery::pending(&events, &self.now())
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
        for d in owed.readers.into_iter().flat_map(|r| r.deliveries) {
            if d.handovers.is_empty() {
                handed.insert(folded(d.delivery.key().to_string()), false);
            }
        }
        Ok(handed)
    }

    /// Whether a submission of `line` is open, or a combination under test.
    fn has_open(&self, line: &Line) -> bool {
        line.subs.values().any(|s| !s.state.is_out())
            || line.doc.candidates.iter().any(|c| c.state.under_test())
    }

    /// Whether a branch has anything a lead would do: a submission in the
    /// queue, a run under test, a landing, an outcome to deliver, a place to
    /// release or a landing of its base to take in.
    fn has_work(&self, line: &Line) -> Result<bool> {
        let doc = &line.doc;
        Ok(self.has_open(line)
            || doc.asked.iter().any(|a| !a.ended())
            || doc.landing.is_some()
            || self.owes_a_drive(line)
            || self.owed_take(line)?.is_some()
            || self.owed_list(line)?.is_some())
    }

    /// Whether the lead of `line`'s branch owes an outcome for a drive. One
    /// that names no drive is in the store of one computer alone, so no other
    /// can tell whether it is owed still.
    fn owes_a_drive(&self, line: &Line) -> bool {
        let owed = self.undelivered_as(line, true);
        owed.iter().any(|o| o.drive.is_some())
    }

    /// The delivery of `item`, `sub`'s outcome on `branch`: recorded with
    /// weir's `record` in the store of `sub`'s drive, `local` where it names
    /// none, under its key `<repository>:<branch>:<id>:<outcome>`, owed to
    /// its one reader `<repository>:<work>`, its message the notice, for
    /// the host's span (`sluices-outcomes-are-events-of-its-store`); a key
    /// the store holds records nothing more. A commit that fails is said on
    /// the host's log naming the store and the submission, and leaves the
    /// item for the next round. Then it is pushed only where its reader is
    /// owed it with no hand-over, past its position, as weir's `pending`
    /// reads the store (`a-reader-keeps-its-own-position`); a push the
    /// carrier took is a hand-over by its way with weir's `deliver`,
    /// confirming it only where the carrier says its reader confirms on
    /// receipt (`a-hand-over-confirms-nothing-by-itself`), and said on the
    /// host's log with where it reached; one it refused stays owed, logged
    /// `pending` on the branch's log, and is pushed by no later round. The
    /// item goes once its delivery stands, whatever the carrier answered. A
    /// step that stops between a push and its record pushes it again, under
    /// the same key.
    ///
    /// The drive's deliveries are held to record it and to read whether to
    /// push it, let go while the carrier pushes it, which may take seconds,
    /// and held again to record what became of the push on the store as it
    /// then is. So `sluice inbox`, a confirmation and a submit wait for no
    /// push
    /// (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`):
    /// an inbox during the push hands the outcome over too, and both
    /// hand-overs stand; a reader's position that passed it meanwhile
    /// stands, and nothing is added. The branch's lock, held through it
    /// all, keeps every other round from pushing it.
    fn deliver_outcome(&self, branch: &str, item: &OutboxItem, sub: &Submission) -> Result<()> {
        let deliveries = self.seams.deliveries;
        let repository = self.peer.repository.as_str();
        let drive = crate::deliveries::drive_of(sub).to_owned();
        let hold = deliveries.hold(&drive);
        let store = DriveStore::new(deliveries, &drive);
        let key = StoreKey::of(repository, branch, &item.id).ok_or_else(|| {
            anyhow!(
                "{branch}'s outbox holds {:?}, which keys no outcome",
                item.id
            )
        })?;
        let printed = key.printed();
        // Another clone of the repository may have recorded it, with the name
        // as that clone spells it.
        let mut there = store.events().unwrap_or_default().into_iter();
        let there = there.find_map(|n| match &n.event {
            weir_delivery::Event::Delivery(d) => {
                StoreKey::read(d.key().as_str()).filter(|k| k.folded() == key.folded())
            }
            _ => None,
        });
        let key = there.unwrap_or(key);
        let readers = askers(&key.repository, sub);
        let key = key.to_string();
        let reader = readers[0].clone();
        let owed_to: Vec<&str> = readers.iter().map(String::as_str).collect();
        let now = self.now();
        if self.failed_lately(&drive, &key) {
            return Ok(());
        }
        let recorded = (|| -> Result<Vec<weir_delivery::Numbered>> {
            let events = store.events()?;
            let notice = crate::notice(item.submission, branch, &item.outcome.to_decided());
            // Every copy of the store gets it, so it holds no path of this
            // computer and no secret.
            let notice = weir_words::clean(&notice, &weir_words::Known::default()).words;
            let span = self.peer.expire_after.as_secs();
            match weir_delivery::record(&events, &key, &notice, &owed_to, &now, span)
                .map_err(|refused| anyhow!("weir refuses its delivery: {refused}"))?
            {
                weir_delivery::Recorded::Add(delivery) => {
                    store.commit(&[delivery.into()])?;
                    store.events()
                }
                weir_delivery::Recorded::Held { .. } => Ok(events),
            }
        })();
        let events = match recorded {
            Ok(events) => events,
            Err(e) => {
                deliveries.note_failed(&drive, &key, Some(&now));
                deliveries.say(&format!(
                    "{repository}: {branch} #{}'s outcome {printed} is not yet recorded in {}, \
                     and is tried again in a minute: {e:#}",
                    item.submission,
                    store_name(&drive)
                ));
                return Ok(());
            }
        };
        deliveries.note_failed(&drive, &key, None);
        let owed = weir_delivery::pending(&events, &now)
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(&drive)))?;
        let unhanded = owed
            .readers
            .iter()
            .filter(|o| o.reader.as_str() == reader)
            .flat_map(|o| &o.deliveries)
            .any(|d| d.delivery.key().as_str() == key && d.handovers.is_empty());
        // The push runs outside the hold.
        drop(hold);
        let delivery = match unhanded {
            false => None,
            true => {
                // The report as it stands, for a driver that shows one; a
                // read that fails pushes the outcome without it.
                let report = self.verdict_of(branch, item.submission).ok().flatten();
                let pushed = self.seams.driver.notify(&Notification {
                    id: item.id.clone(),
                    submission: item.submission,
                    branch: branch.into(),
                    to: sub.from.clone(),
                    decided: item.outcome.to_decided(),
                    report,
                });
                match pushed {
                    Ok(delivery) => Some(delivery),
                    Err(e) if sluice_seams::stopped(&e) => return Err(e),
                    // Its carrier holds up neither the branch nor another
                    // outcome.
                    Err(e) => {
                        deliveries.note_failed(&drive, &key, Some(&now));
                        deliveries.say(&format!(
                            "{repository}: {branch} #{}'s outcome {printed} is not yet handed \
                             over, and is tried again in a minute: {e:#}",
                            item.submission
                        ));
                        return Ok(());
                    }
                }
            }
        };
        let now = self.now();
        if let Some(Delivery::Handed { way, to, confirms }) = &delivery {
            let _hold = deliveries.hold(&drive);
            let handed = store.events().and_then(|events| {
                match weir_delivery::deliver(&events, &key, &reader, way, &now, *confirms)
                    .map_err(|refused| anyhow!("weir refuses its hand-over: {refused}"))?
                {
                    weir_delivery::Delivered::Add(add) => store.commit(&add).map(|()| true),
                    weir_delivery::Delivered::AlreadyConfirmed(_) => Ok(false),
                }
            });
            match handed {
                Ok(true) => {
                    let work = sub.from.worktree.as_str();
                    deliveries.say(&handed_line(
                        repository,
                        branch,
                        item.submission,
                        &printed,
                        way,
                        to,
                    ));
                    if *confirms {
                        deliveries.say(&confirmed_line(
                            repository,
                            branch,
                            item.submission,
                            &printed,
                            work,
                            way,
                        ));
                    }
                }
                Ok(false) => {}
                Err(e) => deliveries.say(&format!(
                    "{repository}: {branch} #{}'s hand-over of {printed} by {way}, reaching {to}, \
                     is not recorded in {}: {e:#}",
                    item.submission,
                    store_name(&drive)
                )),
            }
        }
        let Some(Delivery::Undelivered { why }) = delivery else {
            return Ok(());
        };
        deliveries.say(&unhanded_line(
            repository,
            branch,
            item.submission,
            &printed,
            &why,
        ));
        self.seams.state.change_own(branch, &mut |own| {
            own.unhanded.insert(item.id.clone());
        })
    }

    /// Room of `kind` for a run of `submissions` on the branch of `line`,
    /// whose checks declare `cost`: the one ask for a combination's run. One
    /// that nobody waits for asks to go last ([`Sluice::goes_last`]), and
    /// every other for its ordinary turn
    /// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
    fn hold_for(
        &self,
        kind: RunKind,
        line: &Line,
        rules: &Rules,
        submissions: &[u64],
        cost: &DeclaredCost,
    ) -> Result<Option<Part>> {
        let tests = self.seams.tests;
        let last = match kind {
            RunKind::Queue => self.goes_last(line, rules, submissions)?,
            RunKind::Session | RunKind::Asked => None,
        };
        match last {
            Some(last) => tests.hold_take(&line.branch, &last, cost),
            None => tests.hold(kind, &line.branch, cost),
        }
    }

    /// Make each claimed run's place and start its checks
    /// ([`Sluice::start_run`]) in the part `parts` holds for it, reading
    /// the host where `unmet`, the round's look, has not. Each is acted on
    /// from its written state, its proof read first: a run whose checks
    /// were started is written running from their own start and started no
    /// second time. A run claimed with no part held, a stopped round's, is
    /// started once this host holds room for it, in the checkout that round
    /// made, and waits claimed otherwise; one the check seam refuses at the
    /// bound, and every run decided behind it, goes back to open for a
    /// later round, a place made for it released as any candidate's is
    /// ([`Sluice::release_ended`]). Once a start that failed has left a
    /// checkout for the next round, nothing more is started, and the runs
    /// decided behind it wait claimed. The stopped round's
    /// run is read against the host first, as its start would have read
    /// it, so an engine gone since its claim leaves it a run whose tests
    /// could not run, with the reason. A run a lead marked starting under
    /// the claim it gave a pool's job is no stopped round's; the job's
    /// round holds its part as it starts it.
    fn perform_starts(
        &self,
        branch: &str,
        kind: RunKind,
        unmet: Option<&Unmet>,
        mut parts: Parts,
        releases: &mut Releases,
    ) -> Result<()> {
        let line = self.read_line(branch)?;
        let starting: Vec<(RunOwner, usize)> = line
            .owners_at_work(kind == RunKind::Asked)
            .flat_map(|c| {
                c.runs
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.state == RunState::Claimed && self.mine(r))
                    .filter(|(i, _)| claim_counts(&line, &c.id, *i))
                    .map(|(i, _)| (c.clone(), i))
                    .collect::<Vec<_>>()
            })
            .collect();
        if starting.is_empty() {
            return Ok(());
        }
        let Some(from) = self.start_from(branch, &line)? else {
            return Ok(());
        };
        let fresh;
        let unmet = match unmet {
            Some(u) => u,
            None => {
                fresh = Unmet::of(from.policy.limits.clone());
                &fresh
            }
        };
        let mut full = false;
        for (c, i) in starting {
            let name = c.runs[i].place.clone().expect("a starting run has a place");
            let mut held = parts.remove(&name);
            if self.elsewhere(&line, &c.runs[i])? {
                continue;
            }
            // A start found done is not done again: the run is written
            // running from its own start, nothing is started, and the room
            // held for it goes back.
            if let Some(found) = self.seams.tests.found(&name)? {
                drop(held);
                self.write_running(branch, &c.id, i, None, &found.run, &found.since)?;
                continue;
            }
            // A start before it failed, and left its checkout: nothing more
            // is started until a round has tried it
            // (`a-host-claims-no-run-while-a-place-it-left-stands`).
            if releases.bars() && !full {
                continue;
            }
            if held.is_none() && !given_out(&c.runs[i]) {
                // No room was held for it: a stopped round's. It is started,
                // in the checkout that round made where it made one, once
                // this host holds room for it, and waits claimed for a round
                // with room.
                if self.meets(unmet) {
                    if full {
                        continue;
                    }
                    let cost = from
                        .rules
                        .cost_of(&given_checks(&c, &c.placed(i), &from.rules));
                    match self.hold_for(kind, &line, &from.rules, &c.submissions, &cost)? {
                        Some(part) => held = Some(part),
                        None => {
                            full = true;
                            continue;
                        }
                    }
                } else {
                    let checks = given_checks(&c, &c.runs[i], &from.rules);
                    let executor = from.policy.limits.executor.as_deref().unwrap_or("open");
                    let why = unmet.found().unwrap_or_default().to_string();
                    let report = unstarted(&checks, executor, why.clone());
                    let failed = StartFailed {
                        step: StartFailed::EXECUTOR.into(),
                        words: why,
                    };
                    self.not_started(branch, &from, &c, i, &name, &report, &failed, releases)?;
                    continue;
                }
            }
            // Once a start is refused at the bound, the host holds none of
            // the room this round counted on; each run decided behind it is
            // open again, its part given back, no place made for it.
            if full {
                drop(held);
                self.reopen_made(branch, &from, &c.id, i, &name, releases)
                    .or_waits()?;
                continue;
            }
            let part = match held {
                Some(part) => part,
                // A run a lead marked starting under the claim it gave this
                // pool's job holds its room at the job's start, as
                // `start_claimed` holds it.
                None => match self.hold_for(
                    kind,
                    &line,
                    &from.rules,
                    &c.submissions,
                    &from
                        .rules
                        .cost_of(&given_checks(&c, &c.placed(i), &from.rules)),
                )? {
                    Some(part) => part,
                    None => {
                        self.reopen_made(branch, &from, &c.id, i, &name, releases)
                            .or_waits()?;
                        full = true;
                        continue;
                    }
                },
            };
            let started = self.start_run(branch, &from, &c, i, unmet, part, releases);
            // A run whose end waits stays claimed, and the next one starts.
            full = started.or_waits()? == Some(Started::AtBound);
        }
        Ok(())
    }

    /// Run `i` of candidate `cand`, claimed into `place` and not started
    /// for want of room, ended with no outcome for its checks, counting
    /// toward nothing, its follow-up open to any host with room; the
    /// checkout a start made for it, where one was made, is released only
    /// once that end is written, [`Sluice::release_ended`].
    fn reopen_made(
        &self,
        branch: &str,
        from: &StartFrom,
        cand: &str,
        i: usize,
        place: &str,
        releases: &mut Releases,
    ) -> Result<()> {
        self.end_placed(branch, &from.rules, cand, i, place, How::NoRoom, releases)?;
        Ok(())
    }

    /// Run `i` of `owner`, claimed into `place` and not started, ended as
    /// `how` says. A checkout made for it stays the run's until its release
    /// after this end; with none made, the run closes as it ends. Whether
    /// the operator is to be told of a start that failed.
    #[allow(clippy::too_many_arguments)]
    fn end_placed(
        &self,
        branch: &str,
        rules: &Rules,
        owner: &str,
        i: usize,
        place: &str,
        how: How,
        releases: &mut Releases,
    ) -> Result<bool> {
        let made = self.seams.checkout.made()?.iter().any(|p| p == place);
        let (_, begun) = self.update(branch, |l| {
            let end = End {
                run: run_ref(owner, i),
                hold: Hold::Claimed(self.peer.name.clone()),
                rules: rules.clone(),
                left: made,
                how: how.clone(),
            };
            self.end_in(l, &self.now(), end)
        })?;
        if made {
            self.release_ended(branch, owner, i, place, releases)?;
        }
        Ok(begun)
    }

    /// End a run in `line`: each change it makes, none where the run is held
    /// otherwise by now, and whether a start that failed is to be told to
    /// the operator.
    fn end_in(&self, line: &mut Line, now: &str, end: End) -> Result<(Vec<Change>, bool)> {
        let open = open_combinations(line);
        let ended = self.starts_failed(line, |line| {
            self.settle(line, now, Request::End(Box::new(end)))
        })?;
        self.judged(line, &open, now)?;
        Ok(ended)
    }

    /// What `decide` changes in `line`, and whether a start that failed is to
    /// be told to the operator, as it begins or its step changes.
    fn starts_failed(
        &self,
        line: &mut Line,
        decide: impl FnOnce(&mut Line) -> Result<Vec<Change>>,
    ) -> Result<(Vec<Change>, bool)> {
        let steps = |line: &Line| -> Vec<(String, Option<String>, bool, String)> {
            let standing = line.doc.start_failures.iter();
            standing
                .map(|f| (f.host.clone(), f.system.clone(), f.asked, f.step.clone()))
                .collect()
        };
        let before = steps(line);
        let changes = decide(line)?;
        let failed = |c: &Change| matches!(c, Change::StartFailed { .. });
        let begun = changes.iter().any(failed) && steps(line) != before;
        Ok((changes, begun))
    }

    /// The checkout `place` of run `i` of candidate `cand`, whose end is
    /// written. In a round it is released inside the round's one release
    /// step, where that has not run; where it has, the run stays ended with
    /// its checkout, which the next round releases, and this one starts
    /// nothing more ([`Sluice::release_round`]). A pool's job, no round,
    /// releases it at once, and the run is closed once the release frees
    /// it; a release that failed leaves the run ended.
    fn release_ended(
        &self,
        branch: &str,
        cand: &str,
        i: usize,
        place: &str,
        releases: &mut Releases,
    ) -> Result<()> {
        if releases.by != ReleasedBy::Job {
            return self.release_round(branch, releases);
        }
        let outcome = self.release_made(branch, place)?;
        let freed = outcome.how.freed();
        if outcome.how != Releasing::Released {
            releases.outcomes.push(outcome);
        }
        if freed {
            self.write_closed(branch, cand, i, Some(place))?;
        }
        Ok(())
    }

    /// Start the run of `branch` that `claim` holds and that waits to
    /// start, as a round starts its own: the host read afresh first, then
    /// its checkout, at its combination fetched here where this host lacks
    /// it, and its tests' start; a start that fails or a host that cannot
    /// meet what the run needs recorded as a run whose gate never started,
    /// and a checkout that cannot be made as a run that never began. `None`
    /// where no run of the claim waits to start. Under the branch's lock,
    /// waited for. It holds the run's part of the host's bound before its
    /// checkout is made; where the host has no room, the run is open again
    /// and [`Started::AtBound`] is answered.
    ///
    /// The one start of a claimed run: a round's starts come through it,
    /// and `sluice job run` starts its pool job's run through it under the
    /// job's claim, so the job needs nothing of its own to refuse at
    /// its start.
    pub fn start_claimed(
        &self,
        branch: &str,
        claim: &str,
        releases: &mut Vec<ReleaseOutcome>,
    ) -> Result<Option<Started>> {
        let _lock = self.seams.state.wait_lock(branch)?;
        let line = self.read_line(branch)?;
        let held = line
            .owners_at_work(false)
            .chain(line.owners_at_work(true))
            .find_map(|c| {
                c.runs
                    .iter()
                    .position(|r| r.holder() == Some(claim) && waits_for_its_job(r))
                    .filter(|i| claim_counts(&line, &c.id, *i))
                    .map(|i| (c.clone(), i))
            });
        let Some((c, i)) = held else {
            return Ok(None);
        };
        let Some(mut from) = self.start_from(branch, &line)? else {
            return Ok(None);
        };
        from.claim = Some(claim.to_string());
        // The job is no round: it releases its own checkout alone.
        let mut job = Releases::of(ReleasedBy::Job);
        let cost = from
            .rules
            .cost_of(&given_checks(&c, &c.placed(i), &from.rules));
        let kind = match c.asked() {
            true => RunKind::Asked,
            false => RunKind::Queue,
        };
        let part = self.hold_for(kind, &line, &from.rules, &c.submissions, &cost)?;
        let Some(part) = part else {
            let name = c.runs[i].place.clone().expect("a starting run has a place");
            self.reopen_made(branch, &from, &c.id, i, &name, &mut job)?;
            releases.append(&mut job.outcomes);
            return Ok(Some(Started::AtBound));
        };
        let unmet = Unmet::of(from.policy.limits.clone());
        let started = self.start_run(branch, &from, &c, i, &unmet, part, &mut job)?;
        releases.append(&mut job.outcomes);
        Ok(Some(started))
    }

    /// The run `claim` holds on `branch`, ended as its pool's sign job ends
    /// it: each check the run was given read from what the job signed,
    /// `signed`, a pass it ran passed, a fail failed and a replay unproven,
    /// since a replay counts only through a pass signed for its key
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`); each
    /// check of the run job's report the sign job left out, `left`, with no
    /// outcome for its own why, so a key the combination's tree does not
    /// bear out is left without a result and its follow-up holds it, as a
    /// host's run reads a key it cannot count; and a check it signed
    /// nothing of with no outcome, for `why`. A task of either that is
    /// neither a check the run was given, by its name or by a tag, nor one
    /// that failed such a check, as the report's `failed_by` says, is left
    /// out, so no follow-up holds it
    /// (`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`); with
    /// no report, `None`, a signed fail stands, since nothing says which
    /// check it failed. A run `unsigned` says was
    /// lost counts those checks toward the runs in a row, as a host's run
    /// that left its checks not run counts them ([`read_not_run`]), as does
    /// one that handed over a report and left a check with no outcome, none
    /// having failed: under the bound its follow-up holds them, and past it
    /// each named failed with why, nothing of it recorded under a key
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
    /// One whose job read that its tree fails the settings check keeps what
    /// it read, for the leading host to read too.
    /// The run is written ended and closed in one write, its checkout the
    /// job's runner's, which went with it. `false`, with nothing written,
    /// where the claim no longer holds the run.
    ///
    /// This is [`Sluice::end_read`] for a job that handed over no report.
    pub fn end_claimed(
        &self,
        branch: &str,
        claim: &str,
        signed: &[SignedResult],
        left: &[NotRun],
        why: &str,
        unsigned: Unsigned,
    ) -> Result<bool> {
        let read = JobRead::default();
        self.end_read(branch, claim, signed, left, why, unsigned, read)
    }

    /// [`Sluice::end_claimed`], with what else its job handed over, `read`:
    /// its report, whose checks of the run that did not finish have no
    /// outcome, whatever else of a tag was signed; its `failed_by`, which
    /// says which tasks failed a check the run was given, and by which the
    /// end of an asked run is told: the time limit that ended
    /// it, a check failed by a task it depends on, and the job's address
    /// where a check failed. Nothing of the revision changes between two of
    /// its runs, so each check a reported one leaves with no outcome counts
    /// toward the runs in a row, whatever it was left out for. A run that
    /// could not start is the pool's fault on its system, kept in the write
    /// that ends the run, and one that started ends that fault there; the
    /// job's own start does not, since the machine's setup follows it.
    #[allow(clippy::too_many_arguments)]
    pub fn end_read(
        &self,
        branch: &str,
        claim: &str,
        signed: &[SignedResult],
        left: &[NotRun],
        why: &str,
        unsigned: Unsigned,
        read: JobRead<'_>,
    ) -> Result<bool> {
        let _lock = self.seams.state.wait_lock(branch)?;
        let line = self.read_line(branch)?;
        let Some(base) = line.doc.base.clone() else {
            return Ok(false);
        };
        let rules = self.gate(branch, &base)?;
        let held = line
            .runs()
            .find(|(_, _, r)| r.holder() == Some(claim) && r.state.held())
            .and_then(|(id, _, r)| {
                let c = line.owner(id)?;
                let given = given_checks(&c, r, &rules);
                Some((c, given))
            });
        let Some((c, given)) = held else {
            return Ok(false);
        };
        if given.iter().any(|g| g.starts_with('#')) {
            self.seams.state.fetch_candidate(branch, &c.id)?;
        }
        let failed_by = read.report.map(|r| r.failed_by.as_slice());
        let reported = signed
            .iter()
            .map(|s| s.check.as_str())
            .chain(left.iter().map(|n| n.task.as_str()))
            .chain(failed_by.into_iter().flatten().map(|f| f.task.as_str()))
            .chain(read.report.into_iter().flat_map(|r| {
                let not_run = r.not_run.iter().map(|n| n.task.as_str());
                r.missing.iter().map(String::as_str).chain(not_run)
            }));
        let named = self.given_tasks(&base, &c.revision, &given, reported)?;
        let failing = named.failing(failed_by.unwrap_or_default());
        let of_run = |task: &str| named.holds(task) || failing.contains(task);
        // Those of the run's own checks, by which an asked run's end is told.
        let of_asked: Vec<&FailedBy> = failed_by
            .unwrap_or_default()
            .iter()
            .filter(|f| c.asked() && named.holds(&f.task))
            .collect();
        let signed: Vec<&SignedResult> = signed
            .iter()
            .filter(|s| of_run(&s.check) || (failed_by.is_none() && s.outcome == Outcome::Fail))
            .collect();
        let left: Vec<&NotRun> = left.iter().filter(|n| of_run(&n.task)).collect();
        let report = read.report.cloned().map(|mut r| {
            r.missing.retain(|t| named.holds(t));
            r.not_run.retain(|n| of_run(&n.task));
            r.failed_by.retain(|f| named.holds(&f.task));
            r
        });
        let unsigned = match unsigned {
            Unsigned::PlannedNone if !self.may_plan_none(&base)? => Unsigned::Uncounted,
            other => other,
        };
        let pool = start_failures::pool_of(claim);
        let unstarted = match read.start {
            JobStart::Failed(failed) => Some(StartFailed {
                step: failed.step.clone(),
                words: capped(&failed.words),
            }),
            JobStart::Unsaid | JobStart::Started => None,
        };
        let job = JobEnd {
            claim: claim.into(),
            signed: signed.into_iter().cloned().collect(),
            left: left.into_iter().cloned().collect(),
            why: why.into(),
            unsigned,
            unstarted: unstarted.clone(),
            started: read.start == JobStart::Started,
            report,
            failed_by: of_asked.into_iter().cloned().collect(),
            at: read.at.map(str::to_string),
            signature: read.signature.cloned(),
            files_pushed: read.files_pushed,
        };
        let (ended, begun) = self.update(branch, |l| {
            let held = l
                .runs()
                .find(|(_, _, r)| r.holder() == Some(claim) && r.state.held())
                .map(|(id, i, _)| run_ref(id, i));
            let Some(run) = held else {
                return Ok((false, false));
            };
            let end = End {
                run,
                hold: Hold::Held(claim.into()),
                rules: rules.clone(),
                left: false,
                how: How::Job(Box::new(job.clone())),
            };
            let now = self.now();
            let (changes, begun) = self.end_in(l, &now, end)?;
            Ok((!changes.is_empty(), begun))
        })?;
        if let (true, Some(pool), Some(failed)) = (begun, &pool, &unstarted) {
            warn_unstarted(branch, pool, failed);
        }
        Ok(ended)
    }

    /// Start a run of `head`, a pull request's head onto `branch`, as
    /// `sluice-pr`'s run job runs it in the pool `pool`, under no claim:
    /// its checkout at the head, the branch's gate, tests and limits read
    /// at the branch's current revision, on `system` where one is named.
    /// It holds only the gate's required checks that may run in `pool` and
    /// that the gate asks of `system` ([`Rules::asks_of`]), and costs
    /// theirs; the rest run on a combination of the branch, as any check
    /// does (`a-policy-lists-where-a-check-may-run@840893b4924b`,
    /// `a-pass-on-one-system-never-stands-for-another@d3e870c68add`).
    /// Nothing is written: a head's run is no combination's, and counts for
    /// no merge (`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`). A checkout that
    /// cannot be made is [`Started::Unmade`], and a start that fails is
    /// [`Started::NotRun`], and keeps no fault of the pool's. A gate that
    /// has no check for `pool` on `system` is [`Started::NothingAsked`].
    pub fn start_head(
        &self,
        branch: &str,
        head: &Rev,
        system: Option<&str>,
        pool: &str,
    ) -> Result<Started> {
        let base = self
            .seams
            .branch
            .fetch(branch)?
            .ok_or_else(|| anyhow!("no branch {branch}"))?;
        let policy = self
            .policy_at(&base)?
            .ok_or_else(|| anyhow!("{branch}'s revision {base} has no {POLICY_PATH}"))?;
        let rules = self.gate(branch, &base)?;
        let required: Vec<String> = rules
            .require
            .iter()
            .filter(|c| {
                rules.may_run_in_pool(std::slice::from_ref(*c), pool) && rules.asks_of(c, system)
            })
            .cloned()
            .collect();
        if required.is_empty() {
            let on = system.map(|s| format!(" on {s}")).unwrap_or_default();
            return Ok(Started::NothingAsked(format!(
                "{branch} asks nothing of the pool {pool}{on}"
            )));
        }
        let cost = rules.cost_of(&required);
        let Some(part) = self.seams.tests.hold(RunKind::Queue, branch, &cost)? else {
            return Ok(Started::AtBound);
        };
        let name = head_place(head);
        let place = match self
            .seams
            .checkout
            .materialize(&name, head, &policy.checkout)
        {
            Ok(place) => place,
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => return Ok(Started::Unmade(could_not_start(&e))),
        };
        let request = RunRequest {
            place,
            revision: head.clone(),
            required,
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: rules.timeout,
            limits: policy.limits.clone(),
            tests: policy.tests.clone(),
            command: None,
            replay: true,
            listing: None,
            system: system.map(str::to_string),
            signed: false,
        };
        match self.seams.tests.start(&request, part) {
            Ok(run) => Ok(Started::Running(run)),
            Err(e) if e.downcast_ref::<AtBound>().is_some() => Ok(Started::AtBound),
            Err(e) if passes_through(&e) => Err(e),
            Err(e) => Ok(Started::NotRun {
                why: could_not_start(&e),
                failed: failed_step(&e),
            }),
        }
    }

    /// Start `given`, a claimed run, as its pool's job was given it: its
    /// checks, its revision and its base are the inputs', and no record is
    /// read or written
    /// (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
    /// The policy, the gate's limits and the tests are read at its base. The
    /// tree of a combination is held to the settings check first, but for
    /// the release rules, which the hosts judge; a revision that the branch
    /// holds already has landed, so nothing of it is checked. What it made of
    /// a run that did not start is released.
    pub fn start_given(&self, given: &GivenRun<'_>) -> Result<Started> {
        let GivenRun {
            branch,
            base,
            revision,
            ..
        } = *given;
        let policy = self
            .policy_at(base)?
            .ok_or_else(|| anyhow!("{branch}'s revision {base} has no {POLICY_PATH}"))?;
        let rules = self.gate(branch, base)?;
        let kind = policy.limits.executor.as_deref().unwrap_or("open");
        if !rules.satisfiable_by(kind) {
            bail!(
                "{branch}'s gate trusts {:?}, which no run of [executor] kind = {kind:?} satisfies",
                rules.trust
            );
        }
        let unmet = match self.seams.tests.unmet(&policy.limits) {
            Ok(why) => why,
            Err(e) => Some(format!("looking at the host failed: {e:#}")),
        };
        if let Some(why) = unmet {
            let failed = StartFailed {
                step: StartFailed::EXECUTOR.into(),
                words: why.clone(),
            };
            return Ok(Started::NotRun { why, failed });
        }
        let cost = rules.cost_of(given.checks);
        let Some(part) = self.seams.tests.hold(RunKind::Queue, branch, &cost)? else {
            return Ok(Started::AtBound);
        };
        let name = given_place(given.claim);
        let made = (|| -> Result<std::result::Result<_, Vec<SettingsRefusal>>> {
            if let (Some(id), false) = (given.combination, self.seams.branch.holds(revision)?) {
                self.seams.state.fetch_candidate(branch, id)?;
            }
            let settings = match given.combination {
                None => None,
                Some(_) => {
                    let read = self.settings_at(branch, revision, Some(base), None)?;
                    match read.past_rules(self.policy_at(revision)?) {
                        SettingsRead::Refused(why) => return Ok(Err(why)),
                        SettingsRead::Read(settings) => Some(settings),
                    }
                }
            };
            let place = self
                .seams
                .checkout
                .materialize(&name, revision, &policy.checkout)?;
            Ok(Ok((place, settings)))
        })();
        let (place, settings) = match made {
            Ok(Ok(made)) => made,
            Ok(Err(why)) => return Ok(Started::Refused(why)),
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.release_given(&name);
                return Ok(Started::Unmade(could_not_start(&e)));
            }
        };
        let request = RunRequest {
            place,
            revision: revision.clone(),
            required: given.checks.to_vec(),
            since: given.since.cloned(),
            always: given.always.to_vec(),
            beyond: Vec::new(),
            limit: rules.timeout,
            limits: policy.limits.clone(),
            tests: policy.tests.clone(),
            command: None,
            // The cache supplies outputs; a replay counts only through a
            // trusted pass recorded for its key
            // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
            replay: !given.no_replay,
            listing: settings.as_ref().and_then(|s| s.listing()),
            system: given.system.map(str::to_string),
            signed: rules.signed,
        };
        let e = match self.seams.tests.start(&request, part) {
            Ok(run) => return Ok(Started::Running(run)),
            Err(e) => e,
        };
        self.release_given(&name);
        if e.downcast_ref::<AtBound>().is_some() {
            return Ok(Started::AtBound);
        }
        if passes_through(&e) {
            return Err(e);
        }
        if let (Some(settings), Some(refused)) = (&settings, sluice_seams::settings_refused(&e)) {
            return Ok(Started::Refused(settings.refusals(refused)));
        }
        Ok(Started::NotRun {
            why: could_not_start(&e),
            failed: failed_step(&e),
        })
    }

    /// Release the place `name` of a pool's job whose run did not start. A
    /// release that fails is said, and decides nothing: the job's machine
    /// goes with it.
    fn release_given(&self, name: &str) {
        if let Err(e) = self.seams.checkout.release(name) {
            warn!("the checkout {name} was not released: {e:#}");
        }
    }

    /// What starting `branch`'s claimed runs reads of it, once: `None`
    /// where its records hold no revision yet. A gate no run of its
    /// executor can satisfy starts nothing.
    fn start_from(&self, branch: &str, line: &Line) -> Result<Option<StartFrom>> {
        let Some(base) = line.doc.base.clone() else {
            return Ok(None);
        };
        let policy = self
            .policy_at(&base)?
            .ok_or_else(|| anyhow!("{branch}'s revision {base} has no {POLICY_PATH}"))?;
        let rules = self.gate(branch, &base)?;
        let kind = policy.limits.executor.as_deref().unwrap_or("open");
        if !rules.satisfiable_by(kind) {
            bail!(
                "{branch}'s gate trusts {:?}, which no run of [executor] kind = {kind:?} satisfies",
                rules.trust
            );
        }
        Ok(Some(StartFrom {
            claim: None,
            traces: line
                .subs
                .values()
                .filter_map(|s| Some((s.id, s.trace.clone()?)))
                .collect(),
            verified: line.doc.verified,
            base,
            policy,
            rules,
        }))
    }

    /// Start run `i` of candidate `c`, decided into its place. The host is
    /// read first where `unmet` has not been this round; where it cannot
    /// meet what the run needs, no checkout is made and each check is not
    /// run with the reason, the executor's own report. Then the checkout,
    /// at the combination, fetched by its own ref first where this host
    /// lacks it, however the run's claim reached the host; a checkout that
    /// cannot be made is a run that never began, open again with no outcome
    /// and counting toward nothing. Then the tests' start; a start refused
    /// at the bound is open again, counting toward nothing, and any other
    /// start that fails, a remote's unanswered read aside, leaves each
    /// check not run with the error's words. A host that cannot meet what
    /// the run needs, and a start that fails, are a run whose gate never
    /// started: the queue's own fault, kept for the host with the step that
    /// failed, blaming nobody and counting toward nothing
    /// ([`Sluice::not_started`]). The run starts in `part`, its room in the
    /// host's bound; a part not started is dropped, its room given back at
    /// once.
    #[allow(clippy::too_many_arguments)]
    fn start_run(
        &self,
        branch: &str,
        from: &StartFrom,
        c: &RunOwner,
        i: usize,
        unmet: &Unmet,
        part: Part,
        releases: &mut Releases,
    ) -> Result<Started> {
        let r = &c.runs[i];
        let kind = from.policy.limits.executor.as_deref().unwrap_or("open");
        let span = info_span!(
            "sluice.start",
            sluice.branch = branch,
            sluice.candidate = %c.revision,
            sluice.submissions = ?c.submissions,
            sluice.executor = kind,
            sluice.system = r.system.as_deref().unwrap_or(""),
        )
        .entered();
        link_kept(&span, &c.submissions, |id| from.traces.get(&id).cloned());
        let name = r.place.clone().expect("a starting run has a place");
        let checks = given_checks(c, r, &from.rules);
        if !self.meets(unmet) {
            let why = unmet.found().unwrap_or_default().to_string();
            let report = unstarted(&checks, kind, why.clone());
            let failed = StartFailed {
                step: StartFailed::EXECUTOR.into(),
                words: why.clone(),
            };
            self.not_started(branch, from, c, i, &name, &report, &failed, releases)?;
            return Ok(Started::NotRun { why, failed });
        }
        // A run of the gate, a candidate's first or a follow-up given every
        // check, runs the checks its combination affects since the branch's
        // revision (`a-run-runs-the-checks-its-candidate-affects`). A
        // follow-up that holds checks of its own holds those the run it
        // follows left undecided, which that run's reading chose: it runs
        // each of them and reads no change again, since the branch may have
        // moved under its candidate since.
        // An asked run reads no change at all, and a candidate whose runs
        // run every check they hold gives no revision to narrow them by.
        let gate = r.follows.is_none() || r.checks.is_empty();
        let since = (gate && from.verified && !c.every_check)
            .then(|| c.on.clone())
            .flatten()
            .filter(|on| *on == from.base);
        let reading = (&from.rules, &from.policy.tests);
        let (since, always) = self.with_always(c, r, since, reading);
        // A combination's own settings first, which say what its tree's list
        // of tasks must give; one whose settings cannot be read, which a
        // round reads before it opens a run, makes no checkout. An asked
        // run's revision has landed, so nothing of it is checked.
        let made = self
            .fetch_lacking(branch, c)
            .and_then(|()| match c.asked() {
                true => Ok(None),
                false => {
                    let read = self.settings_at(branch, &c.revision, Some(&from.base), None)?;
                    // A pool's job: the hosts judge the release rules.
                    Ok(Some(match from.claim {
                        Some(_) => read.past_rules(self.policy_at(&c.revision)?),
                        None => read,
                    }))
                }
            })
            .and_then(|settings| {
                let settings = match settings {
                    Some(SettingsRead::Refused(why)) => return Ok(Err(why)),
                    Some(SettingsRead::Read(settings)) => Some(settings),
                    None => None,
                };
                let to = &from.policy.checkout;
                let place = self.seams.checkout.materialize(&name, &c.revision, to)?;
                Ok(Ok((place, settings)))
            });
        let (place, settings) = match made {
            Ok(Ok(made)) => made,
            Ok(Err(why)) => {
                self.refused_run(branch, &from.rules, c, i, &name, &why, releases)?;
                return Ok(Started::Refused(why));
            }
            // A remote that could not answer says nothing of the run; the
            // round is refused as any such read.
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                let why = could_not_start(&e);
                let report = unstarted(&checks, kind, why.clone());
                self.unmade(branch, from, c, i, &name, &report, releases)?;
                return Ok(Started::Unmade(why));
            }
        };
        let started = self.seams.tests.start(
            &RunRequest {
                place,
                revision: c.revision.clone(),
                required: checks.clone(),
                since,
                always,
                beyond: Vec::new(),
                limit: from.rules.timeout,
                limits: from.policy.limits.clone(),
                tests: from.policy.tests.clone(),
                command: None,
                // The cache supplies outputs; a replay counts only through a
                // trusted pass recorded for its key
                // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
                replay: !r.no_replay,
                listing: settings.as_ref().and_then(|s| s.listing()),
                system: r.system.clone(),
                signed: from.rules.signed,
            },
            part,
        );
        let e = match started {
            Ok(run) => {
                // Written running from the run's own start, as the
                // supervisor's files give it.
                let since = match self.seams.tests.found(&name)? {
                    Some(found) => found.since,
                    None => self.now(),
                };
                let claim = from.claim.as_deref();
                self.write_running(branch, &c.id, i, claim, &run, &since)?;
                return Ok(Started::Running(run));
            }
            // Refused before anything of it ran: no run, no outcome, its
            // end written before its checkout is released.
            Err(e) if e.downcast_ref::<AtBound>().is_some() => {
                self.reopen_made(branch, from, &c.id, i, &name, releases)?;
                return Ok(Started::AtBound);
            }
            // A remote that could not answer says nothing of the run; the
            // round is refused as any such read.
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => e,
        };
        if let (Some(settings), Some(refused)) = (&settings, sluice_seams::settings_refused(&e)) {
            let why = settings.refusals(refused);
            self.refused_run(branch, &from.rules, c, i, &name, &why, releases)?;
            return Ok(Started::Refused(why));
        }
        let why = could_not_start(&e);
        let report = unstarted(&checks, kind, why.clone());
        let failed = failed_step(&e);
        self.not_started(branch, from, c, i, &name, &report, &failed, releases)?;
        Ok(Started::NotRun { why, failed })
    }

    /// Run `i` of candidate `cand`, written running under `run` from its own
    /// start `since`; nothing where it is no longer claimed under `claim`, a
    /// pool's job's, or this instance's own where it is `None`.
    #[allow(clippy::too_many_arguments)]
    fn write_running(
        &self,
        branch: &str,
        cand: &str,
        i: usize,
        claim: Option<&str>,
        run: &RunHandle,
        since: &str,
    ) -> Result<()> {
        let started = runs::Started {
            run: run_ref(cand, i),
            // Only under the claim the act is made under.
            hold: Hold::Claimed(claim.unwrap_or(&self.peer.name).into()),
            handle: Some(run.clone()),
            since: since.into(),
        };
        self.update(branch, |l| {
            self.settle(l, &self.now(), Request::Started(started.clone()))
                .or_waits()?;
            Ok(())
        })
    }

    /// Run `i` of candidate `cand`, ended with its checkout `place`
    /// released, written closed and logged; nothing where it is not ended
    /// so. Its checkout leaves the branch's places to release.
    fn write_closed(&self, branch: &str, cand: &str, i: usize, place: Option<&str>) -> Result<()> {
        self.update(branch, |l| self.close(l, cand, i, place, &self.now()))
    }

    /// [`Sluice::write_closed`]'s change of `l`, at `now`.
    fn close(
        &self,
        l: &mut Line,
        cand: &str,
        i: usize,
        place: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let close = runs::Close {
            run: run_ref(cand, i),
            place: place.map(str::to_string),
        };
        self.settle(l, now, Request::Close(close)).or_waits()?;
        Ok(())
    }

    /// Run `i` of candidate `c`, decided into `place`, whose tests could not
    /// be started, read as `report`, a run whose every check was not run,
    /// at the step `failed` names with its words. Its gate never started:
    /// as a run whose checkout could not be made, it has no outcome, counts
    /// toward no runs in a row and blames nobody, and its follow-up is open
    /// for any host, its record saying why until its next run has a result.
    /// It is the queue's own fault, kept for this host and the run's system
    /// with the step and its words until the host starts a run of the
    /// branch, and the operator is told as the host's failure begins. The
    /// host waits before it tries the branch on that system again
    /// (`a-run-whose-gate-never-started-blames-no-one`). Its checkout,
    /// where one was made, is released only once that end is written, as a
    /// run refused at the bound has its released ([`Sluice::release_ended`]).
    #[allow(clippy::too_many_arguments)]
    fn not_started(
        &self,
        branch: &str,
        from: &StartFrom,
        c: &RunOwner,
        i: usize,
        place: &str,
        report: &RunReport,
        failed: &StartFailed,
        releases: &mut Releases,
    ) -> Result<()> {
        let host = &self.peer.name;
        let how = How::NotStarted {
            host: host.clone(),
            failed: failed.clone(),
            not_run: report.not_run.clone(),
        };
        if self.end_placed(branch, &from.rules, &c.id, i, place, how, releases)? {
            warn_unstarted(branch, host, failed);
        }
        Ok(())
    }

    /// Candidate `c`'s combination, fetched by its own ref where this host
    /// lacks it, so its place is made at it however the run's claim reached
    /// the host: a round's claim after its fetch of every candidate, the
    /// lead's own start, or a pool's job.
    fn fetch_lacking(&self, branch: &str, c: &RunOwner) -> Result<()> {
        if self.seams.branch.holds(&c.revision)? {
            return Ok(());
        }
        self.seams.state.fetch_candidate(branch, &c.id)
    }

    /// Run `i` of candidate `c`, decided into `place`, whose place could
    /// not be made, `report` naming each check with why. The run never
    /// began: it has no outcome, counts toward no runs in a row and blames
    /// no one, and its follow-up is open for any host, its record saying
    /// why until its next run has a result. Whatever of the place was made
    /// is released once the run's end is written.
    #[allow(clippy::too_many_arguments)]
    fn unmade(
        &self,
        branch: &str,
        from: &StartFrom,
        c: &RunOwner,
        i: usize,
        place: &str,
        report: &RunReport,
        releases: &mut Releases,
    ) -> Result<()> {
        let how = How::Unmade(report.not_run.clone());
        self.end_placed(branch, &from.rules, &c.id, i, place, how, releases)?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // 2. Decide
    // -----------------------------------------------------------------------

    /// Everything a round decides, written in one write.
    ///
    /// It decides on the branch and its records as the host holds them.
    /// Before it writes a combination whose revision the records lack, or
    /// a landing, through the chain or beside it, a round that has not
    /// asked yet asks the branch's remote. Where the ask brought a revision
    /// or records other than those it decided on, it writes nothing and
    /// returns [`Decided::Again`], to decide again as having asked. Where
    /// the ask fails, it writes only the lead's `kept` where that is due,
    /// and fails with the ask's error
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
    ///
    /// Where `may_land` withholds a submission of the landing it chose, it
    /// writes nothing and returns [`Decided::Again`], to decide again without
    /// that one and the rest of its act, or [`Decided::Unapproved`] where
    /// nothing else is queued.
    ///
    /// Where the round's release step has run, in `releases`, and this
    /// decision leaves a checkout for the next, it claims no run for this
    /// host (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    fn decide(
        &self,
        branch: &str,
        asks: &mut Asks,
        releases: &Releases,
        may_land: MayLand<'_>,
    ) -> Result<Decided> {
        let mut line = self.read_line(branch)?;
        let now = self.now();
        // The branch's revision as the host holds it, read once a round.
        let read = self.seams.branch.held(branch)?;
        // A manual branch's gate counts the approvals of its queued heads at
        // each round, once its records and gate are read and before anything
        // is dropped or any run read. A read that fails holds the round:
        // nothing is started, dropped, landed or written, and the next round
        // reads them again; it holds no other branch
        // (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
        // `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`). A
        // gate that cannot be read is refused below, as any round refuses it.
        let mut awaiting: BTreeSet<u64> =
            match read.as_ref().map(|tip| self.rules_in_force(branch, tip)) {
                Some(Ok(Some(rules))) => match crate::approvals::awaiting_approval(
                    &rules,
                    line.subs.values(),
                    self.seams.approvals,
                ) {
                    Ok(awaiting) => awaiting.into_keys().collect(),
                    Err(why) => {
                        warn!(
                            sluice.branch = branch,
                            "the approvals could not be read; nothing is started, dropped or \
                         landed on {branch}: {why}"
                        );
                        return Ok(Decided::Unapproved);
                    }
                },
                _ => BTreeSet::new(),
            };
        // What may not land now sits out as what waits for an approval does,
        // so the others are formed, tested and landed without it. Where
        // nothing else is queued, its combinations and their passes stand.
        let queued: Vec<&Submission> = line.subs.values().filter(|s| !s.state.is_out()).collect();
        // The rest of its act sits out with it: tested without it, one that
        // needs it would be blamed for what the forge did not say
        // (`a-group-act-takes-every-pull-request-of-it-or-none@bcb40f0d6751`).
        let acts: BTreeMap<u64, u64> = queued.iter().filter_map(|s| Some((s.id, s.act?))).collect();
        let with_their_acts = |sitting: &mut BTreeSet<u64>| {
            let sat: BTreeSet<u64> = sitting
                .iter()
                .filter_map(|id| acts.get(id).copied())
                .collect();
            let rest = acts.iter().filter(|(_, act)| sat.contains(act));
            sitting.extend(rest.map(|(id, _)| *id));
        };
        let mut sitting = may_land.sitting_out(&queued);
        let queued: BTreeSet<u64> = queued.iter().map(|s| s.id).collect();
        sitting.extend(&asks.withheld);
        with_their_acts(&mut sitting);
        let others = |awaiting: &BTreeSet<u64>, sitting: &BTreeSet<u64>| {
            let sits = |id: &u64| awaiting.contains(id) || sitting.contains(id);
            queued.iter().any(|id| !sits(id))
        };
        if others(&awaiting, &sitting) {
            awaiting.extend(&sitting);
        }
        // The combinations the records hold, against which a write that
        // forms one is told.
        let held: BTreeSet<Rev> = line
            .doc
            .candidates
            .iter()
            .map(|c| c.revision.clone())
            .collect();
        // Before any run is read, and before a round that holds the branch
        // returns; a landing the forge refused goes once one of its
        // submissions has left.
        // A hold that this round first tells of is said in the host's log.
        let told = |line: &Line| {
            let hold = line.doc.key_held.as_ref().filter(|h| !h.told.is_empty());
            hold.map(|h| (h.check.clone(), h.since.clone()))
        };
        let told_before = told(&line);
        self.drop_withdrawn(&mut line, &awaiting, &now)?;
        if let Some(landing) = &line.doc.landing {
            // The next push waits after pushes that had no answer, and the
            // landing's end where the store refused it.
            let waits = line.own.unanswered.is_some() || !line.own.refused.is_empty();
            if landing.refused.is_none() && !waits {
                bail!("{branch} has a landing left unfinished");
            }
            // While the forge's refusal of the branch's landing stands,
            // nothing is formed, started or landed on the branch, and the
            // submissions behind the landing wait.
            return Ok(match self.write(&line)? {
                Written::Written(_) => Decided::Refused,
                Written::Refused => Decided::Contended,
            });
        }
        let Some(tip) = read else {
            // What is owed of its work is told all the same.
            if !self.has_open(&line) && line.doc.base.is_some() {
                return Ok(Decided::Gone);
            }
            bail!("{branch} does not exist");
        };
        // A read lacking the landing the branch must contain is a branch
        // whose reading and records disagree, and nothing is formed on it.
        let holds_last = match &line.doc.landed {
            Some(landed) if *landed != tip => self.seams.branch.contains(&tip, landed)?,
            _ => true,
        };
        let read = landing::BranchRead {
            tip: tip.clone(),
            holds_last,
        };
        self.settle(&mut line, &now, Request::BranchRead(read))
            .or_waits()?;
        if !holds_last {
            return Ok(match self.write(&line)? {
                Written::Written(_) => Decided::Held,
                Written::Refused => Decided::Contended,
            });
        }
        // The copy follows the landing this read holds, recorded in this
        // round's write when it is left behind.
        if let Some(landed) = line.doc.landed.clone() {
            let levelled = self.level_copy(branch, &landed)?;
            self.note_copy(&mut line, &landed, &levelled, &now)?;
        }
        let rules = self.gate(branch, &tip)?;
        // The base the branch follows, whose takes it forms and lands with
        // no ask (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
        let follows = crate::takes::followed(&line.doc, Some(&rules));
        // A take its base holds already is withdrawn, and the takes wait
        // while the branch's own work is in its base's queue.
        let takes_wait = match follows.as_deref() {
            Some(base) => {
                self.withdraw_held_takes(&mut line, &tip, base, &now)?;
                self.takes_wait(branch, base)
            }
            None => false,
        };
        let waiting_takes: BTreeSet<u64> = match follows.as_deref() {
            Some(base) if takes_wait => crate::takes::open_takes(&line, base)
                .into_iter()
                .map(|t| t.id)
                .collect(),
            _ => BTreeSet::new(),
        };
        self.weigh_holds(&mut line, &rules, &tip, &now)?;
        let home = self.home_system(&tip)?;
        let listed = self.key_listed(branch, &tip, &rules)?;
        let unmet = Unmet::of(self.policy_at(&tip)?.map(|p| p.limits).unwrap_or_default());
        // The room held for each run marked starting, from this count to
        // its start; given back where the write fails.
        let mut parts = Parts::new();
        // Heads submitted from other hosts, fetched to be formed here, and a
        // candidate another lead formed, to be tested here: an act's ask,
        // made only where one is lacking here. The heads of submissions out
        // of the queue are removed.
        if self.lacks_any(
            line.subs
                .values()
                .filter(|s| !s.state.is_out())
                .map(|s| &s.head)
                .chain(line.doc.candidates.iter().map(|c| &c.revision)),
        )? {
            self.seams.state.fetch_work(branch)?;
        }
        let queued: BTreeSet<&Rev> = line
            .subs
            .values()
            .filter(|s| !s.state.is_out())
            .map(|s| &s.head)
            .collect();
        let gone: BTreeSet<Rev> = line
            .subs
            .values()
            .filter(|s| s.state.is_out() && !queued.contains(&s.head))
            .map(|s| s.head.clone())
            .collect();
        for head in &gone {
            self.drop_head(branch, head)?;
        }
        self.poll(
            &mut line,
            &rules,
            &unmet,
            home.as_deref(),
            listed,
            !asks.refused,
            &now,
        )?;
        // Work the branch already holds, landed by a landing this queue did
        // not make, is landed there; nothing is formed of it.
        self.land_found(&mut line, &tip, &now)?;
        // Work no required check reads lands beside the chain, before
        // anything is formed; a round that lands so does nothing else, and
        // the next forms on the revision it made.
        let beside = info_span!("sluice.beside").in_scope(|| {
            let gate = self.gate_at(&line, &rules, home.as_deref())?;
            self.choose_beside(&mut line, gate, &awaiting, &waiting_takes, &now)
        })?;
        if !beside {
            let arranged = |line: &mut Line| {
                let home = home.as_deref();
                self.arrange(line, &rules, home, &awaiting, takes_wait, &now)
            };
            let mut chain = arranged(&mut line)?;
            // A pass read unsigned is read failed: its entry is blamed and
            // the chain formed again without it, in this round.
            // So is a candidate whose tree fails the settings check, read
            // here before any run of it opens.
            let mut waits = BTreeSet::new();
            let gate = self.gate_at(&line, &rules, home.as_deref())?;
            let chose = loop {
                match self.choose_landing(&mut line, &gate, &chain, &now)? {
                    Chose::Unsigned => chain = arranged(&mut line)?,
                    Chose::Nothing => {
                        let open = to_open(&line, &rules, &chain);
                        if !self.read_opening(&mut line, &gate, &open, &mut waits, &now)? {
                            break Chose::Nothing;
                        }
                        chain = arranged(&mut line)?;
                    }
                    Chose::Landing => break Chose::Landing,
                }
            };
            if chose == Chose::Nothing {
                let barred = releases.ending || releases.ran && self.untried(&line, releases)?;
                parts = self.choose_starts(
                    &mut line,
                    &rules,
                    home.as_deref(),
                    listed,
                    &unmet,
                    &chain,
                    &waits,
                    barred,
                    &now,
                )?;
                self.spare_nowhere(&mut line, &rules, &chain, &now)?;
                let open = chain
                    .iter()
                    .filter_map(|id| line.candidate(id))
                    .filter(|c| c.state.under_test())
                    .map(RunOwner::from)
                    .flat_map(unclaimed)
                    .collect();
                self.launch_on_pools(
                    &mut line,
                    &rules,
                    home.as_deref(),
                    listed,
                    &unmet,
                    open,
                    &now,
                )?;
                self.note_declined(&mut line, &rules, home.as_deref(), listed, &unmet, &now)?;
            }
        }
        // The first told of a hold say it to the branch's operator too.
        let hold_said = match told(&line) {
            now if now.is_some() && now != told_before => {
                said_of_hold(&line, &self.peer.repository)
            }
            _ => None,
        };
        // A combination under test with a run still open is pushed once
        // another host that may take it shows a sign of life, before the
        // write that keeps the run open to its claim.
        let testing = line.doc.candidates.iter().filter(|c| c.state.under_test());
        for c in testing.cloned().collect::<Vec<_>>() {
            if let Err(e) = self.offer(branch, &c, &rules, &now) {
                let gate = self.gate_at(&line, &rules, home.as_deref())?;
                self.sent_back_or(&mut line, &gate, &c.id, e, &now)?;
            }
        }
        self.keep_tasks(&line)?;
        // A write that forms or lands is an act: the remote asked first,
        // and the round decided again where the ask moved what it read. A
        // combination or a landing of takes alone is none: the base's
        // landing is the host's own, and the branch is formed on as the
        // host holds it, its push leased on that revision
        // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
        // `a-host-fetches-only-for-an-act-even-under-load@19964faff924`).
        let takes_alone = |ids: &[u64]| takes_alone(&line, follows.as_deref(), ids);
        let acts = line
            .doc
            .landing
            .as_ref()
            .is_some_and(|l| !takes_alone(&l.ids))
            || line
                .doc
                .candidates
                .iter()
                .any(|c| !held.contains(&c.revision) && !takes_alone(&c.submissions));
        if acts && !asks.asked {
            self.seams.branch.ask(branch)?;
            asks.asked = true;
            let version = self.state_read(branch)?.version;
            if self.seams.branch.held(branch)?.as_ref() != Some(&tip) || version != line.version {
                info!(
                    sluice.branch = branch,
                    "the ask moved what the round read; it decides again"
                );
                return Ok(Decided::Again);
            }
        }
        // Asked last, right before the landing is written. One that sits out
        // already is asked for by whoever withheld it, not again here.
        let lands = line.doc.landing.as_ref();
        if lands.is_some_and(|l| l.ids.iter().any(|id| sitting.contains(id))) {
            return Ok(Decided::Unapproved);
        }
        let withheld = self.withheld(&line, may_land);
        if !withheld.is_empty() {
            sitting.extend(&withheld);
            with_their_acts(&mut sitting);
            asks.withheld.extend(withheld);
            return Ok(match others(&awaiting, &sitting) {
                true => Decided::Again,
                false => Decided::Unapproved,
            });
        }
        asks.lands = line.doc.landing.as_ref().map(|l| l.to.clone());
        let queued = line.subs.values().filter(|s| !s.state.is_out()).count() as u64;
        let written = matches!(self.write(&line)?, Written::Written(_));
        if let Some(said) = hold_said.filter(|_| written) {
            self.seams.deliveries.say(&said);
        }
        if written {
            info!(
                gauge.sluice.queue.depth = queued,
                sluice.repository = self.peer.repository.as_str(),
                sluice.branch = branch
            );
            info!(
                gauge.sluice.window = line.window(rules.parallel) as u64,
                sluice.repository = self.peer.repository.as_str(),
                sluice.branch = branch
            );
        }
        Ok(if written {
            Decided::Written(unmet, parts)
        } else {
            Decided::Contended
        })
    }

    /// The branch's holds, weighed against its revision `tip`
    /// ([`holds::weigh`]): the held check's affected reading is asked where
    /// the branch moved, one that fails ending the hold, its entries formed
    /// again and read afresh; and the branch's own tree is read for what the
    /// hold on its gate names.
    ///
    /// [`holds::weigh`]: crate::machine::holds
    fn weigh_holds(&self, line: &mut Line, rules: &Rules, tip: &Rev, now: &str) -> Result<()> {
        let moved = line.doc.key_held.as_ref().filter(|h| h.at != *tip);
        let key_changed = match moved {
            None => false,
            Some(h) => {
                let reads = match self.policy_at(tip)? {
                    Some(policy) => self.seams.tests.reads(&Reading {
                        required: rules.require.clone(),
                        tests: policy.tests,
                        pairs: vec![(h.at.clone(), tip.clone())],
                        listing: None,
                    }),
                    None => Err(anyhow!("{tip} holds no policy")),
                };
                match reads {
                    Ok(reads) => reads.first().is_none_or(|r| match r {
                        Reads::Every => true,
                        Reads::Checks(c) => c.contains(&h.check),
                    }),
                    Err(e) => {
                        warn!(
                            sluice.branch = %line.branch,
                            "the affected reading failed; the hold on {} ends: {e:#}",
                            h.check
                        );
                        true
                    }
                }
            }
        };
        let weigh = holds::Weigh {
            at: tip.clone(),
            key_changed,
            gate: self.read_gate_hold(line, tip, now)?,
        };
        self.settle(line, now, Request::Weigh(weigh)).or_waits()?;
        Ok(())
    }

    /// Every submission in the queue, not landing and in no candidate
    /// formed on `base`, whose work `base` already holds, as another
    /// queue's landing or a hand's left it there, is landed as the commit
    /// that landed it, logged as found so
    /// (`a-landing-stands-once-the-branch-holds-its-work`); its outcome is
    /// delivered as any landing's, and nothing is formed, run or landed of
    /// it. Only the submissions a round is about to form are read,
    /// once each.
    fn land_found(&self, line: &mut Line, base: &Rev, now: &str) -> Result<()> {
        let mut landed = Vec::new();
        for (id, head) in landing::unformed(line, base) {
            if let Some(to) = self.seams.branch.landed_by(base, &head)? {
                landed.push((id, to));
            }
        }
        if landed.is_empty() {
            return Ok(());
        }
        let found = landing::FoundLanded {
            at: base.clone(),
            landed,
        };
        self.settle(line, now, Request::FoundLanded(found))
            .or_waits()?;
        Ok(())
    }

    /// Drop every combination under test that holds a withdrawn submission,
    /// whoever withdrew it, or one that `awaiting` names, whose head no
    /// approval the gate counts names this round, from `line` as read:
    /// obsolete, it is open to no claim, and the places of this host's runs
    /// of it not yet closed are listed to release, which ends each run
    /// before anything is started or claimed.
    /// None of its runs is read, finished or not. A combination whose
    /// entries ahead landed holds no withdrawn submission, and stands.
    /// Another host's run of it is that host's to end.
    fn drop_withdrawn(&self, line: &mut Line, awaiting: &BTreeSet<u64>, now: &str) -> Result<()> {
        let clear = landing::Clear {
            awaiting: awaiting.clone(),
        };
        let dropped = self.settle(line, now, Request::Clear(clear)).or_waits()?;
        for change in dropped.unwrap_or_default() {
            if let Change::CombinationDropped { combination, .. } = change {
                self.drop_combination(&line.branch, &combination)?;
            }
        }
        Ok(())
    }

    /// Keep the tasks of each run still under test, as its runner tells
    /// them, and drop those of every candidate no longer under test. What
    /// is kept is what the runner says now. Beside the records, read by no
    /// verdict: a runner that cannot say leaves what was kept, and fails
    /// no round.
    fn keep_tasks(&self, line: &Line) -> Result<()> {
        let state = &self.seams.state;
        let kept = state.progress(&line.branch)?;
        let mut testing = BTreeSet::new();
        for c in &line.doc.candidates {
            let going = c.runs.iter().filter(|r| r.state == RunState::Running);
            let mut going = going.filter(|r| self.mine(r));
            if going.try_fold(false, |any, r| anyhow::Ok(any || self.elsewhere(line, r)?))? {
                // The clone that has it keeps its tasks.
                testing.insert(c.id.clone());
                continue;
            }
            let runs: Vec<RunHandle> = c
                .runs
                .iter()
                .filter(|r| r.state == RunState::Running && self.mine(r))
                .filter_map(|r| self.handle(line, r).transpose())
                .collect::<Result<_>>()?;
            if !c.state.under_test() || runs.is_empty() {
                continue;
            }
            testing.insert(c.id.clone());
            let tasks = runs.iter().try_fold(Vec::new(), |mut all, run| {
                all.extend(self.seams.tests.tasks(run)?);
                anyhow::Ok(all)
            });
            match tasks {
                Ok(tasks) if kept.get(&c.id).map(Vec::as_slice).unwrap_or_default() == tasks => {}
                // A run started again on the candidate says nothing yet: the
                // tasks of the run before go.
                Ok(tasks) if tasks.is_empty() => state.put_progress(&line.branch, &c.id, None)?,
                Ok(tasks) => state.put_progress(&line.branch, &c.id, Some(&tasks))?,
                Err(e) => tracing::warn!(
                    sluice.branch = %line.branch,
                    sluice.candidate = %c.revision,
                    "reading a run's tasks failed: {e:#}"
                ),
            }
        }
        for id in kept.keys().filter(|id| !testing.contains(*id)) {
            state.put_progress(&line.branch, id, None)?;
        }
        Ok(())
    }

    /// Read every run that finished: record each check, pass and fail
    /// alike, before the verdict is read from the records
    /// (`every-check-run-is-recorded-before-the-verdict-is-read`). A
    /// candidate has its verdict once every run of it has one, over every
    /// check on every system its gate names.
    ///
    /// Where `lapses` is false, as in a round whose ask was refused, no
    /// claim of another host lapses: the round could not read its holder's
    /// newer sign of life
    /// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`).
    #[allow(clippy::too_many_arguments)]
    fn poll(
        &self,
        line: &mut Line,
        rules: &Rules,
        unmet: &Unmet,
        home: Option<&str>,
        listed: bool,
        lapses: bool,
        now: &str,
    ) -> Result<()> {
        let limits = &unmet.limits;
        let policy = match &line.doc.base {
            Some(base) if rules.signed => self.policy_at(base)?,
            _ => None,
        };
        let pools = policy.as_ref().map(|p| p.pools.clone());
        let pools = pools.unwrap_or_default();
        let gate = self.gate_at(line, rules, home)?;
        let waits = self.open_lacking_runs(line, &gate, now)?;
        let testing: Vec<RunOwner> = line.owners_at_work(false).collect();
        for c in testing {
            let polled = self.poll_runs(line, &c, rules, limits, &pools, home, lapses, now);
            // The end of a run of it waits, so it has no verdict yet.
            if polled.or_waits()?.is_none() {
                continue;
            }
            let lacking = line.owner(&c.id).map(|x| lacks_a_file(&x));
            if let Some(lacking) = lacking.filter(|l| !l.is_empty()) {
                let lacks = holds::Lacks {
                    combination: c.id.clone(),
                    lacking,
                };
                // Nobody is blamed for a file that the hold would name.
                let held = self.settle(line, now, Request::Lacks(lacks));
                if held.or_waits()?.is_none() {
                    continue;
                }
            }
            // An open run no live executor may take, by its system, by the
            // branch's signers or because each live host of it turned it
            // down for what it lacks, is read as not passed once the time
            // limit has gone since it opened; each of its checks says who
            // turned it down and why, where any did. A run a live executor
            // may take is under no limit while it waits: its limit counts
            // from its own running, as its executor holds it.
            // Each open run is marked by whether a live executor may take
            // it, so a status reads it waiting for room or for a host of its
            // system, from the records alone.
            let x = line.owner(&c.id).expect("a polled run's owner");
            let mut may_take = pools.clone();
            if let Some(policy) = &policy {
                let unusable = self.unusable_pools(&line.branch, policy, &x)?;
                may_take.retain(|p| !unusable.contains(&p.name));
            }
            let mut open = BTreeMap::new();
            for (n, r) in x.runs.iter().enumerate() {
                if r.state == RunState::Open {
                    let may = self.takeable(
                        &line.branch,
                        &x,
                        r,
                        home,
                        rules,
                        listed,
                        unmet,
                        &may_take,
                        now,
                    )?;
                    open.insert(n, may);
                }
            }
            let look = runs::Look {
                gate: gate.clone(),
                owner: c.id.clone(),
                takeable: open,
            };
            self.settle(line, now, Request::Look(look)).or_waits()?;
            let read = self.confirm_refusals(line, &c.id, &gate, now)?;
            if read && !waits.contains(&c.id) {
                self.judge(line, &c.id, &gate, now)?;
            }
        }
        Ok(())
    }

    /// Each run of `c` that a claim holds, read as it stands: another
    /// instance's written running or lapsed, this one's ended once its
    /// report is in. `limits` are the policy's, and `pools` its pools.
    #[allow(clippy::too_many_arguments)]
    fn poll_runs(
        &self,
        line: &mut Line,
        c: &RunOwner,
        rules: &Rules,
        limits: &Limits,
        pools: &[crate::policy::Pool],
        home: Option<&str>,
        lapses: bool,
        now: &str,
    ) -> Result<()> {
        let branch = &line.branch.clone();
        for (i, r) in c.runs.iter().enumerate() {
            if !self.mine(r) {
                // Another instance's claim lapses only once its own
                // holder has shown no sign of life for the bound, by
                // this instance's own observation
                // (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`);
                // its run ends with no outcome, naming the claim, closed
                // in the same write, and its holder releases its
                // checkout. Its follow-up holds its checks.
                let host = r
                    .holder()
                    .expect("another's run names its host")
                    .to_string();
                // A pool's job running is written running, from its run
                // job's own start.
                if r.state == RunState::Claimed {
                    let started =
                        self.job_started(branch, &host, pools, rules.remote.as_deref())?;
                    if let Some(since) = started {
                        let started = runs::Started {
                            run: run_ref(&c.id, i),
                            hold: Hold::Claimed(host),
                            handle: None,
                            since,
                        };
                        self.settle(line, now, Request::Started(started))?;
                        continue;
                    }
                }
                let claimed = r.claim.as_ref().map(|k| k.at.as_str());
                let lapse = match r.state.held() && (lapses || host.starts_with("pool/")) {
                    true => {
                        self.lapse(branch, &host, now, pools, rules.remote.as_deref(), claimed)?
                    }
                    false => None,
                };
                if let Some(Lapse::Unstarted(why)) = &lapse {
                    // As one whose start the pool refused.
                    let name = host.split('/').nth(1).unwrap_or_default();
                    let pool = start_failures::pool_name(name);
                    let failed = StartFailed {
                        step: StartFailed::DISPATCH.into(),
                        words: capped(why),
                    };
                    let not_run = lost(&given_checks(c, r, rules), &format!("{NOT_STARTED}{why}"));
                    let end = End {
                        run: run_ref(&c.id, i),
                        hold: Hold::Held(host),
                        rules: rules.clone(),
                        left: false,
                        how: How::NotStarted {
                            host: pool.clone(),
                            failed: failed.clone(),
                            not_run,
                        },
                    };
                    let (_, begun) = self.end_in(line, now, end)?;
                    if begun {
                        warn_unstarted(branch, &pool, &failed);
                    }
                    continue;
                }
                if let Some(Lapse::Gone(why)) = lapse {
                    // What it printed is on the host that held it: nothing
                    // of it is kept here.
                    let end = End {
                        run: run_ref(&c.id, i),
                        hold: Hold::Held(host),
                        rules: rules.clone(),
                        left: false,
                        how: How::Lapsed {
                            system: r.system.as_deref().or(home).map(str::to_string),
                            why,
                        },
                    };
                    self.end_in(line, now, end)?;
                }
                continue;
            }
            // A report is read only for a running run under this host's
            // own claim.
            if r.state != RunState::Running {
                continue;
            }
            let Some(run) = self.handle(line, r)? else {
                continue;
            };
            match self.seams.tests.progress(&run)? {
                Progress::Running => {}
                Progress::Lost => self.stop_run(line, c, i, &run, rules, home, now)?,
                Progress::Finished(report) => {
                    let report = self.after_run(&run, limits, report)?;
                    let base = line.doc.base.as_ref();
                    let report = self.of_given(base, c, i, rules, report)?;
                    self.finish_run(line, c, i, &run, report, rules, home, now)?;
                }
            }
        }
        Ok(())
    }

    /// Each candidate on the branch's revision, under test or passed, whose
    /// runs hold no result for a check on a system that `rules`, the gate
    /// in force there, requires, as a landing ahead of it that changed the
    /// gate leaves it, gets a run of each it lacks, open to the hosts and
    /// pools that may take it as any run of it is, and its verdict waits
    /// for them; one that passed is under test again
    /// (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).
    /// Each is a run of the gate, so on a revision no verdict covers it
    /// runs every check it holds, as [`Sluice::start_run`] starts it
    /// (`an-uncovered-revision-runs-every-required-check@77cc01a1885f`). A
    /// candidate whose runs hold every one, as the runs opened under that
    /// gate do, is left as it is, and so is one holding a submission out
    /// of the queue, which is formed no more. A check it drops with its
    /// task is asked of it no more; where that cannot be read this round,
    /// the candidate is under test, among those returned, and judged at a
    /// later one.
    fn open_lacking_runs(
        &self,
        line: &mut Line,
        gate: &Gate,
        now: &str,
    ) -> Result<BTreeSet<String>> {
        let mut waits = BTreeSet::new();
        for id in forming::lacking(line, gate) {
            let Some(rev) = line.candidate(&id).map(|c| c.revision.clone()) else {
                continue;
            };
            let dropped = match self.read_gate(line, &rev, &gate.rules, now)? {
                GateRead::Asked(none) => Some(none),
                GateRead::Refused(why) => match self.refuse(line, gate, &id, why, now)? {
                    true => continue,
                    false => None,
                },
                GateRead::Waits => None,
            };
            if dropped.is_none() {
                waits.insert(id.clone());
            }
            let open = forming::OpenLacking {
                gate: gate.clone(),
                combination: id,
                dropped,
            };
            // One that waits lands on no gate that it lacks a check of.
            let combination = open.combination.clone();
            let opened = self.settle(line, now, Request::OpenLacking(open));
            if opened.or_waits()?.is_none() {
                waits.insert(combination);
            }
        }
        Ok(waits)
    }

    /// The finished run `run` under `limits`, read with what became of the
    /// host during it and what its executor refused it. Where a check did
    /// not pass in a run its time limit did not end, the check seam is
    /// asked, once, as the report is first taken: first whether the host's
    /// system was switched during the run, whatever the policy asks of the
    /// host; then what the executor reports refusing the run; then, where
    /// the run asks for the container engine, whether the engine has gone.
    /// A switch, or an engine gone, gives the reason, and nothing after it
    /// is asked: every check that failed, was failed by a task it depends
    /// on or was left without a result has no outcome, with why, the tasks
    /// it was failed by none either, and a check that passed keeps its pass
    /// (`a-check-the-run-did-not-judge-has-no-outcome`). A refusal gives
    /// none: the fails stand, and the report says what was refused beside
    /// them (`a-fail-stands-whatever-the-sandbox-refused`). A report of
    /// what was refused that could not be read is kept on the report as
    /// before. A run whose checks all passed, or that its time limit ended,
    /// is never looked at, and a required check the runner keeps out of its
    /// CI mode stays missing.
    pub(crate) fn after_run(
        &self,
        run: &RunHandle,
        limits: &Limits,
        mut report: RunReport,
    ) -> Result<RunReport> {
        let unpassed = report.tasks.iter().any(|t| t.outcome == Outcome::Fail)
            || !report.failed_by.is_empty()
            || report.missing.iter().any(|m| !report.kept_out.contains(m));
        if report.timed_out || !unpassed {
            return Ok(report);
        }
        let reason = match self.seams.tests.switched(run)? {
            Some(why) => why,
            None => {
                match self.seams.tests.refused(run)? {
                    Refusals::Refused(words) => report.refused = Some(words),
                    Refusals::Unread(why) => report.refusals_unread = Some(why),
                    Refusals::None => {}
                }
                if !limits.docker {
                    return Ok(report);
                }
                let engine = Limits {
                    docker: true,
                    ..Limits::default()
                };
                match self.seams.tests.unmet(&engine)? {
                    Some(why) => format!("after the run, {why}"),
                    None => return Ok(report),
                }
            }
        };
        let (failed, passed) = std::mem::take(&mut report.tasks)
            .into_iter()
            .partition(|t| t.outcome == Outcome::Fail);
        let failed: Vec<sluice_seams::TaskResult> = failed;
        report.tasks = passed;
        let (kept_out, missing) = std::mem::take(&mut report.missing)
            .into_iter()
            .partition(|m| report.kept_out.contains(m));
        let missing: Vec<String> = missing;
        report.missing = kept_out;
        // A task a check was failed by has no outcome either, and is
        // recorded nowhere.
        report.dependencies.clear();
        let failed_by = std::mem::take(&mut report.failed_by);
        report.not_run.extend(
            failed
                .into_iter()
                .map(|t| t.task)
                .chain(failed_by.into_iter().map(|f| f.task))
                .chain(missing)
                .map(|task| NotRun {
                    task,
                    reason: reason.clone(),
                    key: None,
                    file: None,
                }),
        );
        Ok(report)
    }

    /// What run `run` of `c`, read failed, printed, kept while its place
    /// still holds it
    /// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`):
    /// one text, what each of `failed` that failed on its own printed of its
    /// own, each under its name, then the run's own output, under the
    /// candidate's id, with `-<system>` where it has more than one run, or
    /// `-<run>` for an asked one, whose revision may be asked of again. A
    /// check failed by a task it depends on never ran, and printed nothing.
    /// None is kept where the output was gone before it was read.
    /// Telemetry's `OUTPUT` event is one per task asked, with what it
    /// printed, its own or else the run's; the kept copy is the record. A flaky task's other run is pointed at, where
    /// the records name what it printed; one that cannot be read holds up no
    /// verdict.
    fn keep_output(
        &self,
        line: &Line,
        c: &RunOwner,
        run: &RunHandle,
        failed: &[FailedTask],
        report: Option<&RunReport>,
    ) -> Result<Kept> {
        let tasks: Vec<String> = failed
            .iter()
            .filter(|f| f.failed_by.is_empty())
            .map(|f| f.task.clone())
            .collect();
        let logs = self.seams.tests.logs(run, &tasks)?;
        let own = |task: &str| -> Option<&String> {
            let own = logs.tasks.iter().find(|l| l.task == task);
            own.map(|l| &l.text).or(logs.run.as_ref())
        };
        let printed = machine::Printed {
            run: logs.run.clone(),
            checks: (logs.tasks.iter())
                .map(|l| (l.task.clone(), l.text.clone()))
                .collect(),
            ..machine::Printed::default()
        };
        // Where the event that ends the run will have it kept.
        let digest = machine::output_digest(&printed);
        let kept = printed.located(&self.seams.state.outputs(), &digest);
        // The output, for telemetry to send as its level says.
        for task in &tasks {
            let text = own(task).cloned().unwrap_or_default();
            let replayed = report.is_some_and(|r| {
                r.tasks
                    .iter()
                    .any(|t| &t.task == task && matches!(t.source, Source::Replayed { .. }))
            });
            tracing::event!(
                target: OUTPUT,
                tracing::Level::INFO,
                sluice.branch = %line.branch,
                sluice.candidate = %c.revision,
                sluice.submissions = ?c.submissions,
                sluice.task = %task,
                sluice.kept = kept.of(task).unwrap_or_default().as_str(),
                sluice.bytes = text.len() as u64,
                sluice.replayed = replayed,
                "{}",
                text
            );
        }
        Ok(Kept {
            output: (!printed.nothing()).then_some(printed),
            other: self.other_logs(line, c, failed),
        })
    }

    /// Where the output of the other run that each flaky task of `failed`
    /// contradicts is kept.
    fn other_logs(
        &self,
        line: &Line,
        c: &RunOwner,
        failed: &[FailedTask],
    ) -> BTreeMap<String, String> {
        let mut logs = BTreeMap::new();
        for f in failed {
            let Some(k) = &f.flaky else {
                continue;
            };
            match self.kept_log(line, Some(&c.id), &f.task, &k.other) {
                Ok(log) => logs.extend(log.map(|log| (f.task.clone(), log))),
                Err(e) => warn!(
                    sluice.branch = %line.branch,
                    sluice.candidate = %c.revision,
                    "reading where a flaky task's other run is kept failed: {e:#}"
                ),
            }
        }
        logs
    }

    /// The handle of `run`, which this host started, as the supervisor's own
    /// files in its place name it: the branch's records name neither. One
    /// whose files are gone goes by its place, and reads as lost; none of one
    /// that another clone here has.
    fn handle(&self, line: &Line, run: &SystemRun) -> Result<Option<RunHandle>> {
        let Some(place) = &run.place else {
            return Ok(None);
        };
        if self.elsewhere(line, run)? {
            return Ok(None);
        }
        let found = self.seams.tests.found(place)?;
        Ok(Some(
            found.map_or_else(|| RunHandle(place.clone()), |f| f.run),
        ))
    }

    /// Run `i` of `c`, whose executor stopped before it reported, ended:
    /// what it printed until then is kept, where its checks are read failed
    /// for it, while its place still holds it.
    #[allow(clippy::too_many_arguments)]
    fn stop_run(
        &self,
        line: &mut Line,
        c: &RunOwner,
        i: usize,
        run: &RunHandle,
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let system = c.runs[i].system.as_deref().or(home);
        let end = |kept| End {
            run: run_ref(&c.id, i),
            hold: running(&c.runs[i]),
            rules: rules.clone(),
            left: true,
            how: How::Stopped {
                system: system.map(str::to_string),
                kept,
            },
        };
        let Some((failed, _)) = self.would_end(line, now, end(None))? else {
            return Ok(());
        };
        // The last of the runs in a row reads its checks failed.
        let last = line.owner_mut(&c.id).map(|x| *x.not_run_runs + 1);
        let kept = match last.is_some_and(|n| n >= NOT_RUN_BOUND) || !failed.is_empty() {
            true => Some(self.keep_output(line, c, run, &failed, None)?),
            false => None,
        };
        self.end_in(line, now, end(kept))?;
        Ok(())
    }

    /// The checks that `end` reads failed in `line`, with what the end says,
    /// nothing being written; `None` where it changes nothing.
    fn would_end(
        &self,
        line: &Line,
        now: &str,
        end: End,
    ) -> Result<Option<(Vec<FailedTask>, Ended)>> {
        let asked = self.asked(&line.branch, Request::End(Box::new(end)));
        let answer = match self.decide_at(&mut line.clone(), now, &asked) {
            Ok(answer) => answer,
            Err(refusal) => return not_its_own(&line.branch, &refusal),
        };
        Ok(answer.changes.into_iter().find_map(|change| match change {
            Change::RunEnded { failed, ended, .. } => Some((failed, *ended)),
            _ => None,
        }))
    }

    /// The repository's list as a branch with `rules` reads it: `Off` where
    /// its policy has no `[quarantine]` table, else the quarantined tests,
    /// or why the list could not be read, which lets each failure count.
    pub(crate) fn quarantine_list(&self, rules: &Rules) -> verdict::List {
        self.read_list(rules).0
    }

    /// [`Sluice::quarantine_list`] with the list's rows it read, none where
    /// it read none.
    fn read_list(&self, rules: &Rules) -> (verdict::List, Vec<sluice_seams::QuarantineRow>) {
        if !rules.quarantine {
            return (verdict::List::Off, Vec::new());
        }
        match self.seams.quarantine.list() {
            Ok(rows) => (verdict::List::of(&rows), rows),
            Err(e) => (verdict::List::Unread(format!("{e:#}")), Vec::new()),
        }
    }

    /// The list's gate: the `[quarantine]` table of the repository's
    /// default branch at its current revision, as this host holds it; `None`
    /// where the repository has no default branch, the branch or its policy
    /// cannot be read, or the policy has no table, so a test found flaky
    /// waits. With it, the default branch's name.
    pub(crate) fn list_gate(&self) -> (Option<crate::policy::QuarantineGate>, Option<String>) {
        let Some(default) = self.seams.quarantine.default_branch() else {
            return (None, None);
        };
        let gate = self
            .seams
            .branch
            .held(&default)
            .ok()
            .flatten()
            .and_then(|rev| self.policy_at(&rev).ok().flatten())
            .and_then(|p| p.quarantine);
        (gate, Some(default))
    }

    /// The gates of the repository's branches at `to`, which landed on the
    /// branch of `line`, its default branch, where they are others than at
    /// the landing before, or where sluice made none before. Whoever reads
    /// them decides nothing, so a policy that does not read holds up no
    /// landing.
    fn gates_changed(&self, line: &Line, to: &Rev) -> Option<Box<GatesChanged>> {
        if self.seams.quarantine.default_branch().as_ref() != Some(&line.branch) {
            return None;
        }
        let at = |rev: &Rev| Some(Gates::of(&self.policy_at(rev).ok()??));
        let gates = at(to)?;
        let before = line.doc.landed.as_ref().and_then(at);
        let changed = before.as_ref() != Some(&gates);
        changed.then(|| {
            Box::new(GatesChanged {
                revision: to.clone(),
                gates,
            })
        })
    }

    /// The tests that a run of `combination` found flaky go on the list, on a
    /// branch whose policy has a `[quarantine]` table, from the run's counted
    /// ran results and the list's `rows` read before the verdict. The host that
    /// leads the default branch then decides on it. A commit that fails is said
    /// on the host's log, naming the store, and the round goes on: the
    /// branch's records decide it, never the list.
    fn commit_to_list(
        &self,
        line: &Line,
        (combination, run): (&RunOwner, usize),
        rules: &Rules,
        rows: &[sluice_seams::QuarantineRow],
        ran: &[sluice_seams::TaskResult],
        now: &str,
    ) {
        if !rules.quarantine {
            return;
        }
        let list = self.seams.quarantine;
        let branch = line.branch.as_str();
        // The run's end is not written yet, so its claim is what it follows.
        let named = &line.doc.named;
        let claim = named.run_id(&run_ref(&combination.id, run));
        let claim = claim.and_then(|id| named.runs.get(id)?.claim.as_ref());
        let commit = |leads| crate::quarantine::Commit {
            branch,
            revision: combination.revision.as_str(),
            combination: &combination.id,
            leads,
            reads_list: true,
            rows,
            ran,
            now,
            cause: claim.map(|claim| claim.event.clone()),
        };
        let added = list.leads().and_then(|leads| {
            let events = crate::quarantine::found(&commit(leads));
            match events.is_empty() {
                true => Ok(()),
                false => list.add(&events),
            }
        });
        if let Err(e) = added {
            return self.seams.deliveries.say(&format!(
                "the list of quarantined tests of {} took nothing of {branch}'s \
                 combination {}: {e:#}",
                list.repository(),
                combination.id
            ));
        }
        self.decide_list();
    }

    /// What this host decides on the list, where it leads the default branch:
    /// from the list as the store has it, so from each request and each end of
    /// a run that stands. A list that is not read is decided at a later round.
    fn decide_list(&self) {
        let list = self.seams.quarantine;
        let Some(gate) = self.list_gate().0 else {
            return;
        };
        let (Ok(true), Ok(rows)) = (list.leads(), list.list()) else {
            return;
        };
        if rows.is_empty() {
            return;
        }
        let approvals = |entry: &str| -> Result<Vec<sluice_seams::Approval>> {
            self.seams.approvals.approvals(&list.drive()?, entry)
        };
        let repository = list.repository();
        // One by one, so that one that the store refuses holds up no other.
        let now = self.now();
        for event in crate::quarantine::decided(&repository, &gate, &rows, &approvals, &now) {
            if let Err(e) = list.add(&[event]) {
                self.seams.deliveries.say(&format!(
                    "the list of quarantined tests of {repository} took no decision: {e:#}"
                ));
            }
        }
    }

    /// The tasks that `given`, the checks a run of `combination` was given,
    /// name: each check by its name, and each task that a tag of them holds,
    /// read from the combination's own tree under the `[tests]` of the
    /// policy at `base`, never from the run's report. The tree is asked only
    /// where a tag is given and one of `reported` is no check by name.
    fn given_tasks<'a>(
        &self,
        base: &Rev,
        combination: &Rev,
        given: &[String],
        mut reported: impl Iterator<Item = &'a str>,
    ) -> Result<GivenTasks> {
        let mut named: BTreeSet<String> = given.iter().cloned().collect();
        let tags: Vec<String> = given
            .iter()
            .filter(|c| c.starts_with('#'))
            .cloned()
            .collect();
        // A run given no check by name runs every test the policy names.
        if given.is_empty() {
            return Ok(GivenTasks::Every);
        }
        if tags.is_empty() || reported.all(|t| named.contains(t)) {
            return Ok(GivenTasks::These(named));
        }
        let policy = self
            .policy_at(base)?
            .ok_or_else(|| anyhow!("{base} holds no policy"))?;
        let held = self
            .seams
            .tests
            .tasks_of(&TasksOf {
                required: tags,
                tests: policy.tests,
                at: combination.clone(),
                run_alone: false,
            })
            .with_context(|| format!("reading the tasks that {combination} tags"))?;
        for (tag, TasksHeld { tasks, .. }) in held {
            // A runner that cannot say which tasks a tag holds gives the tag
            // as its own one task: every task it reports is the tag's.
            if tasks.contains(&tag) {
                return Ok(GivenTasks::Every);
            }
            named.extend(tasks);
        }
        Ok(GivenTasks::These(named))
    }

    /// `report`, of run `i` of `c`, with each task left out that is neither
    /// a check the run was given nor one that failed such a check: a run's
    /// outcomes are of its own checks, and its follow-up holds no other
    /// (`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`). `base`
    /// is the branch's revision, whose policy names the tests.
    fn of_given(
        &self,
        base: Option<&Rev>,
        c: &RunOwner,
        i: usize,
        rules: &Rules,
        mut report: RunReport,
    ) -> Result<RunReport> {
        let Some(base) = base else {
            return Ok(report);
        };
        let given = given_checks(c, &c.runs[i], rules);
        let reported = (report.tasks.iter().map(|t| t.task.as_str()))
            .chain(report.missing.iter().map(String::as_str))
            .chain(report.not_run.iter().map(|n| n.task.as_str()))
            .chain(report.failed_by.iter().map(|f| f.task.as_str()));
        let named = self.given_tasks(base, &c.revision, &given, reported)?;
        let failing = named.failing(&report.failed_by);
        let of_run = |task: &str| named.holds(task) || failing.contains(task);
        report.tasks.retain(|t| of_run(&t.task));
        report.dependencies.retain(|t| of_run(&t.task));
        report.not_run.retain(|n| of_run(&n.task));
        report.missing.retain(|t| named.holds(t));
        report.kept_out.retain(|t| named.holds(t));
        report.failed_by.retain(|f| named.holds(&f.task));
        Ok(report)
    }

    /// One run's report, of the checks the run was given alone
    /// ([`Sluice::of_given`]): its results recorded, then its own verdict
    /// read. The end says of each check whose key names a file that the
    /// combination's tree does not hold that it has no outcome, and which
    /// file: the lead holds the branch on it ([`holds::Lacks`]).
    #[allow(clippy::too_many_arguments)]
    fn finish_run(
        &self,
        line: &mut Line,
        c: &RunOwner,
        i: usize,
        run: &RunHandle,
        mut report: sluice_seams::RunReport,
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let r = &c.runs[i];
        // The store refused what this host said of the run's end: it ends with
        // no result, and nothing of its report counts.
        let id = line.doc.named.run_id(&run_ref(&c.id, i));
        if id.is_some_and(|id| line.own.ends_refused.contains(id)) {
            let end = End {
                run: run_ref(&c.id, i),
                hold: running(r),
                rules: rules.clone(),
                left: true,
                how: How::ResultRefused,
            };
            return self.end_in(line, now, end).map(|_| ());
        }
        // Its end says so where a report that names nothing is no pass, since
        // no event after it does.
        let nothing = report.tasks.is_empty()
            && report.dependencies.is_empty()
            && report.missing.is_empty()
            && report.not_run.is_empty()
            && report.failed_by.is_empty()
            && !report.timed_out;
        if nothing && given_checks(c, r, rules).is_empty() {
            let at = c.on.as_ref().unwrap_or(&c.revision);
            if !self.may_plan_none(at)? {
                report.missing.push(EVERY_CHECK.into());
            }
        }
        let system = r.system.as_deref().or(home);
        let span = info_span!(
            "sluice.verdict",
            sluice.branch = %line.branch,
            sluice.candidate = %c.revision,
            sluice.submissions = ?c.submissions,
            sluice.executor = %report.executor.kind,
            sluice.confined = report.executor.confined,
            sluice.system = system.unwrap_or(""),
            sluice.outcome = "",
            sluice.ran = 0u64,
            sluice.replayed = 0u64,
        );
        link_kept(&span, &c.submissions, |id| {
            line.subs.get(&id).and_then(|s| s.trace.clone())
        });
        let _span = span.enter();
        // Ask for the results of the keys this run reported and of its
        // combination alone.
        let ask = report.tasks.iter().chain(&report.dependencies).fold(
            sluice_seams::ResultAsk::default().combination(&c.revision),
            |ask, t| ask.key(&t.task, &t.hash),
        );
        // A run by `--again` is read by its own results alone, and they weigh
        // in nothing else.
        let mut results = match c.again {
            true => Vec::new(),
            false => self.results_over(line, &ask)?,
        };
        let mut fresh = Vec::new();
        let mut unkept: Vec<NotRun> = Vec::new();
        let mut unkept_replays: Vec<NotRun> = Vec::new();
        let mut proved = false;
        let mut makes_files = Vec::new();
        // On a branch whose records are on its remote, a result is recorded
        // signed, and only for a key the candidate's tree bears out, a task
        // a check was failed by as a check.
        let (proven, refused): (Option<Vec<String>>, Vec<sluice_seams::Refused>) = if rules.signed {
            let proof = self.seams.tests.proven(run, &report)?;
            // A pass the run kept no proof of has no outcome
            // (`a-check-the-run-did-not-judge-has-no-outcome`). It leaves the
            // checks the run judged for those it did not, with the
            // profile's words, before anything is recorded, so nothing is
            // recorded under its key and no verdict reads it; the reading
            // of what the run left not run does the rest. Its cause is
            // noted on the host that read the run, which ran it, before
            // anything returns early.
            proved = report.tasks.iter().any(|t| {
                matches!(t.source, Source::Ran { .. })
                    && t.outcome == Outcome::Pass
                    && proof.proven.contains(&t.task)
            });
            // A replay whose proof is missing is noted beside them, and
            // stays among the run's checks: the reading below says what
            // stands for it.
            unkept_replays = proof.unkept_replays;
            unkept = (proof.unkept.iter().chain(&unkept_replays))
                .cloned()
                .collect();
            report
                .tasks
                .retain(|t| !proof.unkept.iter().any(|n| n.task == t.task));
            report.not_run.extend(proof.unkept);
            makes_files = proof.makes_files;
            (Some(proof.proven), proof.refused)
        } else {
            (None, Vec::new())
        };
        // The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
        // a key naming a file the combination's tree does not hold is no
        // work of any entry's. It is recorded under no key and blames no
        // one: the check is left without an outcome, and the lead holds the
        // branch on it ([`holds::Lacks`]).
        let (mut lacking, refused): (Vec<sluice_seams::Refused>, Vec<sluice_seams::Refused>) =
            refused.into_iter().partition(|r| r.file.is_some());
        if !lacking.is_empty() && !c.asked() {
            // The check it holds on is a check of the run's where one is,
            // which the affected reading names.
            let held = lacking
                .iter()
                .find(|r| report.tasks.iter().any(|t| t.task == r.task))
                .unwrap_or(&lacking[0]);
            let held = held.task.clone();
            lacking.sort_by_key(|r| r.task != held);
        }
        if !lacking.is_empty() {
            let lacks = |task: &str| lacking.iter().any(|r| r.task == task);
            report.tasks.retain(|t| !lacks(&t.task));
            report.dependencies.retain(|t| !lacks(&t.task));
        }
        // The run of a task a check was failed by is recorded under its own
        // key as any check's run is
        // (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
        for t in report.tasks.iter().chain(&report.dependencies) {
            if proven.as_ref().is_some_and(|p| !p.contains(&t.task)) {
                continue;
            }
            let l = ResultLine::of(
                now,
                t,
                &report.executor,
                &line.branch,
                &c.revision,
                None,
                system,
            );
            if !results.iter().any(|x| x.same_as(&l)) {
                fresh.push(l);
            }
        }
        // The event that ends the run records them. What counts on a branch
        // whose gate reads signed results is what the signature bears out.
        let mut signed = Vec::new();
        let mut files_pushed = None;
        if rules.signed && !fresh.is_empty() {
            let at_rest = |how| End {
                run: run_ref(&c.id, i),
                hold: running(r),
                rules: rules.clone(),
                left: true,
                how,
            };
            let sealed = self.seal(line, r, run, &report, &mut fresh, &makes_files);
            let of = match sealed {
                Ok(Sealed::Going) => return Ok(()),
                Ok(Sealed::PushFailed(words)) => {
                    let end = at_rest(How::PushFailed { words });
                    return self.end_in(line, now, end).map(|_| ());
                }
                Ok(Sealed::Signed { of, pushed }) => {
                    files_pushed = pushed;
                    of
                }
                // The same report is refused each time, so the run ends with
                // no result, and the branch goes on.
                Err(e) if result_too_large(&e).is_some() => {
                    warn!(
                        sluice.branch = %line.branch,
                        "the result of {}'s run is not recorded: {e:#}", c.id
                    );
                    let end = at_rest(How::ResultRefused);
                    return self.end_in(line, now, end).map(|_| ());
                }
                Err(e) => return Err(e),
            };
            let mut counted: Vec<ResultLine> = crate::records::parse_lines(&of.counted)?;
            for made in counted.iter_mut().filter_map(|l| l.made.as_mut()) {
                made.pushed = files_pushed == Some(true);
            }
            results.extend(counted.iter().cloned());
            for l in &mut counted {
                l.again = c.again;
            }
            line.counted
                .extend(counted.iter().flat_map(crate::records::to_line));
            signed = of.runs;
        } else {
            results.extend(fresh.iter().cloned());
            for l in &mut fresh {
                l.again = c.again;
            }
            line.counted
                .extend(fresh.iter().flat_map(crate::records::to_line));
        }
        // The repository's list, read once before the verdict, on a branch
        // whose policy has a `[quarantine]` table
        // (`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).
        // It is a gate's: an asked check reads as its signed record says.
        let (list, rows) = match c.asked() {
            true => (verdict::List::Off, Vec::new()),
            false => self.read_list(rules),
        };
        // The run's ran results the gate counts: those recorded under their
        // keys by an executor, or a signer, the branch trusts.
        let counted: Vec<sluice_seams::TaskResult> = report
            .tasks
            .iter()
            .chain(&report.dependencies)
            .filter(|t| matches!(t.source, Source::Ran { .. }))
            .filter(|t| match &proven {
                Some(p) => p.contains(&t.task),
                None => rules.trusts_run(&report.executor.kind, report.executor.confined),
            })
            .cloned()
            .collect();
        if !c.asked() {
            self.commit_to_list(line, (c, i), rules, &rows, &counted, now);
        }
        let end = |kept| End {
            run: run_ref(&c.id, i),
            hold: running(r),
            rules: rules.clone(),
            left: true,
            how: How::Reported(Box::new(Report {
                report: report.clone(),
                system: system.map(str::to_string),
                home: home.map(str::to_string),
                proven: proven.clone(),
                refused: refused.clone(),
                lacking: lacking.clone(),
                unkept: unkept.clone(),
                unkept_replays: unkept_replays.clone(),
                proved,
                results: results.clone(),
                signed: signed.clone(),
                list: list.clone(),
                kept,
                files_pushed,
                makes_files: makes_files.clone(),
            })),
        };
        // What the failed run printed, kept while the place still holds
        // it; a run the time limit ended keeps it whether or not it names
        // a test the limit ended
        // (`a-run-past-its-time-limit-ends-and-reads-as-failed`).
        let kept = match self.would_end(line, now, end(None))? {
            Some((failed, ended)) if ended.timed_out || !failed.is_empty() => {
                Some(self.keep_output(line, c, run, &failed, Some(&report))?)
            }
            _ => None,
        };
        let (changes, _) = self.end_in(line, now, end(kept))?;
        let read = changes.into_iter().find_map(|change| match change {
            Change::RunEnded {
                ended,
                read: Some(read),
                ..
            } => Some((ended, read)),
            _ => None,
        });
        if let Some((ended, read)) = read {
            self.measure_run(line, &span, &ended, &read);
        }
        Ok(())
    }

    /// The results `fresh` of the finished run `r`, signed, each pass of a
    /// task of `makes_files` with its files named. On a branch that pushes
    /// each run's files, one that made files is signed and pushed by the
    /// check seam while the branch goes on, and this reads how far it is
    /// (`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`). The push
    /// and its checkout are those of the branch's current revision, so work
    /// under test changes neither.
    fn seal(
        &self,
        line: &Line,
        r: &SystemRun,
        run: &RunHandle,
        report: &RunReport,
        fresh: &mut [ResultLine],
        makes_files: &[String],
    ) -> Result<Sealed> {
        let made = |l: &ResultLine| {
            l.kind == ResultKind::Ran && l.outcome == Outcome::Pass && makes_files.contains(&l.task)
        };
        // A replay is signed under the executor of the run it came in, which
        // its own line does not name: a run of replays alone has no other line
        // that does, and a pass of its key is weighed with it only under one
        // grant (`a-keys-results-are-weighed-only-under-one-grant@a4bec44c6cc7`).
        let to_sign = |fresh: &[ResultLine]| -> Vec<u8> {
            let under = |l: &ResultLine| ResultLine {
                executor: Some(report.executor.clone()),
                ..l.clone()
            };
            let lines = fresh.iter().map(under);
            lines.flat_map(|l| crate::records::to_line(&l)).collect()
        };
        let branch = line.branch.as_str();
        if !fresh.iter().any(made) {
            let of = self.seams.state.signed(branch, &to_sign(fresh))?;
            return Ok(Sealed::Signed { of, pushed: None });
        }
        let policy = match &line.doc.base {
            Some(base) => self.policy_at(base)?.map(|p| (base, p)),
            None => None,
        };
        let push = policy
            .as_ref()
            .and_then(|(base, p)| Some((*base, p, p.cache.as_ref()?)));
        let (Some((base, policy, cache)), Some(place)) = (push, r.place.as_deref()) else {
            let files = self.seams.tests.files(run, report)?;
            for l in fresh.iter_mut().filter(|l| made(l)) {
                l.made = files.get(&l.hash).map(|files| Made {
                    files: files.clone(),
                    ..Made::default()
                });
            }
            let of = self.seams.state.signed(branch, &to_sign(fresh))?;
            return Ok(Sealed::Signed {
                of,
                pushed: Some(false),
            });
        };
        let checkout = || {
            let name = push_place(place);
            self.seams
                .checkout
                .materialize(&name, base, &policy.checkout)
        };
        let ending = RunEnding {
            branch,
            report,
            lines: &to_sign(fresh),
            push: &cache.push,
            checkout: &checkout,
        };
        Ok(match self.seams.tests.end(run, &ending)? {
            Ending::Going => Sealed::Going,
            Ending::Failed(words) => Sealed::PushFailed(words),
            Ending::Pushed(runs) => Sealed::Signed {
                of: self.seams.state.counted(branch, runs)?,
                pushed: Some(true),
            },
        })
    }

    /// The end of a run, `ended`, as telemetry has it, on its `span`.
    fn measure_run(&self, line: &Line, span: &tracing::Span, ended: &Ended, read: &RunRead) {
        let word = match (read.passed, ended.timed_out) {
            (true, _) => "passed",
            (false, true) => "timed out",
            (false, false) => "failed",
        };
        span.record("sluice.outcome", word);
        span.record("sluice.ran", read.ran as u64);
        span.record("sluice.replayed", read.replayed as u64);
        let branch = line.branch.as_str();
        info!(
            monotonic_counter.sluice.tasks.ran = read.ran as u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch
        );
        info!(
            monotonic_counter.sluice.tasks.replayed = read.replayed as u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch,
        );
        // What the replays saved, in seconds.
        info!(
            monotonic_counter.sluice.tasks.time_saved = read.saved_ms as f64 / 1000.0,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch,
        );
    }

    /// Whether the runner of the policy at `at` can plan no task for a tree:
    /// a suite of commands always has one, so a run of it that names none did
    /// not run it.
    fn may_plan_none(&self, at: &Rev) -> Result<bool> {
        Ok(match self.policy_at(at)? {
            Some(policy) => !self.seams.tests.one_command(&policy.tests)?,
            None => false,
        })
    }

    /// A candidate's verdict, once every run of it has its own: passed
    /// only when every run passed
    /// (`a-pass-on-one-system-never-stands-for-another`).
    fn judge(&self, line: &mut Line, id: &str, gate: &Gate, now: &str) -> Result<()> {
        // The reading of its runs can end it.
        let Some(c) = line.candidate(id).cloned() else {
            return Ok(());
        };
        if c.runs.is_empty() {
            return Ok(());
        }
        // Asked only where an end holds no outcome and nothing names a
        // check for the run: the gate names none, or the combination drops
        // each with its task.
        let may_plan_none = gate_of(&c, &gate.rules).require.is_empty()
            && c.runs.iter().any(|r| r.ended.as_ref().is_some_and(empty))
            && self.may_plan_none(&gate.at)?;
        // A run the settings check refused is read by what its tree and the
        // branch's own name, beside no check that failed on its own.
        let refused = settings_check::refused_of(&c);
        let mut tree = None;
        if !refused.is_empty() {
            let cut = |r: &SystemRun| r.ended.as_ref().is_some_and(|e| e.timed_out);
            let judged = match c.failed.is_empty() && !c.runs.iter().any(cut) {
                true => self.judge_refused(line, &c, refused, now)?,
                false => Some(Tree::Refused(refused)),
            };
            // The branch's own tasks could not be read here: judged again at
            // the next round.
            let Some(judged) = judged else {
                return Ok(());
            };
            tree = Some(judged);
        }
        let judge = runs::Judge {
            gate: gate.clone(),
            combination: id.into(),
            may_plan_none,
            tree,
        };
        let open = open_combinations(line);
        let judged = self.settle(line, now, Request::Judge(judge)).or_waits()?;
        match judged {
            Some(_) => self.judged(line, &open, now),
            None => Ok(()),
        }
    }

    /// What follows the verdict that `line` gives a combination of `open`,
    /// those that had none before, where it gives one. That one has passed
    /// follows from its runs, and no event says it.
    fn judged(&self, line: &Line, open: &[String], now: &str) -> Result<()> {
        let of = |id: &String| line.candidate(id).filter(|c| c.state.has_verdict());
        let Some(c) = open.iter().find_map(of) else {
            return Ok(());
        };
        // A candidate with a verdict is open to no claim.
        self.drop_combination(&line.branch, &c.id)?;
        let word = c.result_word().to_string();
        let branch = line.branch.as_str();
        info!(
            monotonic_counter.sluice.verdicts = 1u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch,
            sluice.outcome = word.as_str(),
        );
        if tracing::enabled!(tracing::Level::INFO) {
            if let Some(secs) = self.tested_for(branch, &c.revision, now)? {
                info!(
                    histogram.sluice.candidate.tested_for = secs,
                    sluice.repository = self.peer.repository.as_str(),
                    sluice.branch = branch,
                    sluice.outcome = word.as_str(),
                );
            }
        }
        Ok(())
    }

    /// The queue in order, with each combination of it formed, what it no
    /// longer holds dropped, and a failure's submission sent back
    /// ([`forming::arrange`]): the combinations, in order.
    /// `awaiting` names what waits for an approval. Where
    /// `takes_wait`, no take of the base the branch follows is formed.
    #[allow(clippy::too_many_arguments)]
    fn arrange(
        &self,
        line: &mut Line,
        rules: &Rules,
        home: Option<&str>,
        awaiting: &BTreeSet<u64>,
        takes_wait: bool,
        now: &str,
    ) -> Result<Vec<String>> {
        let gate = self.gate_at(line, rules, home)?;
        self.merge_again(line, &gate.at, now)?;
        // One whose carried work no longer forms on it is formed again, and
        // never landed without that work. So is one that only a lost lead's
        // clone holds: the same heads on the same revision. One that git fails
        // on stands, and is tried again, until it has failed for long.
        let mut unfit = BTreeSet::new();
        let mut uncarried = BTreeMap::new();
        for c in line.doc.candidates.iter().filter(|c| c.on == gate.at) {
            match self.carried(c)? {
                Carried::At(_) => {}
                Carried::Not => {
                    unfit.insert(c.id.clone());
                }
                Carried::Failed => {
                    let since = line.own.uncarried.get(&c.id).map_or(now, String::as_str);
                    if is_over(since, UNMERGED_FOR, now) {
                        unfit.insert(c.id.clone());
                    } else {
                        uncarried.insert(c.id.clone(), since.to_string());
                    }
                }
            }
        }
        if line.own.uncarried != uncarried {
            line.own.uncarried.clone_from(&uncarried);
            let mut set = |own: &mut Own| own.uncarried.clone_from(&uncarried);
            self.seams.state.change_own(&line.branch, &mut set)?;
        }
        let mut read = forming::Arrange {
            gate,
            awaiting: awaiting.clone(),
            takes_wait,
            unfit,
            lacking: BTreeSet::new(),
            taken: BTreeSet::new(),
        };
        loop {
            let tested: BTreeSet<String> = line
                .doc
                .candidates
                .iter()
                .filter(|c| c.state.under_test())
                .map(|c| c.id.clone())
                .collect();
            let asked = self.asked(&line.branch, Request::Arrange(read.clone()));
            let Some(answer) = self.decided(line, now, &asked).or_waits()? else {
                return Ok(forming::chain(line, &read, now).ids);
            };
            let mut blamed = false;
            for change in &answer.changes {
                match change {
                    Change::CombinationDropped { combination, .. } => {
                        if tested.contains(combination) {
                            self.drop_combination(&line.branch, combination)?;
                        }
                    }
                    Change::Blamed {
                        submission,
                        combination,
                        ..
                    } => {
                        blamed = true;
                        self.measure_blame(line, *submission, combination);
                    }
                    _ => {}
                }
            }
            let merge = answer.acts.into_iter().find_map(|act| match act.job() {
                machine::Job::Merge(merge) => Some((merge.clone(), act)),
                _ => None,
            });
            match merge {
                Some((merge, act)) => match self.merge(line, &merge, now)? {
                    Some(outcome) => {
                        if matches!(outcome, machine::Outcome::Conflict { .. }) {
                            info!(
                                monotonic_counter.sluice.conflicts = 1u64,
                                sluice.repository = self.peer.repository.as_str(),
                                sluice.branch = %line.branch,
                            );
                        }
                        let ended = Message::Ended {
                            act,
                            end: weir_decide::End::Done(outcome),
                        };
                        // It is asked for no more in this round where the
                        // store refused what it came to.
                        if self.decided(line, now, &ended).or_waits()?.is_none() {
                            read.lacking.insert(merge.submission);
                        }
                    }
                    None if line.own.unmerged.contains_key(&merge.submission) => {}
                    None => {
                        read.lacking.insert(merge.submission);
                    }
                },
                None if blamed => {}
                None => {
                    return Ok(forming::chain(line, &read, now).ids);
                }
            }
        }
    }

    /// `head` merged onto `onto`; `None` where git can not merge the two at
    /// all, which is said on the log and holds
    /// nobody else.
    pub(crate) fn merged(&self, onto: &Rev, head: &Rev) -> Result<Option<Formed>> {
        match self.seams.branch.form(onto, head) {
            Ok(formed) => Ok(Some(formed)),
            Err(e) if passes_through(&e) => Err(e),
            Err(e) => {
                warn!("{} could not be merged, so it waits: {e:#}", head.short());
                Ok(None)
            }
        }
    }

    /// Whether `head` surely shares no commit with `tip`.
    pub(crate) fn apart(&self, tip: &Rev, head: &Rev) -> bool {
        matches!(self.seams.branch.merge_base(tip, head), Ok(None))
    }

    /// Try each submission again that git could not merge, on `tip`, a while
    /// after the last time: one that it merges is in the queue again.
    fn merge_again(&self, line: &mut Line, tip: &Rev, now: &str) -> Result<()> {
        let of = |line: &Line, id: &u64| {
            let sub = line.subs.get(id).filter(|s| !s.state.is_out());
            sub.map(|s| s.head.clone())
        };
        for (id, at) in line.own.unmerged.clone() {
            let still = match of(line, &id) {
                None => false,
                Some(_) if still_waits(&at, UNMERGED_FOR, now) => continue,
                Some(head) => self.merged(tip, &head)?.is_none(),
            };
            self.set_unmerged(line, id, still.then_some(now))?;
        }
        Ok(())
    }

    /// Git could not merge `submission` at `at`, or, with none, it can.
    fn set_unmerged(&self, line: &mut Line, submission: u64, at: Option<&str>) -> Result<()> {
        let mut set = |own: &mut Own| {
            match at {
                Some(at) => own.unmerged.insert(submission, at.into()),
                None => own.unmerged.remove(&submission),
            };
        };
        set(&mut line.own);
        self.seams.state.change_own(&line.branch, &mut set)
    }

    /// What `merge` comes to in this host's clone; `None` where the clone
    /// lacks the head, and where git can not merge it.
    fn merge(
        &self,
        line: &mut Line,
        merge: &machine::Merge,
        now: &str,
    ) -> Result<Option<machine::Outcome>> {
        if !self.seams.branch.holds(&merge.head)? {
            return Ok(None);
        }
        let _span = info_span!("sluice.form", sluice.submission = merge.submission).entered();
        let formed = self
            .merged(merge.onto(), &merge.head)
            .with_context(|| format!("merging #{}", merge.submission))?;
        if formed.is_none() && self.apart(&merge.on, &merge.head) {
            // No later round merges them, so its submitter is told.
            let (paths, with) = (Vec::new(), Vec::new());
            return Ok(Some(machine::Outcome::Conflict { paths, with }));
        }
        let Some(formed) = formed else {
            warn!(
                sluice.branch = %line.branch,
                sluice.submission = merge.submission,
                "#{} waits until git can merge it or it is withdrawn",
                merge.submission
            );
            self.set_unmerged(line, merge.submission, Some(now))?;
            return Ok(None);
        };
        Ok(Some(match formed {
            Formed::Revision(rev) => machine::Outcome::Merged(rev),
            Formed::Conflict { paths } => {
                let work = |id| line.sub(id).map(|s| (s.head.clone(), s.from.clone()));
                let with = self.contested(&work, &merge.on, &merge.ahead, &merge.head)?;
                machine::Outcome::Conflict { paths, with }
            }
        }))
    }

    /// The blame of submission `id` for the combination `failed`, as
    /// telemetry has it.
    fn measure_blame(&self, line: &Line, id: u64, failed: &str) {
        let revision = line.candidate(failed).map(|c| c.revision.to_string());
        let _span = info_span!(
            "sluice.blame",
            sluice.branch = %line.branch,
            sluice.submission = id,
            sluice.candidate = %revision.unwrap_or_default(),
        )
        .entered();
        info!(
            monotonic_counter.sluice.culprits = 1u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = %line.branch,
        );
    }

    /// Every submission ahead the head conflicts with alone, or, when none
    /// does, every one ahead up to the one at which the conflict appeared
    /// (`a-conflict-names-what-is-contested-and-every-entry-it-is-contested-with`).
    /// `ahead` pairs each submission ahead with the candidate revision
    /// through it; `work` gives a submission's head and who submitted it,
    /// by its number, from the records or a reader's read of them.
    pub(crate) fn contested(
        &self,
        work: &dyn Fn(u64) -> Result<(Rev, Submitter)>,
        base: &Rev,
        ahead: &[(u64, Rev)],
        head: &Rev,
    ) -> Result<Vec<Contested>> {
        // What git can not merge at all names nobody.
        let conflicts = |onto: &Rev| -> Result<bool> {
            Ok(matches!(
                self.merged(onto, head)?,
                Some(Formed::Conflict { .. })
            ))
        };
        let mut ids = Vec::new();
        if !conflicts(base)? {
            for (id, _) in ahead {
                let alone = self.merged(base, &work(*id)?.0)?;
                if let Some(Formed::Revision(r)) = alone {
                    if conflicts(&r)? {
                        ids.push(*id);
                    }
                }
            }
            if ids.is_empty() {
                for (n, (_, rev)) in ahead.iter().enumerate() {
                    if conflicts(rev)? {
                        ids = ahead[..=n].iter().map(|(i, _)| *i).collect();
                        break;
                    }
                }
            }
        }
        ids.into_iter()
            .map(|id| {
                Ok(Contested {
                    id,
                    from: work(id)?.1,
                })
            })
            .collect()
    }

    /// The revision whose tree `c` lands as: its tested revision with the
    /// work landed beside it since it was formed, in order.
    fn carried(&self, c: &Candidate) -> Result<Carried> {
        if !self.seams.branch.holds(&c.revision)? {
            return Ok(Carried::Not);
        }
        let mut tree = c.revision.clone();
        for head in &c.carries {
            match self.merged(&tree, head)? {
                Some(Formed::Revision(r)) => tree = r,
                Some(Formed::Conflict { .. }) => return Ok(Carried::Not),
                None => return Ok(Carried::Failed),
            }
        }
        Ok(Carried::At(tree))
    }

    /// Land beside the chain each queued entry in no candidate whose work
    /// no required check reads, at the branch's revision `base`, covered by
    /// a verdict, or at any candidate formed on it as it would land now
    /// (`work-no-required-check-reads-lands-beside-the-chain`); in
    /// submission order, each landed one standing as landed for those after
    /// it, so a group's leading heads that qualify land in the act's order.
    /// Each entry read and not landed so for a candidate's checks or a
    /// conflict with an entry ahead is told which entry it waits behind.
    /// Where it writes a landing beside, it takes each entry in intake in
    /// ([`Line::take_in`]). Returns whether a landing beside was written;
    /// nothing is run, and no place or room taken. An entry that `awaiting`
    /// names waits for an approval of its head, and is neither read nor
    /// landed beside, nor read as ahead of another. Nor is one that
    /// `waiting_takes` names, a take that waits while the branch's own work
    /// is in its base's queue, whose combinations, dropped as the chain is
    /// next arranged, hold no other entry back
    /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
    fn choose_beside(
        &self,
        line: &mut Line,
        gate: Gate,
        awaiting: &BTreeSet<u64>,
        waiting_takes: &BTreeSet<u64>,
        now: &str,
    ) -> Result<bool> {
        // What git could not merge is tried again as the queue is formed.
        let mut passed_over: BTreeSet<u64> = awaiting.union(waiting_takes).copied().collect();
        passed_over.extend(line.own.unmerged.keys());
        let mut read = landing::BesideRead {
            gate,
            passed_over,
            waiting_takes: waiting_takes.clone(),
            missing: Vec::new(),
            read: Vec::new(),
        };
        let base = &read.gate.at.clone();
        // Only a submission in no combination, never read so, is read.
        if landing::next_beside(line, &read).is_none() {
            return Ok(false);
        }
        let Some(covering) = line.doc.covered_by.clone() else {
            return Ok(false);
        };
        let Some(policy) = self.policy_at(base)? else {
            return Ok(false);
        };
        // What the branch's revision names no signed result of is run by the
        // queue's next combination
        // (`a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`).
        let making = match self.making(base, &read.gate.rules, &policy.tests) {
            Ok(making) => making,
            Err(e) => {
                warn!(
                    sluice.branch = %line.branch,
                    "which checks make files could not be read; the work takes the queue: {e:#}"
                );
                return Ok(false);
            }
        };
        let before = self.named_at(base, &making)?;
        read.missing = missing(&before, &making);
        if !read.missing.is_empty() {
            return Ok(false);
        }
        let repairs = self.repairs(line, &read.gate, &before, &making, now)?;
        // Work lands so only once `read_beside` found that no check reads it,
        // from the revision that these names are of.
        let unchanged: BTreeSet<String> = landing::tasks(&making).into_iter().collect();
        let named = names(&LandingOf {
            later: false,
            pushes: read.gate.rules.pushes,
            asked: &making,
            counted: &[],
            before: &before,
            unchanged: &unchanged,
            earlier: &Trailers::new(),
            repairs: &repairs,
            now,
        });
        // None lacks one: each is named by the revision.
        let Ok(named) = named else {
            return Ok(false);
        };
        let mut formed: Vec<&Candidate> = line
            .doc
            .candidates
            .iter()
            .filter(|c| c.on == *base)
            .collect();
        formed.sort_by_key(|c| c.submissions.len());
        // A combination that holds a take which waits lands nothing yet.
        let waits = |c: &Candidate| c.submissions.iter().any(|id| waiting_takes.contains(id));
        let mut reading: Vec<(u64, Rev)> = Vec::new();
        for c in formed.into_iter().filter(|c| !waits(c)) {
            match self.carried(c)? {
                Carried::At(tree) => reading.push((c.newest(), tree)),
                // Formed again, or read again, before anything lands beside
                // it.
                Carried::Not | Carried::Failed => return Ok(false),
            }
        }
        let mut tip = base.clone();
        while let Some(next) = landing::next_beside(line, &read) {
            let sub = line.sub(next.submission)?;
            let ahead: Vec<&Submission> = next
                .ahead
                .iter()
                .map(|id| line.sub(*id))
                .collect::<Result<_>>()?;
            // Work this host lacks, its own or an entry's ahead of it, is
            // read beside nothing: it waits in the queue for its head.
            let lacks = !self.holds_all(std::iter::once(sub).chain(ahead.iter().copied()))?;
            let found = match lacks {
                true => Read::Chain,
                false => {
                    let rules = &read.gate.rules;
                    self.read_beside(sub, &tip, &reading, &ahead, rules, &policy.tests)?
                }
            };
            let found = match found {
                Read::Chain => landing::BesideFound::Queue,
                Read::Behind(behind, why) => {
                    info!(
                        sluice.branch = %line.branch,
                        sluice.submission = sub.id,
                        "waits behind #{behind} ({why:?}) beside the queue"
                    );
                    landing::BesideFound::Behind(behind, why)
                }
                Read::Beside { formed, merged } => {
                    let commit = self.seams.branch.commit(
                        &line.branch,
                        &LandingCommit {
                            tree_of: formed.clone(),
                            parent: tip.clone(),
                            head: sub.head.clone(),
                            message: beside_message(
                                &policy.landing_subject,
                                &line.branch,
                                sub,
                                &covering,
                                base,
                                &named,
                            ),
                        },
                    )?;
                    for (r, m) in reading.iter_mut().zip(merged) {
                        r.1 = m;
                    }
                    tip = commit.clone();
                    landing::BesideFound::Lands { formed, commit }
                }
            };
            read.read.push((next.submission, found));
        }
        let behind = read.read.iter().filter_map(|(id, found)| match found {
            landing::BesideFound::Behind(behind, why) => Some((*id, *behind, *why)),
            _ => None,
        });
        let behind: Vec<_> = behind.collect();
        let changes = self.settle(line, now, Request::Beside(read)).or_waits()?;
        // No event says what work waits behind: it is read again where it is
        // lost.
        for (id, behind, why) in behind {
            line.waits_behind_of(id, behind, why);
        }
        let changes = changes.unwrap_or_default();
        let lands = |c: &Change| matches!(c, Change::LandingStarted(_));
        Ok(changes.iter().any(lands))
    }

    /// The required checks that `c`'s combination cannot change from the
    /// branch's revision `base`, by the check's affected reading asked
    /// here, as the work of an entry that lands beside the chain is read
    /// (`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`). It
    /// rules out none, asking nothing, on a revision that no verdict
    /// covers, for a candidate formed on another revision, and where the
    /// policy there names no tests (`tests`, its `[tests]` table). It rules
    /// out none where the reading names every check, and never a check that
    /// no task of the combination's own tree gives, since the reading does
    /// not name a task that the tree lacks. A check that the combination
    /// drops with its task is asked of neither. A reading that fails is an
    /// error, which its caller reads as ruling out none.
    fn unaffected(
        &self,
        line: &Line,
        c: &Candidate,
        base: &Rev,
        rules: &Rules,
        tests: Option<&sluice_seams::Settings>,
    ) -> Result<Unaffected> {
        let Some(tests) = tests.filter(|_| line.doc.verified && c.on == *base) else {
            return Ok(Unaffected::default());
        };
        self.unaffected_since(c, base, base, &gate_of(c, rules), tests)
    }

    /// The checks of `rules`, the gate as `c` is asked for it, that `c`'s
    /// combination cannot change from `since`, by the reading that
    /// [`Sluice::unaffected`] describes. It rules out none that holds a task
    /// that makes files and that the branch's revision `base` names no signed
    /// result of, by the task's name or by a tag: the combination runs it,
    /// whatever it changes.
    fn unaffected_since(
        &self,
        c: &Candidate,
        since: &Rev,
        base: &Rev,
        rules: &Rules,
        tests: &sluice_seams::Settings,
    ) -> Result<Unaffected> {
        let reads = self.seams.tests.reads(&Reading {
            required: rules.require.clone(),
            tests: tests.clone(),
            pairs: vec![(since.clone(), c.revision.clone())],
            listing: None,
        })?;
        let [Reads::Checks(affected)] = reads.as_slice() else {
            return Ok(Unaffected::default());
        };
        let held = self.seams.tests.tasks_of(&TasksOf {
            required: rules.require.clone(),
            tests: tests.clone(),
            at: c.revision.clone(),
            run_alone: true,
        })?;
        let given = |check: &String| {
            held.get(check).is_some_and(|h| {
                let mut tasks = h.tasks.iter().chain(&h.kept_out).peekable();
                // A runner that cannot say which tasks a tag holds gives the
                // tag as its own one task, which no reading names.
                tasks.peek().is_some()
                    && tasks.all(|t| !t.starts_with('#') && !affected.contains(t))
            })
        };
        let missing = self.missing_at(base, &c.revision, rules, tests)?;
        let runs = |check: &String| !missing(std::slice::from_ref(check)).is_empty();
        let checks = rules.require.iter().filter(|c| given(c) && !runs(c));
        Ok(Unaffected {
            checks: checks.cloned().collect(),
            nothing_read: affected.is_empty() && missing(&rules.require).is_empty(),
        })
    }

    /// Those of `tasks`, checks under their own names, that `c`'s combination
    /// cannot change from the branch's revision `base`, by this host's own
    /// reading of the two trees. None on a revision that no verdict covers,
    /// for a combination formed on another, and where the runner cannot narrow
    /// the change.
    fn unchanged(
        &self,
        line: &Line,
        c: &Candidate,
        base: &Rev,
        tasks: Vec<String>,
        tests: &sluice_seams::Settings,
    ) -> Result<BTreeSet<String>> {
        if !line.doc.verified || c.on != *base {
            return Ok(BTreeSet::new());
        }
        let reads = self.seams.tests.reads(&Reading {
            required: tasks.clone(),
            tests: tests.clone(),
            pairs: vec![(base.clone(), c.revision.clone())],
            listing: None,
        })?;
        let [Reads::Checks(changed)] = reads.as_slice() else {
            return Ok(BTreeSet::new());
        };
        let unchanged = tasks.into_iter().filter(|t| !changed.contains(t));
        Ok(unchanged.collect())
    }

    /// The checks of `rules` that make files at `at`, as `tests` give their
    /// tasks there, by their own names.
    fn making(
        &self,
        at: &Rev,
        rules: &Rules,
        tests: &sluice_seams::Settings,
    ) -> Result<Vec<Asked>> {
        Ok(landing::signed::asked(
            rules,
            &self.tasks_held_at(at, rules, tests)?,
        ))
    }

    /// The tasks that each check of `rules` holds at `at`. The runner is asked
    /// of a branch that pushes its runs' files alone, and once of a revision,
    /// since each answer makes a checkout.
    fn tasks_held_at(
        &self,
        at: &Rev,
        rules: &Rules,
        tests: &sluice_seams::Settings,
    ) -> Result<BTreeMap<String, sluice_seams::TasksHeld>> {
        if !rules.pushes || rules.require.is_empty() {
            return Ok(BTreeMap::new());
        }
        let key = (at.clone(), rules.require.clone());
        Ok(match self.policies.held.get(&key) {
            Some(held) => held,
            None => {
                let held = self.seams.tests.tasks_of(&TasksOf {
                    required: rules.require.clone(),
                    tests: tests.clone(),
                    at: at.clone(),
                    run_alone: true,
                })?;
                self.policies.held.keep(key, held.clone());
                held
            }
        })
    }

    /// The signed results that the commit `at` of the branch names; none,
    /// reading nothing, where no check of `making` is asked for one.
    fn named_at(&self, at: &Rev, making: &[Asked]) -> Result<Trailers> {
        if making.is_empty() {
            return Ok(Trailers::new());
        }
        Ok(signed_results_of(&self.seams.branch.message(at)?))
    }

    /// What gives, for some of the checks of `rules`, the tasks they hold that
    /// make files at `at` and that the branch's revision `base` names no
    /// signed result of. A task that a name and a tag both hold is missing for
    /// each of them.
    fn missing_at<'r>(
        &self,
        base: &Rev,
        at: &Rev,
        rules: &'r Rules,
        tests: &sluice_seams::Settings,
    ) -> Result<impl Fn(&[String]) -> Vec<Asked> + 'r> {
        let held = self.tasks_held_at(at, rules, tests)?;
        let before = self.named_at(base, &landing::signed::asked(rules, &held))?;
        Ok(move |checks: &[String]| missing(&before, &asked_of(checks, rules, &held)))
    }

    /// What `run`, one of those `c` holds, is given beside its checks: the
    /// revision that the affected ones are taken against, `since`, and the
    /// tasks that run whatever they show, those that the revision names no
    /// signed result of. Where these cannot be read, it runs every check.
    fn with_always(
        &self,
        c: &RunOwner,
        run: &SystemRun,
        since: Option<Rev>,
        (rules, tests): (&Rules, &sluice_seams::Settings),
    ) -> (Option<Rev>, Vec<String>) {
        let Some(base) = &since else {
            return (since, Vec::new());
        };
        let checks = given_checks(c, run, rules);
        let gate = gate_of(c, rules);
        let missing = match self.missing_at(base, &c.revision, &gate, tests) {
            Ok(missing) => missing(&checks),
            Err(e) => {
                warn!(
                    sluice.candidate = %c.revision,
                    "which checks make files could not be read; its run runs every check: {e:#}"
                );
                return (None, Vec::new());
            }
        };
        let here = |asked: &Asked| {
            asked.system.is_none() || run.system.is_none() || asked.system == run.system
        };
        let missing: Vec<Asked> = missing.into_iter().filter(here).collect();
        (since, landing::tasks(&missing))
    }

    /// The passes of runs by `--again` that a commit after one that names
    /// `before` can name in place of them: those of the same check, system and
    /// key that the gate counts. The key of a signed result is read from the
    /// records; where they do not hold it, it has none.
    fn repairs(
        &self,
        line: &Line,
        gate: &Gate,
        before: &Trailers,
        making: &[Asked],
        now: &str,
    ) -> Result<Vec<Repair>> {
        let copied: Vec<(&Asked, &String)> = making
            .iter()
            .filter_map(|asked| Some((asked, copied(before, asked)?.1)))
            .collect();
        if copied.is_empty() {
            return Ok(Vec::new());
        }
        let ask = copied
            .iter()
            .fold(sluice_seams::ResultAsk::default(), |ask, (asked, _)| {
                ask.task(&asked.task)
            });
        let home = gate.home.as_deref();
        let again: Vec<ResultLine> = self.results_over(line, &ask.of_again())?;
        let made: Vec<ResultLine> = again
            .iter()
            .filter(|r| r.kind == ResultKind::Ran && r.outcome == Outcome::Pass)
            .filter(|r| verdict::recent(&r.at, now))
            .filter(|r| r.made.as_ref().is_some_and(|made| made.pushed))
            .map(|r| ResultLine {
                system: r.system_as_read(home).map(str::to_string),
                ..r.clone()
            })
            .collect();
        if made.is_empty() {
            return Ok(Vec::new());
        }
        let ask = made
            .iter()
            .fold(sluice_seams::ResultAsk::default(), |ask, r| {
                ask.key(&r.task, &r.hash)
            });
        // The copied one may be such a pass itself.
        let mut of_key = self.results_over(line, &ask)?;
        of_key.extend(again);
        let mut repairs = Vec::new();
        for (asked, hash) in copied {
            let named = |r: &&ResultLine| {
                r.task == asked.task && r.made.as_ref().is_some_and(|made| made.signed == *hash)
            };
            let Some(of) = of_key.iter().find(named) else {
                continue;
            };
            let places = asked.places(&gate.rules);
            let by = made.iter().filter(|r| {
                let signed = signed::SignedResults {
                    results: &[],
                    combination: &r.combination,
                    rules: &gate.rules,
                    home,
                    list: &verdict::List::Off,
                    files: verdict::Files::NONE,
                };
                r.task == of.task
                    && r.hash == of.hash
                    && r.system.as_deref() == of.system_as_read(home)
                    && signed.trusted(r)
                    && signed.admitted(r, places.as_ref())
            });
            repairs.extend(by.map(|r| Repair {
                of: hash.clone(),
                by: r.clone(),
            }));
        }
        Ok(repairs)
    }

    /// [`Sluice::unaffected_since`] under the gate `rules` and the `tests` of
    /// the branch's revision `base`, each reading made once while the reader
    /// keeps it, since each makes a checkout. For a pool's start alone: a
    /// landing makes its own.
    fn unaffected_kept(
        &self,
        c: &Candidate,
        since: &Rev,
        base: &Rev,
        rules: &Rules,
        tests: &sluice_seams::Settings,
    ) -> Result<Unaffected> {
        let rules = gate_of(c, rules);
        let (from, to) = (since.clone(), c.revision.clone());
        let key = (base.clone(), from, to, rules.require.clone());
        if let Some(unaffected) = self.policies.unaffected.get(&key) {
            return Ok(unaffected);
        }
        let unaffected = self.unaffected_since(c, since, base, &rules, tests)?;
        self.policies.unaffected.keep(key, unaffected.clone());
        Ok(unaffected)
    }

    /// Whether run `i` of `id`, bound for a pool, waits with no job for the
    /// combination ahead of it to land: that one is tested or passed, and
    /// what `id`'s adds to it changes no check of the run
    /// (`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`). Nothing
    /// passes the run here. Once the one ahead has landed,
    /// [`Sluice::spared`] reads it against the branch, and where that one
    /// fails or leaves, this combination goes with it and the next is read
    /// anew. A run that would keep its job then waits for nothing, and
    /// neither does any where the combinations ahead can wait for this one's
    /// verdict, on a branch with a hold, or where the reading fails.
    fn waits_behind(
        &self,
        line: &Line,
        base: &Rev,
        rules: &Rules,
        tests: &sluice_seams::Settings,
        id: &str,
        i: usize,
    ) -> bool {
        let Some(c) = line.candidate(id).filter(|c| c.on == *base) else {
            return false;
        };
        let run = &c.runs[i];
        let keeps_its_job = c.every_check || run.checks.is_empty() || run.no_replay;
        if keeps_its_job || rules.hold.is_some() {
            return false;
        }
        let Some(ahead) = line.ahead_of(c) else {
            return false;
        };
        match self.unaffected_kept(c, &ahead.revision, base, rules, tests) {
            Ok(read) => run.checks.iter().all(|check| read.checks.contains(check)),
            Err(e) => {
                warn!(
                    sluice.branch = %line.branch,
                    sluice.candidate = %c.revision,
                    "what it adds to the combination ahead could not be read; its pool's job \
                     starts: {e:#}"
                );
                false
            }
        }
    }

    /// How `sub`'s work is read on the branch's revision as it would be
    /// now, `tip`, and on each formed candidate as it would land now,
    /// `formed` (each by its newest entry, in chain order), with the work
    /// of each entry `ahead` of it. A reading that fails takes the chain.
    fn read_beside(
        &self,
        sub: &crate::records::Submission,
        tip: &Rev,
        formed: &[(u64, Rev)],
        ahead: &[&crate::records::Submission],
        rules: &Rules,
        tests: &sluice_seams::Settings,
    ) -> Result<Read> {
        let branch = &self.seams.branch;
        // A conflict on the branch itself is found at forming.
        let Some(Formed::Revision(on_tip)) = self.merged(tip, &sub.head)? else {
            return Ok(Read::Chain);
        };
        // Work that changes the policy changes the gate; it takes the chain.
        if branch.read_file(tip, POLICY_PATH)? != branch.read_file(&on_tip, POLICY_PATH)? {
            return Ok(Read::Chain);
        }
        if self.workflows_take_the_queue(&sub.branch, tip, &on_tip)? {
            return Ok(Read::Chain);
        }
        // A tree that fails the settings check takes the chain, where its
        // candidate is refused: here for its settings, and below for its
        // tasks, listed in the checkout the affected reading makes.
        let SettingsRead::Read(settings) =
            self.settings_at(&sub.branch, &on_tip, Some(tip), None)?
        else {
            return Ok(Read::Chain);
        };
        for a in ahead {
            if let Some(Formed::Revision(alone)) = self.merged(tip, &a.head)? {
                if let Some(Formed::Conflict { .. }) = self.merged(&alone, &sub.head)? {
                    return Ok(Read::Behind(a.id, BesideWhy::Conflict));
                }
            }
        }
        let mut merged = Vec::new();
        for (newest, tree) in formed {
            match self.merged(tree, &sub.head)? {
                Some(Formed::Revision(m)) => merged.push(m),
                Some(Formed::Conflict { .. }) => {
                    return Ok(Read::Behind(*newest, BesideWhy::Conflict));
                }
                None => return Ok(Read::Chain),
            }
        }
        let mut pairs = vec![(tip.clone(), on_tip.clone())];
        pairs.extend(
            formed
                .iter()
                .zip(&merged)
                .map(|((_, t), m)| (t.clone(), m.clone())),
        );
        let reads = match self.seams.tests.reads(&Reading {
            required: rules.require.clone(),
            tests: tests.clone(),
            pairs,
            listing: settings.listing(),
        }) {
            Ok(r) if r.len() == formed.len() + 1 => r,
            Ok(_) => return Ok(Read::Chain),
            Err(e) => {
                warn!(
                    sluice.submission = sub.id,
                    "the affected reading failed; the work takes the queue: {e:#}"
                );
                return Ok(Read::Chain);
            }
        };
        if !reads[0].none() {
            return Ok(Read::Chain);
        }
        if let Some(((newest, _), _)) = formed.iter().zip(&reads[1..]).find(|(_, r)| !r.none()) {
            return Ok(Read::Behind(*newest, BesideWhy::Read));
        }
        Ok(Read::Beside {
            formed: on_tip,
            merged,
        })
    }

    /// Land the longest prefix of the chain whose verdicts allow it, one
    /// commit per submission, writing the intent before the branch moves.
    /// Returns what it chose: a landing, nothing, or a pass the signed
    /// results do not bear out read failed, after which the chain is
    /// arranged again.
    fn choose_landing(
        &self,
        line: &mut Line,
        gate: &Gate,
        chain: &[String],
        now: &str,
    ) -> Result<Chose> {
        let (base, rules) = (&gate.at, &gate.rules);
        let combinations = match landing::ready(line, rules, chain, now) {
            Ready::Nothing => return Ok(Chose::Nothing),
            Ready::Waits { .. } => return Ok(Chose::Nothing),
            Ready::Lands(combinations) => combinations,
        };
        // One whose run of a check that the gate got since waits, since the
        // store refused to plan it, lands nothing and stops nothing else.
        let lacks = forming::lacking(line, gate);
        if combinations.iter().any(|c| lacks.contains(&c.id)) {
            return Ok(Chose::Nothing);
        }
        // On a branch whose records any host may write, a landing reads its
        // verdict again from the signed results
        // (`a-landing-reads-its-verdict-again-from-the-signed-runs`), and its
        // commits name those that made files.
        let mut named = BTreeMap::new();
        if rules.signed {
            let prove = self.signed_on(line, gate, chain, &combinations, now)?;
            for (c, names) in prove.names(line, now) {
                named.insert(c.id, names);
            }
            match self.settle(line, now, Request::Prove(prove)).or_waits()? {
                // A pass that is not proven lands nothing.
                None => return Ok(Chose::Nothing),
                Some(changes) if !changes.is_empty() => return Ok(Chose::Unsigned),
                Some(_) => {}
            }
        }
        let subject = self
            .policy_at(base)?
            .map(|p| p.landing_subject)
            .unwrap_or_else(|| crate::policy::LANDING_SUBJECT.into());
        let mut parent = base.clone();
        let mut commits = Vec::new();
        for c in &combinations {
            // Each names its own verdict, or under deepest first the deepest
            // combination's, on which they land together.
            let verdict = landing::verdict_of(&combinations, c);
            let names = match named.remove(&c.id) {
                Some(Ok(names)) => names,
                Some(Err(lacks)) => {
                    warn!(
                        sluice.branch = %line.branch,
                        sluice.candidate = %c.revision,
                        "no signed result of {:?} can be named, and nothing lands", lacks.0
                    );
                    return Ok(Chose::Nothing);
                }
                None if verdict.id != c.id => Names::LaterEntry,
                None => Names::None,
            };
            let sub = line.sub(c.newest())?;
            // The tested tree with the work landed beside it.
            let tree_of = match self.carried(c)? {
                Carried::At(tree) => tree,
                Carried::Not => bail!(
                    "{} no longer forms with the work landed beside it",
                    c.revision
                ),
                // It lands once git merges the two again.
                Carried::Failed => return Ok(Chose::Nothing),
            };
            let commit = self.seams.branch.commit(
                &line.branch,
                &LandingCommit {
                    tree_of,
                    parent: parent.clone(),
                    head: sub.head.clone(),
                    message: landing_message(&subject, &line.branch, sub, verdict, base, &names),
                },
            )?;
            commits.push((sub.id, commit.clone()));
            parent = commit;
        }
        let land = landing::Land {
            gate: gate.clone(),
            chain: chain.to_vec(),
            commits,
        };
        // The store refused to take it, and it waits.
        Ok(
            match self.settle(line, now, Request::Land(land)).or_waits()? {
                None => Chose::Nothing,
                Some(_) => Chose::Landing,
            },
        )
    }

    /// The signed results on `landing`, the combinations of `chain` that may
    /// land, with this host's own reading of what one cannot change, asked
    /// only where a pass of it is signed by nobody.
    fn signed_on(
        &self,
        line: &Line,
        gate: &Gate,
        chain: &[String],
        landing: &[Candidate],
        now: &str,
    ) -> Result<landing::Prove> {
        // The results of the combinations it lands, and of the keys they
        // replayed or failed, which a pass elsewhere may prove.
        let landed = landing
            .iter()
            .fold(sluice_seams::ResultAsk::default(), |ask, c| {
                ask.combination(&c.revision)
            });
        let mine = self.results_over(line, &landed)?;
        let ask = mine.iter().fold(landed, |ask, r| ask.key(&r.task, &r.hash));
        let mut prove = landing::Prove {
            gate: gate.clone(),
            chain: chain.to_vec(),
            results: self.results_over(line, &ask)?,
            policy: format!("{}'s policy at {}", line.branch, gate.at.short()),
            // Read as the run's end reads it, so a fail passed over there is
            // passed over here.
            list: self.quarantine_list(&gate.rules),
            unaffected: BTreeMap::new(),
            making: BTreeMap::new(),
            before: Trailers::new(),
            unchanged: BTreeMap::new(),
            repairs: Vec::new(),
        };
        let tests = self.policy_at(&gate.at)?.map(|p| p.tests);
        if let Some(tests) = &tests {
            for c in landing {
                let making = self.making(&c.revision, &gate_of(c, &gate.rules), tests)?;
                prove.making.insert(c.id.clone(), making);
            }
            let all: Vec<Asked> = prove.making.values().flatten().cloned().collect();
            prove.before = self.named_at(&gate.at, &all)?;
            prove.repairs = self.repairs(line, gate, &prove.before, &all, now)?;
            for (c, tasks) in prove.to_read(line, now) {
                match self.unchanged(line, &c, &gate.at, tasks, tests) {
                    Ok(unchanged) => {
                        prove.unchanged.insert(c.id, unchanged);
                    }
                    Err(e) => warn!(
                        sluice.branch = %line.branch,
                        sluice.candidate = %c.revision,
                        "whether it changes the checks that make files could not be read; they \
                         run: {e:#}"
                    ),
                }
            }
        }
        let unsigned = prove.read(line, now).unsigned;
        if unsigned.is_empty() {
            return Ok(prove);
        }
        for (id, _) in unsigned {
            let Some(c) = line.candidate(&id) else {
                continue;
            };
            // This host's own reading, whatever the records say. One that
            // fails rules out nothing.
            match self.unaffected(line, c, &gate.at, &gate.rules, tests.as_ref()) {
                Ok(read) => {
                    prove.unaffected.insert(id, read);
                }
                Err(e) => warn!(
                    sluice.branch = %line.branch,
                    sluice.candidate = %c.revision,
                    "the affected reading failed; a pass that no signed result bears out stays \
                     unsigned: {e:#}"
                ),
            }
        }
        Ok(prove)
    }

    /// How many session runs may start now: the bound less the checks
    /// running on the host, and less the part of `reserved`, the runs kept
    /// for submissions' runs, that submissions' runs don't hold. A session
    /// run belongs to the host, not to a branch an instance serves, so
    /// every repository's runs count against it.
    pub fn session_capacity(&self, reserved: usize) -> Result<usize> {
        Ok(self.room(reserved)?.for_sessions())
    }

    /// The host's bound and what counts against it, every repository's
    /// runs, as `session_capacity` decides on it, for a person to read.
    pub fn room(&self, reserved: usize) -> Result<Room> {
        let running = self.seams.tests.running()?;
        let host = self.seams.tests.host_room()?;
        Ok(Room {
            bound: self.seams.tests.bound()?,
            queue: running.queue,
            sessions: running.sessions,
            reserve: reserved,
            cores: crate::overview::RoomCores {
                allocation: host.allocation.cores,
                queue: host.queue.cores,
                sessions: host.sessions.cores,
                reserve: reserved
                    .saturating_mul(host.share)
                    .min(host.allocation.cores),
                share: host.share,
            },
            memory: crate::overview::RoomMemory {
                allocation: host.allocation.memory,
                queue: host.queue.memory,
                sessions: host.sessions.memory,
            },
        })
    }

    /// Start candidates up to the window, and their runs this host takes as
    /// far as the host has room; first the runs of candidates under test
    /// opened again. A run is marked starting only with its part of the
    /// host's bound held, before the decision is written, and no further
    /// run is marked once the host holds none, nor any where the host is
    /// `barred` by a checkout it left: the parts it holds, by place. None
    /// of a candidate `waits` names opens.
    #[allow(clippy::too_many_arguments)]
    fn choose_starts(
        &self,
        line: &mut Line,
        rules: &Rules,
        home: Option<&str>,
        listed: bool,
        unmet: &Unmet,
        chain: &[String],
        waits: &BTreeSet<String>,
        barred: bool,
        now: &str,
    ) -> Result<Parts> {
        let mut parts = Parts::new();
        let mut full = barred;
        let reopened: Vec<(String, usize)> = chain
            .iter()
            .filter_map(|id| line.candidate(id))
            .filter(|c| c.state.under_test())
            .flat_map(|c| {
                c.runs
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| {
                        self.claimable(line, false, c, r, home, rules, listed, unmet, now)
                    })
                    .map(|(i, _)| (c.id.clone(), i))
                    .collect::<Vec<_>>()
            })
            .collect();
        for (id, i) in reopened {
            if full {
                break;
            }
            let c = line.candidate(&id).expect("a chain's candidate");
            let given = given_checks(c, &c.runs[i], rules);
            let cost = rules.cost_of(&given);
            let part = self.hold_for(RunKind::Queue, line, rules, &c.submissions, &cost)?;
            let Some(part) = part else {
                full = true;
                break;
            };
            let claim = runs::Claim {
                rules: rules.clone(),
                run: run_ref(&id, i),
                by: By::Host(self.claimer(home, listed)),
                every_check: false,
            };
            if self
                .settle(line, now, Request::Claim(claim))
                .or_waits()?
                .is_none()
            {
                continue;
            }
            parts.extend(place_in(line, &id, i).map(|place| (place, part)));
        }
        let opening_now = to_open(line, rules, chain);
        let mut held_back = waits.clone();
        let mut taken = BTreeMap::new();
        let mut held = Vec::new();
        for (n, id) in opening_now.iter().enumerate() {
            // Its settings could not be read this round, so none of it opens.
            if waits.contains(id) {
                continue;
            }
            // As it is with its runs open, by which they are placed.
            let mut opening = line.candidate(id).expect("a chain's candidate").clone();
            opening.runs = open_runs(&gate_of(&opening, rules), home);
            let mine = opening.runs.iter().position(|r| {
                self.claimable(line, false, &opening, r, home, rules, listed, unmet, now)
            });
            // A candidate this host would run starts only with room held
            // for it. On a branch whose records are on its remote, a lead
            // with no room opens it all the same, its runs open to every
            // host the branch accepts.
            let part = match mine {
                Some(i) if !full => {
                    let cost = rules.cost_of(&given_checks(&opening, &opening.runs[i], rules));
                    self.hold_for(RunKind::Queue, line, rules, &opening.submissions, &cost)?
                }
                _ => None,
            };
            if mine.is_some() && part.is_none() {
                full = true;
                if !rules.signed {
                    held_back.extend(opening_now[n..].iter().cloned());
                    break;
                }
            }
            if let (Some(run), Some(part)) = (mine, part) {
                opening.runs[run].state = RunState::Claimed;
                let by = self.peer.name.clone();
                taken.insert(id.clone(), machine::Taken { run, by });
                held.push((id.clone(), run, part));
            }
            // Open to another host's claim only once that host can fetch it.
            if let Err(e) = self.offer(&line.branch, &opening, rules, now) {
                let gate = self.gate_at(line, rules, home)?;
                self.sent_back_or(line, &gate, id, e, now)?;
                // Those behind it hold its work, and are formed again.
                taken.remove(id);
                held.retain(|(of, ..)| of != id);
                held_back.extend(opening_now[n..].iter().cloned());
                break;
            }
        }
        let open = forming::Open {
            gate: self.gate_at(line, rules, home)?,
            chain: chain.to_vec(),
            waits: held_back,
            taken,
        };
        self.settle(line, now, Request::Open(open)).or_waits()?;
        for (id, run, part) in held {
            parts.extend(place_in(line, &id, run).map(|place| (place, part)));
        }
        Ok(parts)
    }

    /// Whether `run` is this instance's: its claim names it, or the branch
    /// keeps no claims.
    fn mine(&self, run: &SystemRun) -> bool {
        run.holder().is_none_or(|h| h == self.peer.name)
    }

    /// This host, as what decides which runs it may take reads it: `home`
    /// is the policy's name for its system, and `listed` whether the policy
    /// lists its key ([`Sluice::key_listed`]).
    fn claimer(&self, home: Option<&str>, listed: bool) -> Claimer {
        Claimer {
            name: self.peer.name.clone(),
            signer: self.peer.signer.clone(),
            systems: self.peer.systems.clone(),
            home: home.map(str::to_string),
            listed,
        }
    }

    /// Whether this instance takes `run`, one of the runs `c` holds, of a
    /// combination of `line` or `asked` for: one it may take, on a host that does not
    /// wait to try the branch on that system again after a start that
    /// failed, and that meets what the branch's runs ask of it, which is
    /// looked at only here, once a round. A host that waits may take the
    /// run all the same ([`Claimer::may_take`]), so its wait ends no run as
    /// untaken, and it turns none down.
    #[allow(clippy::too_many_arguments)]
    fn claimable(
        &self,
        line: &Line,
        asked: bool,
        c: &dyn HoldsRuns,
        run: &SystemRun,
        home: Option<&str>,
        rules: &Rules,
        listed: bool,
        unmet: &Unmet,
        now: &str,
    ) -> bool {
        self.claimer(home, listed).may_take(c, run, rules)
            && !waits_there(line, &self.peer.name, run, asked, now)
            && self.meets(unmet)
    }

    /// Whether this host meets what `unmet`'s limits ask of it, what its
    /// executor holds and, where they ask for one, a container engine that
    /// answers, read from the host once a round. A look that fails says so
    /// as what it lacks: the host could not show it meets them.
    fn meets(&self, unmet: &Unmet) -> bool {
        unmet
            .looked
            .get_or_init(|| match self.seams.tests.unmet(&unmet.limits) {
                Ok(why) => why,
                Err(e) => Some(format!("looking at the host failed: {e:#}")),
            })
            .is_none()
    }

    /// Name this host, with what the round's look found it lacks, on each
    /// open run it may take, where it has not said so for that reason
    /// already, logging each once. A host signing as a signer the gate
    /// trusts with a key the branch's policy does not list says so too, on
    /// each open run it would take with a listed key, so no lead waits
    /// on it.
    fn note_declined(
        &self,
        line: &mut Line,
        rules: &Rules,
        home: Option<&str>,
        listed: bool,
        unmet: &Unmet,
        now: &str,
    ) -> Result<()> {
        let Some(why) = self.declines(rules, listed, unmet) else {
            return Ok(());
        };
        let decline = runs::Decline {
            rules: rules.clone(),
            host: self.claimer(home, listed),
            why: Words::of(&why),
        };
        self.settle(line, now, Request::Decline(decline))
            .or_waits()?;
        Ok(())
    }

    /// Why this host turns down the open runs it would otherwise take: what
    /// the round's look found it lacks, or, on a branch whose records are
    /// on its remote, that it signs as a signer the gate trusts with a key
    /// the branch's policy does not list. `None` where it turns down none.
    fn declines(&self, rules: &Rules, listed: bool, unmet: &Unmet) -> Option<String> {
        if let Some(why) = unmet.found() {
            return Some(why.to_string());
        }
        let signer = self.peer.signer.as_deref()?;
        (rules.signed && !listed && rules.claims.contains_key(signer)).then(|| {
            format!("the branch's policy lists no key this host signs with for the signer {signer}")
        })
    }

    /// Whether `branch`'s policy at `tip`, the revision the round read,
    /// lists the key this host signs with for the signer it signs as, asked
    /// of the records, which hold the keys, once where a round claims
    /// (`a-run-is-taken-only-by-its-system-and-a-listed-key`). A branch
    /// whose records are the host's own files, or a host that signs
    /// nothing, asks nothing.
    fn key_listed(&self, branch: &str, tip: &Rev, rules: &Rules) -> Result<bool> {
        match self.signs()? {
            Some(who) if rules.signed => self.seams.state.lists(branch, tip, &who),
            _ => Ok(false),
        }
    }

    /// Refuse a host whose `[runs] systems` names a system it is not, by
    /// the policy of any branch with records. A branch whose tip or policy
    /// cannot be read is passed by
    /// (`a-branch-that-cannot-be-read-is-refused-alone`): its own round
    /// reads the same policy once it reads.
    pub fn check_host_systems(&self) -> Result<()> {
        let Some(names) = &self.peer.systems else {
            return Ok(());
        };
        let p = self.seams.tests.platform()?;
        for b in self.seams.state.branches()? {
            let read = self
                .seams
                .branch
                .held(&b)
                .and_then(|tip| tip.map(|tip| self.policy_at(&tip)).transpose());
            let Ok(Some(Some(policy))) = read else {
                continue;
            };
            for n in names {
                if let Some(s) = policy.systems.get(n) {
                    if s.os != p.os || s.arch != p.arch {
                        bail!(
                            "[runs] systems names {n}, which is {} on {}; this host is {} on {}",
                            s.os,
                            s.arch,
                            p.os,
                            p.arch
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Claim for a pool each open run of a candidate under test that no
    /// live instance able to take it has room for by its last sign of
    /// life, the policy's pools tried in order
    /// (`a-pool-gets-a-run-only-when-no-live-host-has-room`); its job is
    /// dispatched by [`Sluice::perform_dispatches`]. A pool that waits to
    /// try the branch on the run's system again after a start that failed
    /// is passed over, and so is the room of a host that waits. Of the pool
    /// then chosen, the claim holds only the checks that the combination can
    /// change ([`Sluice::spared`]); where there are none the run is ended
    /// with no claim, which is no start of the pool and leaves its fault as
    /// it stands (`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`).
    /// A run whose checks only the work ahead changes stays open until that
    /// work has landed ([`Sluice::waits_behind`]).
    #[allow(clippy::too_many_arguments)]
    fn launch_on_pools(
        &self,
        line: &mut Line,
        rules: &Rules,
        home: Option<&str>,
        listed: bool,
        unmet: &Unmet,
        open: Vec<(RunOwner, usize)>,
        now: &str,
    ) -> Result<()> {
        let branch = &line.branch.clone();
        if !rules.signed {
            return Ok(());
        }
        let Some(base) = line.doc.base.clone() else {
            return Ok(());
        };
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(());
        };
        // A pool of hosts is sent nothing: its machines claim runs
        // themselves.
        if !policy.pools.iter().any(|p| p.starts_jobs()) {
            return Ok(());
        }
        // Each live host's room by its last sign of life: its allocation
        // less the cores and memory it holds, and its even share. One that
        // gives no allocation, an older host's, has none: it claims by its
        // own room (design 8 of
        // `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
        let mut rooms: Vec<(
            String,
            Option<String>,
            Option<String>,
            Option<sluice_seams::HostRoom>,
        )> = Vec::new();
        for (host, (_, beat)) in self.seams.state.beats()? {
            if host == self.peer.name
                || host.starts_with("pool/")
                || self.lapsed(branch, &host, now, &[], None, None)?
            {
                continue;
            }
            let room = beat.room();
            rooms.push((host, beat.signer, beat.system, room));
        }
        // A host whose signer may claim no run of the system takes none
        // (`a-claim-counts-only-when-its-signer-may-make-it`;
        // boomdrive-design's ruling of 2026-11-16).
        let trusted = |signer: &str, system: Option<&str>| {
            rules
                .claims
                .get(signer)
                .is_some_and(|(confined, _)| !rules.confined || *confined)
                && rules.may_claim(signer, system)
        };
        // This host's own room, from its own count: it decides no start,
        // each of which holds its own part; the lead reads it only to tell
        // whether it would take a run itself before it asks a pool.
        let mut lead_room = self.seams.tests.host_room()?;
        let asked = open.iter().any(|(c, _)| c.asked());
        // When this host last found room for each open run, or first saw
        // it open, by its own clock (design 10 of
        // `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
        let mut waits = self.seams.state.pool_waits(branch)?;
        let kept = waits.clone();
        let mut seen = BTreeSet::new();
        let mut unpushing = BTreeMap::new();
        for (c, i) in open {
            // Placed and costed by the names an asked run was asked by.
            let (id, run) = (&c.id, &c.placed(i));
            let key = format!("{id}/{i}");
            seen.insert(key.clone());
            // Its tree was refused as a run of it before this one was read.
            if !line.owners_at_work(asked).any(|x| x.id == *id) {
                continue;
            }
            // A live instance that may take it, with room for its cost,
            // comes first, where every check of it may run on that host by
            // the signer it signs as; a run counts no room of a host outside
            // its places, and one kept to pools that start jobs goes to its
            // pool at once
            // (`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).
            let checks = placed_checks(&c, run, rules);
            let cost = rules.cost_of(&given_checks(&c, run, rules));
            let mut could =
                self.claimable(line, c.asked(), &c, run, home, rules, listed, unmet, now);
            if could {
                // An asked run this host has room for was offered to it
                // before the pools were asked, and refused for the queue.
                let fits = crate::costs::fits(&lead_room, &cost).filter(|_| !asked);
                if let Some(held) = fits {
                    lead_room.holds = lead_room.holds.plus(&held);
                    waits.insert(key, now.to_string());
                    continue;
                }
            }
            // A live host that may take it, with room for its cost there,
            // the even share of that host where a check declares none.
            let mut taker = None;
            for (host, signer, system, room) in rooms.iter_mut() {
                let may = signer.as_deref().is_some_and(|s| {
                    trusted(s, run.system.as_deref()) && rules.may_run_on(&checks, Some(s))
                }) && (run.system.is_none() || *system == run.system)
                    // One that turned the run down takes it no more, so its
                    // room keeps the run from no pool.
                    && !run.declined.contains_key(host.as_str())
                    && !waits_there(line, host, run, c.asked(), now);
                if !may {
                    continue;
                }
                could = true;
                let Some(room) = room.as_mut() else {
                    continue;
                };
                if let Some(held) = crate::costs::fits(room, &cost) {
                    taker = Some((room, held));
                    break;
                }
            }
            if let Some((room, held)) = taker {
                room.holds = room.holds.plus(&held);
                waits.insert(key, now.to_string());
                continue;
            }
            // A take that nobody waits for goes to no pool while a live host
            // can take it, however long it waits, past its hour too. It
            // keeps since when it waits, for work that joins its branch
            // (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).
            if could && crate::takes::nobody_waits_for(line, rules, &c.submissions).is_some() {
                waits.entry(key).or_insert_with(|| now.to_string());
                continue;
            }
            // The first pool that starts jobs with a runner of the run's
            // system, whose signer the gate trusts, where every check of it
            // may run, that the branch's own fault does not make unusable,
            // and that does not wait to try the branch there again.
            // One that this host cannot ask is none, and the status says why.
            let mut unusable = self.unusable_pools(branch, &policy, &c)?;
            for (pool, why) in self.unpushing_pools(rules, &policy, &c, &checks)? {
                unpushing.insert((id.clone(), i, pool.clone()), why);
                unusable.insert(pool);
            }
            let mut may = policy.pools.iter().filter(|p| {
                p.starts_jobs()
                    && trusted(&p.signer, run.system.as_deref())
                    && match &run.system {
                        Some(s) => p.runners.contains_key(s),
                        None => !p.runners.is_empty(),
                    }
                    && rules.may_run_in_pool(&checks, &p.name)
                    && !unusable.contains(&p.name)
                    && !waits_there(
                        line,
                        &start_failures::pool_name(&p.name),
                        run,
                        c.asked(),
                        now,
                    )
            });
            let mut unasked = None;
            let pool = may.find(|p| {
                match self
                    .seams
                    .tests
                    .cannot_ask(&p.kind.0, &p.name, rules.remote.as_deref())
                {
                    Some(why) => {
                        unasked.get_or_insert((&p.name, why));
                        false
                    }
                    None => true,
                }
            });
            let Some(pool) = pool else {
                if let Some((name, why)) = unasked {
                    self.note_pool_refused(branch, name, &why);
                }
                continue;
            };
            // While a live host that could take it is full, it waits the
            // pool's usual start, from the last round that found room for
            // it or else the first that saw it open; a run no live host
            // can take, or bound for a pool with no usual start, goes at
            // once.
            if let (true, Some(usual)) = (could, line.doc.usual_start(&pool.name)) {
                let since = waits
                    .entry(key.clone())
                    .or_insert_with(|| now.to_string())
                    .clone();
                if still_waits(&since, usual as f64, now) {
                    continue;
                }
            }
            let waited = waits.remove(&key);
            let spared = self.spared(line, &base, rules, &policy.tests, id, i, now)?;
            let every_check = spared.is_none();
            let spared = spared.unwrap_or_default();
            if !spared.is_empty() {
                let whole = spared.len() == run.checks.len();
                let gate = self.gate_at(line, rules, None)?;
                if whole && !self.passes_unrun(line, &c, &gate, now)? {
                    continue;
                }
                let spare = runs::Spare {
                    gate,
                    run: run_ref(id, i),
                    checks: Some(spared),
                };
                if self
                    .settle(line, now, Request::Spare(spare))
                    .or_waits()?
                    .is_none()
                    || whole
                {
                    continue;
                }
            }
            // It keeps how long it waited for room, so nothing holds it back
            // once the one ahead of it has landed.
            if !every_check && self.waits_behind(line, &base, rules, &policy.tests, id, i) {
                waits.extend(waited.map(|since| (key, since)));
                continue;
            }
            // The job's `sluice job run` fetches the combination by its own
            // ref, so it is on the remote before the claim is written.
            if let Err(e) = self.push_combination(branch, id, &c.revision) {
                let gate = self.gate_at(line, rules, home)?;
                self.sent_back_or(line, &gate, id, e, now)?;
                continue;
            }
            // The claim is written first; the job is dispatched by the
            // round's perform, once the pool answers that no job of the
            // claim is there.
            let claim = runs::Claim {
                rules: rules.clone(),
                run: run_ref(id, i),
                by: By::Pool(machine::pool_claim(
                    &pool.name,
                    line.doc.next_place,
                    &c.revision,
                )),
                every_check,
            };
            self.settle(line, now, Request::Claim(claim)).or_waits()?;
        }
        // A run no longer open waits for nothing. Those of the other kind,
        // the queue's or the asked, are not this look's.
        let of_asked = |key: &str| {
            let id = key.rsplit_once('/').map_or(key, |(id, _)| id);
            line.doc.asked.iter().any(|a| a.id == id)
        };
        waits.retain(|key, _| seen.contains(key) || of_asked(key) != asked);
        if waits != kept {
            self.seams.state.keep_pool_waits(branch, &waits)?;
        }
        let of_others = line.own.unpushing.iter();
        let of_others = of_others.filter(|((id, i, _), _)| of_asked(&format!("{id}/{i}")) != asked);
        unpushing.extend(of_others.map(|(of, why)| (of.clone(), why.clone())));
        if unpushing != line.own.unpushing {
            line.own.unpushing = unpushing.clone();
            let state = self.seams.state;
            state.change_own(branch, &mut |own| own.unpushing.clone_from(&unpushing))?;
        }
        Ok(())
    }

    /// The pools of `policy` that take no run of `c` that holds `checks`, each
    /// with why: a check of it makes files, the branch pushes its runs' files,
    /// and the policy that the pool's workflow runs from names no push, so no
    /// pass of the run would answer it. A tree whose tasks the runner does not
    /// list keeps the run from no pool, which judges it.
    fn unpushing_pools(
        &self,
        rules: &Rules,
        policy: &Policy,
        c: &RunOwner,
        checks: &[String],
    ) -> Result<Vec<(String, String)>> {
        let mut found = Vec::new();
        if !rules.pushes {
            return Ok(found);
        }
        for pool in policy.pools.iter().filter(|p| p.starts_jobs()) {
            let Some(signer) = policy.signers.get(&pool.signer) else {
                continue;
            };
            let Some(from) = self
                .seams
                .tests
                .workflow_branch(&signer.identity, rules.remote.as_deref())
            else {
                continue;
            };
            let pushes = match self.seams.branch.held(&from)? {
                Some(at) => self.pool_pushes(&at, &pool.name)?,
                None => false,
            };
            if !pushes {
                let why = format!(
                    "it runs from {from}, whose {} names no [cache] push",
                    crate::policy::POLICY_PATH
                );
                found.push((pool.name.clone(), why));
            }
        }
        if found.is_empty() {
            return Ok(found);
        }
        let key = (c.revision.clone(), checks.to_vec());
        let held = match self.policies.held.get(&key) {
            Some(held) => held,
            None => {
                let asked = self.seams.tests.tasks_of(&TasksOf {
                    required: checks.to_vec(),
                    tests: policy.tests.clone(),
                    at: c.revision.clone(),
                    run_alone: true,
                });
                let Ok(held) = asked else {
                    return Ok(Vec::new());
                };
                self.policies.held.keep(key, held.clone());
                held
            }
        };
        match held.values().all(|h| h.makes_files.is_empty()) {
            true => Ok(Vec::new()),
            false => Ok(found),
        }
    }

    /// Whether the jobs of `pool` push what they make where its workflow runs
    /// from `commit`: the policy there names the pool and a push.
    fn pool_pushes(&self, commit: &Rev, pool: &str) -> Result<bool> {
        let policy = self.policy_at(commit)?;
        Ok(policy.is_some_and(|p| p.cache.is_some() && p.pools.iter().any(|x| x.name == pool)))
    }

    /// Whether the run that a pool's workflow ran from `commit` pushed the
    /// files that its results name: what the policy there says of `pool`, and
    /// never what the job says. A commit that this host lacks is brought from
    /// the branch that `signer`'s workflow runs from.
    pub fn pool_pushed(
        &self,
        signer: &(String, sluice_seams::Setting),
        commit: &Rev,
        pool: &str,
        remote: Option<&str>,
    ) -> Result<bool> {
        if !self.seams.branch.holds(commit)? {
            if let Some(from) = self.seams.tests.workflow_branch(signer, remote) {
                self.seams.branch.named(&from, commit.as_str())?;
            }
        }
        self.pool_pushes(commit, pool)
    }

    /// Each open run of `chain` that the branch's own lists leave nowhere to
    /// run is ended for the checks that its combination cannot change.
    fn spare_nowhere(
        &self,
        line: &mut Line,
        rules: &Rules,
        chain: &[String],
        now: &str,
    ) -> Result<()> {
        let Some(base) = line.doc.base.clone() else {
            return Ok(());
        };
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(());
        };
        let under_test = chain.iter().filter_map(|id| line.candidate(id));
        let open: Vec<(RunOwner, usize)> = under_test
            .filter(|c| c.state.under_test())
            .map(RunOwner::from)
            .flat_map(unclaimed)
            .collect();
        for (c, i) in open {
            let places = rules.run_places(&placed_checks(&c, &c.runs[i], rules));
            // Or its tree was refused as a run of it before this one was read.
            let gone = !line.owners_at_work(false).any(|x| x.id == c.id);
            if gone || !places.is_some_and(|p| p.is_empty()) {
                continue;
            }
            let spared = self.spared(line, &base, rules, &policy.tests, &c.id, i, now)?;
            let spared = spared.unwrap_or_default();
            let whole = spared.len() == c.runs[i].checks.len();
            let gate = self.gate_at(line, rules, None)?;
            if spared.is_empty() || (whole && !self.passes_unrun(line, &c, &gate, now)?) {
                continue;
            }
            let spare = runs::Spare {
                gate,
                run: run_ref(&c.id, i),
                checks: Some(spared),
            };
            self.settle(line, now, Request::Spare(spare)).or_waits()?;
        }
        Ok(())
    }

    /// The gate that `branch` had at `rev`, a revision that it left behind. A
    /// policy there that this sluice refuses asked for no check: nobody can
    /// change it any more, and no verdict under it covers a gate of now.
    fn rules_left(&self, branch: &str, rev: &Rev) -> Result<Option<Rules>> {
        self.rules_in_force(branch, rev).or_else(|e| {
            // It was read, so what it says is refused.
            match self.seams.branch.read_file(rev, crate::policy::POLICY_PATH) {
                Ok(_) => Ok(None),
                Err(_) => Err(e),
            }
        })
    }

    /// `rules` as the gate in force at the revision that `line` stands on,
    /// with the gate of the revision that the last landing landed on.
    fn gate_at(&self, line: &Line, rules: &Rules, home: Option<&str>) -> Result<Gate> {
        let at = line.doc.base.clone();
        let before = line.doc.named.before.as_ref().map(Rev::new);
        let before = before.map(|at| self.rules_left(&line.branch, &at));
        Ok(Gate {
            at: at.with_context(|| format!("{} was never read", line.branch))?,
            rules: rules.clone(),
            home: home.map(str::to_string),
            // Where it had no gate, it asked for no check.
            before: before.transpose()?.map(Option::unwrap_or_default),
        })
    }

    /// The checks of run `i` of `id`, bound for a pool, that no job need
    /// start for, since its combination cannot change them: what the reading
    /// of [`Sluice::unaffected`] rules out, asked once for each combination
    /// ([`Sluice::unaffected_kept`]). A follow-up is spared whole or not at
    /// all, since it runs every check it holds. None, asking nothing, for an asked
    /// run, a run given no check by name, one that a replay nothing proved
    /// left to run again, and one of a candidate whose runs run every check.
    /// Where the reading fails, or the gate in force asks for more than the
    /// one before it, there is no answer, and the candidate becomes such a one, so that its
    /// jobs narrow nothing by a reading of their own
    /// (`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`).
    #[allow(clippy::too_many_arguments)]
    fn spared(
        &self,
        line: &mut Line,
        base: &Rev,
        rules: &Rules,
        tests: &sluice_seams::Settings,
        id: &str,
        i: usize,
        now: &str,
    ) -> Result<Option<Vec<String>>> {
        let Some(c) = line.candidate(id) else {
            return Ok(Some(Vec::new()));
        };
        let run = &c.runs[i];
        if c.every_check || run.checks.is_empty() || run.no_replay {
            return Ok(Some(Vec::new()));
        }
        // No verdict covers what a reading would be of, so its job runs every
        // check.
        if !self.gate_at(line, rules, None)?.covered(line) {
            return Ok(None);
        }
        let c = line.candidate(id).expect("read above");
        // One formed on another revision is read against none.
        if c.on != *base {
            return Ok(Some(Vec::new()));
        }
        let read = match self.unaffected_kept(c, base, base, rules, tests) {
            Ok(read) => read,
            Err(e) => {
                warn!(
                    sluice.branch = %line.branch,
                    sluice.candidate = %c.revision,
                    "the affected reading failed; a pool's job runs every check: {e:#}"
                );
                let spare = runs::Spare {
                    gate: self.gate_at(line, rules, None)?,
                    run: run_ref(id, i),
                    checks: None,
                };
                self.settle(line, now, Request::Spare(spare)).or_waits()?;
                return Ok(None);
            }
        };
        let checks = run.checks.iter();
        let spared: Vec<String> = checks
            .filter(|check| read.checks.contains(*check))
            .cloned()
            .collect();
        Ok(Some(
            match run.follows.is_some() && spared.len() < run.checks.len() {
                true => Vec::new(),
                false => spared,
            },
        ))
    }

    /// Each run of `branch` written claimed by a pool's claim whose job is
    /// not yet dispatched has it dispatched once the pool answers that no
    /// job of the claim is there, and is marked dispatched, as it is where
    /// the pool answers one is, sending nothing; the claim's event is
    /// logged with it, carrying the forge's words where the dispatch's
    /// answer was not read, which is never sent again. A dispatch the forge
    /// refused ends the run with no outcome, naming the refusal, closed,
    /// its follow-up the lead's to open, is kept as the pool's fault, and
    /// fails the round with the forge's words. A run whose tree names no
    /// setup that sluice can read for its pool on GitHub gets no job, and
    /// the round goes on: a combination fails the settings check
    /// ([`Sluice::refused_dispatch`]), and an asked revision, which has
    /// landed, is kept as the pool's fault ([`Sluice::setup_unread`]).
    fn perform_dispatches(&self, branch: &str, asked: bool) -> Result<()> {
        let line = self.read_line(branch)?;
        // A combination whose every submission left the queue, or is to leave
        // it, is dropped by the next decision, so no job is started for it.
        let leaves = line.doc.named.owed();
        let wanted = |c: &RunOwner| {
            let mut live = c.submissions.iter().filter_map(|id| line.subs.get(id));
            c.asked() || live.any(|s| !s.state.is_out() && !leaves.contains(&s.id))
        };
        let undispatched: Vec<(RunOwner, usize)> = line
            .owners_at_work(asked)
            .filter(wanted)
            .flat_map(|c| {
                c.runs
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| {
                        r.state == RunState::Claimed
                            && r.claim.as_ref().is_some_and(|k| {
                                k.by.starts_with("pool/") && k.dispatched.is_none()
                            })
                    })
                    .map(|(i, _)| (c.clone(), i))
                    .collect::<Vec<_>>()
            })
            .collect();
        if undispatched.is_empty() {
            return Ok(());
        }
        let Some(base) = line.doc.base.clone() else {
            return Ok(());
        };
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(());
        };
        let rules = self.gate(branch, &base)?;
        for (c, i) in undispatched {
            let run = &c.runs[i];
            let claim = run.holder().expect("a pool's claim").to_string();
            let name = claim.split('/').nth(1).unwrap_or_default();
            let Some(pool) = job_pool(&policy.pools, name) else {
                continue;
            };
            // A job the pool could not be asked of is read as it stood:
            // nothing is started for it this round.
            let job = match self.seams.tests.job(
                &pool.kind,
                &pool.runners,
                &claim,
                rules.remote.as_deref(),
            ) {
                Ok(job) => {
                    self.note_read_of_pool(branch, &pool.name);
                    job
                }
                Err(e) => {
                    self.note_pool_refused(branch, &pool.name, &format!("{e:#}"));
                    continue;
                }
            };
            // Its machines take the setup that the tree under test names.
            if matches!(job, Job::None) && pool.starts_jobs() {
                self.fetch_lacking(branch, &c)?;
                if let Err(why) = self.setup_at(&c.revision, &pool.name)? {
                    // A combination's own tree, so its fault to be blamed
                    // for, unless the branch has the same.
                    if !c.asked() {
                        self.refused_dispatch(branch, &c, i, &claim, &pool.name, why, &rules)?;
                        continue;
                    }
                    self.setup_unread(branch, &c, i, &claim, &pool.name, &rules, &why)?;
                    continue;
                }
            }
            let unanswered = match job {
                Job::None => {
                    let runner = match &run.system {
                        Some(s) => pool.runners.get(s).cloned(),
                        None => pool.runners.values().next().cloned(),
                    }
                    .unwrap_or_default();
                    let signer = policy
                        .signers
                        .get(&pool.signer)
                        .map(|s| s.identity.clone())
                        .expect("a pool's signer is one the policy names");
                    let (checks, since) = given_in_pool(&line, &c, run, &base, &rules);
                    let (since, always) = self.with_always(&c, run, since, (&rules, &policy.tests));
                    let launch = sluice_seams::Launch {
                        pool: pool.name.clone(),
                        kind: pool.kind.clone(),
                        signer,
                        runner,
                        remote: rules.remote.clone(),
                        branch: branch.to_string(),
                        base: base.clone(),
                        candidate: (!c.asked()).then(|| c.id.clone()),
                        combination: c.revision.clone(),
                        checks,
                        since,
                        always,
                        no_replay: run.no_replay,
                        system: run.system.clone(),
                        claim: claim.clone(),
                    };
                    let launched = RefCell::new(None);
                    let begin = Begin {
                        kind: ActKind::Dispatch,
                        target: format!("{} {}", pool.name, things::run_name(&run_ref(&c.id, i))),
                    };
                    self.act(branch, &begin, &|| {
                        let sent = self.seams.tests.launch(&launch);
                        let came = match &sent {
                            Ok(()) => ActCame::done(),
                            // A process that stopped here records no end.
                            Err(e) if sluice_seams::stopped(e) => {
                                return sent.map(|()| ActCame::done())
                            }
                            Err(e) if sluice_seams::unanswered(e) => {
                                ActCame::unknown(format!("{e:#}"))
                            }
                            Err(e) => ActCame::failed(format!("{e:#}")),
                        };
                        *launched.borrow_mut() = Some(sent);
                        Ok(came)
                    })?;
                    let Some(launched) = launched.into_inner() else {
                        // Another thread made it, and the next round reads
                        // the run.
                        continue;
                    };
                    match launched {
                        Ok(()) => None,
                        Err(e) if sluice_seams::unanswered(&e) => Some(format!("{e:#}")),
                        Err(e) => {
                            let why = format!("{NOT_STARTED}{e:#}");
                            let host = start_failures::pool_name(&pool.name);
                            let failed = StartFailed {
                                step: StartFailed::DISPATCH.into(),
                                words: capped(&format!("{e:#}")),
                            };
                            let not_run = lost(&given_checks(&c, run, &rules), &why);
                            let how = How::NotStarted {
                                host: host.clone(),
                                failed: failed.clone(),
                                not_run,
                            };
                            let end = End {
                                run: run_ref(&c.id, i),
                                hold: Hold::Claimed(claim.clone()),
                                rules: rules.clone(),
                                left: false,
                                how,
                            };
                            let (_, begun) =
                                self.update(branch, |l| self.end_in(l, &self.now(), end.clone()))?;
                            if begun {
                                warn_unstarted(branch, &host, &failed);
                            }
                            return Err(e);
                        }
                    }
                }
                Job::Queued | Job::Running { .. } | Job::Unstarted { .. } | Job::Ended { .. } => {
                    None
                }
            };
            let sent = runs::Dispatched {
                run: run_ref(&c.id, i),
                claim,
                unanswered,
            };
            self.update(branch, |l| {
                self.settle(l, &self.now(), Request::Dispatched(sent.clone()))
                    .or_waits()?;
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Run `i` of `c`, claimed for `pool` by `claim`, whose tree's setup
    /// cannot be read, for `why`: no job is started for it, since the job's
    /// machine could install nothing for the tree. As a run whose tests
    /// could not start, it ends with no outcome, counts toward no runs in a
    /// row and blames nobody, its follow-up the lead's to open; the queue
    /// keeps the fault for the pool and the run's system, at the step
    /// `setup`, in the same write, and the operator is told as it begins.
    /// The pool waits before it gets a run of the branch on that system
    /// again, and the tree is read again only then
    /// (`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`,
    /// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12).
    #[allow(clippy::too_many_arguments)]
    fn setup_unread(
        &self,
        branch: &str,
        c: &RunOwner,
        i: usize,
        claim: &str,
        pool: &str,
        rules: &Rules,
        why: &str,
    ) -> Result<()> {
        let host = start_failures::pool_name(pool);
        let failed = StartFailed {
            step: StartFailed::SETUP.into(),
            words: capped(why),
        };
        let given = given_checks(c, &c.runs[i], rules);
        let end = End {
            run: run_ref(&c.id, i),
            hold: Hold::Claimed(claim.into()),
            rules: rules.clone(),
            left: false,
            how: How::NotStarted {
                host: host.clone(),
                failed: failed.clone(),
                not_run: lost(&given, &format!("could not start: {why}")),
            },
        };
        let (_, begun) = self.update(branch, |l| self.end_in(l, &self.now(), end.clone()))?;
        if begun {
            warn_unstarted(branch, &host, &failed);
        }
        Ok(())
    }

    /// Whether the job that the open act `act` starts may be there: not so
    /// only where the pool says that no job has its run's claim.
    pub(crate) fn has_job(&self, branch: &str, act: &sluice_seams::OpenAct) -> Result<bool> {
        let line = self.read_line(branch)?;
        let of = act.target.rsplit_once(' ');
        let run = of.and_then(|(_, run)| machine::run_of_id(run));
        let claim = run.and_then(|run| {
            let owner = line.owner(&run.owner)?;
            Some(owner.runs.get(run.run)?.holder()?.to_string())
        });
        let (Some(claim), Some(base)) = (claim, line.doc.base.clone()) else {
            return Ok(true);
        };
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(true);
        };
        let name = claim.split('/').nth(1).unwrap_or_default();
        let Some(pool) = job_pool(&policy.pools, name) else {
            return Ok(true);
        };
        let remote = self.gate(branch, &base)?.remote;
        let tests = self.seams.tests;
        Ok(
            match tests.job(&pool.kind, &pool.runners, &claim, remote.as_deref()) {
                Ok(job) => {
                    self.note_read_of_pool(branch, &pool.name);
                    !matches!(job, Job::None)
                }
                Err(e) => {
                    self.note_pool_refused(branch, &pool.name, &format!("{e:#}"));
                    true
                }
            },
        )
    }

    /// Whether the run job of the pool's job under `claim` runs; not so for
    /// any claim that is no pool's.
    fn job_started(
        &self,
        branch: &str,
        claim: &str,
        pools: &[crate::policy::Pool],
        remote: Option<&str>,
    ) -> Result<Option<String>> {
        let Some(rest) = claim.strip_prefix("pool/") else {
            return Ok(None);
        };
        let name = rest.split('/').next().unwrap_or_default();
        let Some(p) = job_pool(pools, name) else {
            return Ok(None);
        };
        // A job the pool could not be asked of is read as it stood,
        // still claimed.
        Ok(
            match self.seams.tests.job(&p.kind, &p.runners, claim, remote) {
                Ok(Job::Running { since }) => {
                    self.note_read_of_pool(branch, &p.name);
                    Some(since)
                }
                Ok(_) => {
                    self.note_read_of_pool(branch, &p.name);
                    None
                }
                Err(e) => {
                    self.note_pool_refused(branch, &p.name, &format!("{e:#}"));
                    None
                }
            },
        )
    }

    /// Whether a live executor may take `run`, one of the runs `c` holds:
    /// this host, where it may claim it and meets what the branch's runs
    /// ask of it; a host whose sign of life has not lapsed by this host's
    /// own observation, that takes the run's system, signs as a signer the
    /// gate trusts on whose hosts every check of the run may run, and has
    /// not turned the run down; or a pool that starts jobs the policy lists
    /// for the run's system, `pools`, whose signer the gate trusts.
    #[allow(clippy::too_many_arguments)]
    fn takeable(
        &self,
        branch: &str,
        c: &dyn HoldsRuns,
        run: &SystemRun,
        home: Option<&str>,
        rules: &Rules,
        listed: bool,
        unmet: &Unmet,
        pools: &[crate::policy::Pool],
        now: &str,
    ) -> Result<bool> {
        if self.claimer(home, listed).may_take(c, run, rules) && self.meets(unmet) {
            return Ok(true);
        }
        // A signer that may claim no run of the system takes none
        // (`a-claim-counts-only-when-its-signer-may-make-it`;
        // boomdrive-design's ruling of 2026-11-16).
        let trusted = |signer: &str| {
            rules
                .claims
                .get(signer)
                .is_some_and(|(confined, _)| !rules.confined || *confined)
                && rules.may_claim(signer, run.system.as_deref())
        };
        if !rules.signed {
            return Ok(false);
        }
        // Only a pool, or a live host, where every check of the run may run
        // (`a-policy-lists-where-a-check-may-run@840893b4924b`).
        let checks = placed_checks(c, run, rules);
        if pools.iter().any(|p| {
            p.starts_jobs()
                && trusted(&p.signer)
                && match &run.system {
                    Some(s) => p.runners.contains_key(s),
                    None => !p.runners.is_empty(),
                }
                && rules.may_run_in_pool(&checks, &p.name)
        }) {
            return Ok(true);
        }
        self.another_host_takes(branch, run, &checks, rules, now)
    }

    /// Whether a host other than this one, and no pool, may take `run`: its
    /// sign of life has not lapsed by this host's own observation, it takes
    /// the run's system, it signs as a signer the gate trusts and lets claim
    /// that system, and it has not turned the run down.
    fn another_host_takes(
        &self,
        branch: &str,
        run: &SystemRun,
        checks: &[String],
        rules: &Rules,
        now: &str,
    ) -> Result<bool> {
        // A signer that may claim no run of the system takes none
        // (`a-claim-counts-only-when-its-signer-may-make-it`;
        // boomdrive-design's ruling of 2026-11-16).
        let trusted = |signer: &str| {
            rules
                .claims
                .get(signer)
                .is_some_and(|(confined, _)| !rules.confined || *confined)
                && rules.may_claim(signer, run.system.as_deref())
        };
        for (host, (_, beat)) in self.seams.state.beats()? {
            if host == self.peer.name
                || host.starts_with("pool/")
                || run.declined.contains_key(&host)
            {
                continue;
            }
            if !beat
                .signer
                .as_deref()
                .is_some_and(|s| trusted(s) && rules.may_run_on(checks, Some(s)))
            {
                continue;
            }
            let takes = match &run.system {
                None => true,
                Some(s) => beat.system.as_ref() == Some(s) || beat.systems.contains(s),
            };
            if takes && !self.lapsed(branch, &host, now, &[], None, None)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Push the combination `c`, under test, where one of its runs is open with no claim and another host may take it
    /// ([`Sluice::another_host_takes`]), so that host can fetch it before
    /// it claims. A combination whose runs this host claimed, or that no
    /// other live host may take, stays in this host's clone
    /// (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).
    /// A branch whose records are this host's own pushes nothing.
    fn offer(&self, branch: &str, c: &Candidate, rules: &Rules, now: &str) -> Result<()> {
        if !rules.signed {
            return Ok(());
        }
        for run in c
            .runs
            .iter()
            .filter(|r| r.state == RunState::Open && r.claim.is_none())
        {
            if self.another_host_takes(branch, run, &placed_checks(c, run, rules), rules, now)? {
                return self.push_combination(branch, &c.id, &c.revision);
            }
        }
        Ok(())
    }

    /// Whether `host` has shown no sign of life for the bound, by this
    /// host's own observation of its beats; a pool's job, by its pool
    /// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
    fn lapsed(
        &self,
        branch: &str,
        host: &str,
        now: &str,
        pools: &[crate::policy::Pool],
        remote: Option<&str>,
        claimed: Option<&str>,
    ) -> Result<bool> {
        Ok(self
            .lapse(branch, host, now, pools, remote, claimed)?
            .is_some())
    }

    /// [`Sluice::lapsed`], with why `host`'s claim lapsed where it did: a
    /// pool's job that ended with no record of its run, cancelled or lost
    /// before its sign job wrote the run's end, says so; one that its pool
    /// never started is told apart; any other, that its claim lapsed.
    fn lapse(
        &self,
        branch: &str,
        host: &str,
        now: &str,
        pools: &[crate::policy::Pool],
        remote: Option<&str>,
        claimed: Option<&str>,
    ) -> Result<Option<Lapse>> {
        let lapsed = || format!("{host}'s claim lapsed");
        if let Some(rest) = host.strip_prefix("pool/") {
            let name = rest.split('/').next().unwrap_or_default();
            let Some(p) = job_pool(pools, name) else {
                // A pool the policy no longer names, or one it now names as
                // a pool of hosts, runs no job for it.
                return Ok(Some(Lapse::Gone(lapsed())));
            };
            // A job that ended with no record, or none of the claim's title
            // past the sign-of-life bound since the claim, is a lapsed
            // claim (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).
            // A job the pool could not be asked of is read as it stood, and
            // lapses nothing.
            let job = match self.seams.tests.job(&p.kind, &p.runners, host, remote) {
                Ok(job) => {
                    self.note_read_of_pool(branch, &p.name);
                    job
                }
                Err(e) => {
                    self.note_pool_refused(branch, &p.name, &format!("{e:#}"));
                    return Ok(None);
                }
            };
            return Ok(match job {
                // The pool's own words where it gives why, in place
                // of these.
                Job::Ended {
                    recorded: false,
                    why,
                } => Some(Lapse::Gone(why.unwrap_or_else(|| {
                    format!("{host}'s job ended with no record of its run")
                }))),
                Job::Unstarted { why } => Some(Lapse::Unstarted(why)),
                Job::Ended { recorded: true, .. } => None,
                Job::None => claimed
                    .is_none_or(|at| is_over(at, self.peer.alive.as_secs_f64(), now))
                    .then(|| Lapse::Gone(lapsed())),
                Job::Queued | Job::Running { .. } => None,
            });
        }
        let gone = self.seams.state.gone(branch, host, self.peer.alive)?;
        Ok(gone.then(|| Lapse::Gone(lapsed())))
    }

    /// Whether this host holds the head of each of `subs`.
    fn holds_all<'s>(
        &self,
        subs: impl Iterator<Item = &'s crate::records::Submission>,
    ) -> Result<bool> {
        Ok(!self.lacks_any(subs.map(|s| &s.head))?)
    }

    /// Whether this host lacks any of `revs`, so an act's ask must bring it.
    fn lacks_any<'r>(&self, revs: impl Iterator<Item = &'r Rev>) -> Result<bool> {
        for rev in revs {
            if !self.seams.branch.holds(rev)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What an instance that does not keep `branch` does for it: shows it
    /// is alive, releases the places it made that no claim of its own
    /// holds ([`Sluice::left_places`], as the lead does too), reports its
    /// runs that ended, and claims open runs it may take, earliest first,
    /// up to its bound, then starts them. It claims once each place it
    /// left has been released, gone or held, whatever their releases did:
    /// a held place bars no claim, and keeps its ports and disk beside the
    /// places the claims are run in
    /// (`a-host-claims-no-run-while-a-place-it-left-stands`). A round whose
    /// time for releasing passed before it tried each claims nothing, and
    /// the next goes on releasing. Only a failure to write the records
    /// stops its claims for the round.
    fn execute(&self, branch: &str, releases: &mut Releases) -> Result<()> {
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(());
        };
        let Some(rules) = self.rules_in_force(branch, &tip)? else {
            return Ok(());
        };
        let home = self.home_system(&tip)?;
        let listed = self.key_listed(branch, &tip, &rules)?;
        let unmet = Unmet::of(self.policy_at(&tip)?.map(|p| p.limits).unwrap_or_default());
        let me = self.peer.name.clone();
        let line = self.read_line(branch)?;
        self.show_alive(home.as_deref())?;

        // The heads of this host's own live submissions go to the remote,
        // so the host that leads the branch forms them; one the remote
        // holds costs nothing. A push that fails is tried again by the next
        // round, and stops none of this one
        // (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).
        for s in line
            .subs
            .values()
            .filter(|s| !s.state.is_out() && s.from.host.as_deref() == Some(me.as_str()))
        {
            if let Err(e) = self.push_head(branch, &s.head) {
                warn!(
                    sluice.branch = branch,
                    sluice.submission = s.id,
                    "pushing the head of #{} for the lead failed: {e:#}",
                    s.id
                );
            }
        }

        // This host's copy follows the landings its rounds read, the
        // lead's among them, unless the read lacks the last.
        if let Some(landed) = line.doc.landed.clone() {
            if tip == landed || self.seams.branch.contains(&tip, &landed)? {
                let levelled = self.level_copy(branch, &landed)?;
                self.record_copy(branch, &landed, &levelled)?;
            }
        }

        // What this host has of a branch that names no signers is ended, and its
        // checkouts are released: nobody can tell there that a pass is its own.
        if !rules.signed {
            // A lead whose own take is under way goes on with its runs.
            if line.doc.lead.as_ref().is_some_and(|lead| *lead != me) {
                for asked in [false, true] {
                    self.give_up_mine(branch, asked, &rules)?;
                }
            }
            return self.release_round(branch, releases);
        }
        // This host's runs that ended, reported while its claim holds.
        self.report_mine(branch, false, &tip, &rules, home.as_deref(), &unmet.limits)?;
        self.report_asked(branch, &tip, &rules, home.as_deref(), &unmet.limits)?;
        // This host's checkouts released, and its ended runs closed, in the
        // round's one step. While one that no round has tried stands, it
        // claims and starts nothing
        // (`a-host-claims-no-run-while-a-place-it-left-stands`).
        self.release_round(branch, releases)?;
        if releases.bars() {
            return Ok(());
        }

        // Claims, earliest first (`runs-are-claimed-earliest-first`), up to
        // this host's bound, of candidates fetched from the remote, whatever
        // the releases above did: fetched only where one under test is
        // lacking here.
        // Each claim holds its run's part of the host's bound first, and
        // none is made once the host holds none.
        if self.lacks_any(
            line.doc
                .candidates
                .iter()
                .filter(|c| c.state.under_test())
                .map(|c| &c.revision),
        )? {
            self.seams.state.fetch_work(branch)?;
        }
        // Only a combination this host holds after the ask is claimed: one
        // the lead has not pushed stays open, its checkout not to be made
        // here.
        let mut held: BTreeSet<String> = BTreeSet::new();
        for c in line.doc.candidates.iter().filter(|c| c.state.under_test()) {
            if self.seams.branch.holds(&c.revision)? {
                held.insert(c.id.clone());
            }
        }
        let mut parts = Parts::new();
        // The next run this host may claim, earliest first, and what its
        // checks declare.
        let next_of = |l: &Line, now: &str| {
            l.doc
                .candidates
                .iter()
                .filter(|c| c.state.under_test() && held.contains(&c.id))
                .flat_map(|c| {
                    c.runs
                        .iter()
                        .enumerate()
                        .find(|(i, r)| {
                            !claim_waits(l, &run_ref(&c.id, *i), now)
                                && self.claimable(
                                    l,
                                    false,
                                    c,
                                    r,
                                    home.as_deref(),
                                    &rules,
                                    listed,
                                    &unmet,
                                    now,
                                )
                        })
                        .map(|(i, r)| (c.id.clone(), i, rules.cost_of(&given_checks(c, r, &rules))))
                })
                .next()
        };
        loop {
            let line = self.read_line(branch)?;
            let Some((id, _, cost)) = next_of(&line, &self.now()) else {
                break;
            };
            let holds = line.candidate(&id).map(|c| c.submissions.clone());
            let holds = holds.unwrap_or_default();
            let part = self.hold_for(RunKind::Queue, &line, &rules, &holds, &cost)?;
            let Some(part) = part else {
                break;
            };
            let mut part = Some(part);
            let claimed = self.update(branch, |l| {
                let now = self.now();
                // The run claimed is the one costed, unless another took it
                // meanwhile; the next is costed afresh.
                let Some((id, i, _)) = next_of(l, &now).filter(|(_, _, c)| *c == cost) else {
                    return Ok(false);
                };
                let claim = runs::Claim {
                    rules: rules.clone(),
                    run: run_ref(&id, i),
                    by: By::Host(self.claimer(home.as_deref(), listed)),
                    every_check: false,
                };
                if self
                    .settle(l, &now, Request::Claim(claim))
                    .or_waits()?
                    .is_none()
                {
                    return Ok(false);
                }
                if let Some(place) = place_in(l, &id, i) {
                    parts.extend(part.take().map(|part| (place, part)));
                }
                Ok(true)
            })?;
            if !claimed {
                break;
            }
        }
        // The runs it turned down for what it lacks say so.
        if self.declines(&rules, listed, &unmet).is_some() {
            self.update(branch, |l| {
                let now = self.now();
                self.note_declined(l, &rules, home.as_deref(), listed, &unmet, &now)
            })?;
        }
        self.perform_starts(branch, RunKind::Queue, Some(&unmet), parts, releases)?;
        if releases.bars() {
            return Ok(());
        }
        self.execute_asked(branch, &rules, home.as_deref(), listed, &unmet, releases)
    }

    /// End each run that this host claimed of a branch that another host leads
    /// and that names no signers, the asked ones where `asked` is set: with no
    /// result, started or not, since none of another host counts there. The
    /// lead plans each check again.
    fn give_up_mine(&self, branch: &str, asked: bool, rules: &Rules) -> Result<()> {
        let me = self.peer.name.as_str();
        let at_work = |r: &SystemRun| {
            matches!(r.state, RunState::Claimed | RunState::Running) && r.holder() == Some(me)
        };
        let line = self.read_line(branch)?;
        for owner in line.owners_at_work(asked) {
            for (i, run) in owner.runs.iter().enumerate().filter(|(_, r)| at_work(r)) {
                if self.elsewhere(&line, run)? {
                    continue;
                }
                let end = End {
                    run: run_ref(&owner.id, i),
                    hold: Hold::Held(me.into()),
                    rules: rules.clone(),
                    left: true,
                    how: How::Unusable(LED_BY_ANOTHER.into()),
                };
                let now = self.now();
                self.update(branch, |l| self.end_in(l, &now, end.clone()).map(|_| ()))?;
            }
        }
        Ok(())
    }

    /// This host's runs of the branch that ended, the asked ones where
    /// `asked` is set and the combinations' otherwise, each written ended
    /// with what its report says while this host's claim holds it. `rules`
    /// are the gate at `tip`.
    fn report_mine(
        &self,
        branch: &str,
        asked: bool,
        tip: &Rev,
        rules: &Rules,
        home: Option<&str>,
        limits: &Limits,
    ) -> Result<()> {
        let me = self.peer.name.clone();
        let line = self.read_line(branch)?;
        let mine: Vec<(RunOwner, Vec<usize>)> = line
            .owners_at_work(asked)
            .map(|c| {
                let running = c
                    .runs
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| {
                        r.state == RunState::Running && r.holder() == Some(me.as_str())
                    })
                    .map(|(i, _)| i)
                    .collect();
                (c, running)
            })
            .collect();
        for (c, running) in mine {
            // The runs of one combination that ended with a report, written
            // together, so the hold is decided once each is read.
            let mut finished = Vec::new();
            for i in running {
                let Some(handle) = self.handle(&line, &c.runs[i])? else {
                    continue;
                };
                match self.seams.tests.progress(&handle)? {
                    Progress::Running => {}
                    Progress::Lost => {
                        // Ended with no outcome under this host's own claim,
                        // its checkout released and the run closed below.
                        self.update(branch, |l| {
                            let now = self.now();
                            self.stop_run(l, &c, i, &handle, rules, home, &now)
                        })?;
                    }
                    Progress::Finished(report) => {
                        let report = self.after_run(&handle, limits, report)?;
                        let report = self.of_given(Some(tip), &c, i, rules, report)?;
                        finished.push((i, handle, report));
                    }
                }
            }
            if finished.is_empty() {
                continue;
            }
            self.update(branch, |l| {
                let now = self.now();
                let Some(x) = l.owner(&c.id) else {
                    return Ok(());
                };
                for (i, handle, report) in &finished {
                    let r = &x.runs[*i];
                    // A report under a claim this host no longer
                    // holds is never written.
                    if r.holder() != Some(me.as_str()) || r.state != RunState::Running {
                        continue;
                    }
                    self.finish_run(l, &x, *i, handle, report.clone(), rules, home, &now)?;
                }
                // An ended run's checkout is released below, and the run
                // then closed; one opened again leaves its checkout, which
                // no claim holds, to the same step.
                Ok(())
            })?;
        }
        Ok(())
    }

    /// This host's sign of life, with the room a lead reads, the host's,
    /// every repository's runs counted, shown by a round and kept where
    /// this sluice keeps it.
    fn show_alive(&self, home: Option<&str>) -> Result<()> {
        if let Some(alive) = self.alive {
            alive.shown(home);
        }
        self.beat(home)
    }

    /// This host's sign of life shown again between its rounds, as the last
    /// round showed it, its room and its time read afresh, so a long round
    /// or release lapses none of its claims
    /// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
    /// Whether it showed one: it shows nothing where no round of a sluice
    /// keeping the same [`SignOfLife`] ([`Sluice::showing`]) has shown one.
    pub fn show_alive_again(&self) -> Result<bool> {
        let Some(home) = self.alive.and_then(SignOfLife::last) else {
            return Ok(false);
        };
        self.beat(home.as_deref())?;
        Ok(true)
    }

    /// This host's sign of life, naming `home`, written.
    fn beat(&self, home: Option<&str>) -> Result<()> {
        // Its room as its own count holds it: the gate's allocation, the
        // cores and memory its runs hold, and its even share; `held` and
        // `bound` count its runs. A drained host starts no run, and a lead
        // reads no room of it ([`crate::machine::alive::read`]).
        let room = self.seams.tests.host_room()?;
        let held = self.seams.tests.running()?.total() as u64;
        let alive = sluice_seams::Alive {
            host: self.peer.name.clone(),
            signer: self.peer.signer.clone(),
            system: home.map(str::to_string),
            systems: self.peer.systems.clone().unwrap_or_default(),
            held,
            bound: match room.drained {
                true => held,
                false => self.seams.tests.bound()? as u64,
            },
            drained: room.drained,
            ..sluice_seams::Alive::default()
        };
        let alive = machine::alive::shown(alive, &room, &self.now());
        self.seams.state.shows(alive)
    }

    /// On a branch whose records are on its remote, this host's sign of
    /// life, written in every round of its own, the lead's among them;
    /// nothing on a branch in its own files.
    fn alive_on(&self, branch: &str) -> Result<()> {
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(());
        };
        if !self.rules_in_force(branch, &tip)?.is_some_and(|r| r.signed) {
            return Ok(());
        }
        let home = self.home_system(&tip)?;
        self.show_alive(home.as_deref())
    }

    /// Level this host's copy of `branch` to `landed`, the landing its
    /// records hold, from exactly the value the copy holds
    /// (`a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`).
    /// A levelling that fails, or finds the copy moved meanwhile, leaves it
    /// behind for the next round to try again; it never fails the round,
    /// since the landing stands once the branch holds its work
    /// (`a-landing-stands-once-the-branch-holds-its-work`).
    fn level_copy(&self, branch: &str, landed: &Rev) -> Result<Levelled> {
        let HostCopy::At(copy) = self.seams.branch.copy(branch)? else {
            return Ok(Levelled::Itself);
        };
        if copy.as_ref() == Some(landed) {
            return Ok(Levelled::Holds);
        }
        Ok(
            match self.seams.branch.level(branch, copy.as_ref(), landed) {
                Ok(Moved::Moved) => Levelled::Holds,
                Ok(Moved::Elsewhere(at)) => Levelled::Behind {
                    at,
                    why: "it moved while sluice levelled it".into(),
                },
                Ok(Moved::Refused(words)) => Levelled::Behind {
                    at: copy,
                    why: words,
                },
                Err(e) => Levelled::Behind {
                    at: copy,
                    why: format!("{e:#}"),
                },
            },
        )
    }

    /// What `levelled` says of this host's copy, in `line`. Whether `line`
    /// changed.
    fn note_copy(
        &self,
        line: &mut Line,
        landed: &Rev,
        levelled: &Levelled,
        now: &str,
    ) -> Result<bool> {
        let behind = match levelled {
            Levelled::Itself => return Ok(false),
            Levelled::Holds => None,
            Levelled::Behind { at, why } => Some((at.clone(), why.clone())),
        };
        let copied = Copied {
            landed: landed.clone(),
            behind,
        };
        let changes = self.settle(line, now, Request::Copied(copied)).or_waits()?;
        Ok(changes.is_some_and(|changes| !changes.is_empty()))
    }

    /// [`Sluice::note_copy`] in a write of its own, made only when it
    /// changes the records.
    fn record_copy(&self, branch: &str, landed: &Rev, levelled: &Levelled) -> Result<()> {
        let now = self.now();
        if !self.note_copy(&mut self.read_line(branch)?, landed, levelled, &now)? {
            return Ok(());
        }
        self.update(branch, |l| self.note_copy(l, landed, levelled, &now))?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // A read of the branch's remote the round could not make
    // -----------------------------------------------------------------------

    /// A round `refused` refused, counted in this host's refusal of the
    /// branch's remote, its cause added when no round of the refusal met it
    /// before, and its lines written when the records can be
    /// (`a-refused-remote-read-is-logged-once-per-cause-and-host`). The
    /// round is kept before any write is tried, and a refusal that ended
    /// with lines still unwritten is kept inside the one that opens anew
    /// until a write carries them. The round's error stands whatever
    /// this does.
    fn note_refused(&self, branch: &str, refused: &ReadRefused) {
        let noted = (|| {
            let r = Refusal::refused(self.refusal(branch)?, refused, &self.now());
            self.keep_refusal(branch, Some(&r))?;
            self.write_refusal(branch)
        })();
        if let Err(e) = noted {
            warn!(
                sluice.branch = branch,
                "keeping the refused read of {} in the log failed: {e:#}", refused.remote
            );
        }
    }

    /// A round that read the branch and its records ends this host's
    /// refusal of the remote, and writes its end.
    fn note_read_again(&self, branch: &str) {
        let noted = (|| {
            let Some(mut r) = self.refusal(branch)? else {
                return Ok(());
            };
            r.read_again(&self.now());
            self.keep_refusal(branch, Some(&r))?;
            self.write_refusal(branch)
        })();
        if let Err(e) = noted {
            warn!(
                sluice.branch = branch,
                "keeping the end of a refused read in the log failed: {e:#}"
            );
        }
    }

    /// The lines of this host's refusal not yet in the branch's log, in a
    /// write holding nothing else, when the round's read of the records
    /// reached them; otherwise they wait for the first write that can.
    fn write_refusal(&self, branch: &str) -> Result<()> {
        if self.seams.state.stale(branch).is_some() {
            return Ok(());
        }
        self.write_refusal_lines(branch)
    }

    /// The policy's name for the system this host's executor is, at the
    /// branch's revision `rev`; `None` when the policy names none.
    pub(crate) fn home_system(&self, rev: &Rev) -> Result<Option<String>> {
        match self.policy_at(rev)? {
            Some(policy) => self.home_in(&policy),
            None => Ok(None),
        }
    }

    /// The name `policy` gives the system this host's executor is; `None`
    /// when it names none.
    pub(crate) fn home_in(&self, policy: &Policy) -> Result<Option<String>> {
        if policy.systems.is_empty() {
            return Ok(None);
        }
        let p = self.seams.tests.platform()?;
        Ok(policy
            .systems
            .iter()
            .find(|(_, s)| s.os == p.os && s.arch == p.arch)
            .map(|(n, _)| n.clone()))
    }
}

/// An error a start reads nothing of and passes on, ending the round: a
/// remote that could not answer, a read of it refused, or the process
/// stopped part way through the act.
pub(crate) fn passes_through(e: &anyhow::Error) -> bool {
    sluice_seams::unanswered(e) || read_refused(e).is_some() || sluice_seams::stopped(e)
}

/// Why a host ends a run of a branch with no signers that it leads no more.
const LED_BY_ANOTHER: &str =
    "another host leads the branch, whose policy names no signers, so no result of this host counts";

/// What a combination comes to with the work landed beside it.
enum Carried {
    /// It lands as this revision's tree.
    At(Rev),
    /// That work no longer forms on it, or this host's clone lacks it, as one
    /// that a lead formed and never pushed before it stopped.
    Not,
    /// Git failed, which says nothing of the combination.
    Failed,
}

/// How long a submission that git could not merge waits until it is tried
/// again, and a combination stands that git fails on, in seconds.
const UNMERGED_FOR: f64 = 600.0;

/// How much of what a failing program printed a start's reason keeps,
/// from its end.
const START_SAID: usize = 2048;

/// Why a run's tests could not be started, in the error's words, its whole
/// chain, [`capped`].
fn could_not_start(e: &anyhow::Error) -> String {
    format!("could not start: {}", capped(&format!("{e:#}")))
}

/// `text`, what a failing program printed past its first line, which names
/// what failed, kept to its last [`START_SAID`] bytes.
fn capped(text: &str) -> String {
    let (head, rest) = match text.split_once('\n') {
        Some((head, rest)) if head.len() <= START_SAID => (Some(head), rest),
        _ => (None, text),
    };
    if rest.len() <= START_SAID {
        return text.to_string();
    }
    let mut cut = rest.len() - START_SAID;
    while !rest.is_char_boundary(cut) {
        cut += 1;
    }
    match head {
        Some(head) => format!("{head}\n…{}", &rest[cut..]),
        None => format!("…{}", &rest[cut..]),
    }
}

/// The step the check seam names of `e`, a start that failed, or its start
/// as a whole, with its words.
fn failed_step(e: &anyhow::Error) -> StartFailed {
    match sluice_seams::start_failed(e) {
        Some(f) => StartFailed {
            step: f.step.clone(),
            words: capped(&f.words),
        },
        None => StartFailed {
            step: StartFailed::START.into(),
            words: capped(&format!("{e:#}")),
        },
    }
}

/// The checks that each run of `c` left with no outcome since their key names
/// a file that the tree does not hold, a check of the run's own first.
fn lacks_a_file(c: &RunOwner) -> Vec<(usize, Vec<sluice_seams::Refused>)> {
    let of = |r: &SystemRun| {
        let left = r.lost.iter().flat_map(|l| &l.not_run);
        let mut lacking: Vec<sluice_seams::Refused> = left
            .filter(|n| n.file.is_some())
            .map(|n| sluice_seams::Refused {
                task: n.task.clone(),
                key: n.key.clone().unwrap_or_default(),
                why: n.reason.clone(),
                file: n.file.clone(),
            })
            .collect();
        lacking.sort_by_key(|n| !r.checks.contains(&n.task));
        lacking
    };
    let runs = c.runs.iter().enumerate().map(|(i, r)| (i, of(r)));
    runs.filter(|(_, lacking)| !lacking.is_empty()).collect()
}

/// Whether the claim of run `run` of `owner` has its place in the store's
/// order. Until then another host's can come first, and nothing starts by it.
fn claim_counts(line: &Line, owner: &str, run: usize) -> bool {
    !line.own.waiting.iter().any(|event| match event {
        NamedEvent::RunClaimed(e) => {
            let of = line.doc.named.runs.get(&e.run_id);
            of.is_some_and(|of| of.combination == owner && of.run == run)
        }
        _ => false,
    })
}

/// Whether `event` gives a submission an outcome that somebody is told.
fn is_told(event: &NamedEvent) -> bool {
    matches!(
        event,
        NamedEvent::LandingCompleted(_)
            | NamedEvent::LandingPushRejected(_)
            | NamedEvent::SubmissionRejected(_)
            | NamedEvent::SubmissionAlreadyLanded(_)
            | NamedEvent::MergeConflictFound(_)
            | NamedEvent::BranchProblemFound(_)
    )
}

/// Why a claim holds its run no more.
enum Lapse {
    /// Its holder is gone, in these words.
    Gone(String),
    /// Its pool started no job for it, in the pool's words.
    Unstarted(String),
}

/// Tell the operator of a run that could not start on `host`.
fn warn_unstarted(branch: &str, host: &str, failed: &StartFailed) {
    warn!(
        sluice.branch = branch,
        sluice.host = %host,
        sluice.step = %failed.step,
        "a run of {branch} could not start on {host}: {} failed: {}; \
         nobody is blamed, and its submissions wait to be tried again",
        failed.step,
        failed.words
    );
}

/// The report of a run of `checks`, under the executor `kind` the policy
/// names, whose tests never started: no task, nothing missing, each check
/// not run for `reason`, or, where it names none, its tests as one, so the
/// reason is never lost.
fn unstarted(checks: &[String], kind: &str, reason: String) -> RunReport {
    let unnamed = [UNNAMED_TESTS.to_string()];
    let checks = if checks.is_empty() { &unnamed } else { checks };
    RunReport {
        tasks: Vec::new(),
        executor: sluice_seams::Enforced {
            kind: kind.into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        },
        missing: Vec::new(),
        not_run: checks
            .iter()
            .map(|task| NotRun {
                task: task.clone(),
                reason: reason.clone(),
                key: None,
                file: None,
            })
            .collect(),
        dependencies: Vec::new(),
        failed_by: Vec::new(),
        timed_out: false,
        detail: None,
        kept_out: Vec::new(),
        never_cached: Vec::new(),
        refusals_unread: None,
        refused: None,
    }
}

/// The tasks that the checks a run was given name ([`Sluice::given_tasks`]).
enum GivenTasks {
    /// Every task it reports: it was given no check by name, or a tag whose
    /// tasks the runner cannot say.
    Every,
    /// These, the checks themselves among them.
    These(BTreeSet<String>),
}

impl GivenTasks {
    fn holds(&self, task: &str) -> bool {
        match self {
            GivenTasks::Every => true,
            GivenTasks::These(named) => named.contains(task),
        }
    }

    /// The tasks that, by `failed_by`, failed one of these.
    fn failing(&self, failed_by: &[FailedBy]) -> BTreeSet<String> {
        failed_by
            .iter()
            .filter(|f| self.holds(&f.task))
            .flat_map(|f| f.by.iter().cloned())
            .collect()
    }
}

/// The combinations of `line` with no verdict.
fn open_combinations(line: &Line) -> Vec<String> {
    let open = line.doc.candidates.iter();
    let open = open.filter(|c| !c.state.has_verdict());
    open.map(|c| c.id.clone()).collect()
}

/// The pool `name` of `pools`, where sluice starts jobs for it.
fn job_pool<'p>(pools: &'p [crate::policy::Pool], name: &str) -> Option<&'p crate::policy::Pool> {
    pools.iter().find(|p| p.name == name && p.starts_jobs())
}

/// What the host's log says of the branch's hold on a key, for the branch's
/// operator.
fn said_of_hold(line: &Line, repository: &str) -> Option<String> {
    let hold = line.doc.key_held.as_ref()?;
    Some(format!(
        "{repository}: {branch} holds on {check}, which read {file}, and its combination \
         does not have {file} as {check} read it: nobody is blamed, and sluice status \
         {branch} shows what waits",
        branch = line.branch,
        check = hold.check,
        file = hold.file,
    ))
}

impl Sluice<'_> {
    /// Say of each check that `sub` failed what the results say of it, and no
    /// event of the failure does. Results that cannot be read say nothing.
    pub(crate) fn explain(&self, branch: &str, sub: &mut Submission) {
        let tested = sub.tested.as_ref().map(|t| t.combination.clone());
        let said = tested
            .map_or(Ok(()), |at| {
                self.point_at_flakes(branch, &at, &mut sub.failed)
            })
            .and_then(|()| self.say_unsigned(branch, sub));
        if let Err(e) = said {
            tracing::warn!(
                sluice.branch = %branch,
                sluice.submission = sub.id,
                "reading the results of what it failed failed: {e:#}"
            );
        }
    }

    /// Why no signature bears out each pass that `sub` failed for.
    fn say_unsigned(&self, branch: &str, sub: &mut Submission) -> Result<()> {
        let Some(tested) = sub.tested.clone() else {
            return Ok(());
        };
        if sub.failed.iter().all(|f| f.unsigned_pass.is_none()) {
            return Ok(());
        }
        let Some(rules) = self.rules_in_force(branch, &tested.on)? else {
            return Ok(());
        };
        let ask = sluice_seams::ResultAsk::default().combination(&tested.combination);
        let results = self.results_for(branch, &ask)?;
        let home = self.home_system(&tested.on)?;
        let signed = signed::SignedResults {
            results: &results,
            combination: &tested.combination,
            rules: &rules,
            home: home.as_deref(),
            list: &verdict::List::Off,
            files: verdict::Files::NONE,
        };
        let policy = format!("{branch}'s policy at {}", tested.on.short());
        for f in &mut sub.failed {
            if let Some(why) = &mut f.unsigned_pass {
                *why = signed::why_unsigned(&signed, &policy, &f.task, f.system.as_deref());
            }
        }
        Ok(())
    }

    /// Beside each check of `failed`, at the combination `tested`, the earlier result of its key that
    /// says otherwise, read from the results: the end of a run says that the
    /// gate read the check as failed, and each result has an event of its own.
    pub(crate) fn point_at_flakes(
        &self,
        branch: &str,
        tested: &Rev,
        failed: &mut [FailedTask],
    ) -> Result<()> {
        for f in failed {
            let has_result = !f.hash.is_empty() && f.unsigned.is_none() && f.not_run.is_none();
            if !has_result || f.flaky.is_some() || !f.failed_by.is_empty() {
                continue;
            }
            let ask = sluice_seams::ResultAsk::default().key(&f.task, &f.hash);
            let mut of_key = self.results_for(branch, &ask)?;
            of_key.retain(|r| r.system == f.system || f.system.is_none());
            let here = of_key.iter().rposition(|r| {
                r.branch == branch && r.combination == *tested && r.worktree.is_none()
            });
            let Some(here) = here else {
                continue;
            };
            let (before, own) = (&of_key[..here], &of_key[here]);
            let alike = |r: &ResultLine| match (&r.executor, &own.executor) {
                (Some(a), Some(b)) => verdict::same_limits(a, b),
                _ => true,
            };
            let says_otherwise =
                |r: &&ResultLine| r.kind == ResultKind::Ran && r.outcome != own.outcome && alike(r);
            f.flaky = before.iter().rev().find(says_otherwise).map(|r| FlakyKey {
                here: own.outcome,
                at: Some(own.at.clone()),
                host: own.host.clone().filter(|_| own.kind == ResultKind::Ran),
                other: Recorded {
                    outcome: r.outcome,
                    at: r.at.clone(),
                    branch: r.branch.clone(),
                    combination: r.combination.clone(),
                    host: r.host.clone(),
                    worktree: r.worktree.clone(),
                    log: None,
                },
            });
        }
        Ok(())
    }

    /// Where `task`'s output in the recorded run `r` is kept, as its
    /// branch's records name it: on the candidate that ran it, or on the
    /// submission blamed for it, live or finished. A session run's is on
    /// its place, not here. `own` is the combination that contradicts `r`:
    /// the same head on the same revision is the same commit, so it may be
    /// the one that `r` ran at, and its own output is not `r`'s.
    pub(crate) fn kept_log(
        &self,
        line: &Line,
        own: Option<&str>,
        task: &str,
        r: &Recorded,
    ) -> Result<Option<String>> {
        if r.worktree.is_some() {
            return Ok(None);
        }
        let on = &r.combination;
        let other;
        let line = if r.branch == line.branch {
            line
        } else {
            other = self.read_line(&r.branch)?;
            &other
        };
        let kept = |failed: &[FailedTask]| {
            failed
                .iter()
                .find(|f| f.task == task)
                .and_then(|f| f.log.clone())
        };
        let held = line
            .doc
            .candidates
            .iter()
            .filter(|c| &c.revision == on && Some(c.id.as_str()) != own)
            .find_map(|c| kept(&c.failed))
            .or_else(|| {
                let asked = line.doc.asked.iter().filter(|a| &a.revision == on);
                asked
                    .flat_map(|a| a.failed.values().rev())
                    .find_map(|f| kept(f))
            });
        if held.is_some() {
            return Ok(held);
        }
        let log = Line::read_log(&self.seams.state.read(&line.branch)?)?;
        // The first blame after the result: a later one is of a later run.
        let blamed = log.iter().find_map(|l| match &l.event {
            Event::Blamed { id, combination } if combination == on && l.at >= r.at => Some(*id),
            _ => None,
        });
        let Some(id) = blamed else {
            return Ok(None);
        };
        Ok(match line.subs.get(&id) {
            Some(s) => kept(&s.failed),
            None => self
                .finished_sub(&line.branch, id)?
                .and_then(|s| kept(&s.failed)),
        })
    }

    /// How long a candidate was under test: from the log's last `Testing`
    /// of it to `now`.
    fn tested_for(&self, branch: &str, revision: &Rev, now: &str) -> Result<Option<f64>> {
        let snap = self.seams.state.read(branch)?;
        let log = Line::read_log(&snap)?;
        Ok(log
            .iter()
            .rev()
            .find(|l| matches!(&l.event, Event::Testing { combination, .. } if combination == revision))
            .and_then(|l| seconds_between(&l.at, now)))
    }
}

/// Whether no round has tried to release `place`: no failed try of it
/// stands in `line`, and the round's step, in `releases`, did not try it.
fn never_tried(line: &Line, place: &str, releases: &Releases) -> bool {
    !releases.tried.contains(place) && !line.doc.failed_releases.iter().any(|f| f.place == place)
}

/// Seconds from one record time to another, for a reader.
pub(crate) fn seconds_since(from: &str, to: &str) -> Option<f64> {
    seconds_between(from, to)
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use sluice_fakes::Fakes;

    use super::*;
    use crate::machine::checks::{lacking_runs, read_runs, with_none, LOST};
    use crate::machine::signed::unsigned_checks;
    use crate::records::{
        Beside, CandidateState, CheckOutcome, DecidedRecord, ResultKind, SentBack, State, WayBack,
    };
    use crate::{Clock, Requester, Seams, SubmitHead, SubmitRequest};

    /// A run given `checks`, ended with `ended`, following `follows`.
    fn run_ended(checks: &[&str], ended: Ended, follows: Option<usize>) -> SystemRun {
        SystemRun {
            system: None,
            checks: checks.iter().map(|c| c.to_string()).collect(),
            state: RunState::Closed,
            place: None,
            run: None,
            no_replay: false,
            declined: BTreeMap::new(),
            lost: None,
            opened: None,
            claim: None,
            running: None,
            ended: Some(ended),
            closed: None,
            follows,
            no_executor: false,
            counted: false,
        }
    }

    /// check-systems' "Runs of one combination", "Two places on one system"
    /// and "A pool of hosts on one system": a combination opens one run per system and per list of
    /// places its checks may run in, the checks no `[runs_on]` key names
    /// first, so a policy with no `[runs_on]` opens the runs it did
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`).
    #[test]
    fn a_combination_opens_one_run_per_system_and_place() {
        let systems = "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
                       linux-arm64 = { os = \"linux\", arch = \"aarch64\" }\n\
                       macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n\n";
        let opened = |text: &str, home: Option<&str>| {
            let policy = crate::policy::Policy::parse(text).unwrap();
            let rules = policy.rules_for("main").unwrap().unwrap().clone();
            let runs: Vec<(Option<String>, Vec<String>)> = open_runs(&rules, home)
                .into_iter()
                .map(|r| (r.system, r.checks))
                .collect();
            (rules, runs)
        };
        let run = |system: Option<&str>, checks: &[&str]| {
            (
                system.map(str::to_string),
                checks.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
            )
        };
        // Runs of one combination: no [runs_on], the runs it opened before.
        let (_, runs) = opened(
            &format!(
                "{systems}[branches.main]\nrequire = [\"#check-fast\", \"cli:build\"]\n\
                 systems = [\"linux-x64\"]\n\n[branches.main.systems_for]\n\
                 \"cli:build\" = [\"linux-x64\", \"linux-arm64\", \"macos-arm64\"]\n"
            ),
            None,
        );
        assert_eq!(
            runs,
            [
                run(Some("linux-arm64"), &["cli:build"]),
                run(Some("linux-x64"), &["#check-fast", "cli:build"]),
                run(Some("macos-arm64"), &["cli:build"]),
            ]
        );
        // No system named: one run any system may take.
        let (_, runs) = opened(
            "[branches.main]\nrequire = [\"#check-fast\", \"cli:build\"]\n",
            None,
        );
        assert_eq!(runs, [run(None, &["#check-fast", "cli:build"])]);

        // Two places on one system.
        let pool = "[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", \
                    ref = \"refs/heads/main\" }\n\n[pools.github]\n\
                    github = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
                    runners = { macos-arm64 = \"macos-15\" }\n\n";
        let (rules, runs) = opened(
            &format!(
                "{systems}{pool}[branches.main]\n\
                 require = [\"cli:dist-aarch64-darwin\", \"#check-static\"]\n\
                 systems = [\"macos-arm64\"]\n\n[runs_on]\n\"cli:dist-*\" = [\"github\"]\n"
            ),
            Some("macos-arm64"),
        );
        assert_eq!(
            runs,
            [
                run(Some("macos-arm64"), &["#check-static"]),
                run(Some("macos-arm64"), &["cli:dist-aarch64-darwin"]),
            ]
        );
        // The first a host or a pool may take, the second only github.
        assert!(rules.may_run_on(&runs[0].1, None) && rules.may_run_in_pool(&runs[0].1, "github"));
        assert!(!rules.may_run_on(&runs[1].1, None) && rules.may_run_in_pool(&runs[1].1, "github"));
        // A check of no system rides in a run of its own places.
        let (_, runs) = opened(
            &format!(
                "{systems}{pool}[branches.main]\n\
                 require = [\"cli:dist-aarch64-darwin\", \"#check-static\", \"cli:docs\"]\n\n\
                 [branches.main.systems_for]\n\"cli:dist-aarch64-darwin\" = [\"macos-arm64\"]\n\
                 \"#check-static\" = [\"macos-arm64\"]\n\n\
                 [runs_on]\n\"cli:d*\" = [\"github\"]\n"
            ),
            None,
        );
        assert_eq!(
            runs,
            [
                run(Some("macos-arm64"), &["#check-static"]),
                run(
                    Some("macos-arm64"),
                    &["cli:dist-aarch64-darwin", "cli:docs"]
                ),
            ]
        );

        // A pool of hosts on one system.
        let rules = studio_rules(
            "[\"a:test\", \"#check-static\"]",
            "\"a:test\" = [\"studio\"]",
        );
        let runs: Vec<(Option<String>, Vec<String>)> = open_runs(&rules, Some("macos-arm64"))
            .into_iter()
            .map(|r| (r.system, r.checks))
            .collect();
        assert_eq!(
            runs,
            [
                run(Some("macos-arm64"), &["#check-static"]),
                run(Some("macos-arm64"), &["a:test"]),
            ]
        );
        // The first any trusted host may take, the second only studio's.
        for (host, both) in [("sessions", false), ("studio", true)] {
            assert!(rules.may_run_on(&runs[0].1, Some(host)));
            assert_eq!(rules.may_run_on(&runs[1].1, Some(host)), both, "{host}");
        }
    }

    /// A policy whose `bolt/*` keeps its records on its remote, requires
    /// `require` on `macos-arm64` and trusts `sessions` and `studio`, the
    /// pool `studio` holding the hosts that sign as the second, with
    /// `runs_on` as its `[runs_on]` table; and the gate of `bolt/x`.
    fn studio_rules(require: &str, runs_on: &str) -> Rules {
        let text = format!(
            "[systems]\nmacos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\n\
             [signers.sessions]\nssh = \"deneb ssh-ed25519 AAAA\"\n\n\
             [signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\n\n\
             [pools.studio]\nhosts = {{}}\nsigner = \"studio\"\n\n\
             [branches.\"bolt/*\"]\nrequire = {require}\nsystems = [\"macos-arm64\"]\n\
             trust = [\"sessions\", \"studio\"]\nremote = \"origin\"\n\n[runs_on]\n{runs_on}\n"
        );
        let policy = crate::policy::Policy::parse(&text).unwrap();
        policy.rules_for("bolt/x").unwrap().unwrap().clone()
    }

    /// check-places' "A landing reads the results again"
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`): a
    /// landing counts a result only where the places of its task admit its
    /// signer, a task under a tag by the tag's own places, and names the
    /// signer and `[runs_on]` for one it does not.
    #[test]
    fn a_landing_counts_no_pass_from_outside_a_checks_places() {
        let rules = studio_rules(
            "[\"a:test\", \"#gate\", \"c:test\"]",
            "\"a:test\" = [\"studio\"]\n\"#gate\" = [\"studio\"]",
        );
        let home = Some("macos-arm64");
        let run = |given: &[&str], passed: &[&str]| SystemRun {
            system: home.map(str::to_string),
            ..run_ended(
                given,
                Ended {
                    at: "t".into(),
                    outcomes: passed
                        .iter()
                        .map(|c| (c.to_string(), CheckOutcome::Passed))
                        .collect(),
                    timed_out: false,
                    why: None,
                    untaken: false,
                    never_cached: Vec::new(),
                    settings: Vec::new(),
                    unproven: Vec::new(),
                    quarantine_unread: None,
                    files_pushed: None,
                },
                None,
            )
        };
        let c = Candidate {
            id: "c1".into(),
            on: Rev::new("base"),
            submissions: vec![1],
            revision: Rev::new("combination"),
            state: CandidateState::Passed,
            runs: vec![
                run(&["c:test"], &["c:test"]),
                run(&["a:test", "#gate"], &["a:test", "#gate", "b:test"]),
            ],
            opened: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            every_check: false,
            ran: 3,
            replayed: 0,
            not_run_runs: 0,
            passed_at: None,
            carries: Vec::new(),
            stood_on: Vec::new(),
            not_asked: Vec::new(),
            quarantined: Vec::new(),
        };
        let line = |kind, combination: &str, task: &str, signer: &str| ResultLine {
            schema: crate::records::RESULT_SCHEMA.into(),
            at: "t".into(),
            kind,
            task: task.into(),
            hash: format!("{task}-k"),
            outcome: Outcome::Pass,
            host: Some("h".into()),
            executor: None,
            branch: "bolt/x".into(),
            combination: Rev::new(combination),
            worktree: None,
            system: home.map(str::to_string),
            signer: Some(signer.into()),
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
            made: None,
            again: false,
        };
        // The landing's reading of what the combination changes, which rules
        // out no check, and how many times it is asked.
        let asked = std::cell::Cell::new(0);
        let whys = |results: &[ResultLine]| -> BTreeMap<String, String> {
            asked.set(0);
            unsigned_checks(
                &c,
                results,
                &rules,
                "bolt/x's policy at base",
                home,
                &verdict::List::Off,
                &|| {
                    asked.set(asked.get() + 1);
                    Unaffected::default()
                },
            )
            .into_iter()
            .map(|f| (f.task, f.unsigned_pass.unwrap()))
            .collect()
        };
        let ran = |task: &str, signer: &str| line(ResultKind::Ran, "combination", task, signer);

        // Every pass is by sessions: only c:test, which no key names, may
        // have run there.
        let outside = "its results on this combination are signed by sessions, which its \
                       [runs_on] does not admit: it runs only in studio";
        assert_eq!(
            whys(&["a:test", "b:test", "c:test"].map(|t| ran(t, "sessions"))),
            BTreeMap::from([
                (
                    "#gate".to_string(),
                    format!("a:test: {outside}; b:test: {outside}")
                ),
                ("a:test".to_string(), outside.to_string()),
                ("b:test".to_string(), outside.to_string()),
            ])
        );
        assert_eq!(asked.get(), 1, "a:test has no result its places admit");
        // Each kept check's by studio.
        let inside = [
            ran("a:test", "studio"),
            ran("b:test", "studio"),
            ran("c:test", "sessions"),
        ];
        assert_eq!(whys(&inside), BTreeMap::new());
        assert_eq!(asked.get(), 0, "every pass is signed where it may run");

        // A replay on studio of a key that only sessions passed.
        let replay = line(ResultKind::Replayed, "combination", "a:test", "studio");
        let [_, b, c_test] = inside;
        let results = [
            replay,
            line(ResultKind::Ran, "other", "a:test", "sessions"),
            b,
            c_test,
        ];
        let why = whys(&results);
        assert!(
            why["a:test"].contains("a replay that no pass a signer it trusts signed"),
            "{why:?}"
        );
        assert_eq!(asked.get(), 0, "an unproven replay asks nothing");
    }

    /// `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`:
    /// under a gate, a combination lacks each required check on each system
    /// that no run of it on that system holds, in the runs the gate opens
    /// for them; one opened under that gate lacks none. A landing's verdict
    /// was judged under the gate its revision carries only where its
    /// candidate lacks none of it.
    #[test]
    fn a_combination_lacks_each_check_on_each_system_its_runs_hold_no_result_for() {
        let rules_of = |require: &str| {
            let text = format!(
                "[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\
                 macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\n\
                 [branches.main]\nrequire = {require}\nsystems = [\"linux-x64\"]\n\n\
                 [branches.main.systems_for]\n\"cli:build\" = [\"linux-x64\", \"macos-arm64\"]\n"
            );
            let policy = crate::policy::Policy::parse(&text).unwrap();
            policy.rules_for("main").unwrap().unwrap().clone()
        };
        let old = rules_of("[\"#check-fast\"]");
        let new = rules_of("[\"#check-fast\", \"cli:build\"]");
        let candidate = |runs: Vec<SystemRun>| Candidate {
            id: "c1".into(),
            on: Rev::new("base"),
            submissions: vec![1],
            revision: Rev::new("combination"),
            state: CandidateState::Passed,
            runs,
            opened: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            every_check: false,
            ran: 1,
            replayed: 0,
            not_run_runs: 0,
            passed_at: None,
            carries: Vec::new(),
            stood_on: Vec::new(),
            not_asked: Vec::new(),
            quarantined: Vec::new(),
        };
        let shape = |runs: Vec<SystemRun>| -> Vec<(Option<String>, Vec<String>)> {
            runs.into_iter().map(|r| (r.system, r.checks)).collect()
        };
        let passed = |checks: &[&str]| Ended {
            at: "t".into(),
            outcomes: checks
                .iter()
                .map(|c| (c.to_string(), CheckOutcome::Passed))
                .collect(),
            timed_out: false,
            why: None,
            untaken: false,
            never_cached: Vec::new(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        };
        let on = |system: &str, run: SystemRun| SystemRun {
            system: Some(system.into()),
            ..run
        };

        // Opened under the old gate, it lacks cli:build on both its systems.
        let c = candidate(open_runs(&old, Some("linux-x64")));
        assert!(lacking_runs(&c, &old, Some("linux-x64")).is_empty());
        assert_eq!(
            shape(lacking_runs(&c, &new, Some("linux-x64"))),
            [
                (Some("linux-x64".into()), vec!["cli:build".to_string()]),
                (Some("macos-arm64".into()), vec!["cli:build".to_string()]),
            ]
        );
        // Opened under the new gate, it lacks nothing of it.
        let c = candidate(open_runs(&new, Some("linux-x64")));
        assert!(lacking_runs(&c, &new, Some("linux-x64")).is_empty());
        // A result a run ended with counts, on its own system alone.
        let c = candidate(vec![on(
            "linux-x64",
            run_ended(
                &["#check-fast"],
                passed(&["#check-fast", "cli:build"]),
                None,
            ),
        )]);
        assert_eq!(
            shape(lacking_runs(&c, &new, None)),
            [(Some("macos-arm64".into()), vec!["cli:build".to_string()])]
        );
    }

    /// `main` requiring `required`, with `a:test`, tagged `gate`, reading
    /// `a/`, `b:lint`, tagged `lint`, reading `b/`, and `k:dist`, which the
    /// runner keeps out of its CI mode, reading `k/`: its line, its rules,
    /// and its revision.
    fn requiring(f: &Fakes, required: &str) -> (Line, Rules, Rev) {
        let text = format!("[tests]\nrunner = \"fake\"\n\n[branches.main]\nrequire = {required}\n");
        let base = f.world.init(
            "main",
            &[
                (POLICY_PATH, text.as_str()),
                ("a/lib", "1"),
                ("b/lib", "1"),
                ("k/lib", "1"),
            ],
        );
        f.world.task("a:test", "a/");
        f.world.tagged_task("b:lint", "b/", "lint");
        f.world.untagged_task("k:dist", "k/");
        f.world.keeps_out("k:dist");
        let policy = Policy::parse(&text).unwrap();
        let rules = policy.rules_for("main").unwrap().unwrap().clone();
        let mut line = Line::load("main", f.seams().state.read("main").unwrap()).unwrap();
        line.doc.base = Some(base.clone());
        line.doc.verified = true;
        (line, rules, base)
    }

    /// A combination formed on `on` as `revision`.
    fn formed(on: &Rev, revision: Rev) -> Candidate {
        Candidate {
            id: "c1".into(),
            on: on.clone(),
            submissions: vec![1],
            revision,
            state: CandidateState::Testing,
            runs: Vec::new(),
            opened: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            every_check: false,
            ran: 0,
            replayed: 0,
            not_run_runs: 0,
            passed_at: None,
            carries: Vec::new(),
            stood_on: Vec::new(),
            not_asked: Vec::new(),
            quarantined: Vec::new(),
        }
    }

    /// The `[tests]` table of a policy over the fake runner.
    fn fake_tests() -> sluice_seams::Settings {
        Policy::parse("[tests]\nrunner = \"fake\"\n").unwrap().tests
    }

    /// `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`,
    /// `an-uncovered-revision-runs-every-required-check@77cc01a1885f`: the
    /// checks that a combination cannot change are read for each required
    /// check, by name and by tag. Nothing is asked, and nothing ruled out,
    /// on a revision that no verdict covers or for a candidate formed on
    /// another; a runner that cannot narrow the change rules out nothing;
    /// and a reading that fails is an error.
    #[test]
    fn the_checks_a_combination_cannot_change_are_read_by_name_and_by_tag() {
        let f = Fakes::new();
        let s = sluice(&f);
        let (mut line, rules, base) =
            requiring(&f, "[\"a:test\", \"b:lint\", \"#gate\", \"#lint\"]");
        let tests = fake_tests();
        let read = |line: &Line, c: &Candidate| s.unaffected(line, c, &base, &rules, Some(&tests));
        let named = |checks: &[&str]| checks.iter().map(|c| c.to_string()).collect();
        let on = |changes: &[(&str, Option<&str>)]| formed(&base, f.world.work(&base, changes));

        let a = on(&[("a/lib", Some("2"))]);
        let b = on(&[("b/lib", Some("2"))]);
        let none = on(&[("notes.md", Some("why"))]);
        for (c, checks, nothing_read) in [
            (&a, named(&["b:lint", "#lint"]), false),
            (&b, named(&["a:test", "#gate"]), false),
            (&none, named(&["a:test", "b:lint", "#gate", "#lint"]), true),
        ] {
            assert_eq!(
                read(&line, c).unwrap(),
                Unaffected {
                    checks,
                    nothing_read
                }
            );
        }

        // Nothing is asked where no verdict covers what it was formed on,
        // or where the policy there names no tests.
        let asked = f.world.read_pairs().len();
        assert_eq!(asked, 3, "asked once each");
        let elsewhere = formed(&b.revision, a.revision.clone());
        assert_eq!(read(&line, &elsewhere).unwrap(), Unaffected::default());
        let unnamed = s.unaffected(&line, &a, &base, &rules, None).unwrap();
        assert_eq!(unnamed, Unaffected::default());
        line.doc.verified = false;
        assert_eq!(read(&line, &a).unwrap(), Unaffected::default());
        assert_eq!(f.world.read_pairs().len(), asked, "nothing asked");
        line.doc.verified = true;

        // A pool's start reads one change once, and another anew.
        let kept = |since: &Rev| s.unaffected_kept(&a, since, &base, &rules, &tests);
        let first = kept(&base).unwrap();
        assert_eq!(first, read(&line, &a).unwrap());
        assert_eq!(f.world.read_pairs().len(), asked + 2);
        assert_eq!(kept(&base).unwrap(), first);
        assert_eq!(f.world.read_pairs().len(), asked + 2, "kept");
        assert_eq!(kept(&b.revision).unwrap().checks, BTreeSet::new());
        assert_eq!(f.world.read_pairs().len(), asked + 3);

        f.world.reads_every(true);
        assert_eq!(read(&line, &a).unwrap(), Unaffected::default());
        f.world.reads_every(false);
        f.world.reads_fail(Some("moon could not be equipped"));
        assert!(read(&line, &a).is_err(), "a landing's reading is its own");
        assert!(kept(&none.revision).is_err());
        f.world.reads_fail(None);
        assert!(kept(&none.revision).is_ok(), "a failed one is asked again");
    }

    /// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
    /// on a branch that pushes its runs' files, a check that makes files and
    /// that the branch's revision names no signed result of is never read as
    /// one that the combination cannot change, for a landing and for a pool's
    /// start, by its name and by a tag that holds it. A run that was given
    /// either alone runs it. Every other check is read as before, and so is
    /// that one once the revision names it.
    #[test]
    fn a_check_with_no_trailer_is_never_unaffected() {
        let f = Fakes::new();
        let s = sluice(&f);
        let (mut line, rules, base) =
            requiring(&f, "[\"a:test\", \"b:lint\", \"#gate\", \"#lint\"]");
        f.world.makes_files("b:lint");
        let tests = fake_tests();
        let pushes = Rules {
            pushes: true,
            ..rules.clone()
        };
        let named = |checks: &[&str]| -> BTreeSet<String> {
            checks.iter().map(|c| c.to_string()).collect()
        };
        let page = |on: &Rev| formed(on, f.world.work(on, &[("notes.md", Some("why"))]));
        let read = |line: &Line, c: &Candidate, rules: &Rules| {
            let landing = s.unaffected(line, c, &c.on, rules, Some(&tests)).unwrap();
            let pool = s.unaffected_kept(c, &c.on, &c.on, rules, &tests).unwrap();
            assert_eq!(landing, pool);
            landing
        };
        let every = Unaffected {
            checks: named(&["a:test", "b:lint", "#gate", "#lint"]),
            nothing_read: true,
        };
        let c = page(&base);
        assert_eq!(read(&line, &c, &rules), every, "it does not push");
        s.next_pass();
        s.next_pass();
        assert_eq!(
            read(&line, &c, &pushes),
            Unaffected {
                checks: named(&["a:test", "#gate"]),
                nothing_read: false,
            }
        );
        // Each run of a gate that is split by its places.
        let owner = RunOwner::from(&c);
        let always = |given: &str, on: &Rev| {
            let alone = Rules {
                require: vec![given.into()],
                ..pushes.clone()
            };
            let run = crate::machine::checks::open_runs(&alone, None).remove(0);
            s.with_always(&owner, &run, Some(on.clone()), (&pushes, &tests))
        };
        for (given, runs) in [
            ("b:lint", vec!["b:lint".to_string()]),
            ("#lint", vec!["b:lint".to_string()]),
            ("a:test", vec![]),
            ("#gate", vec![]),
        ] {
            assert_eq!(always(given, &base), (Some(base.clone()), runs), "{given}");
        }

        // The revision that names it.
        let names = Names::Results(Trailers::from([(
            ("b:lint".into(), "linux-x64".into()),
            "a".repeat(64),
        )]));
        let sub: Submission = serde_json::from_value(serde_json::json!({
            "schema": crate::records::SUBMISSION_SCHEMA, "id": 1, "branch": "main",
            "head": c.revision, "from": { "agent": "agent", "worktree": "unit/u" },
            "submitted": "2026-12-27T10:00:00Z", "after": [], "priority": 0,
            "attempt": 1, "state": "landing",
        }))
        .unwrap();
        let landed = LandingCommit {
            tree_of: c.revision.clone(),
            parent: base.clone(),
            head: c.revision.clone(),
            message: landing_message("{from}", "main", &sub, &c, &base, &names),
        };
        let landed = s.seams.branch.commit("main", &landed).unwrap();
        line.doc.base = Some(landed.clone());
        assert_eq!(read(&line, &page(&landed), &pushes), every);
        assert_eq!(always("#lint", &landed), (Some(landed), Vec::new()));
    }

    /// `a-gate-never-passes-on-a-check-that-nothing-gives@a785fedf622d`,
    /// `a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`: a check
    /// that no task of the combination's tree gives, by name or by tag, is
    /// never read as one the combination cannot change, whatever it
    /// changes. One whose only task is kept out of the runner's CI mode is,
    /// where the reading does not name that task.
    #[test]
    fn a_check_no_task_gives_is_never_unaffected() {
        let f = Fakes::new();
        let s = sluice(&f);
        let (line, rules, base) = requiring(&f, "[\"a:test\", \"z:test\", \"#none\", \"k:dist\"]");
        let tests = fake_tests();
        for (path, checks) in [
            ("a/lib", vec!["k:dist"]),
            ("k/lib", vec!["a:test"]),
            ("z/lib", vec!["a:test", "k:dist"]),
        ] {
            let c = formed(&base, f.world.work(&base, &[(path, Some("2"))]));
            let read = s
                .unaffected(&line, &c, &base, &rules, Some(&tests))
                .unwrap();
            let checks: BTreeSet<String> = checks.into_iter().map(String::from).collect();
            assert_eq!(read.checks, checks, "{path}");
        }
    }

    /// `a-landing-reads-its-verdict-again-from-the-signed-runs`: a landing
    /// reads each check by name through a counted result a trusted signer
    /// signed for the combination, and a tag through each task its runs
    /// named. Each check not borne out says why; a fail of a task no run
    /// of it named, from another test of the combination, weighs nothing.
    /// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`:
    /// a check, by name or by tag, with no signed result passes where the
    /// landing's own reading, asked once, says that the combination cannot
    /// change it.
    #[test]
    fn a_landing_says_why_each_pass_is_not_signed() {
        let policy = crate::policy::Policy::parse(
            "[tests]\nrunner = \"fake\"\n\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n\
             trust = [\"box\"]\nremote = \"origin\"\n\n[signers.box]\n\
             ssh = \"box ssh-ed25519 AAAA\"\n\n[signers.other]\n\
             ssh = \"other ssh-ed25519 AAAA\"\n",
        )
        .unwrap();
        let rules = policy.rules_for("bolt/x").unwrap().unwrap().clone();
        let passed = |checks: &[&str]| Ended {
            at: "t".into(),
            outcomes: checks
                .iter()
                .map(|c| (c.to_string(), CheckOutcome::Passed))
                .collect(),
            timed_out: false,
            why: None,
            untaken: false,
            never_cached: Vec::new(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        };
        let checks = ["#gate", "a:test", "b:test", "c:test"];
        let c = Candidate {
            id: "c1".into(),
            on: Rev::new("base"),
            submissions: vec![1],
            revision: Rev::new("combination"),
            state: CandidateState::Passed,
            runs: vec![run_ended(&["#gate"], passed(&checks), None)],
            opened: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            every_check: false,
            ran: 3,
            replayed: 0,
            not_run_runs: 0,
            passed_at: None,
            carries: Vec::new(),
            stood_on: Vec::new(),
            not_asked: Vec::new(),
            quarantined: Vec::new(),
        };
        let line = |task: &str, outcome: Outcome, signer: &str| ResultLine {
            schema: crate::records::RESULT_SCHEMA.into(),
            at: "t".into(),
            kind: ResultKind::Ran,
            task: task.into(),
            hash: format!("{task}-k"),
            outcome,
            host: Some("h".into()),
            executor: None,
            branch: "bolt/x".into(),
            combination: Rev::new("combination"),
            worktree: None,
            system: None,
            signer: Some(signer.into()),
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
            made: None,
            again: false,
        };
        let results = vec![
            line("a:test", Outcome::Pass, "box"),
            line("b:test", Outcome::Fail, "box"),
            line("c:test", Outcome::Pass, "other"),
            // Another test of the same combination failed a task this
            // one never named.
            line("a:install", Outcome::Fail, "box"),
        ];
        // Its runs named tasks, so what the combination changes is never
        // asked.
        let named = || -> Unaffected { panic!("asked of a candidate whose runs named tasks") };
        let why: BTreeMap<String, String> = unsigned_checks(
            &c,
            &results,
            &rules,
            "bolt/x's policy at base",
            None,
            &verdict::List::Off,
            &named,
        )
        .into_iter()
        .map(|f| (f.task, f.unsigned_pass.unwrap()))
        .collect();
        let failed = "its signed result on this combination failed";
        let other = "its results on this combination are signed by other, which bolt/x's \
                     policy at base does not trust: it trusts box";
        assert_eq!(
            why,
            BTreeMap::from([
                (
                    "#gate".to_string(),
                    format!("b:test: {failed}; c:test: {other}")
                ),
                ("b:test".to_string(), failed.to_string()),
                ("c:test".to_string(), other.to_string()),
            ])
        );

        // Signed passes of every task it named bear the tag out.
        let results = vec![
            line("a:test", Outcome::Pass, "box"),
            line("b:test", Outcome::Pass, "box"),
            line("c:test", Outcome::Pass, "box"),
            line("a:install", Outcome::Fail, "box"),
        ];
        assert!(
            unsigned_checks(&c, &results, &rules, "p", None, &verdict::List::Off, &named)
                .is_empty()
        );

        // No signed result at all.
        let why = unsigned_checks(
            &c,
            &[],
            &rules,
            "bolt/x's policy at base",
            None,
            &verdict::List::Off,
            &named,
        );
        assert_eq!(why.len(), 4);
        assert!(why.iter().all(|f| f.unsigned_pass.as_deref()
            == Some(
                "no result of it on this combination is signed by a signer bolt/x's \
                     policy at base trusts (box)"
            )
            || f.task == "#gate"));

        // Runs that named no task, and signed nothing: the tag passes only
        // where the gate reads nothing of what the combination changes,
        // asked once.
        let c = Candidate {
            runs: vec![run_ended(&["#gate"], passed(&["#gate"]), None)],
            ..c
        };
        let asked = &std::cell::Cell::new(0);
        let reads = |nothing_read: bool| {
            move || {
                asked.set(asked.get() + 1);
                Unaffected {
                    checks: BTreeSet::new(),
                    nothing_read,
                }
            }
        };
        let why = unsigned_checks(
            &c,
            &[],
            &rules,
            "bolt/x's policy at base",
            None,
            &verdict::List::Off,
            &reads(false),
        );
        assert_eq!(
            why.iter()
                .map(|f| (f.task.as_str(), f.unsigned_pass.as_deref()))
                .collect::<Vec<_>>(),
            [(
                "#gate",
                Some(
                    "no result of it on this combination is signed by a signer bolt/x's \
                     policy at base trusts (box)"
                )
            )]
        );
        let none = unsigned_checks(
            &c,
            &[],
            &rules,
            "p",
            None,
            &verdict::List::Off,
            &reads(true),
        );
        assert!(none.is_empty(), "{none:?}");
        assert_eq!(asked.get(), 2, "asked once a reading");

        // A gate that names checks beside its tags, each of which the
        // records say passed.
        let mut rules = rules;
        rules.require = ["#lint", "a:test", "b:test", "c:test"]
            .map(String::from)
            .to_vec();
        let judged = |held: &[&str], results: &[ResultLine], checks: &[&str]| {
            asked.set(0);
            let c = Candidate {
                runs: vec![run_ended(held, passed(held), None)],
                ..c.clone()
            };
            let reading = || {
                asked.set(asked.get() + 1);
                Unaffected {
                    checks: checks.iter().map(|c| c.to_string()).collect(),
                    nothing_read: false,
                }
            };
            let list = verdict::List::Off;
            let why = unsigned_checks(&c, results, &rules, "p", None, &list, &reading);
            let why: BTreeMap<String, String> = why
                .into_iter()
                .map(|f| (f.task, f.unsigned_pass.unwrap()))
                .collect();
            (why, asked.get())
        };
        let unsigned = "no result of it on this combination is signed by a signer p trusts (box)";
        let left = |checks: &[(&str, &str)]| -> BTreeMap<String, String> {
            checks
                .iter()
                .map(|(c, why)| (c.to_string(), why.to_string()))
                .collect()
        };
        let a = line("a:test", Outcome::Pass, "box");

        // By name, with nothing signed: only those the reading rules out,
        // asked once for them all.
        let held = ["a:test", "b:test", "c:test"];
        assert_eq!(
            judged(&held, std::slice::from_ref(&a), &["b:test"]),
            (left(&[("c:test", unsigned)]), 1)
        );
        // A result by a signer the gate does not trust is none.
        let foreign = line("b:test", Outcome::Pass, "other");
        assert_eq!(judged(&["b:test"], &[foreign], &["b:test"]).0, left(&[]));
        // Every check signed: nothing is asked.
        assert_eq!(
            judged(&["a:test"], std::slice::from_ref(&a), &[]),
            (left(&[]), 0)
        );
        // A signed fail and a replay nothing proves stay unsigned, whatever
        // the reading would say, and ask nothing.
        let fail = line("b:test", Outcome::Fail, "box");
        let replay = ResultLine {
            kind: ResultKind::Replayed,
            ..line("b:test", Outcome::Pass, "box")
        };
        for (signed, why) in [
            (fail, failed),
            (
                replay,
                "its signed result on this combination is a replay that no pass a signer it \
                 trusts signed for its key proves",
            ),
        ] {
            assert_eq!(
                judged(&["b:test"], &[signed], &["b:test"]),
                (left(&[("b:test", why)]), 0)
            );
        }
        // A task that the gate does not name is no check the reading speaks
        // of.
        assert_eq!(
            judged(&["d:test"], &[], &["d:test"]),
            (left(&[("d:test", unsigned)]), 0)
        );

        // A tag beside an unaffected check: a check with nothing signed
        // bears out no tag, which passes only as it is itself unaffected.
        let held = ["#lint", "b:test"];
        assert_eq!(
            judged(&held, &[], &["b:test"]),
            (left(&[("#lint", unsigned)]), 1)
        );
        assert_eq!(judged(&held, &[], &["#lint", "b:test"]), (left(&[]), 1));
        // Beside a task its runs named that a signed result bears out, it
        // passes as it did.
        let held = ["#lint", "a:test", "b:test"];
        assert_eq!(judged(&held, &[a], &["b:test"]), (left(&[]), 1));
    }

    /// run-signing's "Only another commit's pass is left": a landing takes
    /// for a test that an end of the run, or of a follow-up of it, names as
    /// never cached a pass on the combination alone, for a replay and for a
    /// fail under `flaky = "pass"`; one it does not name is read as before.
    #[test]
    fn a_landing_takes_no_never_cached_pass_of_another_commit() {
        let policy = crate::policy::Policy::parse(
            "[tests]\nrunner = \"fake\"\n\n[branches.\"bolt/*\"]\nrequire = [\"a:live\"]\n\
             trust = [\"box\"]\nremote = \"origin\"\nflaky = \"pass\"\n\n[signers.box]\n\
             ssh = \"box ssh-ed25519 AAAA\"\n",
        )
        .unwrap();
        let rules = policy.rules_for("bolt/x").unwrap().unwrap().clone();
        let end = |outcome: CheckOutcome, never_cached: &[&str]| Ended {
            at: "t".into(),
            outcomes: BTreeMap::from([("a:live".to_string(), outcome)]),
            timed_out: false,
            why: None,
            untaken: false,
            never_cached: never_cached.iter().map(|t| t.to_string()).collect(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        };
        let candidate = |runs: Vec<SystemRun>| Candidate {
            id: "c1".into(),
            on: Rev::new("base"),
            submissions: vec![1],
            revision: Rev::new("combination"),
            state: CandidateState::Passed,
            runs,
            opened: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            every_check: false,
            ran: 1,
            replayed: 0,
            not_run_runs: 0,
            passed_at: None,
            carries: Vec::new(),
            stood_on: Vec::new(),
            not_asked: Vec::new(),
            quarantined: Vec::new(),
        };
        let line = |kind, combination: &str, outcome: Outcome| ResultLine {
            schema: crate::records::RESULT_SCHEMA.into(),
            at: "t".into(),
            kind,
            task: "a:live".into(),
            hash: "live-k".into(),
            outcome,
            host: Some("h".into()),
            executor: None,
            branch: "bolt/x".into(),
            combination: Rev::new(combination),
            worktree: None,
            system: None,
            signer: Some("box".into()),
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
            made: None,
            again: false,
        };
        let why = |c: &Candidate, results: &[ResultLine]| -> Vec<String> {
            unsigned_checks(c, results, &rules, "p", None, &verdict::List::Off, &|| {
                panic!("asked of a candidate whose runs named a task")
            })
            .into_iter()
            .map(|f| f.unsigned_pass.unwrap())
            .collect()
        };
        let one = |never_cached: &[&str]| {
            candidate(vec![run_ended(
                &["a:live"],
                end(CheckOutcome::Passed, never_cached),
                None,
            )])
        };
        // Named by the first end alone, whose follow-up passed it.
        let followed = candidate(vec![
            run_ended(&["a:live"], end(CheckOutcome::Unproven, &["a:live"]), None),
            run_ended(&["a:live"], end(CheckOutcome::Passed, &[]), Some(0)),
        ]);
        let failed = "its signed result on this combination failed";
        let replayed = "its signed result on this combination is a replay that no pass a \
                        signer it trusts signed for its key proves";
        for (own, said) in [
            (line(ResultKind::Ran, "combination", Outcome::Fail), failed),
            (
                line(ResultKind::Replayed, "combination", Outcome::Pass),
                replayed,
            ),
        ] {
            let elsewhere = [own.clone(), line(ResultKind::Ran, "other", Outcome::Pass)];
            assert_eq!(why(&one(&["a:live"]), &elsewhere), [said]);
            assert_eq!(why(&followed, &elsewhere), [said]);
            assert!(why(&one(&[]), &elsewhere).is_empty(), "a cached test");
            let here = [own, line(ResultKind::Ran, "combination", Outcome::Pass)];
            assert!(why(&one(&["a:live"]), &here).is_empty());
        }
    }

    /// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a run's
    /// end and the landing of the same combination give one verdict on a
    /// replay that only a worktree's signed pass can prove: proven where
    /// the pass names the host's system, as `sluice exec` signs it, and
    /// unproven by both where it names none, as an older `sluice exec`
    /// signed it.
    #[test]
    fn a_runs_end_and_its_landing_agree_on_a_replay_only_a_session_pass_proves() {
        let policy = crate::policy::Policy::parse(
            "[tests]\nrunner = \"fake\"\n\n[branches.\"bolt/*\"]\nrequired = [\"a:test\"]\n\
             trust = [\"sessions\"]\nremote = \"origin\"\n\n[signers.sessions]\n\
             ssh = \"s ssh-ed25519 BBBB\"\nsystems = [\"macos-arm64\"]\n\n[systems]\n\
             macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n",
        )
        .unwrap();
        let rules = policy.rules_for("bolt/x").unwrap().unwrap().clone();
        let home = Some("macos-arm64");
        let executor = sluice_seams::Enforced {
            kind: "sandbox".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        };
        // The gate's run of the combination, on this macOS host, replays
        // a:test.
        let report = RunReport {
            detail: None,
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            tasks: vec![sluice_seams::TaskResult {
                took_ms: None,
                attempts: None,
                tests: None,
                task: "a:test".into(),
                hash: "a-k".into(),
                outcome: Outcome::Pass,
                source: Source::Replayed { from_run_at: None },
                figures: Default::default(),
            }],
            executor: executor.clone(),
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            refusals_unread: None,
            refused: None,
        };
        let ended = Ended {
            at: "t".into(),
            outcomes: BTreeMap::from([("a:test".to_string(), CheckOutcome::Passed)]),
            timed_out: false,
            why: None,
            untaken: false,
            never_cached: Vec::new(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        };
        let c = Candidate {
            id: "c1".into(),
            on: Rev::new("base"),
            submissions: vec![1],
            revision: Rev::new("combination"),
            state: CandidateState::Passed,
            runs: vec![run_ended(&["a:test"], ended, None)],
            opened: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            every_check: false,
            ran: 0,
            replayed: 1,
            not_run_runs: 0,
            passed_at: None,
            carries: Vec::new(),
            stood_on: Vec::new(),
            not_asked: Vec::new(),
            quarantined: Vec::new(),
        };
        let line = |kind, combination: &str, system: Option<&str>| ResultLine {
            schema: crate::records::RESULT_SCHEMA.into(),
            at: "t".into(),
            kind,
            task: "a:test".into(),
            hash: "a-k".into(),
            outcome: Outcome::Pass,
            host: (kind == ResultKind::Ran).then(|| "s".to_string()),
            executor: (kind == ResultKind::Ran).then(|| executor.clone()),
            branch: "bolt/x".into(),
            combination: Rev::new(combination),
            worktree: (kind == ResultKind::Ran).then(|| "/w/a".to_string()),
            system: system.map(str::to_string),
            signer: Some("sessions".into()),
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
            made: None,
            again: false,
        };
        // The run's replay, signed on the host's system.
        let replay = line(ResultKind::Replayed, "combination", home);
        for (pass_on, proven) in [(home, true), (None, false)] {
            // The worktree's pass of the same key, signed on `pass_on`.
            let results = vec![line(ResultKind::Ran, "head", pass_on), replay.clone()];
            let end = crate::verdict::read(
                &report,
                &c.revision,
                &results,
                &rules,
                home,
                home,
                None,
                &[],
                &[],
                &crate::verdict::List::Off,
                crate::verdict::Files::NONE,
            );
            let landing = unsigned_checks(
                &c,
                &results,
                &rules,
                "p",
                home,
                &verdict::List::Off,
                &|| panic!("asked of a candidate whose runs named a task"),
            );
            assert_eq!(
                end.unproven.is_empty(),
                proven,
                "a pass on {pass_on:?}: the run's end"
            );
            assert_eq!(
                landing.is_empty(),
                proven,
                "a pass on {pass_on:?}: the landing: {landing:?}"
            );
        }
    }

    /// `sluices-runs-end-with-its-host-process@e814b716f3b1`: a lost run
    /// that was given no check by name is never read as passed; its
    /// follow-up is given every check, and its pass decides the run.
    #[test]
    fn a_lost_run_with_no_named_check_is_tested_again() {
        let lost_run = run_ended(&[], with_none(&lost(&[], LOST), "t"), None);
        let read = read_runs(std::slice::from_ref(&lost_run), true);
        assert!(read.waiting && !read.failed);
        assert_eq!(read.follow, vec![(0, Vec::<String>::new(), false)]);

        let passed = Ended {
            at: "t".into(),
            outcomes: [("command".to_string(), CheckOutcome::Passed)].into(),
            timed_out: false,
            why: None,
            untaken: false,
            never_cached: Vec::new(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        };
        let read = read_runs(&[lost_run, run_ended(&[], passed, Some(0))], true);
        assert!(!read.waiting && !read.failed && read.follow.is_empty());
    }

    /// `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
    /// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`:
    /// an end that holds no outcome is undecided, whoever wrote it, and its
    /// follow-up holds what the run was given; it is a pass only where
    /// nothing names a check for the run.
    #[test]
    fn an_end_with_no_outcome_is_a_pass_only_where_nothing_names_a_check() {
        let empty: Ended = serde_json::from_str(r#"{"at":"t"}"#).unwrap();
        for (given, may_plan_none, passes) in [
            (&[][..], true, true),
            (&[][..], false, false),
            (&["#gate", "a:test"][..], true, false),
            (&["#gate", "a:test"][..], false, false),
        ] {
            let run = run_ended(given, empty.clone(), None);
            let read = read_runs(std::slice::from_ref(&run), may_plan_none);
            assert_eq!(!read.waiting, passes, "{given:?} {may_plan_none}");
            assert!(!read.failed);
            let follow: Vec<String> = given.iter().map(|c| c.to_string()).collect();
            let follows = match passes {
                true => Vec::new(),
                false => vec![(0, follow, false)],
            };
            assert_eq!(read.follow, follows);
        }
    }

    const POLICY: &str = "[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\n";

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> chrono::DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 10, 30, 12, 0, 0).unwrap()
        }
    }

    /// The time once a delivery that failed at [`Noon`] is tried again.
    struct AMinuteOn;

    /// The time once one that failed again at [`AMinuteOn`] is tried again.
    struct TwoMinutesOn;

    impl Clock for TwoMinutesOn {
        fn now(&self) -> chrono::DateTime<Utc> {
            AMinuteOn.now() + chrono::Duration::seconds(61)
        }
    }

    impl Clock for AMinuteOn {
        fn now(&self) -> chrono::DateTime<Utc> {
            Noon.now() + chrono::Duration::seconds(61)
        }
    }

    fn sluice(f: &Fakes) -> Sluice<'_> {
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
        Sluice::new(seams, &Noon)
    }

    fn submit(s: &Sluice<'_>, worktree: &str) -> u64 {
        let req = SubmitRequest {
            head: SubmitHead::Worktree(worktree.into()),
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        s.submit(&req).unwrap().unwrap().id
    }

    /// Whether the branch's log holds a result for the combination `rev`.
    fn result_read(s: &Sluice<'_>, rev: &Rev) -> bool {
        let log = Line::read_log(&s.seams.state.read("main").unwrap()).unwrap();
        log.into_iter()
            .any(|l| matches!(l.event, Event::Result { combination, .. } if combination == *rev))
    }

    fn holding(line: &Line, ids: &[u64]) -> Option<Candidate> {
        line.doc
            .candidates
            .iter()
            .find(|c| c.submissions == ids)
            .cloned()
    }

    /// A clock a test moves on.
    struct Moving(std::cell::Cell<chrono::DateTime<Utc>>);

    impl Moving {
        fn at_noon() -> Moving {
            Moving(std::cell::Cell::new(Noon.now()))
        }

        fn advance(&self, minutes: i64) {
            self.0
                .set(self.0.get() + chrono::Duration::minutes(minutes));
        }
    }

    impl Clock for Moving {
        fn now(&self) -> chrono::DateTime<Utc> {
            self.0.get()
        }
    }

    /// Step `main` until submission `id` is in an end state the round
    /// leaves it in, or ten rounds have run.
    fn settle(s: &Sluice<'_>, id: u64) -> State {
        for _ in 0..10 {
            s.step("main").unwrap();
            let state = s.state(id).unwrap().unwrap().state;
            if matches!(state, State::Landed | State::Failed | State::Conflict) {
                return state;
            }
        }
        panic!("#{id} was not decided in ten rounds")
    }

    /// The repository a test's sluice names, `Peer::default()`'s.
    const REPO: &str = "this-repository";

    /// `key`, `<id>:<outcome>`, as the store holds it on `main`.
    fn on_main(key: &str) -> String {
        format!("{REPO}:main:{key}")
    }

    /// `work` as the store holds it as a reader.
    fn reader(work: &str) -> String {
        format!("{REPO}:{work}")
    }

    /// The delivery events of `drive`'s store of the fakes, as weir reads
    /// them.
    fn events_of(f: &Fakes, drive: &str) -> Vec<weir_delivery::Numbered> {
        crate::deliveries::DriveStore::new(&f.deliveries, drive)
            .events()
            .unwrap()
    }

    /// The keys of `drive`'s deliveries, in the store's order, each with its
    /// number.
    fn deliveries_in(f: &Fakes, drive: &str) -> Vec<(u64, String)> {
        events_of(f, drive)
            .into_iter()
            .filter_map(|n| match n.event {
                weir_delivery::Event::Delivery(d) => Some((n.number.get(), d.key().to_string())),
                _ => None,
            })
            .collect()
    }

    /// The number of the delivery `local`'s store holds under `key` on
    /// `main`.
    fn number_of(f: &Fakes, key: &str) -> u64 {
        let key = on_main(key);
        deliveries_in(f, "local")
            .into_iter()
            .find(|(_, k)| *k == key)
            .unwrap_or_else(|| panic!("no delivery under {key}"))
            .0
    }

    /// The number of `work`'s position in `local`'s store, as weir's
    /// `pending` reads it; 0 where it holds none.
    fn position_of(f: &Fakes, work: &str) -> u64 {
        let reader = reader(work);
        weir_delivery::pending(&events_of(f, "local"), "2026-10-30T12:00:00Z")
            .unwrap()
            .positions
            .iter()
            .find(|p| p.reader.as_str() == reader)
            .map_or(0, |p| p.number.get())
    }

    /// The ways `work` was handed the delivery under `key` on `main`.
    fn handed_by(f: &Fakes, key: &str, work: &str) -> Vec<String> {
        let (key, reader) = (on_main(key), reader(work));
        events_of(f, "local")
            .into_iter()
            .filter_map(|n| match n.event {
                weir_delivery::Event::Handover(h)
                    if h.key.as_str() == key && h.reader.as_str() == reader =>
                {
                    Some(h.by.to_string())
                }
                _ => None,
            })
            .collect()
    }

    /// `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`:
    /// a round decides its starts in order, each held at its cost, and
    /// stops at the first that does not fit. On twelve cores with
    /// `max = 3`, another repository's two runs of the even share hold
    /// eight; three combinations whose gate costs two cores each wait, and
    /// two start, where a count of runs would have started one.
    #[test]
    fn a_round_starts_runs_while_their_costs_fit() {
        let f = Fakes::new();
        let policy = format!("{POLICY}\n[costs]\n\"#gate\" = {{ cores = 2 }}\n");
        let tip = f.world.init(
            "main",
            &[
                (POLICY_PATH, policy.as_str()),
                ("a/lib", "1"),
                ("b/lib", "1"),
                ("c/lib", "1"),
            ],
        );
        for p in ["a", "b", "c"] {
            f.world.task(&format!("{p}:test"), &format!("{p}/"));
        }
        f.world.host_allocation(12, 48 << 30, 3);
        f.world.other_runs(2);
        f.world.hold_runs(true);
        let s = sluice(&f);
        for p in ["a", "b", "c"] {
            let head = f.world.work(&tip, &[(&format!("{p}/lib"), Some("2"))]);
            f.world.session(&format!("unit/{p}"), "agent", &head);
            submit(&s, &format!("unit/{p}"));
        }
        s.round("main").unwrap();
        let two = sluice_seams::Cost {
            cores: 2,
            memory: 0,
        };
        assert_eq!(f.world.started_costs(), [two, two]);
        assert_eq!(f.world.held_costs(), [two, two], "no third was held");
    }

    /// `main` on `origin`, its runs for `linux-x64`, which this world's
    /// hosts are, taken by them or by the `forge` pool.
    const POOLED: &str = "[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\n\
        trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n\
        \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
        \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
        \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
        runners = { linux-x64 = \"ubuntu-24.04\" }\n\
        \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";

    /// `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`: the
    /// sign of life of a drained host says so and shows no room: no
    /// allocation, which the lead of any version counts as none, and a
    /// bound that its runs fill. Another host reads it as drained, with
    /// room for nothing. Before the drain it showed its room.
    #[test]
    fn a_drained_hosts_sign_of_life_shows_no_room() {
        let (f, tip) = on_origin(SIGNED);
        f.world.signs_as("box");
        f.world.host_allocation(12, 48 << 30, 3);
        let shown = || -> serde_json::Value {
            let beat = sluice_seams::State::beats(&f.state)
                .unwrap()
                .remove("b")
                .expect("its sign of life");
            serde_json::to_value(&beat.1).unwrap()
        };
        let b = as_host(&f, "b");
        submitted(&f, &b, &tip, "a/lib");
        b.step("main").unwrap();
        let open = shown();
        assert_eq!(open["allocation"]["cores"], 12, "{open}");
        assert!(open.get("drained").is_none(), "{open}");

        f.world.drain();
        b.step("main").unwrap();
        let drained = shown();
        assert_eq!(drained["drained"], true, "{drained}");
        for key in ["allocation", "holds", "share"] {
            assert!(drained.get(key).is_none(), "{key}: {drained}");
        }
        assert_eq!(drained["bound"], drained["held"], "{drained}");
        let read = as_host(&f, "lead").hosts().unwrap();
        let b = read.iter().find(|h| h.host == "b").expect("b");
        assert!(b.drained && b.room == 0, "{b:?}");
    }

    /// The host that runs `main`'s queue is its one live host, with room
    /// for the run, and drained: it claims no run, and asks the pool for
    /// it. Open, the same host runs it itself, and asks no pool.
    #[test]
    fn a_drained_lead_asks_a_pool_for_its_run() {
        for drained in [false, true] {
            let (f, tip) = on_origin(POOLED);
            f.world.signs_as("box");
            if drained {
                f.world.be_host("lead");
                f.world.drain();
            }
            let lead = as_host(&f, "lead");
            submitted(&f, &lead, &tip, "a/lib");
            lead.step("main").unwrap();
            lead.step("main").unwrap();
            let pools: Vec<String> = f.world.launches().into_iter().map(|l| l.pool).collect();
            match drained {
                true => assert_eq!(pools, ["forge"]),
                false => assert!(pools.is_empty(), "{pools:?}"),
            }
            assert_eq!(f.world.held_costs().is_empty(), drained);
        }
    }

    /// `a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`: a host
    /// drained while a combination is under test starts no other's run,
    /// and once the run passes it lands the submission.
    #[test]
    fn a_drained_host_still_lands_what_passed() {
        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[(POLICY_PATH, POLICY), ("a/lib", "1"), ("b/lib", "1")],
        );
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.hold_runs(true);
        let s = sluice(&f);
        let first = submitted(&f, &s, &tip, "a/lib");
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let under_test = holding(&line, &[first]).expect("its combination").revision;
        f.world.drain();
        let second = submitted(&f, &s, &tip, "b/lib");
        s.step("main").unwrap();
        assert_eq!(f.world.held_costs().len(), 1, "it starts no other run");
        f.world.complete(&under_test);
        assert_eq!(settle(&s, first), State::Landed);
        assert_ne!(s.state(second).unwrap().unwrap().state, State::Landed);
        assert_eq!(f.world.held_costs().len(), 1, "it starts no other run");
    }

    /// run-claims' "A pool's usual start is the median of its last twenty
    /// starts": a pool whose runs started 60, 300 and 90 seconds after
    /// their dispatch usually starts in 90, the lower middle where the
    /// starts are even in number; a twenty-first start lets the oldest go;
    /// a pool with no start recorded has no usual start. The start a claim
    /// names is its pool's.
    #[test]
    fn a_pools_usual_start_is_the_median_of_its_last_twenty() {
        let mut doc = crate::records::BranchDoc::new("main");
        assert_eq!(doc.usual_start("forge"), None);
        for s in [60, 300, 90] {
            doc.note_pool_start("forge", s);
        }
        assert_eq!(doc.usual_start("forge"), Some(90));
        doc.note_pool_start("forge", 30);
        assert_eq!(doc.usual_start("forge"), Some(60), "the lower middle");
        let mut doc = crate::records::BranchDoc::new("main");
        for s in 1..=20 {
            doc.note_pool_start("forge", s);
        }
        doc.note_pool_start("forge", 21);
        assert_eq!(
            doc.pool_starts["forge"],
            (2..=21).collect::<Vec<u64>>(),
            "the newest twenty"
        );
        assert_eq!(doc.usual_start("codebuild"), None);
        assert_eq!(
            start_failures::pool_of("pool/forge/7").as_deref(),
            Some("pool/forge")
        );
        assert_eq!(
            start_failures::pool_of("pool/forge/7-0123456789ab").as_deref(),
            Some("pool/forge")
        );
        assert_eq!(start_failures::pool_of("box"), None);
        // The records give them under `pool_starts`, and read back as written.
        let json = serde_json::to_value(&doc).unwrap();
        assert_eq!(json["pool_starts"]["forge"][0], 2);
        let back: crate::records::BranchDoc = serde_json::from_value(json).unwrap();
        assert_eq!(back.usual_start("forge"), Some(11));
    }

    /// `sluices-outcomes-are-events-of-its-store`: each decided outcome is
    /// one `v4.Delivery` in the store of its submission's drive, `local`
    /// where it names none, keyed `<repository>:<branch>:<id>:<outcome>`,
    /// owed to `<repository>:<work>`, its message the notice; its number is
    /// its place in that store's order, and a round that runs again
    /// records nothing more.
    #[test]
    fn a_delivery_is_recorded_in_its_drives_store() {
        use sluice_seams::Branch as _;
        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[(POLICY_PATH, POLICY), ("a/lib", "1"), ("b/lib", "1")],
        );
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.fails_with("b:test", "b/lib", "broken");
        let a = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &a);
        let s = sluice(&f);

        let one = submit(&s, "unit/a");
        assert_eq!(settle(&s, one), State::Landed);
        let landing = format!("{one}:landed");
        let events = events_of(&f, "local");
        let delivery = events
            .iter()
            .find_map(|n| match &n.event {
                weir_delivery::Event::Delivery(d) => Some(d.clone()),
                _ => None,
            })
            .expect("a delivery in sluice_local");
        assert_eq!(delivery.key().as_str(), on_main(&landing));
        assert_eq!(
            delivery
                .readers()
                .iter()
                .map(|r| r.to_string())
                .collect::<Vec<_>>(),
            [reader("unit/a")]
        );
        assert!(
            delivery
                .message()
                .as_str()
                .starts_with(&format!("[sluice] #{one} landed on main")),
            "{}",
            delivery.message()
        );

        let tip = f.branch.fetch("main").unwrap().unwrap();
        let b = f.world.work(&tip, &[("b/lib", Some("broken"))]);
        f.world.session("unit/b", "agent-b", &b);
        let req = SubmitRequest {
            head: SubmitHead::Worktree("unit/b".into()),
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: Some("d1".into()),
        };
        let two = s.submit(&req).unwrap().unwrap().id;
        assert_eq!(settle(&s, two), State::Failed);
        s.step("main").unwrap();
        assert_eq!(
            deliveries_in(&f, "d1"),
            [(1, on_main(&format!("{two}:failed")))],
            "in its drive's store"
        );
        assert_eq!(
            deliveries_in(&f, "local"),
            [(number_of(&f, &landing), on_main(&landing))],
            "and none in sluice_local"
        );

        let a = f.world.work(&tip, &[("a/lib", Some("3"))]);
        f.world.session("unit/c", "agent-c", &a);
        let three = submit(&s, "unit/c");
        assert_eq!(settle(&s, three), State::Landed);
        s.step("main").unwrap();
        assert!(number_of(&f, &format!("{three}:landed")) > number_of(&f, &landing));
        assert_eq!(deliveries_in(&f, "local").len(), 2, "each recorded once");
    }

    /// `an-outcomes-outbox-item-stays-until-its-delivery-stands`: a store
    /// that cannot be written leaves the outcome's outbox item, pushes no
    /// notice, and the host's log names the store and the submission; the
    /// next round, once the store can be written, records the delivery and
    /// pushes it.
    #[test]
    fn a_delivery_that_fails_to_commit_keeps_its_outbox_item() {
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &head);
        let s = sluice(&f);
        f.world.fail_store_adds("local", Some("the disk is full"));
        let one = submit(&s, "unit/a");
        assert_eq!(settle(&s, one), State::Landed);
        let landing = format!("{one}:landed");
        let outbox = |s: &Sluice<'_>| -> Vec<String> {
            s.undelivered(&s.read_line("main").unwrap())
                .iter()
                .map(|o| o.id.clone())
                .collect()
        };
        assert_eq!(outbox(&s), std::slice::from_ref(&landing));
        assert!(f.world.delivered().is_empty(), "no notice pushed");
        assert!(deliveries_in(&f, "local").is_empty());
        let said = f.world.said().join("\n");
        assert!(
            said.contains("sluice_local") && said.contains(&format!("#{one}")),
            "{said}"
        );

        f.world.fail_store_adds("local", None);
        let s = Sluice::new(sluice(&f).seams, &AMinuteOn);
        s.step("main").unwrap();
        assert_eq!(deliveries_in(&f, "local").len(), 1);
        assert!(outbox(&s).is_empty());
        assert!(f.world.delivered().iter().any(|n| n.id == landing));
        assert_eq!(handed_by(&f, &landing, "unit/a"), ["notice"]);
    }

    /// A push of an outcome that fails fails no round and holds up no other
    /// outcome; it is tried again a minute on.
    #[test]
    fn a_push_of_an_outcome_that_fails_is_tried_again() {
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &head);
        let s = sluice(&f);
        f.world.carrier_fails(Some("the forge is away"));
        let one = submit(&s, "unit/a");
        assert_eq!(settle(&s, one), State::Landed);
        s.step("main").unwrap();
        assert!(f.world.delivered().is_empty());
        assert!(!s.in_play("main").unwrap(), "it waits");
        let said = f.world.said();
        let told = said.iter().filter(|l| l.contains("the forge is away"));
        assert_eq!(told.count(), 1, "{said:?}");

        f.world.carrier_fails(None);
        let s = Sluice::new(sluice(&f).seams, &AMinuteOn);
        assert!(s.in_play("main").unwrap());
        s.step("main").unwrap();
        assert_eq!(f.world.delivered().len(), 1);
        assert!(!s.in_play("main").unwrap());
    }

    /// `main` with one landing that nobody was handed, since its store does
    /// not take it.
    fn untold(f: &Fakes) -> String {
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &head);
        f.world.fail_store_adds("local", Some("the disk is full"));
        let s = sluice(f);
        let one = submit(&s, "unit/a");
        assert_eq!(settle(&s, one), State::Landed);
        format!("{one}:landed")
    }

    /// Nobody is told an outcome while the event that gives it waits for its
    /// place in the store's order.
    #[test]
    fn an_outcome_whose_event_waits_is_told_to_nobody_yet() {
        let f = Fakes::new();
        let landing = untold(&f);
        let s = sluice(&f);
        let owed = |waiting: Option<(&str, &str)>| -> Vec<String> {
            let mut line = s.read_line("main").unwrap();
            line.own.waiting = waiting
                .map(|(kind, name)| {
                    let event = crate::published::file(8, name)["examples"][0].clone();
                    NamedEvent::read(kind, event).unwrap()
                })
                .into_iter()
                .collect();
            s.undelivered(&line).into_iter().map(|o| o.id).collect()
        };
        assert_eq!(owed(None), std::slice::from_ref(&landing));
        assert_eq!(owed(Some(("v8.RunClaimed", "RunClaimed"))), [landing]);
        for name in [
            "BranchProblemFound",
            "LandingCompleted",
            "LandingPushRejected",
            "MergeConflictFound",
            "SubmissionAlreadyLanded",
            "SubmissionRejected",
        ] {
            let kind = format!("v8.{name}");
            assert!(owed(Some((&kind, name))).is_empty(), "{name}");
        }
    }

    /// Two clones that spell the name of one repository otherwise have one
    /// delivery of an outcome between them.
    #[test]
    fn an_outcome_is_told_once_however_a_clone_spells_its_repository() {
        let f = Fakes::new();
        untold(&f);
        f.world.fail_store_adds("local", None);
        let of = |repository: &str| {
            let peer = crate::Peer {
                repository: repository.into(),
                ..crate::Peer::default()
            };
            Sluice::new(sluice(&f).seams, &AMinuteOn).as_peer(peer)
        };
        let (this, other) = (REPO.to_string(), REPO.to_uppercase());
        f.world.carrier_fails(Some("the forge is away"));
        of(&this).perform_outbox("main").unwrap();
        assert_eq!(deliveries_in(&f, "local").len(), 1);
        assert!(f.world.delivered().is_empty());

        // The other clone hands over what the first recorded.
        f.world.carrier_fails(None);
        let s = Sluice::new(sluice(&f).seams, &TwoMinutesOn).as_peer(crate::Peer {
            repository: other,
            ..crate::Peer::default()
        });
        s.perform_outbox("main").unwrap();
        assert_eq!(deliveries_in(&f, "local").len(), 1);
        assert_eq!(f.world.delivered().len(), 1);
        assert!(!s.in_play("main").unwrap());
        assert!(!of(&this).in_play("main").unwrap());
    }

    /// An agent in one clone reads, and hands on, what a clone recorded that
    /// spells the repository otherwise.
    #[test]
    fn an_inbox_shows_what_another_spelling_of_its_repository_recorded() {
        let f = Fakes::new();
        let landing = untold(&f);
        f.world.fail_store_adds("local", None);
        f.world.carrier_fails(Some("the forge is away"));
        let s = Sluice::new(sluice(&f).seams, &AMinuteOn);
        s.perform_outbox("main").unwrap();

        let s = s.as_peer(crate::Peer {
            repository: REPO.to_uppercase(),
            ..crate::Peer::default()
        });
        let me = s.seams.driver.session("unit/a").unwrap().from;
        let owed = s.owed(&me, crate::owed::Collect::All).unwrap();
        let keys: Vec<&str> = owed.outcomes.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(keys, [landing.as_str()]);
        assert_eq!(s.owed_on_branch("main").unwrap().len(), 1);
        assert_eq!(s.outcomes_after("local", 0).unwrap().outcomes.len(), 1);
        owed.hand("inbox", "unit/a", false).unwrap();
        let who = crate::owed::ConfirmAs::Folder(me.clone());
        let answers = s.confirm(&[landing], &who).unwrap().answers;
        assert!(
            matches!(answers[..], [crate::owed::Confirmation::Confirmed { .. }]),
            "{answers:?}"
        );
        let left = s.owed(&me, crate::owed::Collect::All).unwrap();
        assert!(left.outcomes.is_empty());
    }

    /// What a branch still owes once it is gone is told, and the branch is
    /// left alone after.
    #[test]
    fn a_branch_that_is_gone_tells_what_it_owes_and_is_quiet() {
        let f = Fakes::new();
        untold(&f);
        f.world.fail_store_adds("local", None);
        f.world.delete_branch("main");
        let s = Sluice::new(sluice(&f).seams, &AMinuteOn);
        assert!(s.in_play("main").unwrap());
        s.step("main").unwrap();
        assert_eq!(f.world.delivered().len(), 1);
        assert!(!s.in_play("main").unwrap());
    }

    /// `the-round-pushes-an-outcome-at-most-once`: a round that stopped
    /// after its push, before it recorded the hand-over, runs again: it
    /// finds the delivery's key held and records nothing more, and pushes
    /// it again under the same key, recording that hand-over once.
    #[test]
    fn a_round_run_again_records_its_delivery_once() {
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &head);
        let s = sluice(&f);
        f.world.crash_after_next_notify();
        let one = submit(&s, "unit/a");
        for _ in 0..10 {
            if s.step("main").is_err() {
                break;
            }
        }
        let landing = format!("{one}:landed");
        assert_eq!(
            deliveries_in(&f, "local").len(),
            1,
            "recorded before the push"
        );
        assert!(handed_by(&f, &landing, "unit/a").is_empty());
        s.step("main").unwrap();
        assert_eq!(deliveries_in(&f, "local").len(), 1, "recorded once");
        assert_eq!(handed_by(&f, &landing, "unit/a"), ["notice"]);
        assert_eq!(
            f.world
                .delivered()
                .iter()
                .filter(|n| n.id == landing)
                .count(),
            2,
            "pushed again under the same key"
        );
        s.step("main").unwrap();
        assert_eq!(handed_by(&f, &landing, "unit/a"), ["notice"]);
    }

    /// A driver that posts a request's outcome on its request, which
    /// confirms on receipt, and pushes any other's as the fakes do.
    struct Posting<'a>(&'a sluice_fakes::FakeDriver);

    impl sluice_seams::Driver for Posting<'_> {
        fn session(&self, worktree: &str) -> Result<sluice_seams::Session> {
            self.0.session(worktree)
        }

        fn named(&self, branch: &str) -> Result<sluice_seams::Submitter> {
            self.0.named(branch)
        }

        fn notify(&self, n: &Notification) -> Result<Delivery> {
            match n.to.worktree.starts_with("pull/") {
                true => Ok(Delivery::Handed {
                    way: "pull-request".into(),
                    to: n.to.worktree.clone(),
                    confirms: true,
                }),
                false => self.0.notify(n),
            }
        }
    }

    /// `a-reader-keeps-its-own-position`: every way that confirms moves its
    /// reader's position in the store forward to the delivery it names, in
    /// the add of its hand-over where it has one: `sluice inbox --confirm`
    /// to the last delivery it hands over, a wait's `--confirm` (as `wt
    /// submit` removing a landed worktree), a resubmission, the operator's
    /// confirm, and a request's post, which confirms on receipt.
    #[test]
    fn every_way_that_confirms_moves_the_readers_position() {
        use sluice_seams::{Branch as _, Driver as _};
        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[(POLICY_PATH, POLICY), ("a/lib", "1"), ("b/lib", "1")],
        );
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.fails_with("b:test", "b/lib", "broken");
        let posting = Posting(&f.driver);
        let s = Sluice::new(
            Seams {
                driver: &posting,
                ..sluice(&f).seams()
            },
            &Noon,
        );
        let tip = std::cell::RefCell::new(tip);
        let decided = |worktree: &str, file: &str, content: &str| {
            let head = f.world.work(&tip.borrow(), &[(file, Some(content))]);
            f.world.session(worktree, worktree, &head);
            let id = submit(&s, worktree);
            let state = settle(&s, id);
            s.step("main").unwrap();
            *tip.borrow_mut() = f.branch.fetch("main").unwrap().unwrap();
            (id, state)
        };
        let me = |worktree: &str| f.driver.session(worktree).unwrap().from;

        // `sluice inbox --confirm`: each handed over, the position at the last.
        let (one, _) = decided("unit/a", "a/lib", "2");
        let (two, _) = decided("unit/a", "a/lib", "3");
        let owed = s.owed(&me("unit/a"), crate::owed::Collect::All).unwrap();
        assert_eq!(owed.outcomes.len(), 2);
        owed.hand("inbox", "unit/a", true).unwrap();
        let last = number_of(&f, &format!("{two}:landed"));
        assert_eq!(position_of(&f, "unit/a"), last);
        assert!(handed_by(&f, &format!("{one}:landed"), "unit/a").contains(&"inbox".into()));
        assert!(handed_by(&f, &format!("{two}:landed"), "unit/a").contains(&"inbox".into()));

        // A wait's `--confirm`, as `wt submit` removing a landed worktree.
        let (three, state) = decided("unit/b", "b/lib", "broken");
        assert_eq!(state, State::Failed);
        let one_of = crate::owed::Collect::One {
            branch: "main".into(),
            id: three,
        };
        s.owed(&me("unit/b"), one_of)
            .unwrap()
            .hand("wait", "unit/b", true)
            .unwrap();
        assert_eq!(
            position_of(&f, "unit/b"),
            number_of(&f, &format!("{three}:failed"))
        );
        assert!(handed_by(&f, &format!("{three}:failed"), "unit/b").contains(&"wait".into()));

        // A resubmission of a blame.
        let (four, state) = decided("unit/c", "b/lib", "broken");
        assert_eq!(state, State::Failed);
        let head = f.world.work(&tip.borrow(), &[("a/lib", Some("4"))]);
        f.world.session("unit/c", "unit/c", &head);
        submit(&s, "unit/c");
        assert_eq!(s.state(four).unwrap().unwrap().state, State::Withdrawn);
        assert_eq!(
            position_of(&f, "unit/c"),
            number_of(&f, &format!("{four}:failed"))
        );

        // The operator's confirm.
        let (five, state) = decided("unit/d", "b/lib", "broken");
        assert_eq!(state, State::Failed);
        s.confirm(
            &[format!("{five}:failed")],
            &crate::owed::ConfirmAs::Operator,
        )
        .unwrap();
        assert_eq!(
            position_of(&f, "unit/d"),
            number_of(&f, &format!("{five}:failed"))
        );

        // A request's post, which confirms on receipt.
        let (six, _) = decided("pull/41", "a/lib", "5");
        let posted = format!("{six}:landed");
        assert_eq!(position_of(&f, "pull/41"), number_of(&f, &posted));
        assert_eq!(handed_by(&f, &posted, "pull/41"), ["pull-request"]);
    }

    /// `the-round-pushes-an-outcome-at-most-once`: submission 1 from
    /// `unit/a` lands, its delivery recorded and its notice still to push,
    /// and before the round pushes it `unit/a` confirms a later delivery in
    /// the store; the round pushes nothing, and lets its item go
    /// (`a-reader-keeps-its-own-position`).
    #[test]
    fn the_round_pushes_no_outcome_a_confirmation_passed() {
        use sluice_seams::Driver as _;
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &head);
        let s = sluice(&f);
        let one = submit(&s, "unit/a");
        let now = "2026-10-30T12:00:00Z";
        let lock = s.seams.state.wait_lock("main").unwrap();
        crate::rewrite(&f, &s, "main", |l| {
            let sub = l.sub_mut(one);
            sub.state = State::Landed;
            sub.landed_as = Some(head.clone());
            l.push_outcome(OutboxItem {
                id: format!("{one}:landed"),
                submission: one,
                host: None,
                drive: None,
                refused: false,
                outcome: DecidedRecord::Landed {
                    landed_as: head.clone(),
                    beside: false,
                    covered_by: None,
                },
            });
        });
        drop(lock);
        // The round recorded #1's delivery and stopped before its push; a
        // later delivery to `unit/a` follows it in the store.
        let store = crate::deliveries::DriveStore::new(&f.deliveries, "local");
        for (key, message) in [
            (
                format!("{one}:landed"),
                format!("[sluice] #{one} landed on main."),
            ),
            (
                "90:landed".to_string(),
                "[sluice] #90 landed on main.".to_string(),
            ),
        ] {
            let events = store.events().unwrap();
            let recorded = weir_delivery::record(
                &events,
                &on_main(&key),
                &message,
                &[&reader("unit/a")],
                now,
                3600,
            )
            .unwrap();
            let weir_delivery::Recorded::Add(d) = recorded else {
                panic!("held");
            };
            store.commit(&[d.into()]).unwrap();
        }
        assert!(number_of(&f, "90:landed") > number_of(&f, &format!("{one}:landed")));
        let me = f.driver.session("unit/a").unwrap().from;
        s.confirm(&["90:landed".into()], &crate::owed::ConfirmAs::Folder(me))
            .unwrap();

        let lock = s.seams.state.wait_lock("main").unwrap();
        s.perform_outbox("main").unwrap();
        drop(lock);
        assert!(
            f.world
                .delivered()
                .iter()
                .all(|n| n.id != format!("{one}:landed")),
            "no pane prompted for #{one}"
        );
        assert!(s.undelivered(&s.read_line("main").unwrap()).is_empty());
        assert_eq!(
            deliveries_in(&f, "local").len(),
            2,
            "nothing recorded again"
        );
    }

    /// The fakes' driver, with something done on another thread while each
    /// notice is pushed: `during` is given fakes of the same world.
    struct During<'a> {
        driver: &'a sluice_fakes::FakeDriver,
        world: sluice_fakes::World,
        during: fn(&Fakes) -> Vec<String>,
        /// What `during` answered inside each push; `None` where it did not
        /// end within five seconds, having waited for the push.
        ended: std::sync::Mutex<Vec<Option<Vec<String>>>>,
    }

    impl sluice_seams::Driver for During<'_> {
        fn session(&self, worktree: &str) -> Result<sluice_seams::Session> {
            self.driver.session(worktree)
        }

        fn named(&self, branch: &str) -> Result<Submitter> {
            self.driver.named(branch)
        }

        fn notify(&self, notification: &Notification) -> Result<Delivery> {
            let (tx, rx) = std::sync::mpsc::channel();
            let (world, during) = (self.world.clone(), self.during);
            std::thread::spawn(move || {
                let _ = tx.send(during(&Fakes::of(world)));
            });
            let ended = rx.recv_timeout(std::time::Duration::from_secs(5)).ok();
            self.ended.lock().unwrap().push(ended);
            self.driver.notify(notification)
        }
    }

    /// `unit/a`'s submission landed on `main` by rounds whose driver does
    /// `during` inside each push: its number, and what `during` answered.
    fn landed_during(
        f: &Fakes,
        during: fn(&Fakes) -> Vec<String>,
    ) -> (u64, Vec<Option<Vec<String>>>) {
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent-a", &head);
        let driver = During {
            driver: &f.driver,
            world: f.world.clone(),
            during,
            ended: std::sync::Mutex::default(),
        };
        let s = Sluice::new(
            Seams {
                driver: &driver,
                ..seams_of(f)
            },
            &Noon,
        );
        let one = submit(&s, "unit/a");
        assert_eq!(settle(&s, one), State::Landed);
        assert!(s.undelivered(&s.read_line("main").unwrap()).is_empty());
        let ended = driver.ended.lock().unwrap().clone();
        (one, ended)
    }

    /// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`:
    /// an inbox asked while the landing's notice is being pushed ends inside
    /// the push and holds the landing; once the push is taken, the delivery
    /// holds one hand-over by the inbox and one by the push.
    #[test]
    fn an_inbox_waits_for_no_push_of_a_notice() {
        use sluice_seams::Driver as _;
        let f = Fakes::new();
        let (one, ended) = landed_during(&f, |f| {
            let s = sluice(f);
            let me = f.driver.session("unit/a").unwrap().from;
            let owed = s.owed(&me, crate::owed::Collect::All).unwrap();
            let keys = owed.outcomes.iter().map(|o| o.key.clone()).collect();
            owed.hand("inbox", "unit/a", false).unwrap();
            keys
        });
        let landing = format!("{one}:landed");
        assert_eq!(
            ended,
            [Some(vec![landing.clone()])],
            "the inbox ended inside the one push, holding the landing"
        );
        assert_eq!(handed_by(&f, &landing, "unit/a"), ["inbox", "notice"]);
    }

    /// A confirmation made while the notice is being pushed stands: once
    /// the push is taken, the store holds what it held as the confirmation
    /// ended, with no hand-over by the push, and the next round pushes
    /// nothing (`a-reader-keeps-its-own-position`).
    #[test]
    fn a_confirmation_during_a_push_stands() {
        use sluice_seams::Driver as _;
        let f = Fakes::new();
        let held = |f: &Fakes| -> Vec<String> {
            events_of(f, "local")
                .iter()
                .map(|n| format!("{n:?}"))
                .collect()
        };
        let (one, ended) = landed_during(&f, |f| {
            let s = sluice(f);
            let me = f.driver.session("unit/a").unwrap().from;
            let keys: Vec<String> = s
                .owed(&me, crate::owed::Collect::All)
                .unwrap()
                .outcomes
                .iter()
                .map(|o| o.key.clone())
                .collect();
            s.confirm(&keys, &crate::owed::ConfirmAs::Folder(me))
                .unwrap();
            events_of(f, "local")
                .iter()
                .map(|n| format!("{n:?}"))
                .collect()
        });
        let landing = format!("{one}:landed");
        assert_eq!(ended, [Some(held(&f))], "nothing is added after it");
        assert_eq!(position_of(&f, "unit/a"), number_of(&f, &landing));
        assert!(handed_by(&f, &landing, "unit/a").is_empty());

        let pushed = f.world.delivered().len();
        sluice(&f).step("main").unwrap();
        assert_eq!(f.world.delivered().len(), pushed, "pushed again");
    }

    /// `each-entrys-life-is-one-span`: a submission's combination goes under
    /// test, the clock moves four minutes, and the round that reads its
    /// verdict keeps four minutes on its record.
    #[test]
    fn every_write_keeps_a_submission_s_time_under_test() {
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent", &head);
        f.world.hold_runs(true);
        let clock = Moving::at_noon();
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
        let s = Sluice::new(seams, &clock);
        let one = submit(&s, "unit/a");
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let held = holding(&line, &[one]).expect("#1 under test");
        assert!(held.state.under_test());
        let record = line.sub(one).unwrap();
        assert_eq!(
            record.under_test_since.as_deref(),
            Some("2026-10-30T12:00:00Z")
        );
        assert_eq!(record.under_test_ms, 0);
        clock.advance(4);
        f.world.complete(&held.revision);
        s.step("main").unwrap();
        let record = s.state(one).unwrap().unwrap();
        assert_eq!(record.state, State::Landed);
        assert_eq!(record.under_test_ms, 240_000);
        assert_eq!(record.under_test_since, None);
    }

    /// `main`'s seams of the fakes `f`.
    fn seams_of(f: &Fakes) -> Seams<'_> {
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

    /// A landing drops the systems of a check while a run of it waits for a
    /// pool behind it: no verdict covers the branch then, so nothing of the run
    /// is spared, and its job runs every check.
    #[test]
    fn a_run_that_waits_for_a_pool_is_spared_nothing_once_the_gate_asks_for_more() {
        for changes in [false, true] {
            let f = Fakes::new();
            let on = "[tests]\nrunner = \"moon\"\n\n[branches.main]\nrequire = [\"a:test\"]\n\
                      parallel = 2\n";
            let of_systems = "\n[branches.main.systems_for]\n\"a:test\" = [\"macos-arm64\"]\n";
            let systems = "\n[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
            let (narrow, wide) = (
                format!("{on}{of_systems}{systems}"),
                format!("{on}{systems}"),
            );
            let tip = f
                .world
                .init("main", &[(POLICY_PATH, &narrow), ("b/lib", "1")]);
            f.world.task("a:test", "a/");
            let to = match changes {
                true => wide.clone(),
                false => format!("{narrow}\n"),
            };
            let base = f.world.work(&tip, &[(POLICY_PATH, Some(&to))]);
            let revision = f.world.work(&base, &[("b/lib", Some("2"))]);
            let clock = Moving::at_noon();
            let s = Sluice::new(seams_of(&f), &clock);
            let mut line = Line::load("main", sluice_seams::Snapshot::default()).unwrap();
            line.doc.base = Some(base.clone());
            line.doc.verified = true;
            line.doc.named.before = Some(tip.0.clone());
            let run = SystemRun {
                state: RunState::Open,
                ended: None,
                system: Some("macos-arm64".into()),
                ..run_ended(&["a:test"], with_none(&[], "t"), None)
            };
            let mut c = formed(&base, revision);
            c.id = "2".into();
            c.runs = vec![run];
            line.doc.candidates.push(c);
            let policy = s.policy_at(&base).unwrap().unwrap();
            let rules = policy.rules_for("main").unwrap().unwrap().clone();
            let spared = s
                .spared(&mut line, &base, &rules, &policy.tests, "2", 0, "t")
                .unwrap();
            let whole = (!changes).then(|| vec!["a:test".to_string()]);
            assert_eq!(spared, whole);
        }
    }

    /// The step submission `id`'s record stands in, and since when.
    fn step_of(s: &Sluice<'_>, id: u64) -> Option<(crate::records::QueueStep, String)> {
        s.state(id)
            .unwrap()
            .expect("its record")
            .step
            .map(|st| (st.name, st.since))
    }

    /// `each-step-is-a-span-of-the-tool-that-keeps-it`: a submission made
    /// at 12:00 stands in intake until the round that reads it writes at
    /// 12:01, finding no room, then in combine until its combination starts
    /// at 12:02, in gate until it passes at 12:05, in land until it lands
    /// at 12:06, and in no step once it has landed.
    #[test]
    fn a_submission_s_step_follows_it_through_the_queue() {
        use crate::records::QueueStep::{Combine, Gate, Intake, Land};
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent", &head);
        f.world.hold_runs(true);
        let clock = Moving::at_noon();
        let s = Sluice::new(seams_of(&f), &clock);
        let at = |minute: u32| format!("2026-10-30T12:{minute:02}:00Z");
        let one = submit(&s, "unit/a");
        assert_eq!(step_of(&s, one), Some((Intake, at(0))));

        clock.advance(1);
        f.world.refuse_next_hold();
        s.step("main").unwrap();
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Queued);
        assert_eq!(step_of(&s, one), Some((Combine, at(1))));

        clock.advance(1);
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let held = holding(&line, &[one]).expect("#1 under test");
        assert_eq!(line.sub(one).unwrap().state, State::Testing);
        assert_eq!(step_of(&s, one), Some((Gate, at(2))));

        // The round that reads its pass writes its landing at 12:05, and
        // the branch moves at 12:06.
        clock.advance(3);
        f.world.complete(&held.revision);
        let lock = s.seams.state.lock("main").unwrap().expect("the lock");
        let Decided::Written(unmet, parts) = s
            .decide(
                "main",
                &mut Asks::default(),
                &Releases::of(ReleasedBy::Round),
                &AnyLands,
            )
            .unwrap()
        else {
            panic!("the round's decision is written");
        };
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Landing);
        assert_eq!(step_of(&s, one), Some((Land, at(5))));
        clock.advance(1);
        s.perform(
            "main",
            Some(&unmet),
            parts,
            &mut Releases::of(ReleasedBy::Round),
            &AnyLands,
            None,
        )
        .unwrap();
        drop(lock);
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Landed);
        assert_eq!(step_of(&s, one), None);
    }

    /// `each-step-is-a-span-of-the-tool-that-keeps-it`,
    /// `work-no-required-check-reads-lands-beside-the-chain`: on a branch
    /// whose revision a verdict covers, docs and then code are made at
    /// 12:00, and the round that reads them writes at 12:01 and lands the
    /// docs beside the chain. The docs go from intake to land and hold no
    /// step once landed; the code stands in combine since 12:01.
    #[test]
    fn a_round_that_lands_beside_takes_in_what_it_read() {
        use crate::records::QueueStep::{Combine, Intake};
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let clock = Moving::at_noon();
        let s = Sluice::new(seams_of(&f), &clock);
        let at = |minute: u32| format!("2026-10-30T12:{minute:02}:00Z");
        // A verdict covers the branch's revision: one submission landed
        // through the chain.
        let first = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/w", "agent-w", &first);
        let w = submit(&s, "unit/w");
        assert_eq!(settle(&s, w), State::Landed);
        assert!(s.read_line("main").unwrap().doc.verified);

        let tip = f.world.tip("main");
        let docs = f.world.work(&tip, &[("docs/guide.md", Some("guide"))]);
        f.world.session("unit/d", "agent-d", &docs);
        let d = submit(&s, "unit/d");
        let code = f.world.work(&tip, &[("a/lib", Some("3"))]);
        f.world.session("unit/c", "agent-c", &code);
        let c = submit(&s, "unit/c");
        assert_eq!(step_of(&s, c), Some((Intake, at(0))));

        clock.advance(1);
        f.world.hold_runs(true);
        s.step("main").unwrap();
        let docs = s.state(d).unwrap().unwrap();
        assert_eq!(docs.state, State::Landed);
        assert_eq!(docs.beside, Some(Beside::Landed));
        assert_eq!(docs.step, None);
        let code = s.state(c).unwrap().unwrap();
        assert_eq!(code.state, State::Queued);
        assert_eq!(step_of(&s, c), Some((Combine, at(1))));
    }

    /// `each-step-is-a-span-of-the-tool-that-keeps-it`,
    /// `a-check-the-run-did-not-judge-has-no-outcome`: a check with no
    /// outcome is kept on its submission's gate until a blame sends it back,
    /// which the record keeps with its time and no step; a conflict found by
    /// the round that takes a submission in sends it back at that round; and
    /// a landing the forge refuses twice in the same words is kept on its
    /// land once, at its first refusal.
    #[test]
    fn each_way_back_is_kept_where_it_came() {
        use crate::records::QueueStep::{Gate, Land};
        let at = |minute: u32| format!("2026-10-30T12:{minute:02}:00Z");
        let kept = |s: &Sluice<'_>, id: u64| {
            let record = s.state(id).unwrap().expect("its record");
            (
                record.step.as_ref().map(|st| st.name),
                record
                    .step
                    .map(|st| {
                        st.ways_back
                            .into_iter()
                            .map(|w| (w.name, w.first, w.times))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default(),
                record.sent_back,
            )
        };

        // Blamed after a run with no outcome: its first run passes `a:test`
        // and leaves `b:test` without one, its follow-ups decide nothing,
        // and it is blamed at the round of 12:04.
        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[(POLICY_PATH, POLICY), ("a/lib", "1"), ("b/lib", "1")],
        );
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.skips("b:test");
        let head = f
            .world
            .work(&tip, &[("a/lib", Some("2")), ("b/lib", Some("2"))]);
        f.world.session("unit/a", "agent", &head);
        let clock = Moving::at_noon();
        let s = Sluice::new(seams_of(&f), &clock);
        let one = submit(&s, "unit/a");
        let mut on_gate = Vec::new();
        for _ in 0..10 {
            clock.advance(1);
            s.step("main").unwrap();
            let (step, ways, _) = kept(&s, one);
            if step == Some(Gate) && !ways.is_empty() {
                on_gate = ways;
            }
            if s.state(one).unwrap().unwrap().state == State::Failed {
                break;
            }
        }
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Failed);
        let first = s.state(one).unwrap().unwrap().runs_with_no_outcome;
        assert_eq!(first, 2, "each of its follow-ups");
        assert_eq!(on_gate.len(), 1, "{on_gate:?}");
        assert_eq!(on_gate[0].0, WayBack::NoOutcome);
        assert_eq!(on_gate[0].2, 1);
        assert_eq!(
            kept(&s, one),
            (
                None,
                Vec::new(),
                Some(SentBack {
                    name: WayBack::Blamed,
                    at: at(4)
                })
            )
        );

        // Found in conflict by the round that takes it in, at 12:01.
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        for (work, lib) in [("unit/a", "2"), ("unit/b", "3")] {
            let head = f.world.work(&tip, &[("a/lib", Some(lib))]);
            f.world.session(work, "agent", &head);
        }
        f.world.hold_runs(true);
        let clock = Moving::at_noon();
        let s = Sluice::new(seams_of(&f), &clock);
        let (_, two) = (submit(&s, "unit/a"), submit(&s, "unit/b"));
        clock.advance(1);
        s.step("main").unwrap();
        assert_eq!(s.state(two).unwrap().unwrap().state, State::Conflict);
        assert_eq!(
            kept(&s, two),
            (
                None,
                Vec::new(),
                Some(SentBack {
                    name: WayBack::Conflicting,
                    at: at(1)
                })
            )
        );

        // A landing the forge refuses at 12:06 and again at 12:07.
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent", &head);
        f.world.hold_runs(true);
        f.world.forge_refuses("main", Some("declined by a rule"));
        let clock = Moving::at_noon();
        let s = Sluice::new(seams_of(&f), &clock);
        let three = submit(&s, "unit/a");
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let held = holding(&line, &[three]).expect("#1 under test");
        f.world.complete(&held.revision);
        clock.advance(6);
        s.step("main").unwrap();
        assert_eq!(s.state(three).unwrap().unwrap().state, State::Refused);
        clock.advance(1);
        s.step("main").unwrap();
        assert_eq!(f.world.refused_moves().len(), 2, "pushed at each round");
        assert_eq!(
            kept(&s, three),
            (Some(Land), vec![(WayBack::RefusedPush, at(6), 1)], None)
        );
    }

    /// A combination's run no live host may take, ended at its time limit,
    /// counts one run with no outcome on each submission it holds, and
    /// blames none.
    #[test]
    fn a_run_no_host_took_counts_as_no_outcome_on_its_submissions() {
        let f = Fakes::new();
        let policy = "[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\nbatch = true\n\
                      timeout = \"20m\"\nsystems = [\"macos-arm64\"]\n\n[systems]\n\
                      linux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
                      macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
        let tip = f.world.init(
            "main",
            &[(POLICY_PATH, policy), ("a/lib", "1"), ("b/lib", "1")],
        );
        f.world.platform("linux", "x86_64");
        for p in ["a", "b"] {
            f.world.task(&format!("{p}:test"), &format!("{p}/"));
            let head = f.world.work(&tip, &[(&format!("{p}/lib"), Some("2"))]);
            f.world.session(&format!("unit/{p}"), "agent", &head);
        }
        let clock = Moving::at_noon();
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
        let s = Sluice::new(seams, &clock).as_peer(crate::Peer {
            systems: Some(vec!["linux-x64".into()]),
            ..crate::Peer::default()
        });
        let (one, two) = (submit(&s, "unit/a"), submit(&s, "unit/b"));
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let held = holding(&line, &[one, two]).expect("#1 and #2 under test");
        assert_eq!(held.runs[0].system.as_deref(), Some("macos-arm64"));
        clock.advance(21);
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let read = line.candidate(&held.id);
        assert!(read.is_none_or(|c| c.state == CandidateState::NotPassed));
        for id in [one, two] {
            let record = line.sub(id).unwrap();
            assert_eq!(record.runs_with_no_outcome, 1, "#{id}");
            assert_ne!(record.state, State::Failed, "#{id} is blamed");
        }
    }

    /// A round drops the combination holding a withdrawn submission before
    /// it reads any run, its place listed to release and its finished run
    /// read for nothing, while the combination whose entry ahead landed as
    /// tested stands.
    #[test]
    fn a_withdrawn_submissions_combination_is_dropped_before_any_run_is_read() {
        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[
                (POLICY_PATH, POLICY),
                ("a/lib", "1"),
                ("b/lib", "1"),
                ("c/lib", "1"),
            ],
        );
        for p in ["a", "b", "c"] {
            f.world.task(&format!("{p}:test"), &format!("{p}/"));
            let head = f.world.work(&tip, &[(&format!("{p}/lib"), Some("2"))]);
            f.world.session(&format!("unit/{p}"), "agent", &head);
        }
        f.world.hold_runs(true);
        let s = sluice(&f);
        let (one, two, three) = (
            submit(&s, "unit/a"),
            submit(&s, "unit/b"),
            submit(&s, "unit/c"),
        );
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let first = holding(&line, &[one]).expect("#1 under test");
        let last = holding(&line, &[one, two, three]).expect("#3 under test");
        let place = last.runs[0].place.clone().expect("a run of #3 here");
        f.world.complete(&first.revision);
        f.world.complete(&last.revision);
        s.withdraw(three, &Requester::Operator).unwrap().unwrap();

        // The round's decision, written before anything of it is done,
        // under the branch's lock as a round's is.
        let lock = s.seams.state.lock("main").unwrap().expect("the lock");
        let Decided::Written(unmet, parts) = s
            .decide(
                "main",
                &mut Asks::default(),
                &Releases::of(ReleasedBy::Round),
                &AnyLands,
            )
            .unwrap()
        else {
            panic!("the round's decision is written");
        };
        let line = s.read_line("main").unwrap();
        assert!(line
            .doc
            .candidates
            .iter()
            .all(|c| !c.submissions.contains(&three)));
        // Listed before #1's run is read; #1's run ended, its checkout
        // released after its end is written.
        let first_place = first.runs[0].place.clone().expect("a run of #1 here");
        let read = holding(&line, &[one]).expect("#1's combination");
        assert_eq!(read.runs[0].state, RunState::Closed);
        assert!(result_read(&s, &first.revision), "#1's run was read");
        assert!(!result_read(&s, &last.revision), "#3's run was read");
        assert_eq!(f.world.live_runs(), 2, "#2's and #3's");

        let mut releases = Releases::of(ReleasedBy::Round);
        s.perform("main", Some(&unmet), parts, &mut releases, &AnyLands, None)
            .unwrap();
        drop(lock);
        assert!(releases.outcomes.is_empty(), "{:?}", releases.outcomes);
        assert!(f.world.released_places().contains(&place));
        assert!(f.world.released_places().contains(&first_place));
        assert_eq!(f.world.live_runs(), 1, "#3's run is ended");
        let line = s.read_line("main").unwrap();
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Landed);
        let stands = holding(&line, &[two]).expect("#2's combination stands");
        assert!(stands.state.under_test());
        assert_eq!(Some(&stands.on), line.doc.base.as_ref());
        assert!(!result_read(&s, &last.revision));
    }

    /// Six submissions under test on `main`, each changing its own
    /// project, every run held: each combination of the chain under test
    /// on this host, in a place of its own.
    fn six_under_test(f: &Fakes) {
        let mut files = vec![(
            POLICY_PATH.to_string(),
            "[branches.main]\nrequire = [\"#gate\"]\nparallel = 6\n".to_string(),
        )];
        for n in 0..6 {
            files.push((format!("p{n}/lib"), "1".to_string()));
        }
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let tip = f.world.init("main", &files);
        for n in 0..6 {
            f.world.task(&format!("p{n}:test"), &format!("p{n}/"));
            let head = f.world.work(&tip, &[(&format!("p{n}/lib"), Some("2"))]);
            f.world.session(&format!("unit/{n}"), "agent", &head);
        }
        f.world.hold_runs(true);
    }

    /// The places of this host's runs not yet closed, as the records hold
    /// them.
    fn open_places(s: &Sluice<'_>) -> BTreeSet<String> {
        let line = s.read_line("main").unwrap();
        line.doc
            .candidates
            .iter()
            .flat_map(|c| &c.runs)
            .filter(|r| r.state != RunState::Closed)
            .filter_map(|r| r.place.clone())
            .collect()
    }

    /// A combination tested again and again holds a closed run, its place
    /// released as the run closed, for each time it was tested. Withdrawn,
    /// only the place its run under way still holds is released, and the
    /// round that drops it writes the records a bounded number of times,
    /// however many runs it had (atlas-kit's bolt, 2026-12-11: one
    /// combination run 605 times, whose withdrawal released each place
    /// again, a push of the records for each).
    #[test]
    fn a_withdrawal_releases_only_the_places_its_runs_still_hold() {
        let f = Fakes::new();
        let tip = f
            .world
            .init("main", &[(POLICY_PATH, POLICY), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&tip, &[("a/lib", Some("2"))]);
        f.world.session("unit/a", "agent", &head);
        f.world.hold_runs(true);
        let s = sluice(&f);
        let one = submit(&s, "unit/a");
        s.step("main").unwrap();
        let tested = holding(&s.read_line("main").unwrap(), &[one]).expect("#1 under test");
        let live = tested.runs[0].place.clone().expect("its run's place");
        // Forty runs of it before, each closed and its place released, as
        // the records of a combination tested forty times hold them.
        let lock = s.seams.state.lock("main").unwrap().expect("the lock");
        crate::rewrite(&f, &s, "main", |l| {
            let c = l.candidate_mut(&tested.id).expect("the combination");
            let mut closed = c.runs[0].clone();
            closed.state = RunState::Closed;
            closed.run = None;
            for n in 100..140 {
                closed.place = Some(format!("sluice/try/main/{n}"));
                c.runs.push(closed.clone());
            }
        });
        drop(lock);
        let before = f.world.version("main");

        s.withdraw(one, &Requester::Operator).unwrap().unwrap();
        s.step("main").unwrap();
        let writes = f.world.version("main") - before;
        assert_eq!(f.world.released_places(), std::slice::from_ref(&live));
        assert_eq!(f.world.live_runs(), 0, "#1's run is ended");
        assert!(writes <= 2, "{writes} writes");
    }

    /// A withdrawal that leaves many places releases them in one write of
    /// the branch's records: withdrawing the first of six submissions under
    /// test makes every combination of the chain obsolete, and the round's
    /// release of their six places, listed by its decision, is one write.
    #[test]
    fn a_withdrawals_places_are_released_in_one_write() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = sluice(&f);
        let ids: Vec<u64> = (0..6).map(|n| submit(&s, &format!("unit/{n}"))).collect();
        s.step("main").unwrap();
        let places = open_places(&s);
        assert_eq!(places.len(), 6, "{places:?}");
        s.withdraw(ids[0], &Requester::Operator).unwrap().unwrap();

        // The round's decision, then its releases, under the branch's lock
        // as a round's are.
        let lock = s.seams.state.lock("main").unwrap().expect("the lock");
        let Decided::Written(..) = s
            .decide(
                "main",
                &mut Asks::default(),
                &Releases::of(ReleasedBy::Round),
                &AnyLands,
            )
            .unwrap()
        else {
            panic!("the round's decision is written");
        };
        let before = f.world.version("main");
        let mut releases = Releases::of(ReleasedBy::Round);
        s.release_round("main", &mut releases).unwrap();
        drop(lock);
        assert!(releases.outcomes.is_empty(), "{:?}", releases.outcomes);
        assert_eq!(f.world.version("main"), before, "a write");
        let released: BTreeSet<String> = f.world.released_places().into_iter().collect();
        assert_eq!(released, places);
    }

    /// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`:
    /// an end that holds no outcome counts once toward the runs in a row,
    /// and so does its follow-up's own.
    #[test]
    fn an_end_with_no_outcome_counts_once() {
        let f = Fakes::new();
        f.world.init(
            "main",
            &[(POLICY_PATH, "[branches.main]\n"), ("a/lib", "a1")],
        );
        f.world.runs_one_command("true");
        f.world.hold_runs(true);
        let head = f.world.work(&f.world.tip("main"), &[("a/lib", Some("a2"))]);
        f.world.session("unit/a", "agent-a", &head);
        let s = sluice(&f);
        submit(&s, "unit/a");
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let revision = line.doc.candidates[0].revision.clone();
        for runs in [2, 3] {
            f.world.lose(&revision);
            s.step("main").unwrap();
            let line = s.read_line("main").unwrap();
            assert_eq!(line.doc.candidates[0].runs.len(), runs);
            assert!(line.doc.candidates[0].state.under_test());
        }
        f.world.lose(&revision);
        s.step("main").unwrap();
        assert_eq!(s.state(1).unwrap().unwrap().state, State::Failed);
    }

    /// The records a stopped round left with `six_under_test` under test:
    /// the runs of the first `ended` combinations ended, their checkouts
    /// still made, and the last `dropped` combinations dropped. The checkouts
    /// of each.
    fn leave(
        f: &Fakes,
        s: &Sluice<'_>,
        ended: usize,
        dropped: usize,
    ) -> (Vec<String>, Vec<String>) {
        let _lock = s.seams.state.lock("main").unwrap().expect("the lock");
        let first = s.update("main", |l| {
            let now = s.now();
            let of = |c: &Candidate| (c.id.clone(), c.runs[0].place.clone().expect("a place"));
            let first: Vec<_> = l.doc.candidates[..ended].iter().map(of).collect();
            let base = l.doc.base.clone().expect("a base");
            let rules = s.gate("main", &base)?;
            for (id, _) in &first {
                let run = &l.candidate(id).expect("a combination").runs[0];
                let hold = match run.state {
                    RunState::Claimed => Hold::Claimed(s.peer.name.clone()),
                    _ => running(run),
                };
                let end = End {
                    run: run_ref(id, 0),
                    hold,
                    rules: rules.clone(),
                    left: true,
                    how: How::Unusable(crate::machine::checks::LOST.into()),
                };
                let (changes, _) = s.end_in(l, &now, end)?;
                assert!(!changes.is_empty(), "{id} was held otherwise");
            }
            Ok(first.into_iter().map(|(_, p)| p).collect())
        });
        let mut last = Vec::new();
        crate::rewrite(f, s, "main", |l| {
            let from = l.doc.candidates.len() - dropped;
            let dropped = l.doc.candidates.split_off(from);
            last.extend(dropped.iter().filter_map(|c| c.runs[0].place.clone()));
        });
        (first.unwrap(), last)
    }

    /// One round's releases are one step: a round that finds the checkouts of
    /// one ended run and of two dropped combinations releases the three, and
    /// writes nothing of them for other computers. Asked again in the round,
    /// the step tries nothing.
    #[test]
    fn a_round_releases_ended_and_dropped_places_in_one_step() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = sluice(&f);
        for n in 0..6 {
            submit(&s, &format!("unit/{n}"));
        }
        s.step("main").unwrap();
        let (ended, dropped) = leave(&f, &s, 1, 2);
        let places: BTreeSet<String> = [ended, dropped].concat().into_iter().collect();
        let before = f.world.version("main");

        let lock = s.seams.state.lock("main").unwrap().expect("the lock");
        let mut releases = Releases::of(ReleasedBy::Round);
        s.release_round("main", &mut releases).unwrap();
        let released: BTreeSet<String> = f.world.released_places().into_iter().collect();
        assert_eq!(released, places);
        let line = s.read_line("main").unwrap();
        assert_eq!(line.doc.candidates[0].runs[0].state, RunState::Closed);
        assert!(releases.ran && !releases.left && releases.outcomes.is_empty());

        s.release_round("main", &mut releases).unwrap();
        drop(lock);
        assert_eq!(f.world.version("main"), before, "a write");
        assert_eq!(f.world.release_attempts().len(), 3);
    }

    /// A round has one time for every release: with each taking four
    /// seconds, a round that finds the checkouts of three ended runs and of
    /// three dropped combinations tries three, starts and claims no run, and
    /// the next round tries the other three
    /// (`a-long-release-keeps-no-ask-waiting-past-one-round@8c5938363245`).
    #[test]
    fn a_round_has_one_time_for_every_release() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = world_sluice(&f);
        for n in 0..6 {
            submit(&s, &format!("unit/{n}"));
        }
        s.step("main").unwrap();
        let (ended, dropped) = leave(&f, &s, 3, 3);
        let started = f.world.started().len();
        f.world.release_takes(chrono::Duration::seconds(4));

        s.step("main").unwrap();
        assert_eq!(f.world.released_places().len(), 3);
        assert_eq!(f.world.started().len(), started, "a run started");
        let line = s.read_line("main").unwrap();
        let runs: Vec<RunState> = line
            .doc
            .candidates
            .iter()
            .flat_map(|c| &c.runs)
            .map(|r| r.state)
            .collect();
        assert_eq!(runs, [RunState::Closed; 3], "none is claimed");

        s.step("main").unwrap();
        let released: BTreeSet<String> = f.world.released_places().into_iter().collect();
        assert_eq!(released, [ended, dropped].concat().into_iter().collect());
    }

    /// A landing waits for no release: where what a check left goes on after
    /// it was asked to end, the round lands all the same. It fails nothing,
    /// and no run starts until a later round released that checkout
    /// (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    #[test]
    fn a_landing_waits_for_no_server_that_a_check_left() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = sluice(&f);
        let one = submit(&s, "unit/0");
        s.step("main").unwrap();
        let line = s.read_line("main").unwrap();
        let revision = holding(&line, &[one]).expect("#1").revision.clone();
        let place = open_places(&s).pop_first().expect("#1's place");
        f.world.ends_slowly(&place, true);
        f.world.complete(&revision);
        s.step("main").unwrap();
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Landed);
        assert!(f.world.live_places().contains(&place), "still made");
        assert!(f.world.release_attempts().is_empty(), "its release ran");
        let line = s.read_line("main").unwrap();
        assert!(line.doc.failed_releases.is_empty(), "it is no failure");
        assert!(s.has_acts(&line).unwrap(), "its next round comes");

        let started = f.world.started().len();
        submit(&s, "unit/1");
        s.step("main").unwrap();
        assert_eq!(f.world.started().len(), started, "a run started");

        f.world.ends_slowly(&place, false);
        s.step("main").unwrap();
        assert_eq!(f.world.released_places(), [place]);
        assert_eq!(f.world.started().len(), started + 1, "#2's run started");
    }

    /// A checkout whose release failed before bars nothing: the round tries
    /// it once more, and starts the run it claimed in that round
    /// (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    #[test]
    fn a_failed_release_tried_again_delays_no_start() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = sluice(&f);
        let one = submit(&s, "unit/0");
        s.step("main").unwrap();
        let place = open_places(&s).pop_first().expect("#1's place");
        f.world.place_release_fails(&place, Some("it is busy"));
        s.withdraw(one, &Requester::Operator).unwrap().unwrap();
        s.step("main").unwrap();
        assert_eq!(f.world.release_attempts(), [place.as_str()]);
        assert!(f.world.live_places().contains(&place), "still made");

        submit(&s, "unit/1");
        let started = f.world.started().len();
        s.step("main").unwrap();
        assert_eq!(f.world.release_attempts(), [place.as_str(); 2]);
        assert_eq!(f.world.started().len(), started + 1, "#2's run started");
        let line = s.read_line("main").unwrap();
        assert_eq!(line.doc.failed_releases[0].tries, 2);
    }

    /// A start that fails once the round's step has released a listed
    /// checkout leaves its own for the next round, made and its run ended,
    /// and nothing more starts in that round; the next releases it, closes
    /// the run and starts the rest.
    #[test]
    fn a_start_that_fails_after_the_rounds_releases_leaves_its_place() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = sluice(&f);
        let one = submit(&s, "unit/0");
        s.step("main").unwrap();
        let listed = open_places(&s).pop_first().expect("#1's place");
        let started = f.world.started().len();
        s.withdraw(one, &Requester::Operator).unwrap().unwrap();
        for n in 1..4 {
            submit(&s, &format!("unit/{n}"));
        }
        f.world.crash_next_start();

        let runs = |s: &Sluice<'_>| -> Vec<RunState> {
            let line = s.read_line("main").unwrap();
            line.doc
                .candidates
                .iter()
                .flat_map(|c| &c.runs)
                .map(|r| r.state)
                .collect()
        };
        s.step("main").unwrap();
        assert_eq!(f.world.released_places(), std::slice::from_ref(&listed));
        let left = f.world.live_places();
        assert_eq!(left.len(), 1, "the failed start's alone: {left:?}");
        assert_eq!(f.world.started().len(), started, "a later run started");
        assert_eq!(
            runs(&s),
            [RunState::Closed, RunState::Claimed, RunState::Claimed]
        );

        s.step("main").unwrap();
        assert_eq!(f.world.released_places(), [listed, left[0].clone()]);
        assert_eq!(f.world.started().len(), started + 3);
        assert_eq!(
            runs(&s),
            [
                RunState::Closed,
                RunState::Running,
                RunState::Running,
                RunState::Running
            ]
        );
    }

    /// A round tries places' releases for `RELEASING_FOR` at most: with
    /// each release taking four seconds, the round after a withdrawal that
    /// left six places releases some, writes them, and ends, so the host
    /// answers its other asks; it starts no run while a place it left
    /// stands (`a-host-claims-no-run-while-a-place-it-left-stands`), and
    /// the rounds after it release the rest, then start the chain formed
    /// again without the withdrawn submission.
    #[test]
    fn a_round_releases_for_its_time_and_the_next_goes_on() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = world_sluice(&f);
        let ids: Vec<u64> = (0..6).map(|n| submit(&s, &format!("unit/{n}"))).collect();
        s.step("main").unwrap();
        let places = open_places(&s);
        assert_eq!(places.len(), 6, "{places:?}");
        let started = f.world.started().len();
        f.world.release_takes(chrono::Duration::seconds(4));
        s.withdraw(ids[0], &Requester::Operator).unwrap().unwrap();

        s.step("main").unwrap();
        let released = f.world.released_places();
        assert!(
            !released.is_empty() && released.len() < 6,
            "released {released:?} in one round"
        );
        let left = f.world.live_places();
        assert_eq!(left.len(), 6 - released.len(), "{left:?}");
        assert_eq!(f.world.started().len(), started, "a run started");

        let mut rounds = 1;
        while f.world.released_places().len() < 6 {
            assert_eq!(f.world.started().len(), started, "a run started");
            s.step("main").unwrap();
            rounds += 1;
            assert!(rounds <= 6, "six places in {rounds} rounds");
        }
        let released: BTreeSet<String> = f.world.released_places().into_iter().collect();
        assert_eq!(released, places);
        s.step("main").unwrap();
        assert_eq!(
            f.world.started().len(),
            started + 5,
            "the chain without #{} started",
            ids[0]
        );
    }

    // -- sluice-host-fetches-only-for-the-acts-it-names ------------------

    /// The fakes' world's clock, as this crate's sluice reads the time.
    struct WorldClock(sluice_fakes::World);

    impl Clock for WorldClock {
        fn now(&self) -> chrono::DateTime<Utc> {
            self.0.now()
        }
    }

    /// A sluice of the fakes on the world's clock.
    fn world_sluice(f: &Fakes) -> Sluice<'_> {
        let clock: &WorldClock = Box::leak(Box::new(WorldClock(f.world.clone())));
        Sluice::new(seams_of(f), clock)
    }

    /// `main` on `origin`, with `policy` and the files `a/lib` and `b/lib`,
    /// each read by a check of its own, every run held: the fakes and the
    /// branch's first revision.
    fn on_origin(policy: &str) -> (Fakes, Rev) {
        let f = Fakes::new();
        let tip = f.world.init(
            "main",
            &[(POLICY_PATH, policy), ("a/lib", "1"), ("b/lib", "1")],
        );
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.on_remote("main");
        f.world.hold_runs(true);
        (f, tip)
    }

    /// Work on `tip` changing `path`, made in a worktree of its own and
    /// submitted to `main`: its number.
    fn submitted(f: &Fakes, s: &Sluice<'_>, tip: &Rev, path: &str) -> u64 {
        let head = f.world.work(tip, &[(path, Some("2"))]);
        let worktree = format!("unit/{path}");
        f.world.session(&worktree, "agent", &head);
        submit(s, &worktree)
    }

    /// A round of `main` each second on the world's clock for `seconds`,
    /// none failing: how many calls the remote took meanwhile.
    fn rounds_each_second(f: &Fakes, s: &Sluice<'_>, seconds: usize) -> usize {
        let calls = f.world.calls();
        for _ in 0..seconds {
            f.world.advance(chrono::Duration::seconds(1));
            s.round("main").unwrap();
        }
        f.world.calls() - calls
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`:
    /// another host lands on `origin`'s `main` after this host last fetched
    /// it. The round that would write #1's combination on the copy asks
    /// `origin` first, in one call, decides again on what the ask brought,
    /// and forms the combination on the revision the other host landed.
    #[test]
    fn a_round_decides_again_on_what_its_ask_brought() {
        let (f, tip) = on_origin(POLICY);
        let s = world_sluice(&f);
        let one = submitted(&f, &s, &tip, "a/lib");
        let landed = f.world.work(&tip, &[("b/lib", Some("3"))]);
        f.world.set_branch("main", &landed);
        f.world.advance(sluice_fakes::FLOOR);
        let calls = f.world.calls();
        assert_eq!(s.round("main").unwrap().step, Step::Stepped);
        assert_eq!(f.world.calls(), calls + 1, "one call, before the write");
        let line = s.read_line("main").unwrap();
        assert_eq!(line.doc.base.as_ref(), Some(&landed));
        assert_eq!(line.doc.candidates.len(), 1, "{:?}", line.doc.candidates);
        let formed = holding(&line, &[one]).expect("#1's combination");
        assert_eq!(formed.on, landed, "formed on the revision the ask brought");
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`: with
    /// #2's combination passed behind #1's, under test in a run this host
    /// holds, rounds every second for ten minutes ask `origin` nothing.
    /// Once #1's run passes, the round that lands them both asks it once.
    #[test]
    fn a_round_behind_a_combination_under_test_asks_nothing() {
        let (f, tip) = on_origin(POLICY);
        let s = world_sluice(&f);
        let one = submitted(&f, &s, &tip, "a/lib");
        let two = submitted(&f, &s, &tip, "b/lib");
        s.round("main").unwrap();
        let line = s.read_line("main").unwrap();
        let first = holding(&line, &[one]).expect("#1 under test");
        let behind = holding(&line, &[one, two]).expect("#2 behind it");
        f.world.complete(&behind.revision);
        assert_eq!(
            rounds_each_second(&f, &s, 600),
            0,
            "asked while #1 is tested"
        );
        let line = s.read_line("main").unwrap();
        let passed = holding(&line, &[one, two]).expect("#2's combination");
        assert_eq!(passed.state, CandidateState::Passed);
        assert_ne!(s.state(one).unwrap().unwrap().state, State::Landed);
        f.world.complete(&first.revision);
        assert_eq!(rounds_each_second(&f, &s, 1), 1, "the landing's one call");
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Landed);
        assert_eq!(s.state(two).unwrap().unwrap().state, State::Landed);
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`: #1's
    /// combination passed and waits under a hold of five minutes to land
    /// with #2's, under test in a run this host holds. No round asks
    /// `origin` while the hold stands, and the round that lands #1 once it
    /// runs out asks it once.
    #[test]
    fn a_round_under_a_hold_asks_nothing_until_it_lands() {
        let (f, tip) = on_origin(&format!("{POLICY}hold = \"5m\"\n"));
        let s = world_sluice(&f);
        let one = submitted(&f, &s, &tip, "a/lib");
        let two = submitted(&f, &s, &tip, "b/lib");
        s.round("main").unwrap();
        let line = s.read_line("main").unwrap();
        f.world
            .complete(&holding(&line, &[one]).expect("#1 under test").revision);
        assert_eq!(rounds_each_second(&f, &s, 300), 0, "asked under the hold");
        assert!(s.state(one).unwrap().unwrap().held.is_some(), "#1 is held");
        assert_eq!(rounds_each_second(&f, &s, 1), 1, "the landing's one call");
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Landed);
        assert_ne!(s.state(two).unwrap().unwrap().state, State::Landed);
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`: a run
    /// this host holds fails #1's combination. No round before its verdict
    /// asks `origin`, and the round that reads it, blames #1 and forms #2
    /// again without it asks once, before it writes the new combination.
    #[test]
    fn a_round_asks_only_where_its_own_verdict_has_it_form() {
        let (f, tip) = on_origin(POLICY);
        f.world.fails_with("a:test", "a/lib", "2");
        let s = world_sluice(&f);
        let one = submitted(&f, &s, &tip, "a/lib");
        let two = submitted(&f, &s, &tip, "b/lib");
        s.round("main").unwrap();
        let line = s.read_line("main").unwrap();
        let first = holding(&line, &[one]).expect("#1 under test");
        assert_eq!(
            rounds_each_second(&f, &s, 60),
            0,
            "asked while #1 is tested"
        );
        f.world.complete(&first.revision);
        assert_eq!(
            rounds_each_second(&f, &s, 1),
            1,
            "the new combination's call"
        );
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Failed);
        let line = s.read_line("main").unwrap();
        assert!(
            holding(&line, &[two]).is_some(),
            "#2 formed again without #1"
        );
    }

    /// `main`'s policy with its records on `origin`, trusting the signer
    /// `box`, which every host here signs as.
    const SIGNED: &str = "[branches.main]\nrequired = [\"#gate\"]\nparallel = 4\n\
                          trust = [\"box\"]\nremote = \"origin\"\n\n\
                          [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";

    /// Instance `name`, on its own host from now, signing as `box`, with a
    /// lease of five minutes and another host's claim lapsing after 90
    /// seconds with no sign of life.
    fn as_host<'a>(f: &'a Fakes, name: &str) -> Sluice<'a> {
        f.world.be_host(name);
        world_sluice(f).as_peer(crate::Peer {
            name: name.into(),
            lease: std::time::Duration::from_secs(300),
            alive: std::time::Duration::from_secs(90),
            signer: Some("box".into()),
            ..crate::Peer::default()
        })
    }

    /// `main` on `origin`, its records there, kept by `lead`, which has no
    /// room of its own, with #1's combination under test in a run that
    /// `b` holds.
    fn run_of_b() -> Fakes {
        let (f, tip) = on_origin(SIGNED);
        f.world.signs_as("box");
        {
            let lead = as_host(&f, "lead");
            f.world.no_room();
            submitted(&f, &lead, &tip, "a/lib");
            lead.step("main").unwrap();
            as_host(&f, "b").step("main").unwrap();
            let line = lead.read_line("main").unwrap();
            let held: Vec<Option<&str>> = line
                .doc
                .candidates
                .iter()
                .flat_map(|c| c.runs.iter().map(|r| r.holder()))
                .collect();
            assert_eq!(held, [Some("b")]);
        }
        f
    }

    /// Whether `main`'s log holds a lapse.
    fn lapsed_any(f: &Fakes) -> bool {
        let log = Line::read_log(&sluice_seams::State::read(&f.state, "main").unwrap()).unwrap();
        log.iter().any(|l| matches!(l.event, Event::Lapsed { .. }))
    }

    /// `host`'s sign of life, as the remote holds it.
    fn beat_of(f: &Fakes, host: &str) -> Option<String> {
        sluice_seams::State::beats(&f.state)
            .unwrap()
            .remove(host)
            .map(|(marker, _)| marker)
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`: while
    /// `main`'s one combination is under test in a run `b` holds, and `b`
    /// shows its sign of life, rounds of `lead` every second for ten
    /// minutes call `origin` one time in each minute, and no more.
    #[test]
    fn a_round_waiting_on_another_hosts_verdict_asks_once_a_minute() {
        let f = run_of_b();
        for minute in 0..10 {
            let calls = f.world.calls();
            for second in 1..=60 {
                f.world.advance(chrono::Duration::seconds(1));
                if second % 30 == 0 {
                    as_host(&f, "b").round("main").unwrap();
                }
                as_host(&f, "lead").round("main").unwrap();
            }
            assert_eq!(f.world.calls(), calls + 1, "minute {minute}");
        }
        assert!(!lapsed_any(&f));
    }

    /// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`:
    /// `b`, which holds a run of `main`, is not connected for the bound by
    /// the list that `lead` holds. The list asked for anew shows it, so its
    /// claim stands, and no round asks `origin` for it. Once `b` is absent
    /// for the bound again, by the list asked for anew too, the round asks
    /// `origin` once and lapses the claim.
    #[test]
    fn a_round_asks_once_when_a_claims_bound_passes() {
        let f = run_of_b();
        let rounds = |from: i64, to: i64| {
            let calls = f.world.calls();
            for _ in from..=to {
                f.world.advance(chrono::Duration::seconds(1));
                as_host(&f, "lead").round("main").unwrap();
            }
            f.world.calls() - calls
        };
        assert_eq!(rounds(1, 89), 1, "the minute's ask alone");
        f.world.is_back("b");
        assert_eq!(rounds(90, 90), 0, "nothing waits on the claim");
        assert!(!lapsed_any(&f), "the list asked for anew shows b");
        assert_eq!(rounds(91, 179), 1, "the minute's ask alone");
        assert!(!lapsed_any(&f));
        assert_eq!(rounds(180, 180), 1, "the claim's ask as its bound passes");
        assert!(lapsed_any(&f), "b is still absent: its claim lapses");
    }

    /// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`:
    /// `b`'s claim on a run of `main` passes its bound, and the ask of
    /// `lead`'s round is refused. The round lapses nothing, and writes
    /// `lead`'s sign of life as a round that does not act writes it.
    #[test]
    fn a_refused_ask_lapses_no_claim() {
        let f = run_of_b();
        for _ in 1..=89 {
            f.world.advance(chrono::Duration::seconds(1));
            as_host(&f, "lead").round("main").unwrap();
        }
        assert!(!lapsed_any(&f), "within the bound");
        let lead = as_host(&f, "lead");
        f.world
            .refuse_fetches("main", Some("fatal: unable to access"));
        let beat = beat_of(&f, "lead");
        f.world.advance(chrono::Duration::seconds(1));
        assert_eq!(lead.round("main").unwrap().step, Step::Stepped);
        assert!(!lapsed_any(&f), "a refused ask lapses no claim");
        assert_ne!(beat_of(&f, "lead"), beat, "its sign of life is written");
        assert!(f.world.refusal("main").is_some(), "counted as refused");
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`:
    /// `lead` keeps `main`, its records on `origin`, with #1's combination
    /// under test in a run it holds, and `origin` refuses every fetch for
    /// ten minutes. Each round reads its copy and writes `lead`'s sign of
    /// life, and `b`, which rounds too, takes nothing and lapses nothing: a
    /// lead that is connected stays the lead, however quiet.
    #[test]
    fn a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands() {
        let (f, tip) = on_origin(SIGNED);
        f.world.signs_as("box");
        let lead = as_host(&f, "lead");
        submitted(&f, &lead, &tip, "a/lib");
        lead.step("main").unwrap();
        as_host(&f, "lead");
        f.world
            .refuse_fetches("main", Some("fatal: unable to access"));
        for second in 1..=600 {
            f.world.advance(chrono::Duration::seconds(1));
            let beat = beat_of(&f, "lead");
            let round = as_host(&f, "lead").round("main");
            assert_eq!(round.unwrap().step, Step::Stepped, "second {second}");
            assert_ne!(beat_of(&f, "lead"), beat, "its sign of life, {second}");
            if second % 30 == 0 {
                let b = as_host(&f, "b").round("main").unwrap();
                assert_eq!(b.step, Step::Led, "second {second}");
            }
        }
        assert!(!lapsed_any(&f));
        let doc = world_sluice(&f).read_line("main").unwrap().doc;
        assert_eq!(doc.lead.as_deref(), Some("lead"));
    }

    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`:
    /// `lead` keeps `main` with #1's combination under test in a run it
    /// holds, and the round that would form #2's combination behind it has
    /// its ask refused. The round writes nothing, fails saying that the read
    /// failed, and `lead` leads on.
    #[test]
    fn a_refused_act_still_keeps_the_lead() {
        let (f, tip) = on_origin(SIGNED);
        f.world.signs_as("box");
        let lead = as_host(&f, "lead");
        let one = submitted(&f, &lead, &tip, "a/lib");
        lead.step("main").unwrap();
        let two = submitted(&f, &lead, &tip, "b/lib");
        f.world.advance(chrono::Duration::seconds(150));
        f.world
            .refuse_fetches("main", Some("fatal: unable to access"));
        let before = lead.read_line("main").unwrap();
        let err = lead.round("main").unwrap_err();
        assert!(read_refused(&err).is_some(), "{err:#}");
        let after = lead.read_line("main").unwrap();
        assert_eq!(after.version, before.version, "a write");
        assert!(lead.leads_now(&after));
        assert_eq!(
            after.doc.candidates, before.doc.candidates,
            "nothing formed"
        );
        assert!(holding(&after, &[one]).is_some());
        assert_eq!(
            after.sub(two).unwrap().state,
            before.sub(two).unwrap().state
        );
    }

    /// `rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`:
    /// the forge refuses every push of #1's landing on `main`, #2 waits
    /// behind it, and a round of `main` runs every second for three
    /// minutes. The landing is pushed again one time in each minute, each
    /// push asks `origin` first, and no other round asks it.
    #[test]
    fn a_held_landing_with_work_behind_it_is_pushed_once_a_minute() {
        let (f, tip) = on_origin(POLICY);
        f.world.forge_refuses("main", Some("push declined"));
        let s = world_sluice(&f);
        let one = submitted(&f, &s, &tip, "a/lib");
        for _ in 0..10 {
            if s.holds_refused_landing("main").unwrap() {
                break;
            }
            f.world.complete_all();
            s.round("main").unwrap();
        }
        assert!(
            s.holds_refused_landing("main").unwrap(),
            "#1's landing held"
        );
        let two = submitted(&f, &s, &tip, "b/lib");
        for minute in 0..3 {
            let pushed = f.world.refused_moves().len();
            let calls = rounds_each_second(&f, &s, 60);
            assert_eq!(f.world.refused_moves().len(), pushed + 1, "minute {minute}");
            assert_eq!(calls, 1, "the push's ask alone, minute {minute}");
        }
        assert_eq!(s.state(one).unwrap().unwrap().state, State::Refused);
        assert_eq!(s.state(two).unwrap().unwrap().state, State::Waiting);
        let line = s.read_line("main").unwrap();
        assert!(holding(&line, &[two]).is_none(), "nothing formed for #2");
    }

    // -- sluice-takes-each-landing-into-each-branch-that-follows-its-base --

    mod takes {
        use super::*;
        use crate::branches::RemoveRefusal;
        use crate::takes::{is_take_of, OpenTake};
        use sluice_seams::{Branch, Formed, Merges};

        use crate::{GroupRequest, SubmitRefusal};

        /// `main` and every bolt gated by `#gate`, which one check carries.
        const BOLTS: &str = "[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\n\n\
                                        [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\nparallel = 4\n";

        /// The fakes with `main` under `policy`, holding `a` and `b`, a
        /// check `#gate` carries and one `#check-static` carries, each
        /// reading every path: the fakes and `main`'s revision.
        fn world(policy: &str) -> (Fakes, Rev) {
            let f = Fakes::new();
            let tip = f
                .world
                .init("main", &[(POLICY_PATH, policy), ("a", "1"), ("b", "1")]);
            f.world.task("app:test", "");
            f.world.tagged_task("app:static", "", "check-static");
            (f, tip)
        }

        /// Work on `branch` as the host holds it, writing `path`, submitted
        /// from a worktree of its own: its number.
        fn submit_on(f: &Fakes, s: &Sluice<'_>, branch: &str, path: &str) -> u64 {
            let tip = s.seams.branch.held(branch).unwrap().expect("the branch");
            let head = f.world.work(&tip, &[(path, Some(branch))]);
            let worktree = format!("unit/{branch}/{path}");
            f.world.session(&worktree, "agent", &head);
            let req = SubmitRequest {
                head: SubmitHead::Worktree(worktree),
                branch: branch.into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            s.submit(&req).unwrap().unwrap().id
        }

        /// Rounds of `branch`, asked for, until submission `id` lands on it.
        fn land(s: &Sluice<'_>, branch: &str, id: u64) {
            for _ in 0..10 {
                s.step(branch).unwrap();
                if s.state_on(branch, id).unwrap().unwrap().state == State::Landed {
                    return;
                }
            }
            panic!("#{id} did not land on {branch} in ten rounds");
        }

        /// The state of `bolt/x`'s submission `id`, as a reader is told it.
        fn state(s: &Sluice<'_>, id: u64) -> State {
            s.state_on("bolt/x", id).unwrap().unwrap().state
        }

        /// The takes of `main` still in `branch`'s queue.
        fn takes_on(s: &Sluice<'_>, branch: &str) -> Vec<Submission> {
            s.read_line(branch)
                .unwrap()
                .subs
                .into_values()
                .filter(|t| is_take_of(t, "main") && !t.state.is_out())
                .collect()
        }

        /// [`takes_on`] `branch`, once its own round took its base in.
        fn taken_on(s: &Sluice<'_>, branch: &str) -> Vec<Submission> {
            s.take_base(branch).unwrap();
            takes_on(s, branch)
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// `bolt/x` and `bolt/y` follow `main`, each with a landing of its
        /// own; a submission lands on `main`, and each bolt holds one queued
        /// take of the revision it landed, owed no more by `main`. A bolt
        /// removed into `main` before the landing gains nothing.
        #[test]
        fn a_landing_is_taken_into_each_branch_that_follows_its_base() {
            let (f, main) = world(BOLTS);
            let s = sluice(&f);
            for bolt in ["bolt/x", "bolt/y", "bolt/w"] {
                assert_eq!(s.make_branch(bolt, "main").unwrap(), Ok(main.clone()));
            }
            for (bolt, path) in [("bolt/x", "x"), ("bolt/y", "y")] {
                let id = submit_on(&f, &s, bolt, path);
                land(&s, bolt, id);
            }
            assert_eq!(s.remove_branch("bolt/w", "main").unwrap(), Ok(main));
            let removed = s.read_line("bolt/w").unwrap().version;
            let id = submit_on(&f, &s, "main", "b");
            land(&s, "main", id);
            let to = f.world.tip("main");
            for bolt in ["bolt/x", "bolt/y"] {
                assert!(s.in_play(bolt).unwrap(), "{bolt} is woken");
                let takes = taken_on(&s, bolt);
                assert_eq!(takes.len(), 1, "{bolt}: {takes:?}");
                assert_eq!(takes[0].head, to, "{bolt}");
                assert_eq!(takes[0].state, State::Queued, "{bolt}");
            }
            assert_eq!(s.owed_take(&s.read_line("bolt/x").unwrap()).unwrap(), None);
            s.take_base("bolt/w").unwrap();
            assert_eq!(
                s.read_line("bolt/w").unwrap().version,
                removed,
                "the removed bolt took"
            );
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// a submission lands on `main`, whose round writes nothing in
        /// `bolt/x`. The next round of `bolt/x` writes the take, and `bolt/x` takes the landing in exactly
        /// once, however many rounds follow.
        #[test]
        fn a_take_is_made_once_by_its_own_branchs_round() {
            let (f, main) = world(BOLTS);
            let s = sluice(&f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(&f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            let id = submit_on(&f, &s, "main", "b");
            land(&s, "main", id);
            let to = f.world.tip("main");
            let owed = |s: &Sluice<'_>| s.owed_take(&s.read_line("bolt/x").unwrap()).unwrap();
            assert_eq!(owed(&s), Some(("main".to_string(), to.clone())));
            assert!(takes_on(&s, "bolt/x").is_empty());
            assert!(s.in_play("bolt/x").unwrap(), "an owed take is work");
            s.step("bolt/x").unwrap();
            let takes = takes_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            assert_eq!(takes[0].head, to);
            assert_eq!(owed(&s), None);
            land(&s, "bolt/x", takes[0].id);
            for branch in ["main", "bolt/x", "main", "bolt/x"] {
                s.step(branch).unwrap();
            }
            assert!(takes_on(&s, "bolt/x").is_empty(), "taken in twice");
        }

        /// `head` submitted to `to` by name: its number, or the refusal.
        fn by_name(
            s: &Sluice<'_>,
            head: &str,
            to: &str,
        ) -> std::result::Result<u64, SubmitRefusal> {
            let req = SubmitRequest {
                head: SubmitHead::Branch(head.into()),
                branch: to.into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            s.submit(&req).unwrap().map(|a| a.id)
        }

        /// `branch` submitted to `main` by name: its number.
        fn submit_by_name(s: &Sluice<'_>, branch: &str) -> u64 {
            by_name(s, branch, "main").unwrap()
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// `bolt/x` lands work of its own and then lands into `main` by
        /// name; another submission lands on `main`, and `bolt/x` gains no
        /// take, so `remove_branch` removes it into `main`. A bolt made from
        /// `main` with no landing of its own gains no take either.
        #[test]
        fn no_take_is_made_into_a_branch_its_base_holds() {
            let (f, main) = world(BOLTS);
            let s = sluice(&f);
            for bolt in ["bolt/x", "bolt/v"] {
                assert_eq!(s.make_branch(bolt, "main").unwrap(), Ok(main.clone()));
            }
            let id = submit_on(&f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            let id = submit_by_name(&s, "bolt/x");
            land(&s, "main", id);
            let id = submit_on(&f, &s, "main", "b");
            land(&s, "main", id);
            for bolt in ["bolt/x", "bolt/v"] {
                assert!(taken_on(&s, bolt).is_empty(), "{bolt} took");
            }
            assert_eq!(s.owed_take(&s.read_line("bolt/x").unwrap()).unwrap(), None);
            let bolt = f.world.tip("bolt/x");
            assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(bolt));
        }

        /// `main` and `bolt/x` kept on the remote under `policy`, `bolt/x`
        /// made from `main` with a landing of its own, and a submission
        /// landed on `main` after it: the fakes, a sluice on the world's
        /// clock, and the take's number on `bolt/x`.
        fn taken(policy: &str) -> (&'static Fakes, Sluice<'static>, u64) {
            taken_writing(policy, "x")
        }

        /// [`taken`], `bolt/x`'s own landing writing `path`: where it is
        /// `b`, which `main`'s landing writes too, the take conflicts.
        fn taken_writing(policy: &str, path: &str) -> (&'static Fakes, Sluice<'static>, u64) {
            let (f, main) = world(policy);
            let f: &'static Fakes = Box::leak(Box::new(f));
            f.world.on_remote("main");
            let s = world_sluice(f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            f.world.on_remote("bolt/x");
            let id = submit_on(f, &s, "bolt/x", path);
            land(&s, "bolt/x", id);
            let id = submit_on(f, &s, "main", "b");
            land(&s, "main", id);
            let takes = taken_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            let take = takes[0].id;
            (f, s, take)
        }

        /// [`taken`], where `main` took `bolt/x`'s own landing while the take
        /// was under test, and the take landed on `bolt/x` after it: the
        /// fakes, a sluice and `bolt/x`'s revision, the take's landing, which
        /// `main` lacks.
        fn over() -> (&'static Fakes, Sluice<'static>, Rev) {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Testing
            );
            let (main, bolt) = (f.world.tip("main"), f.world.tip("bolt/x"));
            let Formed::Revision(landed) = f.branch.form(&main, &bolt).unwrap() else {
                panic!("bolt/x does not merge onto main");
            };
            f.world.set_branch("main", &landed);
            f.world.on_remote("main");
            f.world.hold_runs(false);
            f.world.complete_all();
            rounds_until_landed(&s, "bolt/x", take);
            let tip = f.world.tip("bolt/x");
            assert!(!f.world.is_ancestor(&tip, &landed), "main holds the take");
            (f, s, tip)
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// `main` holds `bolt/x`'s own landing, and all `bolt/x` holds beyond
        /// it is a take of `main` that landed after. Each later landing on
        /// `main` is taken into it no more.
        #[test]
        fn no_take_is_made_into_a_branch_that_is_over() {
            let (f, s, tip) = over();
            for path in ["a", "b"] {
                let id = submit_on(f, &s, "main", path);
                land(&s, "main", id);
                assert!(taken_on(&s, "bolt/x").is_empty(), "took {path}'s landing");
            }
            assert_eq!(s.owed_take(&s.read_line("bolt/x").unwrap()).unwrap(), None);
            assert_eq!(f.world.tip("bolt/x"), tip);
        }

        /// `main` submitted by name to a branch that is over is refused, and
        /// nothing is written. Once the branch holds work of its own that
        /// `main` lacks, the same submit is taken.
        #[test]
        fn a_take_asked_for_into_a_branch_that_is_over_is_refused() {
            let (f, s, _) = over();
            let version = s.read_line("bolt/x").unwrap().version;
            assert_eq!(
                by_name(&s, "main", "bolt/x"),
                Err(SubmitRefusal::Over {
                    branch: "bolt/x".into(),
                    base: "main".into(),
                })
            );
            assert_eq!(s.read_line("bolt/x").unwrap().version, version);
            let id = submit_on(f, &s, "bolt/x", "y");
            land(&s, "bolt/x", id);
            by_name(&s, "main", "bolt/x").expect("refused with work of its own");
        }

        /// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere@dd26ebca1034`:
        /// the branch of `no_take_is_made_into_a_branch_that_is_over` is
        /// removed into `main`, from the revision read.
        #[test]
        fn a_branch_that_is_over_is_removed() {
            let (f, s, tip) = over();
            assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(tip));
            assert!(!f.world.branches().contains(&"bolt/x".to_string()));
        }

        /// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere@dd26ebca1034`:
        /// `main` and `bolt/x` each merged the other's landing, so they have
        /// two merge bases, and `bolt/x` differs from each of them. `main`
        /// then moves on over a file the take brought in. Merging `bolt/x`
        /// into `main` still changes nothing, so it is over.
        #[test]
        fn a_branch_with_two_merge_bases_is_over() {
            let (f, s, tip) = over();
            let landed = f.world.tip("main");
            let bases = f.world.parents(&landed);
            assert_eq!(bases.len(), 2);
            for base in &bases {
                assert!(f.world.is_ancestor(base, &tip));
                assert_ne!(f.world.tree(base), f.world.tree(&tip));
            }
            f.world.hand_commit("main", &[("b", Some("later"))]);
            f.world.on_remote("main");
            assert_eq!(
                f.branch.merges(&f.world.tip("main"), &tip).unwrap(),
                Merges::Clean { changes: false }
            );
            assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(tip));
        }

        /// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere@dd26ebca1034`:
        /// one commit of `bolt/x`'s own that `main` lacks, landed there or
        /// pushed by a person, even one that changes no file: `bolt/x` is
        /// not removed, and `main`'s next landing is taken into it.
        #[test]
        fn a_branch_with_a_commit_of_its_own_is_not_over() {
            for own in ["landed", "pushed", "empty"] {
                let (f, s, _) = over();
                if own == "landed" {
                    let id = submit_on(f, &s, "bolt/x", "y");
                    land(&s, "bolt/x", id);
                } else {
                    let file = [("y", Some("1"))];
                    let changes = if own == "pushed" { &file[..] } else { &[] };
                    f.world.hand_commit("bolt/x", changes);
                    f.world.on_remote("bolt/x");
                }
                let tip = f.world.tip("bolt/x");
                f.world.advance(sluice_fakes::FLOOR);
                assert_eq!(
                    s.remove_branch("bolt/x", "main").unwrap(),
                    Err(RemoveRefusal::NotLanded(tip)),
                    "{own}"
                );
                let id = submit_on(f, &s, "main", "a");
                land(&s, "main", id);
                assert_eq!(taken_on(&s, "bolt/x").len(), 1, "{own}");
            }
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// `main` holds all `bolt/x` landed, and a person then pushes a
        /// commit to `bolt/x`: `main`'s next landing is taken into it, and
        /// its round forms the take.
        #[test]
        fn a_commit_pushed_to_a_landed_branch_is_kept_current() {
            let (f, main) = world(BOLTS);
            let s = sluice(&f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(&f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            let id = submit_by_name(&s, "bolt/x");
            land(&s, "main", id);
            f.world.hand_commit("bolt/x", &[("y", Some("1"))]);
            let id = submit_on(&f, &s, "main", "b");
            land(&s, "main", id);
            let takes = taken_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            land(&s, "bolt/x", takes[0].id);
        }

        /// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere@dd26ebca1034`:
        /// `bolt/x`, removed once over, is made again from `main` and holds
        /// a take of `main` alone. The removed one's landing, which its log
        /// and `main` still hold, is none of its own: it is not over, and
        /// follows `main`.
        #[test]
        fn a_branch_made_again_is_not_over_by_the_removed_ones_landing() {
            let (f, s, tip) = over();
            assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(tip));
            f.world.advance(sluice_fakes::FLOOR);
            s.make_branch("bolt/x", "main").unwrap().unwrap();
            f.world.on_remote("bolt/x");
            let id = submit_on(f, &s, "main", "a");
            land(&s, "main", id);
            assert!(taken_on(&s, "bolt/x").is_empty());
            let take = by_name(&s, "main", "bolt/x").unwrap();
            land(&s, "bolt/x", take);
            let tip = f.world.tip("bolt/x");
            assert_eq!(
                s.remove_branch("bolt/x", "main").unwrap(),
                Err(RemoveRefusal::NotLanded(tip))
            );
            assert_eq!(s.follows("bolt/x").unwrap().as_deref(), Some("main"));
            let id = submit_on(f, &s, "main", "b");
            land(&s, "main", id);
            assert_eq!(taken_on(&s, "bolt/x").len(), 1);
        }

        /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`:
        /// after a landing on `main` is taken into `bolt/x`, both kept on
        /// the remote, the round of `bolt/x` that forms the take's
        /// combination asks the remote nothing: it forms it on `bolt/x` as
        /// the host holds it.
        #[test]
        fn a_round_forms_a_take_with_no_ask() {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            let (fetches, calls) = (f.world.fetches(), f.world.calls());
            s.round("bolt/x").unwrap();
            assert_eq!(
                (f.world.fetches(), f.world.calls()),
                (fetches, calls),
                "the take's round asked the remote"
            );
            let line = s.read_line("bolt/x").unwrap();
            let formed = holding(&line, &[take]).expect("the take's combination");
            assert_eq!(
                Some(&formed.on),
                s.seams.branch.held("bolt/x").unwrap().as_ref()
            );
            assert_eq!(line.sub(take).unwrap().state, State::Testing);
        }

        /// Rounds of `branch`, as the host runs them, until submission `id`
        /// lands on it.
        fn rounds_until_landed(s: &Sluice<'_>, branch: &str, id: u64) {
            for _ in 0..10 {
                s.round(branch).unwrap();
                if s.state_on(branch, id).unwrap().unwrap().state == State::Landed {
                    return;
                }
            }
            panic!("#{id} did not land on {branch} in ten rounds");
        }

        /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`:
        /// the take of `a_round_forms_a_take_with_no_ask` passes its checks
        /// and lands on `bolt/x` with one push, from the revision it was
        /// formed on, which its landing commit names as the one whose gate
        /// judged it, and asks the remote nothing.
        #[test]
        fn a_take_lands_with_one_push_and_no_ask() {
            let (f, s, take) = taken(BOLTS);
            let (fetches, moves) = (f.world.fetches(), f.world.moves().len());
            let from = s.seams.branch.held("bolt/x").unwrap().unwrap();
            rounds_until_landed(&s, "bolt/x", take);
            assert_eq!(f.world.fetches(), fetches, "the take asked the remote");
            let moved = f.world.moves();
            assert_eq!(moved.len(), moves + 1, "{moved:?}");
            let pushed = moved.last().unwrap();
            assert_eq!(pushed.branch, "bolt/x");
            assert_eq!(pushed.from, from);
            assert_eq!(f.world.tip("bolt/x"), pushed.to);
            assert!(f.world.is_ancestor(&f.world.tip("main"), &pushed.to));
            let message = f.world.message(&pushed.to);
            let judged: Vec<&str> = message
                .lines()
                .filter_map(|l| l.strip_prefix("Sluice-Judged-At: "))
                .collect();
            assert_eq!(judged, [from.as_str()], "{message}");
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
        /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`: a
        /// person pushes `bolt/x` on the remote to `S`, which holds its last
        /// landing, while its take is under test. The take's push is
        /// refused, its round asks the remote once, the next round forms the
        /// take again on `S`, and it lands with one more push, leased on
        /// `S`, and no more asks.
        #[test]
        fn a_take_whose_lease_is_refused_asks_once() {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            let formed = holding(&line, &[take]).expect("the take's combination");
            let pushed = f.world.hand_commit("bolt/x", &[("person", Some("1"))]);
            f.world.advance(sluice_fakes::FLOOR);
            let (calls, moves) = (f.world.calls(), f.world.moves().len());
            f.world.complete(&formed.revision);
            s.round("bolt/x").unwrap();
            assert_eq!(f.world.calls(), calls + 1, "one ask on the refused lease");
            assert_eq!(f.world.moves().len(), moves, "the refused push moved");
            // The landing ends where the branch moved, and its combination
            // with it.
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Queued
            );
            assert_eq!(s.seams.branch.held("bolt/x").unwrap(), Some(pushed.clone()));
            f.world.advance(sluice_fakes::FLOOR);
            for _ in 0..10 {
                f.world.complete_all();
                s.round("bolt/x").unwrap();
                if s.state_on("bolt/x", take).unwrap().unwrap().state == State::Landed {
                    break;
                }
            }
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Landed
            );
            assert_eq!(f.world.calls(), calls + 1, "asked again for the take");
            let moved = f.world.moves();
            assert_eq!(moved.len(), moves + 1, "{moved:?}");
            assert_eq!(moved.last().unwrap().from, pushed, "leased on S");
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// with take A of `R1` under test on `bolt/x`, `main` lands `R2` and
        /// then `R3`. The take of `R2` is withdrawn `by` `resubmission`, the
        /// take of `R3` waits in no combination, and A stays under test;
        /// once A lands, the next round of `bolt/x` forms the take of `R3`
        /// on A's landing.
        #[test]
        fn a_take_waits_behind_the_take_under_test() {
            let (f, s, a) = taken(BOLTS);
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            let first = holding(&line, &[a]).expect("A's combination");
            f.world.hold_runs(false);
            let id = submit_on(f, &s, "main", "a");
            land(&s, "main", id);
            let two = taken_on(&s, "bolt/x")
                .into_iter()
                .find(|t| t.id != a)
                .expect("the take of R2")
                .id;
            let id = submit_on(f, &s, "main", "b");
            land(&s, "main", id);
            let r3 = f.world.tip("main");
            s.round("bolt/x").unwrap();
            let withdrawn = s.state_on("bolt/x", two).unwrap().unwrap();
            assert_eq!(withdrawn.state, State::Withdrawn);
            assert_eq!(withdrawn.withdrawn.unwrap().by, "resubmission");
            let takes = takes_on(&s, "bolt/x");
            assert_eq!(takes.len(), 2, "{takes:?}");
            let three = takes.iter().find(|t| t.head == r3).expect("the take of R3");
            let three = s.state_on("bolt/x", three.id).unwrap().unwrap();
            assert_eq!(three.state, State::Waiting);
            let line = s.read_line("bolt/x").unwrap();
            assert!(
                !line
                    .doc
                    .candidates
                    .iter()
                    .any(|c| c.submissions.contains(&three.id)),
                "the waiting take was formed"
            );
            assert_eq!(line.sub(a).unwrap().state, State::Testing);
            f.world.complete(&first.revision);
            rounds_until_landed(&s, "bolt/x", a);
            let landed = f.world.tip("bolt/x");
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            let formed = holding(&line, &[three.id]).expect("the take of R3 formed");
            assert_eq!(formed.on, landed);
        }

        /// `bolt/x` made from `main` with a landing of its own, then
        /// submission 8, work on `main`, and submission 9, `bolt/x` by
        /// name, under test on `main`, every run held, and 8 landed there:
        /// the fakes, a sluice, 9 and its combination, and `bolt/x`'s take
        /// of 8's landing.
        fn submitted_to_its_base() -> (&'static Fakes, Sluice<'static>, u64, Candidate, u64) {
            submitted_to_its_base_under(BOLTS)
        }

        /// [`submitted_to_its_base`], under `policy`.
        fn submitted_to_its_base_under(
            policy: &str,
        ) -> (&'static Fakes, Sluice<'static>, u64, Candidate, u64) {
            let (f, main) = world(policy);
            f.world.tagged_task("app:own", "x", "own");
            let f: &'static Fakes = Box::leak(Box::new(f));
            let s = world_sluice(f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            f.world.hold_runs(true);
            let eight = submit_on(f, &s, "main", "b");
            let nine = submit_by_name(&s, "bolt/x");
            s.step("main").unwrap();
            let line = s.read_line("main").unwrap();
            let first = holding(&line, &[eight]).expect("8's combination");
            let both = holding(&line, &[eight, nine]).expect("9's combination");
            f.world.complete(&first.revision);
            land(&s, "main", eight);
            let takes = taken_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            (f, s, nine, both, takes[0].id)
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// submission 9, `bolt/x` by name, is under test on `main` behind
        /// 8. Once 8 lands, `bolt/x`'s take of it waits in no combination;
        /// once 9 lands, `bolt/x`'s next round withdraws the take `by`
        /// `landing`, `bolt/x` has not moved, and it is removed into `main`.
        #[test]
        fn a_take_waits_while_its_branch_is_submitted_to_its_base() {
            let (f, s, nine, both, take) = submitted_to_its_base();
            let bolt = f.world.tip("bolt/x");
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            assert_eq!(state(&s, take), State::Waiting);
            assert!(line.doc.candidates.is_empty(), "{:?}", line.doc.candidates);
            f.world.complete(&both.revision);
            land(&s, "main", nine);
            assert_eq!(
                takes_on(&s, "bolt/x").len(),
                1,
                "its own round's to withdraw"
            );
            s.round("bolt/x").unwrap();
            let withdrawn = s.state_on("bolt/x", take).unwrap().unwrap();
            assert_eq!(withdrawn.state, State::Withdrawn);
            assert_eq!(withdrawn.withdrawn.unwrap().by, "landing");
            assert!(takes_on(&s, "bolt/x").is_empty());
            assert_eq!(f.world.tip("bolt/x"), bolt, "bolt/x moved");
            assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(bolt));
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// submission 9, `bolt/x` by name, is under test on `main`, and no
        /// check of `bolt/x` reads what its take of `main` changes. The take
        /// waits all the same, and does not land beside the queue.
        #[test]
        fn a_take_no_check_reads_waits_while_its_branch_is_submitted_to_its_base() {
            let (f, s, _, _, take) = submitted_to_its_base_under(
                "[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\n\n\
                 [branches.\"bolt/*\"]\nrequire = [\"#own\"]\nparallel = 4\n",
            );
            let bolt = f.world.tip("bolt/x");
            for _ in 0..3 {
                s.round("bolt/x").unwrap();
            }
            assert_eq!(f.world.tip("bolt/x"), bolt, "bolt/x moved");
            let line = s.read_line("bolt/x").unwrap();
            assert_eq!(state(&s, take), State::Waiting);
            assert!(line.doc.candidates.is_empty(), "{:?}", line.doc.candidates);
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// `bolt/x` is made from `main` and nothing lands on it, `main`
        /// moves on, and `main` is then submitted to `bolt/x` by name: a
        /// take. `main` holds the revision `bolt/x` was made at, which is no
        /// landing of `bolt/x`'s, so the take is not withdrawn: it takes its
        /// turn and lands on `bolt/x`.
        #[test]
        fn a_take_into_a_bolt_with_no_landing_waits_for_its_turn() {
            let (f, main) = world(BOLTS);
            let s = sluice(&f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(&f, &s, "main", "b");
            land(&s, "main", id);
            let req = SubmitRequest {
                head: SubmitHead::Branch("main".into()),
                branch: "bolt/x".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            let take = s.submit(&req).unwrap().unwrap().id;
            s.round("bolt/x").unwrap();
            let after = s.state_on("bolt/x", take).unwrap().unwrap();
            assert_ne!(after.state, State::Withdrawn, "{:?}", after.withdrawn);
            land(&s, "bolt/x", take);
            assert!(f
                .world
                .is_ancestor(&f.world.tip("main"), &f.world.tip("bolt/x")));
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// `bolt/x` lands work of its own, submission 9, `bolt/x` by name,
        /// is under test on `main` behind 8, and 8 lands and takes its
        /// landing into `bolt/x`: a take is open beside its branch's
        /// submission to its base only behind that submission
        /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).
        /// 9 lands before a round of `bolt/x` looked at the take. `main` holds `bolt/x`'s landing, and the
        /// next round of `bolt/x` withdraws the take still queued `by`
        /// `landing`.
        #[test]
        fn a_take_into_a_bolt_its_base_landed_is_withdrawn() {
            let (f, s, nine, both, take) = submitted_to_its_base();
            f.world.complete(&both.revision);
            land(&s, "main", nine);
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Queued
            );
            s.round("bolt/x").unwrap();
            let withdrawn = s.state_on("bolt/x", take).unwrap().unwrap();
            assert_eq!(withdrawn.state, State::Withdrawn);
            assert_eq!(withdrawn.withdrawn.unwrap().by, "landing");
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// submission 9, `bolt/x` by name, is blamed on `main` while
        /// `bolt/x`'s take of `main` waits, and the next round of `bolt/x`
        /// forms the take.
        #[test]
        fn a_take_is_formed_once_its_branch_is_blamed_on_its_base() {
            let (f, s, nine, both, take) = submitted_to_its_base();
            s.round("bolt/x").unwrap();
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Waiting
            );
            f.world.fails_with("app:test", "x", "bolt/x");
            f.world.complete(&both.revision);
            for _ in 0..10 {
                s.step("main").unwrap();
                if s.state_on("main", nine).unwrap().unwrap().state == State::Failed {
                    break;
                }
            }
            assert_eq!(
                s.state_on("main", nine).unwrap().unwrap().state,
                State::Failed
            );
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            assert!(holding(&line, &[take]).is_some(), "the take was not formed");
            assert_eq!(line.sub(take).unwrap().state, State::Testing);
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// the policy requires `#gate` of every bolt and `#check-static` of
        /// `main`. `bolt/x`'s take of `main` runs `#gate`, its own branch's
        /// gate, and lands only once `#gate` passes.
        #[test]
        fn a_take_is_judged_by_its_branchs_gate() {
            let (f, s, take) = taken(
                "[branches.main]\nrequire = [\"#check-static\"]\n\n\
                 [branches.\"bolt/*\"]\nrequire = [\"#gate\"]\n",
            );
            f.world.hold_runs(true);
            for _ in 0..3 {
                s.round("bolt/x").unwrap();
            }
            let line = s.read_line("bolt/x").unwrap();
            let formed = holding(&line, &[take]).expect("the take's combination");
            let runs: Vec<RunRequest> = f
                .world
                .requests()
                .into_iter()
                .filter(|r| r.revision == formed.revision)
                .collect();
            assert!(!runs.is_empty(), "the take's combination ran nothing");
            for run in &runs {
                assert_eq!(run.required, ["#gate"]);
            }
            assert!(
                f.world
                    .requests()
                    .iter()
                    .any(|r| r.required == ["#check-static"]),
                "main's landing ran its own gate"
            );
            assert_eq!(line.sub(take).unwrap().state, State::Testing);
            f.world.complete(&formed.revision);
            rounds_until_landed(&s, "bolt/x", take);
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// with the host at its bound, `bolt/x`'s round forms its take's
        /// combination and starts no run of it; once the host has room, the
        /// next round starts it.
        #[test]
        fn a_takes_run_waits_for_room_at_the_hosts_bound() {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            f.world.no_room();
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            let formed = holding(&line, &[take]).expect("the take's combination");
            assert!(
                !f.world.started().contains(&formed.revision),
                "started at the bound"
            );
            f.world.has_room();
            s.round("bolt/x").unwrap();
            assert!(
                f.world.started().contains(&formed.revision),
                "not started with room"
            );
        }

        // -- a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once --

        /// Whether `main`'s records hold a submission whose work is `bolt/x`.
        fn bolt_submitted(s: &Sluice<'_>) -> bool {
            s.read_line("main")
                .unwrap()
                .subs
                .values()
                .any(|t| t.from.worktree == "bolt/x")
        }

        /// The refusal of `bolt/x`'s own submission to `main` while its take
        /// `id` of `main` is in `state`.
        fn take_open(id: u64, state: State) -> SubmitRefusal {
            SubmitRefusal::TakeOpen {
                branch: "bolt/x".into(),
                base: "main".into(),
                takes: vec![OpenTake { id, state }],
            }
        }

        /// A worktree on `branch`, holding work on it that writes `path`.
        fn worktree_on(f: &Fakes, branch: &str, path: &str) {
            let head = f.world.work(&f.world.tip(branch), &[(path, Some(branch))]);
            f.world.session(branch, "agent", &head);
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// while `bolt/x`'s take of `main` is queued, a submit of `bolt/x`
        /// by name to `main` is taken, and the next round of `bolt/x` leaves
        /// the take waiting, in no combination.
        #[test]
        fn a_branch_is_taken_at_its_base_while_its_take_is_queued() {
            let (_, s, take) = taken(BOLTS);
            assert_eq!(state(&s, take), State::Queued);
            by_name(&s, "bolt/x", "main").expect("refused for a take that is queued");
            assert!(bolt_submitted(&s));
            s.round("bolt/x").unwrap();
            waits_unformed(&s, take);
        }

        /// `bolt/x`'s take `take` waits, and no combination holds it.
        fn waits_unformed(s: &Sluice<'_>, take: u64) {
            assert_eq!(state(s, take), State::Waiting);
            let line = s.read_line("bolt/x").unwrap();
            let mut formed = line.doc.candidates.iter();
            assert!(!formed.any(|c| c.submissions.contains(&take)));
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// the host has no room, so `bolt/x`'s take of `main` is formed and
        /// no run of it started, on a branch with signers, whose records say
        /// `testing` then, as on one without. A submit of `bolt/x` by name to
        /// `main` is taken, and with room again the next round of `bolt/x`
        /// drops the take's combination and starts no run of it.
        #[test]
        fn a_take_that_waits_for_room_refuses_no_submission() {
            let signed = format!(
                "{BOLTS}trust = [\"box\"]\nremote = \"origin\"\n\n\
                 [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
            );
            for policy in [BOLTS, signed.as_str()] {
                let (f, main) = world(policy);
                let f: &'static Fakes = Box::leak(Box::new(f));
                let s = match policy == BOLTS {
                    true => world_sluice(f),
                    false => {
                        f.world.signs_as("box");
                        as_host(f, "lead")
                    }
                };
                f.world.on_remote("main");
                assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
                f.world.on_remote("bolt/x");
                let id = submit_on(f, &s, "bolt/x", "x");
                land(&s, "bolt/x", id);
                let id = submit_on(f, &s, "main", "b");
                land(&s, "main", id);
                f.world.hold_runs(true);
                f.world.no_room();
                s.step("bolt/x").unwrap();
                let take = takes_on(&s, "bolt/x")[0].id;
                let line = s.read_line("bolt/x").unwrap();
                let formed = holding(&line, &[take]).expect("the take's combination");
                assert!(!f.world.started().contains(&formed.revision));

                by_name(&s, "bolt/x", "main").expect("refused for a take that waits for room");
                f.world.has_room();
                s.step("bolt/x").unwrap();
                waits_unformed(&s, take);
                assert!(
                    !f.world.started().contains(&formed.revision),
                    "a run of the take started"
                );
            }
        }

        // -- a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test --

        /// Each ask for a run's room of `bolt/x` after the first `before` of
        /// the world's: what it said of going last.
        fn asks_of_bolt(f: &Fakes, before: usize) -> Vec<Option<sluice_seams::GoesLast>> {
            let asks = f.world.combination_asks().into_iter().skip(before);
            let of = asks.filter(|(branch, _)| branch == "bolt/x");
            let of: Vec<_> = of.map(|(_, last)| last).collect();
            assert!(!of.is_empty(), "bolt/x asked for no room");
            of
        }

        /// What a take of `main` that nobody waits for asks with: since
        /// `main`'s last landing.
        fn since_mains_landing(s: &Sluice<'_>) -> Option<sluice_seams::GoesLast> {
            let line = s.read_line("main").unwrap();
            let landed = line.logged(true, |l| {
                matches!(l.event, Event::Landed { .. }).then_some(l.at)
            });
            Some(sluice_seams::GoesLast {
                base: "main".into(),
                since: landed.unwrap().expect("a landing on main"),
            })
        }

        /// `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`:
        /// the run of `bolt/x`'s take of `main`, with nothing else on
        /// `bolt/x`, asks to go last since `main`'s landing, and every run
        /// before it, of work somebody submitted, asked for its turn.
        #[test]
        fn a_take_nobody_waits_for_asks_to_go_last() {
            let (f, s, _) = taken(BOLTS);
            let asks = f.world.combination_asks();
            assert!(!asks.is_empty());
            assert!(asks.iter().all(|(_, last)| last.is_none()), "{asks:?}");
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            let (last, since) = (asks_of_bolt(f, asks.len()), since_mains_landing(&s));
            assert!(last.iter().all(|asked| *asked == since), "{last:?}");
        }

        /// `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`:
        /// `bolt/x`'s take asked to go last and found no room. Work is
        /// submitted to `bolt/x`, and the take's next ask is for its ordinary
        /// turn.
        #[test]
        fn a_take_asks_for_its_turn_once_work_joins_its_branch() {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            f.world.no_room();
            let before = f.world.combination_asks().len();
            s.round("bolt/x").unwrap();
            let (last, since) = (asks_of_bolt(f, before), since_mains_landing(&s));
            assert!(last.iter().all(|asked| *asked == since), "{last:?}");
            submit_on(f, &s, "bolt/x", "y");
            f.world.has_room();
            let before = f.world.combination_asks().len();
            s.round("bolt/x").unwrap();
            let asks = asks_of_bolt(f, before);
            assert!(asks.iter().all(Option::is_none), "{asks:?}");
            let line = s.read_line("bolt/x").unwrap();
            let formed = holding(&line, &[take]).expect("the take's combination");
            assert!(f.world.started().contains(&formed.revision));
        }

        /// `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`:
        /// `bolt/x` is kept by a lead with no room, and another host claims
        /// the run of its take: it asks its own room to go last since the
        /// same landing, and once work joined `bolt/x`, for its turn.
        #[test]
        fn a_host_that_does_not_lead_asks_the_same() {
            let signed = format!(
                "{BOLTS}trust = [\"box\"]\nremote = \"origin\"\n\n\
                 [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
            );
            for joined in [false, true] {
                let (f, main) = world(&signed);
                f.world.on_remote("main");
                f.world.signs_as("box");
                let lead = || as_host(&f, "lead");
                let s = lead();
                assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
                f.world.on_remote("bolt/x");
                let id = submit_on(&f, &s, "bolt/x", "x");
                land(&s, "bolt/x", id);
                let id = submit_on(&f, &s, "main", "b");
                land(&s, "main", id);
                f.world.hold_runs(true);
                f.world.no_room();
                if joined {
                    submit_on(&f, &s, "bolt/x", "y");
                }
                s.step("bolt/x").unwrap();
                let since = since_mains_landing(&s);
                let before = f.world.combination_asks().len();
                as_host(&f, "b").step("bolt/x").unwrap();
                let asks = asks_of_bolt(&f, before);
                let first = if joined { None } else { since };
                assert_eq!(asks[0], first, "joined: {joined}");
                let line = lead().read_line("bolt/x").unwrap();
                let mut runs = line.doc.candidates.iter().flat_map(|c| &c.runs);
                assert!(runs.any(|r| r.holder() == Some("b")), "b claimed no run");
            }
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// while `bolt/x`'s take of `main` is under test, a submit to
        /// `main` from a worktree on `bolt/x` is refused, naming the take as
        /// `testing`.
        #[test]
        fn a_worktree_on_a_branch_is_refused_at_its_base_while_its_take_is_under_test() {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Testing
            );
            worktree_on(f, "bolt/x", "w");
            let req = SubmitRequest {
                head: SubmitHead::Worktree("bolt/x".into()),
                branch: "main".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            assert_eq!(
                s.submit(&req).unwrap().map(|a| a.id),
                Err(take_open(take, State::Testing))
            );
            assert!(!bolt_submitted(&s));
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// once `bolt/x`'s take of `main` lands, and in another world once
        /// it conflicts, a submit of `bolt/x` by name to `main` is taken.
        #[test]
        fn a_branch_is_taken_at_its_base_once_its_take_is_decided() {
            let (_, s, take) = taken(BOLTS);
            rounds_until_landed(&s, "bolt/x", take);
            let id = by_name(&s, "bolt/x", "main").expect("taken once the take landed");
            assert_eq!(
                s.state_on("main", id).unwrap().unwrap().state,
                State::Queued
            );

            let (_, s, take) = taken_writing(BOLTS, "b");
            for _ in 0..10 {
                s.round("bolt/x").unwrap();
                if s.state_on("bolt/x", take).unwrap().unwrap().state == State::Conflict {
                    break;
                }
            }
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Conflict
            );
            let id = by_name(&s, "bolt/x", "main").expect("taken once the take conflicted");
            assert_eq!(
                s.state_on("main", id).unwrap().unwrap().state,
                State::Queued
            );
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// submission 9, `bolt/x` by name, is under test on `main` and
        /// `bolt/x`'s take of `main` waits behind it. Once `bolt/x` moves on
        /// by a landing of its own, a submit of `bolt/x` by name to `main`
        /// is taken, withdrawing 9 `by` `resubmission`, and the take goes on
        /// waiting, formed into no combination.
        #[test]
        fn a_resubmission_the_take_waits_behind_is_taken() {
            let (f, s, nine, _, take) = submitted_to_its_base();
            s.round("bolt/x").unwrap();
            assert_eq!(
                s.state_on("bolt/x", take).unwrap().unwrap().state,
                State::Waiting
            );
            let before = f.world.tip("bolt/x");
            f.world.hold_runs(false);
            let id = submit_on(f, &s, "bolt/x", "y");
            land(&s, "bolt/x", id);
            assert_ne!(f.world.tip("bolt/x"), before, "bolt/x did not move");
            f.world.hold_runs(true);
            let ten = by_name(&s, "bolt/x", "main").expect("the resubmission was refused");
            assert_ne!(ten, nine);
            let withdrawn = s.state_on("main", nine).unwrap().unwrap();
            assert_eq!(withdrawn.state, State::Withdrawn);
            assert_eq!(withdrawn.withdrawn.unwrap().by, "resubmission");
            s.round("bolt/x").unwrap();
            let line = s.read_line("bolt/x").unwrap();
            assert_eq!(state(&s, take), State::Waiting);
            assert!(
                holding(&line, &[take]).is_none()
                    && !line
                        .doc
                        .candidates
                        .iter()
                        .any(|c| c.submissions.contains(&take)),
                "the waiting take was formed"
            );
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// `bolt/x`, made from `main` under a policy whose bolts follow no
        /// base, holds a landing of its own and a queued submission by name
        /// of `main`, which is no take; a submit of `bolt/x` by name to
        /// `main` is taken.
        #[test]
        fn a_branch_that_follows_no_base_is_refused_nothing() {
            let (f, main) = world(&format!("{BOLTS}follow_base = false\n"));
            let s = sluice(&f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(&f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            let id = submit_on(&f, &s, "main", "b");
            land(&s, "main", id);
            let main_in = by_name(&s, "main", "bolt/x").expect("main by name into bolt/x");
            assert_eq!(
                s.state_on("bolt/x", main_in).unwrap().unwrap().state,
                State::Queued
            );
            let id = by_name(&s, "bolt/x", "main").expect("refused with no base followed");
            assert_eq!(
                s.state_on("main", id).unwrap().unwrap().state,
                State::Queued
            );
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`,
        /// `several-heads-submitted-as-one-act-are-taken-all-or-none`: with
        /// `bolt/x`'s take of `main` under test, one submit to `main` naming a
        /// worktree on `bolt/x` and one on `unit/a` is refused whole, naming
        /// the worktree on `bolt/x`.
        #[test]
        fn a_group_naming_a_branch_whose_take_is_open_is_refused_whole() {
            let (f, s, take) = taken(BOLTS);
            f.world.hold_runs(true);
            s.round("bolt/x").unwrap();
            worktree_on(f, "bolt/x", "w");
            let head = f.world.work(&f.world.tip("main"), &[("a", Some("unit/a"))]);
            f.world.session("unit/a", "agent-a", &head);
            let version = s.read_line("main").unwrap().version;
            let req = GroupRequest {
                branch: "main".into(),
                heads: vec![
                    SubmitHead::Worktree("bolt/x".into()),
                    SubmitHead::Worktree("unit/a".into()),
                ],
                after: Vec::new(),
                priority: 0,
                subjects: Vec::new(),
                trace: None,
                drive: None,
                launch: None,
                expects: Vec::new(),
            };
            assert_eq!(
                s.submit_group(&req).unwrap().map(|a| a.len()),
                Err(vec![("bolt/x".into(), take_open(take, State::Testing))])
            );
            assert_eq!(s.read_line("main").unwrap().version, version);
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`:
        /// a submission to `main` has passed and lands next, and `bolt/x`
        /// follows `main` with a landing of its own and no take. Beside a
        /// submit of `bolt/x` by name to `main`, between its numbering and
        /// its write, another process's round of `main` lands that
        /// submission, and one of `bolt/x` starts the run of its take: the
        /// submit is refused at its write, naming the take, and `main`'s records hold
        /// no submission of `bolt/x`.
        #[test]
        fn a_take_written_beside_a_submit_refuses_it_at_its_write() {
            let (f, main) = world(BOLTS);
            let f: &'static Fakes = Box::leak(Box::new(f));
            let s = world_sluice(f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            f.world.hold_runs(true);
            let passed = submit_on(f, &s, "main", "b");
            s.step("main").unwrap();
            let line = s.read_line("main").unwrap();
            let formed = holding(&line, &[passed]).expect("the combination");
            f.world.complete(&formed.revision);
            assert!(takes_on(&s, "bolt/x").is_empty());
            let ran = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let once = ran.clone();
            f.world.before_commit(move |world| {
                if once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    return;
                }
                let beside = Fakes::of(world.clone());
                let beside = world_sluice(&beside);
                beside.step("main").unwrap();
                beside.step("bolt/x").unwrap();
            });
            let refused = by_name(&s, "bolt/x", "main");
            assert!(
                ran.load(std::sync::atomic::Ordering::SeqCst),
                "no round ran"
            );
            assert_eq!(
                s.state_on("main", passed).unwrap().unwrap().state,
                State::Landed
            );
            let takes = takes_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            assert_eq!(refused, Err(take_open(takes[0].id, State::Testing)));
            assert!(!bolt_submitted(&s));
        }

        /// The remote's count: its fetches, its calls and the pushes made.
        fn counts(f: &Fakes) -> (usize, usize, usize) {
            (f.world.fetches(), f.world.calls(), f.world.moves().len())
        }

        /// `main`, `bolt/a`, `bolt/b` and `bolt/c` kept on the remote under
        /// `policy`, each bolt made from `main` with a landing of its own,
        /// and a submission to `main` landed by its rounds: the fakes, a
        /// sluice on the world's clock, and what the remote had counted
        /// before that submission.
        fn landed_with_bolts(
            policy: &str,
        ) -> (&'static Fakes, Sluice<'static>, (usize, usize, usize)) {
            let (f, main) = world(policy);
            let f: &'static Fakes = Box::leak(Box::new(f));
            f.world.on_remote("main");
            let s = world_sluice(f);
            for (bolt, path) in [("bolt/a", "x"), ("bolt/b", "y"), ("bolt/c", "z")] {
                assert_eq!(s.make_branch(bolt, "main").unwrap(), Ok(main.clone()));
                f.world.on_remote(bolt);
                let id = submit_on(f, &s, bolt, path);
                land(&s, bolt, id);
            }
            f.world.advance(sluice_fakes::FLOOR);
            let before = counts(f);
            let id = submit_on(f, &s, "main", "b");
            rounds_until_landed(&s, "main", id);
            (f, s, before)
        }

        /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`:
        /// with three bolts following `main` on the remote, a landing on
        /// `main` and the rounds that land each bolt's take of it fetch and
        /// call the remote no more than the same landing does where the
        /// bolts follow nothing, and push four times: `main`'s landing and
        /// one take on each bolt.
        #[test]
        fn a_landing_with_takes_on_asks_only_for_itself() {
            let (alone, _, before) = landed_with_bolts(&format!("{BOLTS}follow_base = false\n"));
            let now = counts(alone);
            let own = (now.0 - before.0, now.1 - before.1, now.2 - before.2);
            assert_eq!(own.2, 1, "the landing's own push");
            let (f, s, before) = landed_with_bolts(BOLTS);
            for bolt in ["bolt/a", "bolt/b", "bolt/c"] {
                let takes = taken_on(&s, bolt);
                assert_eq!(takes.len(), 1, "{bolt}: {takes:?}");
                rounds_until_landed(&s, bolt, takes[0].id);
            }
            let now = counts(f);
            assert_eq!(
                (now.0 - before.0, now.1 - before.1),
                (own.0, own.1),
                "the takes asked the remote"
            );
            assert_eq!(now.2 - before.2, 4, "{:?}", f.world.moves());
        }
    }
}
