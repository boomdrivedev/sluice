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

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, Context as _, Result};
use sluice_seams::{
    read_refused, AtBound, Contested, CoveringVerdict, Delivery, FailedBy, Formed, HostCopy, Job,
    LandingCommit, Limits, Moved, NotRun, Notification, Outcome, Part, Progress, ReadRefused,
    Reading, Reads, Refusals, Rev, RunHandle, RunKind, RunLogs, RunReport, RunRequest,
    SettingsRefusal, Source, StartFailed, Submitter, TaskLog, TasksHeld, TasksOf, Written,
};
use tracing::{info, info_span, warn};

use crate::deliveries::{
    confirmed_line, handed_line, store_name, DriveStore, StoreKey, StoreReader,
};
use crate::line::{HoldsRuns, Line, RunOwner};
use crate::overview::Room;
use crate::policy::{CheckPlace, Policy, Rules, POLICY_PATH};
use crate::records::{
    Beside, BesideWhy, BranchHold, Candidate, CandidateState, CheckOutcome, Claim, ConflictRecord,
    CopyBehind, DecidedRecord, Ended, Event, FailedTask, Held, HomeState, KeyHold,
    LandingCommitRecord, LandingIntent, LandingRefused, LostRun, Moving, OutboxItem, OwedTake,
    QueueStep, Recorded, ResultKind, ResultLine, RunLog, RunState, SentBack, State, Submission,
    SystemRun, Tested, WayBack, HERE,
};
use crate::refused::Refusal;
use settings_check::Judged;

use crate::release::{ReleaseOutcome, Releasing, RELEASING_FOR};
use crate::settings::SettingsRead;
use crate::text::{beside_message, landing_message};
use crate::{proof, start_failures, verdict, SignOfLife, Sluice, OUTPUT};

mod asked_checks;
mod settings_check;

/// The deployment's bound on a candidate's runs in a row that leave a
/// check not run and fail none on its own result, past which it reads not
/// passed (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
pub const NOT_RUN_BOUND: u32 = 3;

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

/// One check's result as a pool's sign job signed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedResult {
    pub check: String,
    pub outcome: Outcome,
    pub replayed: bool,
}

/// What a pool's run that its record ends with nothing signed came to, as
/// the record reads what its run job handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unsigned {
    /// The run started and was lost before it reported, or its job handed
    /// over no report and no why, a lapsed claim: each check it ends with
    /// no outcome counts toward the runs in a row, as a host's lost run's
    /// does (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
    /// `a-run-whose-executor-stopped-has-no-outcome`).
    Lost,
    /// Its tests never began, or what it handed over counts for nothing:
    /// it counts toward nothing
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    Uncounted,
    /// Its report passed and its runner planned no task, so there was
    /// nothing to sign: where the run was given no check by name, it ends
    /// with no outcome and none named, as a host's such run does, and its
    /// reader says what that comes to ([`read_runs`]).
    PlannedNone,
    /// Its job read that its tree fails the settings check for these, and
    /// started no task. The job's word is unsigned, so its checks stay
    /// undecided until the host that leads the branch reads the tree too
    /// (`a-pools-refusal-blames-only-once-a-host-reads-the-same`).
    Settings(Vec<SettingsRefusal>),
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

impl JobRead<'_> {
    /// `outcomes`, what an asked run's job signed or left out of the checks
    /// `given`, with what its report says of the rest: a check failed by a
    /// task that failed, by `failed_by`, those a time limit cut off, and each task of
    /// `asked` a name stands for that has no result, for `why`. Whether the
    /// time limit ended the run.
    fn fill(
        &self,
        asked: &crate::records::AskedChecks,
        given: &[String],
        failed_by: &[&FailedBy],
        outcomes: &mut BTreeMap<String, CheckOutcome>,
        why: &str,
    ) -> bool {
        let Some(report) = self.report else {
            return false;
        };
        let failed = |o: Option<&CheckOutcome>| o == Some(&CheckOutcome::Failed);
        for f in failed_by {
            if f.by.iter().any(|by| failed(outcomes.get(by))) {
                outcomes.insert(f.task.clone(), CheckOutcome::Failed);
            }
        }
        for task in asked.tasks_of_all(given) {
            outcomes
                .entry(task)
                .or_insert_with(|| match report.timed_out {
                    true => CheckOutcome::Failed,
                    false => CheckOutcome::None { why: why.into() },
                });
        }
        report.timed_out
    }
}

/// The tests of `report` that its runner never caches, as a run's end keeps
/// them (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
fn reported_never_cached(report: &RunReport) -> Vec<String> {
    let tasks = report.tasks.iter().map(|t| &t.task);
    tasks
        .filter(|t| report.never_cached.contains(t))
        .cloned()
        .collect()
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
    /// A round of the branch's lead, which releases the listed checkouts
    /// too.
    Lead,
    /// A round of an instance that does not lead the branch: its own
    /// checkouts alone.
    Instance,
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
}

impl Releases {
    fn of(by: ReleasedBy) -> Releases {
        Releases {
            by,
            outcomes: Vec::new(),
            ran: false,
            tried: BTreeSet::new(),
            left: false,
        }
    }
}

/// What a round's decide step did.
enum Decided {
    /// Its write was made; what the round looked at of the host, and the
    /// parts it holds for the runs it marked starting, go on to its starts.
    Written(Unmet, Parts),
    /// It wrote the hold and nothing else.
    Held,
    /// Its write was refused.
    Contended,
    /// The branch's landing the forge refused is held: nothing was formed,
    /// started or landed.
    Refused,
    /// The approvals of a manual branch's queued heads could not be read:
    /// nothing was started, dropped, landed or written (design.md D4).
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

/// What a round's asks of the branch's remote came to.
#[derive(Clone, Copy, Debug, Default)]
struct Asks {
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

impl Sluice<'_> {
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
        self.round_of(branch, true)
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
        self.round_of(branch, false)
    }

    /// [`Sluice::round`], asking the branch's remote first where `asked`.
    fn round_of(&self, branch: &str, asked: bool) -> Result<Round> {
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
        let mut releases = Releases::of(ReleasedBy::Lead);
        let step = self.step_locked(branch, asked, &round, &mut releases)?;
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
        round: &tracing::Span,
        releases: &mut Releases,
    ) -> Result<Step> {
        let Some(_lock) = self.seams.state.lock(branch)? else {
            round.record("sluice.step", "busy");
            return Ok(Step::Busy);
        };
        let mut met = None;
        let stepped = self.step_held(branch, asked, round, releases, &mut met);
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
        round: &tracing::Span,
        releases: &mut Releases,
        met: &mut Option<anyhow::Error>,
    ) -> Result<Step> {
        let mut asks = Asks::default();
        if asked {
            self.seams.branch.ask(branch)?;
            asks.asked = true;
        } else {
            *met = self.ask_for_wait(branch, &mut asks)?;
        }
        // Before the branch is read, what this host owes a move is carried,
        // wherever its home is not moving: the submissions it made left in
        // a remote home closed toward the hosts' own files come into its
        // own the first time a round of its own reads that home. A moving
        // home is carried only by the round that keeps it, once nothing is
        // under test ([`Sluice::decide`]). As there, a round that carries
        // does nothing more: the next reads the branch where its queue
        // is now.
        let held = self.seams.state.read_held(branch)?;
        let moving = match held.files.get(crate::records::HOME_FILE) {
            Some(bytes) => serde_json::from_slice::<crate::records::HomeDoc>(bytes)
                .is_ok_and(|h| h.state == HomeState::Moving),
            None => false,
        };
        if !moving && self.seams.state.carry(branch)?.to.is_some() {
            round.record("sluice.step", "carried");
            return Ok(Step::Stepped);
        }
        if !self.keeps_held(branch)? {
            // Another instance keeps the branch; this one takes, runs and
            // reports runs of its own.
            releases.by = ReleasedBy::Instance;
            info_span!("sluice.claim").in_scope(|| self.execute(branch, releases))?;
            round.record("sluice.step", "elsewhere");
            return Ok(Step::Led);
        }
        // The lead shows its sign of life each round, as every claim
        // holder does.
        self.alive_on(branch)?;
        // A round whose release step left a checkout no round has tried
        // decides nothing: it claims no run while one stands
        // (`a-host-claims-no-run-while-a-place-it-left-stands`), and the
        // next round goes on releasing.
        if info_span!("sluice.recover").in_scope(|| self.recover(branch, releases))? {
            round.record("sluice.step", "releasing");
            return Ok(Step::Stepped);
        }
        // What a landing here still owes the branches that follow this one,
        // as a round that stopped after the landing's write leaves it, is
        // written before anything is decided
        // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
        info_span!("sluice.takes").in_scope(|| self.write_owed_takes(branch))?;
        let decided = loop {
            match info_span!("sluice.decide")
                .in_scope(|| self.decide(branch, &mut asks, releases))?
            {
                // Asked now, it decides once more on what the ask brought,
                // and asks no more.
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
                // approvals again. The checks asked for wait for none.
                self.asked_step(branch, !asks.refused, releases)?;
                round.record("sluice.step", "unapproved");
                return Ok(Step::Stepped);
            }
            Decided::Refused => {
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
        info_span!("sluice.perform")
            .in_scope(|| self.perform(branch, Some(&unmet), parts, releases))?;
        self.asked_step(branch, !asks.refused, releases)?;
        round.record("sluice.step", "stepped");
        Ok(Step::Stepped)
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
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        if !line.home.as_ref().is_some_and(|h| h.at != HERE) {
            return Ok(None);
        }
        let home = match self.seams.branch.held(branch)? {
            Some(tip) => self.home_system(&tip)?,
            None => None,
        };
        let now = self.now();
        let leads = line.doc.lead.as_deref() == Some(self.peer.name.as_str());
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
                None if !self.runs_system(r, home.as_deref()) => wait = Some(Wait::Verdict),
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
    /// The home decides first. A queue open in this host's own files is
    /// this host's, with no lead. A remote home is taken or kept only by an
    /// instance the rules at the branch's revision accept: it signs as a
    /// signer they trust, and the records say they list the key it signs
    /// with; where they name no signer, as for a branch coming home, any
    /// instance may lead it, through the lease, so one carries its queue
    /// home. An instance they do not accept never writes itself as lead,
    /// and a lead they no longer accept keeps nothing from its next round,
    /// so an accepted one takes the branch once the lease passes.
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
        let Some(tip) = self.seams.branch.held(branch)? else {
            return Ok(true);
        };
        // The rules at the branch's revision are read before anything is
        // decided, wherever its home is, so a policy refused there refuses
        // the round before it levels this host's copy, lands or
        // runs anything.
        let rules = self.rules_in_force(branch, &tip)?;
        if line.home.as_ref().is_some_and(|h| h.at == HERE) {
            return Ok(true);
        }
        let signed = rules.as_ref().is_some_and(|r| r.signed);
        // Records with no home yet go where the rules at the head send them.
        if line.home.is_none() && !signed {
            return Ok(true);
        }
        if signed && !self.accepted(branch, &tip, rules.as_ref())? {
            return Ok(false);
        }
        let me = self.peer.name.clone();
        let from = match &line.doc.lead {
            Some(l) if *l == me => return Ok(true),
            None => None,
            Some(other) => {
                let now = self.now();
                let seen = self.seams.state.observed(branch)?;
                let since = match seen {
                    Some((v, at)) if v == line.version => at,
                    _ => {
                        self.seams.state.observe(branch, line.version, &now)?;
                        return Ok(false);
                    }
                };
                let waited = seconds_between(&since, &now).unwrap_or(0.0);
                if waited < self.peer.lease.as_secs_f64() || !has_work(&line) {
                    return Ok(false);
                }
                Some(other.clone())
            }
        };
        let mut taken = line;
        taken.doc.lead = Some(me.clone());
        let now = self.now();
        taken.doc.kept = Some(now.clone());
        taken.log(&now, Event::Took { by: me, from });
        Ok(matches!(self.write(&taken)?, Written::Written(_)))
    }

    /// In a round this instance keeps as the lead of a remote home, while a
    /// run of the branch is claimed or under test, or open on a combination
    /// under test, `kept` is written once half a lease has passed by this
    /// instance's own clock since its last, so the branch's state never
    /// stands a lease while the lead is alive
    /// (`a-lead-keeps-a-branch-only-by-writing-its-records`); a round that
    /// writes anything else writes it anyway ([`Sluice::write`]), and with
    /// no such run nothing is written for it.
    fn keep_lead(&self, line: &mut Line, now: &str) {
        if line.doc.lead.as_deref() != Some(self.peer.name.as_str()) {
            return;
        }
        let asked = line.doc.asked.iter().any(|a| a.at_work());
        if !asked && !line.doc.candidates.iter().any(|c| c.state.under_test()) {
            return;
        }
        let half = self.peer.lease.as_secs_f64() / 2.0;
        let due = line
            .doc
            .kept
            .as_deref()
            .and_then(|k| seconds_between(k, now))
            .is_none_or(|s| s >= half);
        if due {
            line.doc.kept = Some(now.to_string());
        }
    }

    /// The one write of a round whose act's ask failed: the records as
    /// read, with the lead's `kept` where [`Sluice::keep_lead`] has it due,
    /// and nothing where it does not. A write that fails is logged, and
    /// the round fails with its ask's error all the same.
    fn keep_lead_alone(&self, branch: &str, now: &str) {
        let kept = (|| {
            let mut line = self.read_line(branch)?;
            let was = line.doc.kept.clone();
            self.keep_lead(&mut line, now);
            if line.doc.kept != was {
                self.write(&line)?;
            }
            anyhow::Ok(())
        })();
        if let Err(e) = kept {
            warn!(
                sluice.branch = branch,
                "keeping the lead of a round whose ask failed failed: {e:#}"
            );
        }
    }

    /// Whether another machine forms the combinations of a head this host
    /// submits to the branch `line` reads, so the submit pushes the head
    /// before it writes: the records name another host as the branch's
    /// lead, or the rules at `tip` do not accept this host as one
    /// ([`Sluice::accepted`]). It reads the lead as written, and measures
    /// no lease. A branch whose records are this host's own pushes no head
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks`, item 16).
    pub(crate) fn another_forms(&self, line: &Line, tip: &Rev) -> Result<bool> {
        if line.home.as_ref().is_some_and(|h| h.at == HERE) {
            return Ok(false);
        }
        let rules = self.rules_at(&line.branch, tip)?;
        let signed = rules.as_ref().is_some_and(|r| r.signed);
        if line.home.is_none() && !signed {
            return Ok(false);
        }
        if line
            .doc
            .lead
            .as_deref()
            .is_some_and(|l| l != self.peer.name)
        {
            return Ok(true);
        }
        Ok(signed && !self.accepted(&line.branch, tip, rules.as_ref())?)
    }

    /// Whether the rules at `tip`, a branch whose records are on its
    /// remote, accept this instance: it signs as a signer they trust, and
    /// the records say they list the key it signs with
    /// ([`Sluice::key_listed`]).
    pub(crate) fn accepted(&self, branch: &str, tip: &Rev, rules: Option<&Rules>) -> Result<bool> {
        let Some(rules) = rules else {
            return Ok(false);
        };
        let trusted = self
            .peer
            .signer
            .as_ref()
            .is_some_and(|s| rules.claims.contains_key(s));
        Ok(trusted && self.key_listed(branch, tip, rules)?)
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
    fn recover(&self, branch: &str, releases: &mut Releases) -> Result<bool> {
        if self.untried(&self.read_line(branch)?, releases)? {
            self.release_round(branch, releases)?;
        }
        self.perform_rest(branch, None, Parts::new(), releases)?;
        Ok(releases.ran && releases.left)
    }

    // -----------------------------------------------------------------------
    // 3. Perform
    // -----------------------------------------------------------------------

    /// What the round decided, done: its release step, where it has not run,
    /// then the rest ([`Sluice::perform_rest`]).
    fn perform(
        &self,
        branch: &str,
        unmet: Option<&Unmet>,
        parts: Parts,
        releases: &mut Releases,
    ) -> Result<()> {
        self.release_round(branch, releases)?;
        self.perform_rest(branch, unmet, parts, releases)
    }

    /// A round's landing, outcomes, starts and dispatches, after its
    /// releases. `unmet`, where the round has it, is what it looked at of
    /// the host before its claims. `parts`, the room it holds for the runs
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
    ) -> Result<()> {
        // An ended run's checkout is released, and the run closed, before
        // its combination's landing takes its record out of the branch's.
        if !self.closes_before_landing(&self.read_line(branch)?, releases) {
            self.perform_landing(branch)?;
        }
        releases.left = self.untried(&self.read_line(branch)?, releases)?;
        self.perform_outbox(branch)?;
        if !releases.left {
            self.perform_starts(branch, RunKind::Queue, unmet, parts, releases)?;
        }
        self.perform_dispatches(branch, false)
    }

    /// Whether the landing `line` holds waits for a round to close a run of
    /// its own combination first: one of this host's that ended, whose
    /// checkout no round has tried. A run whose checkout's release failed
    /// holds no landing (`a-failed-release-holds-its-place-and-never-its-branch`).
    fn closes_before_landing(&self, line: &Line, releases: &Releases) -> bool {
        let Some(intent) = &line.doc.landing else {
            return false;
        };
        line.doc
            .candidates
            .iter()
            .filter(|c| c.on == intent.from && c.submissions == intent.ids)
            .flat_map(|c| &c.runs)
            .any(|r| self.to_close(line, r, releases))
    }

    /// Whether `run` is this host's, ended, and waits for a first try at
    /// its checkout's release, or, having made none, only to be closed.
    fn to_close(&self, line: &Line, run: &SystemRun, releases: &Releases) -> bool {
        run.state == RunState::Ended
            && self.mine(run)
            && run
                .place
                .as_deref()
                .is_none_or(|p| never_tried(line, p, releases))
    }

    /// Whether a checkout stands that no round has tried to release, as
    /// `line` holds the branch's records: an ended run's, one listed for
    /// release, where this host leads the branch, or one this host made
    /// that no claim of its own holds. One whose release failed before is
    /// none of them, and bars nothing
    /// (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    fn untried(&self, line: &Line, releases: &Releases) -> Result<bool> {
        let listed = releases.by == ReleasedBy::Lead
            && line
                .doc
                .release
                .iter()
                .any(|p| never_tried(line, p, releases));
        let ended = line
            .runs()
            .any(|(_, _, r)| self.to_close(line, r, releases));
        Ok(listed
            || ended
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
        let none = Releases::of(ReleasedBy::Instance);
        let ended = line.runs().any(|(_, _, r)| self.to_close(line, r, &none));
        Ok(ended || (line.doc.lead.is_some() && self.untried(line, &none)?))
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
    /// to close; then, where this host leads the branch, each listed for
    /// release, its candidate's verdict read or dropped, and each held one
    /// whose working copy has gone since, released once as any gone place
    /// is; then each this host made that no claim of its own holds
    /// ([`Sluice::left_places`]). Only places sluice made
    /// (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
    /// A place held, or made by another host, is passed over. A release
    /// that fails holds its place, never the round, and is tried once a
    /// round (`a-failed-release-holds-its-place-and-never-its-branch`); it
    /// leaves its run ended. An ended run whose checkout the place profile
    /// no longer lists is closed with no release command run, and one that
    /// made none is closed as it is. A run whose checkout was left untried
    /// stays ended for the next round.
    fn release_round(&self, branch: &str, releases: &mut Releases) -> Result<()> {
        let line = self.read_line(branch)?;
        if releases.ran {
            releases.left = self.untried(&line, releases)?;
            return Ok(());
        }
        let failures = &line.doc.failed_releases;
        let elsewhere = |f: &crate::records::FailedRelease| {
            f.host.as_deref().is_some_and(|h| h != self.peer.name)
        };
        let ended: Vec<(String, usize, Option<String>)> = line
            .runs()
            .filter(|(_, _, r)| r.state == RunState::Ended && self.mine(r))
            .map(|(id, i, r)| (id.to_string(), i, r.place.clone()))
            .collect();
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
        if releases.by == ReleasedBy::Lead {
            let gone_since = failures
                .iter()
                .filter(|f| f.stopped && !elsewhere(f) && self.held_gone(&f.place))
                .map(|f| &f.place);
            for place in line.doc.release.iter().chain(gone_since) {
                let passed_over = failures.iter().any(|f| {
                    f.place == *place && ((f.stopped && !self.held_gone(place)) || elsewhere(f))
                });
                if !passed_over && seen.insert(place.clone()) {
                    places.push(place.clone());
                }
            }
        }
        for place in self.left_places(&line)? {
            if seen.insert(place.clone()) {
                places.push(place);
            }
        }
        let tries = self.try_releases(&places, Some(RELEASING_FOR));
        releases.tried = tries.tried.iter().map(|(p, _)| p.clone()).collect();
        // A run closes once its checkout is freed, and at once where it
        // made none the place profile lists; one whose checkout was left
        // untried, or failed, stays ended.
        let closes = |place: &Option<String>, outcomes: &[ReleaseOutcome]| match place {
            Some(p) if made.contains(p) => outcomes.iter().any(|o| o.place == *p && o.how.freed()),
            _ => true,
        };
        releases.ran = !tries.tried.is_empty() || closing.iter().any(|(_, _, p)| closes(p, &[]));
        if releases.ran {
            let now = self.now();
            let outcomes = self.write_releases(branch, &tries.tried, |l, outcomes| {
                for (cand, i, place) in &closing {
                    if closes(place, outcomes) {
                        self.close(l, cand, *i, place.as_deref(), &now);
                    }
                }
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
        releases.left = match releases.ran {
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
        let prefix = format!("sluice/try/{branch}/");
        let mut places = Vec::new();
        for p in self.seams.checkout.made()? {
            if !p.starts_with(&prefix) || held.contains(p.as_str()) {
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
    /// dropped first, pushing nothing, the rest back in the queue.
    ///
    /// [`State::held_pushed`]: sluice_seams::State::held_pushed
    fn perform_landing(&self, branch: &str) -> Result<()> {
        let line = self.read_line(branch)?;
        let Some(intent) = line.doc.landing.clone() else {
            return Ok(());
        };
        if intent.refused.is_some()
            && self
                .update(branch, |l| Ok(l.drop_left_landing()))?
                .is_some()
        {
            return Ok(());
        }
        if intent.refused.is_some() {
            let now = self.now();
            let due = self
                .seams
                .state
                .held_pushed(branch)?
                .and_then(|at| seconds_between(&at, &now))
                .is_none_or(|s| s >= MINUTE.as_secs_f64());
            if !due {
                return Ok(());
            }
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
        }
        let found = self.seams.branch.held(branch)?;
        let moved = match &found {
            // Moved by a step that stopped before recording it.
            Some(f) if *f == intent.to => Moved::Moved,
            Some(f) if *f == intent.from => {
                self.seams
                    .branch
                    .move_to(branch, &intent.from, &intent.to)?
            }
            // Moved, then moved again before the landing was recorded: it
            // is in the branch's history all the same.
            Some(f) if self.seams.branch.contains(f, &intent.to)? => Moved::Moved,
            _ => Moved::Elsewhere(found.clone()),
        };
        let now = self.now();
        // A push the forge refused is held; the next is a minute on.
        if matches!(moved, Moved::Refused(_)) {
            if let Err(e) = self.seams.state.note_held_pushed(branch, &now) {
                warn!(
                    sluice.branch = branch,
                    "keeping when the held landing was pushed failed: {e:#}"
                );
            }
        }
        // The branch is covered by the landing's verdict only where that
        // verdict was judged under the gate the landed revision carries:
        // the revision it landed onto carries the same gate, and the
        // verdict's runs hold a result for every check on every system it
        // requires. A landing that changes the gate, or whose verdict lacks
        // one, leaves the branch covered by no verdict under the gate it now
        // carries (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).
        // A landing beside keeps the policy and runs nothing: the verdict it
        // names covered the revision it landed on.
        let same_gate = matches!(moved, Moved::Moved) && {
            let from = self.rules_in_force(branch, &intent.from)?;
            let landed = self.rules_in_force(branch, &intent.to)?;
            from == landed
                && (intent.beside || judged_under(&line.doc.candidates, &intent, landed.as_ref()))
        };
        match moved {
            Moved::Moved => {
                // Each branch that follows this one is owed a take of the
                // landing, listed from what the host holds and written in
                // the write that confirms the landing, so a round that
                // stops before writing the takes loses none
                // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
                let takers = self.following(branch, &intent.to)?;
                let confirmed = self.update(branch, |l| {
                    if l.doc.landing.as_ref() != Some(&intent) {
                        return Ok(false);
                    }
                    l.doc.landing = None;
                    for taker in &takers {
                        l.doc.owed_takes.retain(|o| o.branch != *taker);
                        l.doc.owed_takes.push(OwedTake {
                            branch: taker.clone(),
                            head: intent.to.clone(),
                        });
                    }
                    let mut heads = Vec::new();
                    for c in &intent.commits {
                        let s = l.sub_mut(c.id);
                        s.state = State::Landed;
                        s.landed_as = Some(c.commit.clone());
                        if intent.beside {
                            s.beside = Some(Beside::Landed);
                            heads.push(s.head.clone());
                        }
                        // Work landed beside carries the verdict that
                        // covered it, as its landing commit names it.
                        let covered_by = if intent.beside {
                            s.covered_by.clone()
                        } else {
                            None
                        };
                        let item = OutboxItem {
                            id: format!("{}:landed", c.id),
                            submission: c.id,
                            outcome: DecidedRecord::Landed {
                                landed_as: c.commit.clone(),
                                beside: intent.beside,
                                covered_by,
                            },
                        };
                        l.push_outcome(item);
                    }
                    l.log(
                        &now,
                        Event::Landed {
                            ids: intent.ids.clone(),
                            to: intent.to.clone(),
                            beside: intent.beside,
                        },
                    );
                    // Every candidate formed before a landing beside is the
                    // same candidate on the revision it made, carrying its
                    // work; its runs and verdict stand.
                    if intent.beside {
                        for c in &mut l.doc.candidates {
                            if c.on == intent.from {
                                c.on = intent.to.clone();
                                c.carries.extend(heads.iter().cloned());
                            }
                        }
                    }
                    // The candidates behind what landed hold exactly the tree
                    // they held: they now extend the new revision, with their
                    // runs, and the next round gives each a run of what the
                    // gate there requires that they lack
                    // ([`Sluice::open_lacking_runs`]). One that landed whole
                    // while under test, on a deeper candidate's verdict, has
                    // its place released.
                    let mut release = Vec::new();
                    l.doc.candidates.retain_mut(|c| {
                        if c.on == intent.from && c.submissions.starts_with(&intent.ids) {
                            c.submissions.drain(..intent.ids.len());
                            c.on = intent.to.clone();
                            if c.submissions.is_empty() {
                                release.extend(self.unclosed(c));
                                return false;
                            }
                        }
                        true
                    });
                    l.doc.release.extend(release);
                    l.doc.base = Some(intent.to.clone());
                    l.doc.verified = same_gate;
                    // The verdict that covers the revision landed, which
                    // each landing beside on it names; none where the gate
                    // changed, or the intent named none.
                    l.doc.covered_by = if same_gate {
                        intent.covering.clone()
                    } else {
                        None
                    };
                    // Every later read of the branch must contain it.
                    l.doc.landed = Some(intent.to.clone());
                    Ok(true)
                })?;
                span.record("sluice.outcome", "landed");
                // Then each take owed is written into its branch's records,
                // and the takes of each branch whose work landed here, which
                // this branch now holds, are withdrawn.
                if confirmed {
                    self.write_owed_takes(branch)?;
                    let landed: Vec<&crate::records::Submission> = intent
                        .ids
                        .iter()
                        .filter_map(|id| line.subs.get(id))
                        .collect();
                    self.withdraw_landed_takes(branch, &landed);
                }
                // The copy follows the landing; one left behind is recorded
                // beside it and never fails it.
                if confirmed {
                    match self.level_copy(branch, &intent.to) {
                        Ok(levelled) => self.record_copy(branch, &intent.to, &levelled)?,
                        Err(e) => tracing::warn!(
                            sluice.branch = branch,
                            "reading this host's copy after a landing failed: {e:#}"
                        ),
                    }
                }
                if confirmed {
                    for id in &intent.ids {
                        let waited = line
                            .subs
                            .get(id)
                            .and_then(|s| seconds_between(&s.submitted, &now));
                        info!(
                            monotonic_counter.sluice.landed = 1u64,
                            sluice.repository = self.peer.repository.as_str(),
                            sluice.branch = branch,
                        );
                        if let Some(secs) = waited {
                            info!(
                                histogram.sluice.submission.landed_after = secs,
                                sluice.repository = self.peer.repository.as_str(),
                                sluice.branch = branch,
                            );
                        }
                    }
                }
                Ok(())
            }
            // Refused again in the words it is held with: the refusal is
            // logged once for each of the forge's words, and only counted
            // on each of its submissions' land step (the design of
            // `sluice-traces-each-submission`, decision 6).
            Moved::Refused(words) if intent.refused.as_ref().is_some_and(|r| r.words == words) => {
                span.record("sluice.outcome", "forge_refused");
                self.update(branch, |l| {
                    if l.doc.landing.as_ref() != Some(&intent) {
                        return Ok(());
                    }
                    for id in &intent.ids {
                        l.sub_mut(*id)
                            .keep_way_back(QueueStep::Land, WayBack::RefusedPush, &now);
                    }
                    Ok(())
                })
            }
            Moved::Refused(words) => {
                // The forge refused the landing with the branch where it
                // expected it: held with the forge's words, its submissions
                // refused, logged once for each of its words, and pushed
                // again at the next round
                // (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
                span.record("sluice.outcome", "forge_refused");
                self.update(branch, |l| {
                    if l.doc.landing.as_ref() != Some(&intent) {
                        return Ok(());
                    }
                    if let Some(landing) = l.doc.landing.as_mut() {
                        landing.refused = Some(LandingRefused {
                            words: words.clone(),
                            at: now.clone(),
                        });
                    }
                    for id in &intent.ids {
                        let s = l.sub_mut(*id);
                        if s.state == State::Landing {
                            s.state = State::Refused;
                        }
                        s.keep_way_back(QueueStep::Land, WayBack::RefusedPush, &now);
                        // Its work is owed word of the hold, which decides
                        // no outcome.
                        let item = OutboxItem {
                            id: format!("{id}:refused"),
                            submission: *id,
                            outcome: DecidedRecord::Refused {
                                words: words.clone(),
                            },
                        };
                        l.push_outcome(item);
                    }
                    l.log(
                        &now,
                        Event::ForgeRefused {
                            ids: intent.ids.clone(),
                            words: words.clone(),
                        },
                    );
                    Ok(())
                })
            }
            Moved::Elsewhere(found) => {
                span.record("sluice.outcome", "refused");
                info!(
                    monotonic_counter.sluice.refused = 1u64,
                    sluice.repository = self.peer.repository.as_str(),
                    sluice.branch = branch
                );
                self.update(branch, |l| {
                    if l.doc.landing.as_ref() != Some(&intent) {
                        return Ok(());
                    }
                    l.doc.landing = None;
                    for id in &intent.ids {
                        let s = l.sub_mut(*id);
                        if matches!(s.state, State::Landing | State::Refused) {
                            s.state = State::Queued;
                            s.tested = None;
                            s.result = None;
                            s.covered_by = None;
                        }
                    }
                    l.log(
                        &now,
                        Event::Refused {
                            ids: intent.ids.clone(),
                            expected: intent.from.clone(),
                            found: found.clone(),
                        },
                    );
                    Ok(())
                })?;
                // A landing of takes alone was pushed with no ask: the
                // remote is asked once now, so the next round forms the
                // takes again on the branch as the ask brought it, and a
                // revision lacking the last landing holds the branch as any
                // read does
                // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
                if takes {
                    self.seams.branch.ask(branch)?;
                }
                Ok(())
            }
        }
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
        for item in line.doc.outbox.clone() {
            let sub = line.sub(item.submission)?.clone();
            self.deliver_outcome(branch, &item, &sub)?;
        }
        Ok(())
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
        let key = key.to_string();
        let reader = StoreReader::of(repository, &sub.from.worktree).to_string();
        let now = self.now();
        let recorded = (|| -> Result<Vec<weir_delivery::Numbered>> {
            let events = store.events()?;
            let notice = crate::notice(item.submission, branch, &item.outcome.to_decided());
            let span = self.peer.expire_after.as_secs();
            match weir_delivery::record(&events, &key, &notice, &[&reader], &now, span)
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
                deliveries.say(&format!(
                    "{repository}: {branch} #{}'s outcome {printed} is not yet recorded in {}, \
                     so its next round tries again: {e:#}",
                    item.submission,
                    store_name(&drive)
                ));
                return Ok(());
            }
        };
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
                Some(self.seams.driver.notify(&Notification {
                    id: item.id.clone(),
                    submission: item.submission,
                    branch: branch.into(),
                    to: sub.from.clone(),
                    decided: item.outcome.to_decided(),
                    report,
                })?)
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
        self.update(branch, |l| {
            let Some(n) = l.doc.outbox.iter().position(|o| o.id == item.id) else {
                return Ok(());
            };
            l.doc.outbox.remove(n);
            if let Some(Delivery::Undelivered { why }) = &delivery {
                l.log(
                    &now,
                    Event::Pending {
                        id: item.submission,
                        notification: item.id.clone(),
                        why: why.clone(),
                    },
                );
            }
            Ok(())
        })?;
        Ok(())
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
            // A start found done is not done again: the run is written
            // running from its own start, nothing is started, and the room
            // held for it goes back.
            if let Some(found) = self.seams.tests.found(&name)? {
                drop(held);
                self.write_running(branch, &c.id, i, &name, None, &found.run, &found.since)?;
                continue;
            }
            // A start before it failed, and left its checkout: nothing more
            // is started until a round has tried it
            // (`a-host-claims-no-run-while-a-place-it-left-stands`).
            if releases.left && !full {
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
                    match self.seams.tests.hold(kind, branch, &cost)? {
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
                    self.not_started(branch, &c, i, &name, &report, &failed, releases)?;
                    continue;
                }
            }
            // Once a start is refused at the bound, the host holds none of
            // the room this round counted on; each run decided behind it is
            // open again, its part given back, no place made for it.
            let given = given_checks(&c, &c.runs[i], &from.rules);
            if full {
                drop(held);
                self.reopen_made(branch, &c.id, i, &name, &given, releases)?;
                continue;
            }
            let part = match held {
                Some(part) => part,
                // A run a lead marked starting under the claim it gave this
                // pool's job holds its room at the job's start, as
                // `start_claimed` holds it.
                None => match self.seams.tests.hold(
                    kind,
                    branch,
                    &from
                        .rules
                        .cost_of(&given_checks(&c, &c.placed(i), &from.rules)),
                )? {
                    Some(part) => part,
                    None => {
                        self.reopen_made(branch, &c.id, i, &name, &given, releases)?;
                        full = true;
                        continue;
                    }
                },
            };
            full = self.start_run(branch, &from, &c, i, unmet, part, releases)? == Started::AtBound;
        }
        Ok(())
    }

    /// Run `i` of candidate `cand`, claimed into `place` and not started
    /// for want of room, ended with no outcome for `checks`
    /// ([`Sluice::reopen`]); the checkout a start made for it, where one
    /// was made, is released only once that end is written,
    /// [`Sluice::release_ended`].
    fn reopen_made(
        &self,
        branch: &str,
        cand: &str,
        i: usize,
        place: &str,
        checks: &[String],
        releases: &mut Releases,
    ) -> Result<()> {
        let made = self.seams.checkout.made()?.iter().any(|p| p == place);
        self.reopen(branch, cand, i, place, made, checks)?;
        if made {
            self.release_ended(branch, cand, i, place, releases)?;
        }
        Ok(())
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
        let given = given_checks(&c, &c.runs[i], &from.rules);
        let cost = from
            .rules
            .cost_of(&given_checks(&c, &c.placed(i), &from.rules));
        let kind = match c.asked() {
            true => RunKind::Asked,
            false => RunKind::Queue,
        };
        let Some(part) = self.seams.tests.hold(kind, branch, &cost)? else {
            let name = c.runs[i].place.clone().expect("a starting run has a place");
            self.reopen_made(branch, &c.id, i, &name, &given, &mut job)?;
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
    /// one that was given no check by name and handed over a report that
    /// names a task, of which nothing is signed: under the bound with no outcome, its follow-up holding them, and past it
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
    /// its report's `failed_by`, which says which tasks failed a check the
    /// run was given, and by which the end of an asked run is told: the time limit that ended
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
            .chain(failed_by.into_iter().flatten().map(|f| f.task.as_str()));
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
        let pool = start_failures::pool_of(claim);
        let unstarted = match read.start {
            JobStart::Failed(failed) => Some(StartFailed {
                step: failed.step.clone(),
                words: capped(&failed.words),
            }),
            JobStart::Unsaid | JobStart::Started => None,
        };
        let (ended, begun) = self.update(branch, |l| {
            let now = self.now();
            let held = l
                .runs()
                .find(|(_, _, r)| r.holder() == Some(claim) && r.state.held())
                .map(|(id, i, _)| (id.to_string(), i));
            let Some((cand, i)) = held else {
                return Ok((false, false));
            };
            let owner = l.owner(&cand).expect("the run's owner");
            let begun = match (&pool, &unstarted) {
                (Some(pool), Some(failed)) => note_unstarted(l, pool, &owner, i, failed, &now),
                (Some(pool), None) if read.start == JobStart::Started => {
                    let system = owner.runs[i].system.as_deref();
                    let standing = &mut l.doc.start_failures;
                    for line in start_failures::end(standing, pool, system, &now) {
                        l.log(&now, line);
                    }
                    false
                }
                _ => false,
            };
            let mut outcomes: BTreeMap<String, CheckOutcome> = signed
                .iter()
                .map(|s| {
                    let outcome = match () {
                        _ if s.replayed => CheckOutcome::Unproven,
                        _ if s.outcome == Outcome::Pass => CheckOutcome::Passed,
                        _ => CheckOutcome::Failed,
                    };
                    (s.check.clone(), outcome)
                })
                .collect();
            for n in &left {
                outcomes
                    .entry(n.task.clone())
                    .or_insert_with(|| CheckOutcome::None {
                        why: n.reason.clone(),
                    });
            }
            let asked = l.doc.asked.iter().find(|a| a.id == cand);
            let timed_out =
                asked.is_some_and(|a| read.fill(a, &given, &of_asked, &mut outcomes, why));
            // A tag given is read by the checks it names, as a run's own
            // report is read (outcomes_of), each check it names that the
            // job left out undecided beside it; a check given that the job
            // signed nothing of has no outcome.
            let mut none: Vec<NotRun> = Vec::new();
            for check in &given {
                outcomes.entry(check.clone()).or_insert_with(|| {
                    match check.starts_with('#') && !signed.is_empty() {
                        true => CheckOutcome::Passed,
                        false => {
                            none.push(NotRun {
                                task: check.clone(),
                                reason: why.into(),
                                key: None,
                            });
                            CheckOutcome::None { why: why.into() }
                        }
                    }
                });
            }
            // Where nothing says what a run given no check by name came to,
            // it is every check of the run that has no outcome, but for one
            // whose report passed with no task planned.
            let nothing = outcomes.is_empty() && unsigned != Unsigned::PlannedNone;
            if nothing {
                none = lost(&given, why);
                outcomes = with_none(&none, &now).outcomes;
            }
            let x = l.owner_mut(&cand).expect("the run's owner");
            x.runs[i].place = None;
            // A lost run's checks count toward the runs in a row, and past
            // the bound read failed with why, on the run's system. So does
            // such a run that handed over its report: it started, and left
            // no outcome.
            let asked_run = owner.asked();
            let reported = asked_run && read.report.is_some();
            if reported {
                none = unjudged_in(&outcomes);
            }
            let started = reported || (nothing && read.report.is_some());
            if (unsigned == Unsigned::Lost || started) && !none.is_empty() {
                let c = owner;
                let system = c.runs[i].system.clone();
                // An asked run's checks are each read alone.
                let judged = !c.asked() && outcomes.values().any(|o| *o == CheckOutcome::Failed);
                if let Some(named) =
                    read_not_run(l, &c, i, &none, judged, system.as_deref(), claim, &now)
                {
                    for n in &named {
                        outcomes.insert(n.task.clone(), CheckOutcome::Failed);
                    }
                    add_failed(l, &cand, i, named);
                }
            }
            let undecided = outcomes
                .values()
                .any(|o| matches!(o, CheckOutcome::None { .. }));
            // A check failed by a task it depends on is named with that task.
            for f in &of_asked {
                let failed = |t: &&String| outcomes.get(*t) == Some(&CheckOutcome::Failed);
                let by: Vec<String> = f.by.iter().filter(failed).cloned().collect();
                let system = l.owner(&cand).and_then(|c| c.runs[i].system.clone());
                let named = |task: &String, failed_by| FailedTask {
                    task: task.clone(),
                    hash: String::new(),
                    log: None,
                    flaky: None,
                    system: system.clone(),
                    not_run: None,
                    failed_by,
                    unsigned: None,
                    unsigned_pass: None,
                    settings: Vec::new(),
                };
                let mut all: Vec<FailedTask> = by.iter().map(|t| named(t, Vec::new())).collect();
                if !by.is_empty() {
                    all.push(named(&f.task, by));
                    add_failed(l, &cand, i, all);
                }
            }
            let failed = outcomes.values().any(|o| *o == CheckOutcome::Failed);
            if let Some(at) = read.at.filter(|_| asked_run && failed) {
                let system = l.owner(&cand).and_then(|c| c.runs[i].system.clone());
                let log = Some(at.to_string());
                l.add_run_log(&cand, i, RunLog { system, log });
            }
            let ended = Ended {
                at: now.clone(),
                outcomes,
                timed_out,
                why: undecided.then(|| why.to_string()),
                untaken: false,
                never_cached: read.report.map(reported_never_cached).unwrap_or_default(),
                settings: match &unsigned {
                    Unsigned::Settings(refused) => refused.clone(),
                    Unsigned::Lost | Unsigned::Uncounted | Unsigned::PlannedNone => Vec::new(),
                },
            };
            end_run(l, &cand, i, ended, &now);
            Ok((true, begun))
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
    /// Nothing is written: a head's run is no combination's, and its keys
    /// count by key alone once signed
    /// (`a-pull-requests-head-run-counts-by-its-key`). A checkout that
    /// cannot be made is [`Started::Unmade`], and a start that fails, or
    /// a gate that has no check for `pool` on `system`,
    /// [`Started::NotRun`], and keeps no fault of the pool's.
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
            let why = format!("no required check of {branch} may run in the pool {pool}{on}");
            let failed = StartFailed {
                step: StartFailed::START.into(),
                words: why.clone(),
            };
            return Ok(Started::NotRun { why, failed });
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
            beyond: Vec::new(),
            limit: rules.timeout,
            limits: policy.limits.clone(),
            tests: policy.tests.clone(),
            command: None,
            replay: true,
            listing: None,
            system: system.map(str::to_string),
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
            self.not_started(branch, c, i, &name, &report, &failed, releases)?;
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
                self.refused_run(branch, c, i, &name, &why, releases)?;
                return Ok(Started::Refused(why));
            }
            // A remote that could not answer says nothing of the run; the
            // round is refused as any such read.
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                let why = could_not_start(&e);
                let report = unstarted(&checks, kind, why.clone());
                self.unmade(branch, c, i, &name, &report, releases)?;
                return Ok(Started::Unmade(why));
            }
        };
        let started = self.seams.tests.start(
            &RunRequest {
                place,
                revision: c.revision.clone(),
                required: checks.clone(),
                since,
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
                self.write_running(branch, &c.id, i, &name, claim, &run, &since)?;
                return Ok(Started::Running(run));
            }
            // Refused before anything of it ran: no run, no outcome, its
            // end written before its checkout is released.
            Err(e) if e.downcast_ref::<AtBound>().is_some() => {
                self.reopen_made(branch, &c.id, i, &name, &checks, releases)?;
                return Ok(Started::AtBound);
            }
            // A remote that could not answer says nothing of the run; the
            // round is refused as any such read.
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => e,
        };
        if let (Some(settings), Some(refused)) = (&settings, sluice_seams::settings_refused(&e)) {
            let why = settings.refusals(refused);
            self.refused_run(branch, c, i, &name, &why, releases)?;
            return Ok(Started::Refused(why));
        }
        let why = could_not_start(&e);
        let report = unstarted(&checks, kind, why.clone());
        let failed = failed_step(&e);
        self.not_started(branch, c, i, &name, &report, &failed, releases)?;
        Ok(Started::NotRun { why, failed })
    }

    /// Run `i` of candidate `cand`, claimed into `place`, written running
    /// under `run` from its own start `since`; nothing where it is no
    /// longer claimed into that place under `claim`, a pool's job's, or
    /// this instance's own where it is `None`.
    #[allow(clippy::too_many_arguments)]
    fn write_running(
        &self,
        branch: &str,
        cand: &str,
        i: usize,
        place: &str,
        claim: Option<&str>,
        run: &RunHandle,
        since: &str,
    ) -> Result<()> {
        self.update(branch, |l| {
            let now = self.now();
            let Some(x) = l.owner_mut(cand) else {
                return Ok(());
            };
            let combination = x.revision.clone();
            let Some(xr) = x.runs.get_mut(i) else {
                return Ok(());
            };
            // Only under the claim the act is made under.
            let held = match claim {
                Some(c) => xr.holder() == Some(c),
                None => self.mine(xr),
            };
            if xr.state != RunState::Claimed || xr.place.as_deref() != Some(place) || !held {
                return Ok(());
            }
            xr.state = RunState::Running;
            xr.run = Some(run.clone());
            xr.running = Some(since.to_string());
            let system = xr.system.clone();
            l.log(
                &now,
                Event::Running {
                    combination,
                    system,
                    run: i,
                },
            );
            // A run started here ends this host's failure to start one
            // (`a-run-whose-gate-never-started-blames-no-one`).
            let standing = &mut l.doc.start_failures;
            for line in start_failures::end(standing, &self.peer.name, None, &now) {
                l.log(&now, line);
            }
            Ok(())
        })
    }

    /// Run `i` of candidate `cand`, ended with its checkout `place`
    /// released, written closed and logged; nothing where it is not ended
    /// so. Its checkout leaves the branch's places to release.
    fn write_closed(&self, branch: &str, cand: &str, i: usize, place: Option<&str>) -> Result<()> {
        self.update(branch, |l| {
            let now = self.now();
            self.close(l, cand, i, place, &now);
            Ok(())
        })
    }

    /// [`Sluice::write_closed`]'s change of `l`, at `now`.
    fn close(&self, l: &mut Line, cand: &str, i: usize, place: Option<&str>, now: &str) {
        let Some(x) = l.owner_mut(cand) else {
            return;
        };
        let combination = x.revision.clone();
        let Some(xr) = x.runs.get_mut(i) else {
            return;
        };
        // Only under this host's own claim.
        if xr.state != RunState::Ended || xr.place.as_deref() != place || !self.mine(xr) {
            return;
        }
        xr.state = RunState::Closed;
        xr.closed = Some(now.to_string());
        let system = xr.system.clone();
        if let Some(p) = place {
            l.doc.release.retain(|q| q != p);
        }
        l.log(
            now,
            Event::Closed {
                combination,
                system,
                run: i,
            },
        );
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
        c: &RunOwner,
        i: usize,
        place: &str,
        report: &RunReport,
        failed: &StartFailed,
        releases: &mut Releases,
    ) -> Result<()> {
        let made = self.seams.checkout.made()?.iter().any(|p| p == place);
        let host = &self.peer.name;
        let begun = self.update(branch, |l| {
            let now = self.now();
            let Some(xr) = l.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i)) else {
                return Ok(false);
            };
            if xr.state != RunState::Claimed || xr.place.as_deref() != Some(place) {
                return Ok(false);
            }
            // A checkout made stays the run's until its release, after this
            // end; with none made, the run closes as it ends.
            if !made {
                xr.place = None;
            }
            xr.lost = Some(LostRun {
                host: host.clone(),
                system: xr.system.clone(),
                not_run: report.not_run.clone(),
            });
            l.log(
                &now,
                Event::Lost {
                    combination: c.revision.clone(),
                    not_run: report.not_run.clone(),
                },
            );
            let owner = l.owner(&c.id).expect("the run's owner");
            let begun = note_unstarted(l, host, &owner, i, failed, &now);
            // Ended with no outcome, counting toward nothing, its follow-up
            // holding its checks.
            end_run(l, &c.id, i, with_none(&report.not_run, &now), &now);
            Ok(begun)
        })?;
        if begun {
            warn_unstarted(branch, host, failed);
        }
        if made {
            self.release_ended(branch, &c.id, i, place, releases)?;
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
    fn unmade(
        &self,
        branch: &str,
        c: &RunOwner,
        i: usize,
        place: &str,
        report: &RunReport,
        releases: &mut Releases,
    ) -> Result<()> {
        let made = self.seams.checkout.made()?.iter().any(|p| p == place);
        self.update(branch, |l| {
            let now = self.now();
            let Some(xr) = l.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i)) else {
                return Ok(());
            };
            if xr.state != RunState::Claimed || xr.place.as_deref() != Some(place) {
                return Ok(());
            }
            // A checkout made stays the run's until its release, after this
            // end; with none made, the run closes as it ends.
            if !made {
                xr.place = None;
            }
            xr.lost = Some(LostRun {
                host: self.peer.name.clone(),
                system: xr.system.clone(),
                not_run: report.not_run.clone(),
            });
            l.log(
                &now,
                Event::Lost {
                    combination: c.revision.clone(),
                    not_run: report.not_run.clone(),
                },
            );
            // Ended with no outcome, counting toward nothing, its follow-up
            // holding its checks.
            end_run(l, &c.id, i, with_none(&report.not_run, &now), &now);
            Ok(())
        })?;
        if made {
            self.release_ended(branch, &c.id, i, place, releases)?;
        }
        Ok(())
    }

    /// Run `i` of candidate `cand`, claimed into `place` and not started for
    /// want of room, ends with no outcome for each of `checks`, counting
    /// toward nothing, and its follow-up, open to any host with room, holds
    /// them; `made` when its checkout was made, which stays the run's until
    /// its release after this end, and otherwise it is closed in the
    /// same write.
    fn reopen(
        &self,
        branch: &str,
        cand: &str,
        i: usize,
        place: &str,
        made: bool,
        checks: &[String],
    ) -> Result<()> {
        self.update(branch, |l| {
            let now = self.now();
            let Some(r) = l.owner_mut(cand).and_then(|c| c.runs.get_mut(i)) else {
                return Ok(());
            };
            if r.state != RunState::Claimed || r.place.as_deref() != Some(place) {
                return Ok(());
            }
            if !made {
                r.place = None;
            }
            end_run(l, cand, i, with_none(&lost(checks, AT_BOUND), &now), &now);
            Ok(())
        })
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
    /// Where the round's release step has run, in `releases`, and this
    /// decision leaves a checkout for the next, it claims no run for this
    /// host (`a-host-claims-no-run-while-a-place-it-left-stands@f8be9df479a4`).
    fn decide(&self, branch: &str, asks: &mut Asks, releases: &Releases) -> Result<Decided> {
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
        let awaiting = match read.as_ref().map(|tip| self.rules_in_force(branch, tip)) {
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
        self.drop_withdrawn(&mut line, &awaiting)?;
        if let Some(landing) = &line.doc.landing {
            if landing.refused.is_none() {
                bail!("{branch} has a landing left unfinished");
            }
            // While the forge's refusal of the branch's landing stands,
            // nothing is formed, started or landed on the branch, and the
            // submissions behind the landing wait.
            let held: BTreeSet<u64> = landing.ids.iter().copied().collect();
            let mut changed = false;
            for s in line.subs.values_mut() {
                if !s.state.is_out() && !held.contains(&s.id) && s.state != State::Waiting {
                    s.state = State::Waiting;
                    changed = true;
                }
            }
            if !changed {
                return Ok(Decided::Refused);
            }
            return Ok(match self.write(&line)? {
                Written::Written(_) => Decided::Refused,
                Written::Refused => Decided::Contended,
            });
        }
        let Some(tip) = read else {
            bail!("{branch} does not exist");
        };
        // Records written before the revision a read must contain take the
        // log's last landing, or `base` when `base` lacks it: a branch
        // removed and made again, whose log holds the removed one's
        // landings, which bind no reading of it.
        if line.doc.landed.is_none() {
            line.doc.landed = match (line.last_landed()?, &line.doc.base) {
                (Some(last), Some(base)) if !self.seams.branch.contains(base, &last)? => {
                    Some(base.clone())
                }
                (last, _) => last,
            };
        }
        // A read lacking the landing the branch must contain is a branch
        // whose reading and records disagree
        // (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).
        // Nothing is polled, formed, started or landed, and `base` stays the
        // revision last formed on, so a landing put back keeps
        // every candidate.
        if let Some(lacks) = line.doc.landed.clone() {
            if tip != lacks && !self.seams.branch.contains(&tip, &lacks)? {
                let hold = line.doc.held.as_ref();
                if hold.is_none_or(|h| h.read != tip || h.lacks != lacks) {
                    line.log(
                        &now,
                        Event::Held {
                            read: tip.clone(),
                            lacks: lacks.clone(),
                        },
                    );
                    line.doc.held = Some(BranchHold {
                        read: tip,
                        lacks,
                        since: now,
                    });
                }
                return Ok(match self.write(&line)? {
                    Written::Written(_) => Decided::Held,
                    Written::Refused => Decided::Contended,
                });
            }
        }
        line.doc.held = None;
        // The copy follows the landing this read holds, recorded in this
        // round's write when it is left behind.
        if let Some(landed) = line.doc.landed.clone() {
            let levelled = self.level_copy(branch, &landed)?;
            self.note_copy(&mut line, &landed, &levelled, &now);
        }
        if line.doc.base.as_ref() != Some(&tip) {
            // Moved by something other than this branch's landing, or never
            // read: every candidate is formed again on it.
            if let Some(old) = line.doc.base.clone() {
                line.log(
                    &now,
                    Event::Moved {
                        from: old,
                        to: tip.clone(),
                    },
                );
            }
            line.doc.base = Some(tip.clone());
            line.doc.verified = false;
            // Nor is a verdict that covers it named.
            line.doc.covered_by = None;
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
        self.weigh_key_hold(&mut line, &rules, &tip, &now)?;
        self.weigh_gate_hold(&mut line, &tip, &now)?;
        // The home the rules at the head name, weighed against the one the
        // queue is open in.
        let moving = self.weigh_home(&mut line, &crate::home::named(&rules), &tip, &now);
        let home = self.home_system(&tip)?;
        let listed = self.key_listed(branch, &tip, &rules)?;
        let unmet = Unmet::of(self.policy_at(&tip)?.map(|p| p.limits).unwrap_or_default());
        // The room held for each run marked starting, from this count to
        // its start; given back where the write fails.
        let mut parts = Parts::new();
        // A new branch starts at its widest window.
        if line.doc.window == 0 {
            line.doc.window = rules.parallel;
        }
        line.doc.window = line.doc.window.clamp(1, rules.parallel);
        // A moving home with no combination under test or judged, and no
        // landing unsettled, is carried under this round's lock: the round's
        // decisions written first, then every live submission carried to
        // the home the move names, logged `carried` there, and the old home
        // closed with its pointer
        // (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`).
        // The round ends there; the next forms in the new home.
        if moving && !line.doc.candidates.iter().any(|c| c.state.pins()) {
            if let Written::Refused = self.write(&line)? {
                return Ok(Decided::Contended);
            }
            self.seams.state.carry(branch)?;
            return Ok(Decided::Written(unmet, Parts::new()));
        }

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
            self.seams.state.unpublish_head(branch, head)?;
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
        // Nothing lands beside a queue whose move is written, which waits
        // for no landing but its chain's.
        // What the host's log says of a hold this round first tells of.
        let mut hold_said = None;
        let beside = !moving
            && info_span!("sluice.beside").in_scope(|| {
                self.choose_beside(&mut line, &rules, &tip, &awaiting, &waiting_takes, &now)
            })?;
        if !beside {
            let arranged = |line: &mut Line| loop {
                let (chain, removed, unformed) =
                    self.arrange(line, &rules, moving, &awaiting, takes_wait, &now)?;
                if !removed {
                    break anyhow::Ok((chain, unformed));
                }
            };
            let (mut chain, mut unformed) = arranged(&mut line)?;
            // A pass read unsigned is read failed: its entry is blamed and
            // the chain formed again without it, in this round.
            // So is a candidate whose tree fails the settings check, read
            // here before any run of it opens.
            let mut waits = BTreeSet::new();
            let chose = loop {
                match self.choose_landing(&mut line, &rules, &chain, &now)? {
                    Chose::Unsigned => (chain, unformed) = arranged(&mut line)?,
                    Chose::Nothing => {
                        let open = to_open(&line, &rules, &chain);
                        if !self.read_opening(&mut line, &rules, &open, &mut waits, &now)? {
                            break Chose::Nothing;
                        }
                        (chain, unformed) = arranged(&mut line)?;
                    }
                    Chose::Landing => break Chose::Landing,
                }
            };
            if chose == Chose::Nothing {
                let barred = releases.ran && self.untried(&line, releases)?;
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
                self.note_declined(&mut line, &rules, home.as_deref(), listed, &unmet, &now);
            }
            derive_states(&mut line, &chain, moving, &unformed);
            hold_said = tell_of_hold(&mut line, &self.peer.repository);
        }
        // A combination under test with a run still open is pushed once
        // another host that may take it shows a sign of life, before the
        // write that keeps the run open to its claim.
        for c in line.doc.candidates.iter().filter(|c| c.state.under_test()) {
            self.offer(branch, &c.id, &c.revision, &c.runs, &rules, &now)?;
        }
        self.keep_tasks(&line)?;
        self.keep_lead(&mut line, &now);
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
            if let Err(e) = self.seams.branch.ask(branch) {
                self.keep_lead_alone(branch, &now);
                return Err(e);
            }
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
                gauge.sluice.window = line.doc.window as u64,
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

    /// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
    /// the branch's hold on a key, weighed against its revision `tip`. It
    /// ends where no entry it holds is left in the queue, or where `tip`
    /// changes the held check's inputs from the revision the hold was read
    /// on, by the check's affected reading; a reading that fails ends it,
    /// its entries formed again and read afresh. Its end is logged once.
    fn weigh_key_hold(&self, line: &mut Line, rules: &Rules, tip: &Rev, now: &str) -> Result<()> {
        let live: BTreeSet<u64> = line
            .subs
            .values()
            .filter(|s| !s.state.is_out())
            .map(|s| s.id)
            .collect();
        let Some(h) = line.doc.key_held.as_mut() else {
            return Ok(());
        };
        h.ids.retain(|id| live.contains(id));
        let ended = if h.ids.is_empty() {
            Some(None)
        } else if h.at != *tip {
            let changes = match self.policy_at(tip)? {
                Some(policy) => self.seams.tests.reads(&Reading {
                    required: rules.require.clone(),
                    tests: policy.tests,
                    pairs: vec![(h.at.clone(), tip.clone())],
                    listing: None,
                }),
                None => Err(anyhow!("{tip} holds no policy")),
            };
            let changed = match changes {
                Ok(reads) => reads.first().is_none_or(|r| match r {
                    sluice_seams::Reads::Every => true,
                    sluice_seams::Reads::Checks(c) => c.contains(&h.check),
                }),
                Err(e) => {
                    warn!(
                        sluice.branch = %line.branch,
                        "the affected reading failed; the hold on {} ends: {e:#}",
                        h.check
                    );
                    true
                }
            };
            changed.then(|| Some(tip.clone()))
        } else {
            None
        };
        if let Some(revision) = ended {
            let h = line.doc.key_held.take().expect("a hold weighed");
            line.log(
                now,
                Event::KeyHoldEnded {
                    check: h.check,
                    revision,
                },
            );
        }
        Ok(())
    }

    /// In a round that keeps the queue's open home, the home the rules at
    /// the head `tip` name, `named`, against it. Where they differ, the
    /// move is written in the home, logged `moving`; a head naming the open
    /// home again ends a move written, logged `stayed`; one naming a third
    /// home writes the move there instead. Whether the queue's move stands
    /// written after it. Records with no home yet have the one their first
    /// write writes, and move nothing.
    fn weigh_home(&self, line: &mut Line, named: &str, tip: &Rev, now: &str) -> bool {
        let Some(home) = line.home.as_mut() else {
            return false;
        };
        let event = match home.state {
            HomeState::Closed => return false,
            HomeState::Open if home.at == named => return false,
            HomeState::Moving if home.at == named => {
                home.state = HomeState::Open;
                home.moving = None;
                Event::Stayed {
                    at: Some(tip.clone()),
                }
            }
            HomeState::Moving if home.moving_to() == Some(named) => return true,
            HomeState::Open | HomeState::Moving => {
                home.state = HomeState::Moving;
                home.moving = Some(Moving {
                    to: named.to_string(),
                    chosen_at: Some(tip.clone()),
                    since: now.to_string(),
                });
                Event::Moving {
                    to: named.to_string(),
                    at: Some(tip.clone()),
                }
            }
        };
        let moving = matches!(event, Event::Moving { .. });
        line.log(now, event);
        moving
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
        let unformed: Vec<(u64, Rev)> = line
            .subs
            .values()
            .filter(|s| !s.state.is_out() && s.state != State::Landing)
            .filter(|s| {
                !line
                    .doc
                    .candidates
                    .iter()
                    .any(|c| c.on == *base && c.submissions.contains(&s.id))
            })
            .map(|s| (s.id, s.head.clone()))
            .collect();
        let mut found: BTreeMap<Rev, Vec<u64>> = BTreeMap::new();
        for (id, head) in unformed {
            if let Some(to) = self.seams.branch.landed_by(base, &head)? {
                found.entry(to).or_default().push(id);
            }
        }
        for (to, ids) in found {
            for &id in &ids {
                let s = line.sub_mut(id);
                s.state = State::Landed;
                s.landed_as = Some(to.clone());
                s.landed_elsewhere = true;
                s.held = None;
                line.push_outcome(OutboxItem {
                    id: format!("{id}:landed"),
                    submission: id,
                    outcome: DecidedRecord::Landed {
                        landed_as: to.clone(),
                        beside: false,
                        covered_by: None,
                    },
                });
            }
            line.log(now, Event::FoundLanded { ids, to });
        }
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
    fn drop_withdrawn(&self, line: &mut Line, awaiting: &BTreeSet<u64>) -> Result<()> {
        // A landing the forge refused goes once one of its submissions has
        // left the queue.
        line.drop_left_landing();
        let subs = &line.subs;
        let obsolete: BTreeSet<String> = line
            .doc
            .candidates
            .iter()
            .filter(|c| c.state.under_test())
            .filter(|c| {
                c.submissions.iter().any(|id| {
                    awaiting.contains(id)
                        || subs.get(id).is_some_and(|s| s.state == State::Withdrawn)
                })
            })
            .map(|c| c.id.clone())
            .collect();
        if obsolete.is_empty() {
            return Ok(());
        }
        // Only the places its runs still hold: a closed run's place was
        // released as the run closed, and listing it again releases it
        // again, a write for each run the combination ever had.
        let mut release = Vec::new();
        line.doc.candidates.retain(|c| {
            let keep = !obsolete.contains(&c.id);
            if !keep {
                release.extend(self.unclosed(c));
            }
            keep
        });
        for id in &obsolete {
            self.seams.state.unpublish_candidate(&line.branch, id)?;
        }
        line.doc.release.extend(release);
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
            let runs: Vec<&RunHandle> = c
                .runs
                .iter()
                .filter(|r| r.state == RunState::Running && self.mine(r))
                .filter_map(|r| r.run.as_ref())
                .collect();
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
        let waits = self.open_lacking_runs(line, rules, home, now)?;
        let testing: Vec<RunOwner> = line.owners_at_work(false).collect();
        for c in testing {
            self.poll_runs(line, &c, rules, limits, &pools, home, lapses, now)?;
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
            let mut ending = BTreeSet::new();
            let mut marked = Vec::new();
            for (n, r) in x.runs.iter().enumerate() {
                if r.state != RunState::Open {
                    continue;
                }
                let takeable = self.takeable(&x, r, home, rules, listed, unmet, &may_take, now)?;
                if r.no_executor == takeable {
                    marked.push((n, !takeable));
                }
                let opened = r.opened.as_deref().or(x.opened.as_deref());
                let over = rules.timeout.is_some_and(|limit| {
                    opened
                        .and_then(|o| seconds_between(o, now))
                        .is_some_and(|s| s >= limit.as_secs_f64())
                });
                if over && !takeable {
                    ending.insert(n);
                }
            }
            if !marked.is_empty() {
                let x = line.candidate_mut(&c.id).expect("polled candidate");
                for (n, none) in marked {
                    x.runs[n].no_executor = none;
                }
            }
            {
                if !ending.is_empty() {
                    let mut closing = Vec::new();
                    let x = line.candidate_mut(&c.id).expect("polled candidate");
                    for (n, r) in x.runs.iter_mut().enumerate() {
                        if ending.contains(&n) {
                            let checks = given_checks(&c, r, rules);
                            let why = match r.declined.is_empty() {
                                false => waited_for(&r.declined),
                                true => NO_LIVE_HOST.to_string(),
                            };
                            r.state = RunState::Closed;
                            r.ended = Some(Ended {
                                untaken: true,
                                never_cached: Vec::new(),
                                ..with_none(&lost(&checks, &why), now)
                            });
                            r.closed = Some(now.to_string());
                            closing.push((r.system.clone(), n, why, r.ended.clone()));
                        }
                    }
                    // Ended and closed in one write, having made
                    // no checkout.
                    for (system, n, why, ended) in closing {
                        // A run that decided nothing counts on each
                        // submission it held.
                        if let Some(ended) = &ended {
                            line.count_no_outcome(&c.id, ended);
                        }
                        for event in [
                            Event::Ended {
                                combination: c.revision.clone(),
                                system: system.clone(),
                                run: n,
                                why: Some(why),
                            },
                            Event::Closed {
                                combination: c.revision.clone(),
                                system,
                                run: n,
                            },
                        ] {
                            line.log(now, event);
                        }
                    }
                }
            }
            let read = self.confirm_refusals(line, &c.id, rules, now)?;
            if read && !waits.contains(&c.id) {
                self.judge(line, &c.id, rules, now)?;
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
        // The checks each run read below lacks a file for.
        let mut lacking = Vec::new();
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
                    if let Some(since) =
                        self.job_started(branch, &host, pools, rules.remote.as_deref())?
                    {
                        let x = line.owner_mut(&c.id).expect("a polled run's owner");
                        let xr = &mut x.runs[i];
                        xr.state = RunState::Running;
                        // How long the pool took from its dispatch to
                        // the start, kept for its usual start.
                        let waited = xr
                            .claim
                            .as_ref()
                            .and_then(|k| k.dispatched.as_deref())
                            .and_then(|at| seconds_between(at, &since));
                        xr.running = Some(since);
                        let system = xr.system.clone();
                        if let (Some(pool), Some(waited)) = (pool_of(&host), waited) {
                            line.doc
                                .note_pool_start(pool, waited.max(0.0).round() as u64);
                        }
                        line.log(
                            now,
                            Event::Running {
                                combination: c.revision.clone(),
                                system,
                                run: i,
                            },
                        );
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
                if let Some(why) = lapse {
                    line.log(
                        now,
                        Event::Lapsed {
                            combination: c.revision.clone(),
                            host: host.clone(),
                        },
                    );
                    let none = lost(&given_checks(c, r, rules), &why);
                    line.owner_mut(&c.id).expect("a polled run's owner").runs[i].place = None;
                    // The lapse counts toward the runs in a row, its
                    // follow-up holding its checks under the bound and
                    // past it each named with why.
                    // What it printed is on the host that held it:
                    // nothing of it is kept here.
                    let system = r.system.as_deref().or(home);
                    let (ended, named) = lapsed_end(line, c, i, &none, system, &host, now);
                    add_failed(line, &c.id, i, named.unwrap_or_default());
                    end_run(line, &c.id, i, ended, now);
                }
                continue;
            }
            // A report is read only for a running run under this host's
            // own claim, through the handle its running wrote.
            if r.state != RunState::Running {
                continue;
            }
            let Some(run) = r.run.clone() else {
                continue;
            };
            match self.seams.tests.progress(&run)? {
                Progress::Running => {}
                Progress::Lost => {
                    // No outcome: the run ends with none for its checks,
                    // its checkout released after, and its follow-up
                    // runs them again; it counts toward the runs in a
                    // row, past whose bound each check is named
                    // with why.
                    line.log(
                        now,
                        Event::Lost {
                            combination: c.revision.clone(),
                            not_run: Vec::new(),
                        },
                    );
                    let system = r.system.as_deref().or(home);
                    let none = lost(&given_checks(c, r, rules), LOST);
                    let host = self.peer.name.clone();
                    let (ended, named) = lapsed_end(line, c, i, &none, system, &host, now);
                    // Read failed past the bound, it keeps what it
                    // printed until it stopped, while its place is
                    // still on it; under the bound it keeps nothing.
                    if let Some(mut named) = named {
                        self.keep_output(line, c, i, &run, system, &mut named, None)?;
                        add_failed(line, &c.id, i, named);
                    }
                    end_run(line, &c.id, i, ended, now);
                }
                Progress::Finished(report) => {
                    let report = self.after_run(&run, limits, report)?;
                    let base = line.doc.base.as_ref();
                    let report = self.of_given(base, c, i, rules, report)?;
                    let lacks = self.finish_run(line, c, i, &run, report, rules, home, now)?;
                    lacking.push((i, lacks));
                }
            }
        }
        hold_on_lacking(line, &c.id, &lacking, now);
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
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<BTreeSet<String>> {
        let mut waits = BTreeSet::new();
        let Some(base) = line.doc.base.clone() else {
            return Ok(waits);
        };
        let lacking: Vec<String> = line
            .doc
            .candidates
            .iter()
            .filter(|c| c.on == base)
            .filter(|c| c.state.under_test() || c.state == CandidateState::Passed)
            .filter(|c| {
                c.submissions
                    .iter()
                    .all(|id| line.subs.get(id).is_some_and(|s| !s.state.is_out()))
            })
            .filter(|c| !lacking_runs(c, rules, home).is_empty())
            .map(|c| c.id.clone())
            .collect();
        for id in lacking {
            match self.read_lacking(line, &id, rules, home, now)? {
                Some(true) => {}
                Some(false) => continue,
                None => {
                    waits.insert(id);
                    continue;
                }
            }
            let x = line.candidate_mut(&id).expect("a lacking candidate");
            x.state = CandidateState::Testing;
            x.passed_at = None;
            let first = x.runs.len();
            let runs = lacking_runs(x, rules, home);
            x.runs.extend(runs.into_iter().map(|r| SystemRun {
                opened: Some(now.to_string()),
                ..r
            }));
            let x = x.clone();
            for (n, r) in x.runs.iter().enumerate().skip(first) {
                line.log(
                    now,
                    Event::Opened {
                        combination: x.revision.clone(),
                        system: r.system.clone(),
                        run: n,
                    },
                );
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
                }),
        );
        Ok(report)
    }

    /// What run `run` of `c`, read failed, printed, kept while its place
    /// still holds it
    /// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`):
    /// the run's own output and what each of `failed` that failed on its
    /// own printed of its own, under the candidate's id, with `-<system>`
    /// where it has more than one run, or `-<run>` for an asked one, whose
    /// revision may be asked of again. Each such task's `log` names its own
    /// kept file, or else the kept run's output; a check failed by a task
    /// it depends on never ran, and printed nothing of its own. The run's
    /// [`RunLog`] goes on the candidate, with no `log` where its output was
    /// gone before it was read. Telemetry's `OUTPUT` event is one per task
    /// asked, with what it printed, its own or else the run's; the kept
    /// copy is the record.
    fn keep_output(
        &self,
        line: &mut Line,
        c: &RunOwner,
        i: usize,
        run: &RunHandle,
        system: Option<&str>,
        failed: &mut [FailedTask],
        report: Option<&RunReport>,
    ) -> Result<()> {
        let tasks: Vec<String> = failed
            .iter()
            .filter(|f| f.failed_by.is_empty())
            .map(|f| f.task.clone())
            .collect();
        let logs = self.seams.tests.logs(run, &tasks)?;
        let key = match system {
            _ if c.asked() => format!("{}-{i}", c.id),
            Some(s) if c.runs.len() > 1 => format!("{}-{s}", c.id),
            _ => c.id.clone(),
        };
        let kept = self.seams.state.keep_logs(&line.branch, &key, &logs)?;
        let own = |logs: &RunLogs, task: &str| -> Option<String> {
            logs.tasks
                .iter()
                .find(|l| l.task == task)
                .map(|l| l.text.clone())
                .or_else(|| logs.run.clone())
        };
        for f in failed.iter_mut().filter(|f| f.failed_by.is_empty()) {
            f.log = own(&kept, &f.task);
        }
        // The output, for telemetry to send as its level says.
        for task in &tasks {
            let text = own(&logs, task).unwrap_or_default();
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
                sluice.kept = own(&kept, task).unwrap_or_default().as_str(),
                sluice.bytes = text.len() as u64,
                sluice.replayed = replayed,
                "{}",
                text
            );
        }
        line.add_run_log(
            &c.id,
            i,
            RunLog {
                system: system.map(str::to_string),
                log: kept.run,
            },
        );
        Ok(())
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

    /// The combination's one commit to the list after its verdict, on a
    /// branch whose policy has a `[quarantine]` table, built through
    /// [`crate::quarantine::events`] from the run's counted ran results and
    /// the list's `rows` read before the verdict. A commit that fails is
    /// said on the host's log, naming the store, and the round goes on: the
    /// branch's records decide it, never the list.
    fn commit_to_list(
        &self,
        branch: &str,
        combination: &Rev,
        rules: &Rules,
        rows: &[sluice_seams::QuarantineRow],
        ran: &[sluice_seams::TaskResult],
        now: &str,
    ) {
        if !rules.quarantine {
            return;
        }
        let (gate, default) = self.list_gate();
        let repository = self.seams.quarantine.repository();
        let drive = self.seams.quarantine.drive();
        let approvals = |entry: &str| -> Result<Vec<sluice_seams::Approval>> {
            let drive = drive.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
            self.seams.approvals.approvals(drive, entry)
        };
        let commit = crate::quarantine::Commit {
            repository: &repository,
            branch,
            combination: combination.as_str(),
            default: default.as_deref() == Some(branch),
            reads_list: true,
            gate: gate.as_ref(),
            rows,
            ran,
            now,
        };
        let events = crate::quarantine::events(&commit, &approvals);
        if events.is_empty() {
            return;
        }
        if let Err(e) = self.seams.quarantine.add(&events) {
            self.seams.deliveries.say(&format!(
                "the list of quarantined tests of {repository} took nothing of {branch}'s \
                 combination {}: {e:#}",
                combination.short()
            ));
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
    /// read. Returns each check it lacks an outcome for because its key
    /// names a file the combination's tree does not hold, first the one the
    /// branch would hold on, for [`hold_on_lacking`]; none for an asked run,
    /// which holds no branch.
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
    ) -> Result<Vec<sluice_seams::Refused>> {
        let r = &c.runs[i];
        // Why its last run had no outcome goes once its next report is
        // read, whatever that says.
        if let Some(xr) = line.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i)) {
            xr.lost = None;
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
        let mut results = self.results_for(&line.branch, &ask)?;
        let mut fresh = Vec::new();
        let mut unkept_replays: Vec<NotRun> = Vec::new();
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
            let proved = report.tasks.iter().any(|t| {
                matches!(t.source, Source::Ran { .. })
                    && t.outcome == Outcome::Pass
                    && proof.proven.contains(&t.task)
            });
            // A replay whose proof is missing is noted beside them, and
            // stays among the run's checks: the reading below says what
            // stands for it.
            unkept_replays = proof.unkept_replays;
            let noted: Vec<NotRun> = (proof.unkept.iter().chain(&unkept_replays))
                .cloned()
                .collect();
            for event in proof::note(
                &mut line.doc.proof_missing,
                &self.peer.name,
                &noted,
                proved,
                now,
            ) {
                line.log(now, event);
            }
            report
                .tasks
                .retain(|t| !proof.unkept.iter().any(|n| n.task == t.task));
            report.not_run.extend(proof.unkept);
            (Some(proof.proven), proof.refused)
        } else {
            (None, Vec::new())
        };
        // The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
        // a key naming a file the combination's tree does not hold is no
        // work of any entry's. It is recorded under no key and blames no
        // one: the check is left without an outcome. The caller holds the
        // branch on it, once it has read whether a run of the combination
        // failed ([`hold_on_lacking`]).
        let (mut lacking, refused): (Vec<sluice_seams::Refused>, Vec<sluice_seams::Refused>) =
            refused.into_iter().partition(|r| r.file.is_some());
        if !lacking.is_empty() && c.asked() {
            // No branch is held for a check that was asked for: it has no
            // result, saying so, and is tried again within the bound.
            report.not_run.extend(lacking.iter().map(|r| NotRun {
                task: r.task.clone(),
                reason: r.why.clone(),
                key: Some(r.key.clone()),
            }));
        } else if !lacking.is_empty() {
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
            let event = match &t.source {
                Source::Ran { host } => Event::Ran {
                    combination: c.revision.clone(),
                    task: t.task.clone(),
                    hash: t.hash.clone(),
                    outcome: t.outcome,
                    host: host.clone(),
                },
                Source::Replayed { from_run_at } => Event::Replayed {
                    combination: c.revision.clone(),
                    task: t.task.clone(),
                    hash: t.hash.clone(),
                    outcome: t.outcome,
                    from_run_at: from_run_at.clone(),
                },
            };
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
            line.log(now, event);
        }
        // What the runner said of the run, kept for the report, and what
        // its executor refused it or why it could not read it; no verdict
        // reads any of them (`a-runners-own-figures-are-shown-and-never-read`).
        let detail = report.detail.clone().unwrap_or_default();
        if !detail.is_empty()
            || !report.kept_out.is_empty()
            || report.refusals_unread.is_some()
            || report.refused.is_some()
        {
            line.log(
                now,
                Event::Detail {
                    combination: c.revision.clone(),
                    system: system.map(str::to_string),
                    detail,
                    kept_out: report.kept_out.clone(),
                    refusals_unread: report.refusals_unread.clone(),
                    refused: report.refused.clone(),
                },
            );
        }
        if !fresh.is_empty() {
            let mut bytes = Vec::new();
            for l in &fresh {
                bytes.extend(crate::records::to_line(l));
            }
            self.seams.state.record_results(&bytes)?;
            if rules.signed {
                // What counts is what the records hold signed.
                results = self.results_for(&line.branch, &ask)?;
            } else {
                results.extend(fresh);
            }
        }
        // A check, or a task a check was failed by, whose key the tree did
        // not bear out was signed by no one, so it is no pass: the verdict
        // reads it failed under that key.
        let checks = &given_checks(c, r, rules);
        // The repository's list, read once before the verdict, on a branch
        // whose policy has a `[quarantine]` table
        // (`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).
        // It is a gate's: an asked check reads as its signed record says.
        let (list, rows) = match c.asked() {
            true => (verdict::List::Off, Vec::new()),
            false => self.read_list(rules),
        };
        let mut v = verdict::read(
            &report,
            &c.revision,
            &results,
            rules,
            system,
            home,
            proven.as_deref(),
            checks,
            &placed_checks(c, r, rules),
            &list,
        );
        // What the landing asks of each check that reads passed is asked
        // here first, so a pass that nothing stands for on this combination
        // is run again rather than blamed on an entry there
        // (`a-check-the-run-did-not-judge-has-no-outcome`). A replay is
        // unproven, once: its follow-up runs with no replay. A pass that ran,
        // or a replay the runner answered though asked for none, is not run,
        // so it counts toward the runs in a row. One by a signer the gate
        // does not count passes on, for the landing to say why.
        let unproven_by_key = !v.unproven.is_empty();
        if rules.signed {
            let signed = SignedResults {
                results: &results,
                combination: &c.revision,
                rules,
                home,
                list: &list,
            };
            let on = signed.on(r.system.as_deref());
            let (first, mut never_cached) = first_run(&c.runs, r);
            never_cached.extend(report.never_cached.iter().map(String::as_str));
            let held = given_checks(c, first, rules);
            let mut not_borne = Vec::new();
            for t in &report.tasks {
                if v.failed.iter().any(|f| f.task == t.task)
                    || v.unproven.iter().any(|u| u.task == t.task)
                    || v.missing.contains(&t.task)
                {
                    continue;
                }
                let places = rules.places_of_task(&t.task, &held);
                let never_cached = never_cached.contains(t.task.as_str());
                if !signed
                    .stands(&on, &t.task, places.as_ref(), never_cached)
                    .runs_again()
                {
                    continue;
                }
                let refusal = refused
                    .iter()
                    .find(|r| r.task == t.task && r.key == t.hash)
                    .map(|r| (r.why.clone(), Some(r.key.clone())));
                let (why, key) = refusal
                    .or_else(|| {
                        let n = unkept_replays.iter().find(|n| n.task == t.task)?;
                        Some((n.reason.clone(), n.key.clone()))
                    })
                    .unwrap_or_else(|| (NOT_BORNE_OUT.into(), None));
                v.passed = false;
                if matches!(t.source, Source::Replayed { .. }) && !r.no_replay {
                    v.unproven.push(crate::records::UnprovenKey {
                        task: t.task.clone(),
                        key: t.hash.clone(),
                        why,
                    });
                } else {
                    not_borne.push(NotRun {
                        task: t.task.clone(),
                        reason: why,
                        key,
                    });
                }
            }
            report.not_run.extend(not_borne);
        }
        // Each check passed over names its quarantined tests, and a list not
        // read says why, on the branch's log, which a report reads.
        for q in &v.quarantined {
            line.log(
                now,
                Event::Quarantined {
                    combination: c.revision.clone(),
                    task: q.task.clone(),
                    tests: q.tests.clone(),
                },
            );
        }
        if let Some(why) = &v.quarantine_unread {
            line.log(
                now,
                Event::QuarantineUnread {
                    combination: c.revision.clone(),
                    why: why.clone(),
                },
            );
        }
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
            self.commit_to_list(&line.branch, &c.revision, rules, &rows, &counted, now);
        }
        // A check failed under a key the check profile refused says why, in
        // the profile's words, on the submission blamed for it.
        for f in &mut v.failed {
            if let Some(r) = refused.iter().find(|r| r.task == f.task && r.key == f.hash) {
                f.unsigned = Some(r.why.clone());
            }
        }
        // A replay no trusted pass proved, or that has no result on this
        // combination, counts for nothing
        // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`): the
        // run ends with it unproven, every other outcome kept, and its
        // follow-up runs it again with no replay.
        let mut why: Option<String> = None;
        if !v.unproven.is_empty() {
            why = Some(match unproven_by_key {
                true => UNPROVEN.into(),
                false => v.unproven[0].why.clone(),
            });
            line.log(
                now,
                Event::Unproven {
                    combination: c.revision.clone(),
                    tasks: v.unproven.iter().map(|u| u.task.clone()).collect(),
                    keys: v.unproven.clone(),
                },
            );
        }
        // Checks whose results this host signed with a key the branch's
        // policy does not list are missing, never failed: with nothing
        // failed on a result the gate counts, the run ends with no outcome
        // for them, and its follow-up is open for a host whose
        // results count.
        if !v.missing.is_empty() && v.failed.is_empty() && !v.timed_out {
            why.get_or_insert_with(|| UNCOUNTED.into());
            line.log(
                now,
                Event::Uncounted {
                    combination: c.revision.clone(),
                    tasks: v.missing.clone(),
                    host: self.peer.name.clone(),
                },
            );
        }
        // A revision with no verdict runs every required check
        // (`an-uncovered-revision-runs-every-required-check`); a report
        // holding none of them is no pass.
        if c.every_check && !checks.is_empty() && report.tasks.is_empty() {
            v.passed = false;
            // A group of checks, where the report names no check at all,
            // has no outcome, as a check by name has.
            let unnamed = report.not_run.is_empty()
                && v.unjudged.is_empty()
                && v.none.is_empty()
                && v.failed.is_empty();
            for check in checks.iter().filter(|c| unnamed && c.starts_with('#')) {
                v.none.push(NotRun {
                    task: check.clone(),
                    reason: verdict::NO_OUTCOME.into(),
                    key: None,
                });
            }
        }
        // The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
        // a check whose key names a file the tree does not hold has no
        // outcome, in the profile's words; those of a hold are added where
        // the branch holds ([`hold_on_lacking`]).
        let mut none: Vec<NotRun> = Vec::new();
        for r in lacking.iter().filter(|_| !c.asked()) {
            v.none.retain(|n| n.task != r.task);
            none.push(NotRun {
                task: r.task.clone(),
                reason: r.why.clone(),
                key: Some(r.key.clone()),
            });
            v.passed = false;
        }
        if let Some(n) = v.none.first().or(none.first()) {
            why.get_or_insert_with(|| n.reason.clone());
        }
        // A check every task it was failed by reads passed was judged by
        // nothing, and is read as one the run did not judge; under the
        // bound, with none failed on its own result, the run ends with no
        // outcome for it. So is a check the report holds nothing for, which
        // counts toward the runs in a row, so its follow-ups stop at the
        // bound; beside a check that failed on its own result it keeps no
        // outcome, and nobody is blamed for it.
        // Each check of an asked run is read alone, so one that failed leaves
        // the rest to be tried again.
        let judged = (!v.failed.is_empty() && !c.asked()) || v.timed_out;
        let mut not_run: Vec<NotRun> = report.not_run.iter().chain(&v.unjudged).cloned().collect();
        match judged {
            true => none.append(&mut v.none),
            false => not_run.append(&mut v.none),
        }
        if !not_run.is_empty() {
            let host = &self.peer.name;
            match read_not_run(line, c, i, &not_run, judged, system, host, now) {
                Some(named) => {
                    v.passed = false;
                    v.failed.extend(named);
                }
                None => {
                    why.get_or_insert_with(|| not_run[0].reason.clone());
                    none.extend(not_run);
                }
            }
        }
        // What the failed run printed, kept while the place still holds
        // it; a run the time limit ended keeps it whether or not it names
        // a test the limit ended
        // (`a-run-past-its-time-limit-ends-and-reads-as-failed`).
        if !v.passed && (v.timed_out || !v.failed.is_empty()) {
            self.keep_output(line, c, i, run, system, &mut v.failed, Some(&report))?;
        }
        // Where the run a flaky task contradicts is kept, when the records
        // name it; a pointer, so one that cannot be read holds up no
        // verdict. This run's time and host are those of its own line,
        // recorded before the verdict was read
        // (`every-check-run-is-recorded-before-the-verdict-is-read`): the
        // newest of the kind it reported for the task on this combination
        // and system, the one written at `now` or the same result written
        // before it; neither for a result with no line.
        for f in &mut v.failed {
            if let Some(k) = &mut f.flaky {
                let kind = report
                    .tasks
                    .iter()
                    .chain(&report.dependencies)
                    .find(|t| t.task == f.task && t.hash == f.hash)
                    .map(|t| match t.source {
                        Source::Ran { .. } => ResultKind::Ran,
                        Source::Replayed { .. } => ResultKind::Replayed,
                    });
                let this = results
                    .iter()
                    .filter(|l| {
                        Some(l.kind) == kind
                            && l.task == f.task
                            && l.hash == f.hash
                            && l.branch == line.branch
                            && l.combination == c.revision
                            && l.worktree.is_none()
                            && l.system.as_deref() == system
                    })
                    .max_by(|a, b| a.at.cmp(&b.at));
                k.at = this.map(|l| l.at.clone());
                k.host = this.and_then(|l| l.host.clone());
                k.other.log = match self.kept_log(line, &f.task, &k.other) {
                    Ok(log) => log,
                    Err(e) => {
                        tracing::warn!(
                            sluice.branch = %line.branch,
                            sluice.candidate = %c.revision,
                            "reading where a flaky task's other run is kept failed: {e:#}"
                        );
                        None
                    }
                };
            }
        }
        let word = if v.passed {
            "passed"
        } else if v.timed_out {
            "timed out"
        } else {
            "failed"
        };
        span.record("sluice.outcome", word);
        span.record("sluice.ran", v.ran as u64);
        span.record("sluice.replayed", v.replayed as u64);
        let branch = line.branch.clone();
        info!(
            monotonic_counter.sluice.tasks.ran = v.ran as u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch.as_str()
        );
        info!(
            monotonic_counter.sluice.tasks.replayed = v.replayed as u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch.as_str(),
        );
        // What the replays saved, in seconds.
        info!(
            monotonic_counter.sluice.tasks.time_saved = v.saved_ms as f64 / 1000.0,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = branch.as_str(),
        );
        let ended = Ended {
            at: now.to_string(),
            outcomes: outcomes_of(checks, &v, &report, &none),
            timed_out: v.timed_out,
            why: why.filter(|_| !v.timed_out && v.failed.is_empty()),
            untaken: false,
            never_cached: reported_never_cached(&report),
            settings: Vec::new(),
        };
        let ended_why = ended.why.clone();
        // A run that decided nothing counts on each submission it held.
        line.count_no_outcome(&c.id, &ended);
        // Its end, after its results and before its checkout's release,
        // which [`Sluice::release_round`] makes.
        let x = line.owner_mut(&c.id).expect("a polled run's owner");
        let xr = &mut x.runs[i];
        xr.state = RunState::Ended;
        xr.ended = Some(ended);
        let system = xr.system.clone();
        line.add_failed(&c.id, i, v.failed);
        if let Some(x) = line.candidate_mut(&c.id) {
            x.ran += v.ran;
            x.replayed += v.replayed;
        }
        line.log(
            now,
            Event::Ended {
                combination: c.revision.clone(),
                system,
                run: i,
                why: ended_why,
            },
        );
        Ok(match c.asked() {
            true => Vec::new(),
            false => lacking,
        })
    }

    /// A candidate's verdict, once every run of it has its own: passed
    /// only when every run passed
    /// (`a-pass-on-one-system-never-stands-for-another`).
    fn judge(&self, line: &mut Line, id: &str, rules: &Rules, now: &str) -> Result<()> {
        let mut c = line.candidate(id).expect("judged candidate").clone();
        if c.runs.is_empty() {
            return Ok(());
        }
        // Asked only where an end holds no outcome and nothing names a
        // check for the run: the gate names none, or the combination drops
        // each with its task.
        let may_plan_none = gate_of(&c, rules).require.is_empty()
            && c.runs.iter().any(|r| r.ended.as_ref().is_some_and(empty))
            && match self.policy_at(line.doc.base.as_ref().unwrap_or(&c.on))? {
                Some(policy) => !self.seams.tests.one_command(&policy.tests)?,
                None => false,
            };
        let read = read_runs(&c.runs, may_plan_none);
        // A run the settings check refused is read by what its tree and the
        // branch's own name, beside no check that failed on its own.
        let refused = settings_check::refused_of(&c);
        let mut held = false;
        if !refused.is_empty() {
            let judged = match c.failed.is_empty() && !read.timed_out {
                true => self.judge_refused(line, &c, refused, now)?,
                false => Judged::Blamed(refused),
            };
            match judged {
                Judged::Blamed(why) => {
                    let failed = FailedTask::settings_check(why);
                    c.failed.push(failed.clone());
                    let x = line.candidate_mut(id).expect("judged candidate");
                    x.failed.push(failed);
                }
                Judged::Held => held = true,
                Judged::Waits => return Ok(()),
            }
        }
        let bounded = !read.failed
            && !read.timed_out
            && self.count_empty_ends(line, &RunOwner::from(&c), &read, rules, now);
        let state = if held {
            // Nobody is blamed, and its submissions are formed again once
            // the branch gives or drops what they wait on.
            CandidateState::NotPassed
        } else if read.failed || bounded {
            CandidateState::Failed
        } else if read.timed_out {
            CandidateState::TimedOut
        } else if read.untaken {
            // A run no live executor may take ended at the limit: not
            // passed, and nobody blamed.
            CandidateState::NotPassed
        } else if read.waiting
            && line
                .doc
                .key_held
                .as_ref()
                .is_some_and(|h| c.submissions.iter().all(|id| h.ids.contains(id)))
        {
            // The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
            // a combination the branch holds on is not run again, and nobody
            // is blamed: not passed, its entries formed again once the hold
            // ends.
            CandidateState::NotPassed
        } else if read.waiting {
            // Each run ended with checks undecided is followed up, holding
            // only those; the verdict waits for it.
            self.follow_up(line, id, &read.follow, now);
            return Ok(());
        } else {
            CandidateState::Passed
        };
        // A candidate with a verdict is open to no claim.
        self.seams.state.unpublish_candidate(&line.branch, id)?;
        let x = line.candidate_mut(id).expect("judged candidate");
        x.state = state;
        x.passed_at = (state == CandidateState::Passed).then(|| now.to_string());
        let word = x.result_word().to_string();
        let branch = line.branch.clone();
        let branch = branch.as_str();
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
        line.log(
            now,
            Event::Result {
                combination: c.revision.clone(),
                result: word,
                failed: c.failed.iter().map(|f| f.task.clone()).collect(),
            },
        );
        if state == CandidateState::Passed && Some(&c.on) == line.doc.base.as_ref() {
            line.doc.window = (line.doc.window + 1).min(rules.parallel);
        }
        Ok(())
    }

    /// Each run of `c` that `read` follows up for an end that holds no
    /// outcome at all, whoever wrote it, counted once toward the runs in a
    /// row, since each is followed up once
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`).
    /// One counted as it was written, a lapse that a sluice before this
    /// reading wrote with no check named, is not counted again. Whether the
    /// bound is reached, the candidate then holding its checks failed with
    /// why; the ends stand as written.
    fn count_empty_ends(
        &self,
        line: &mut Line,
        c: &RunOwner,
        read: &RunsRead,
        rules: &Rules,
        now: &str,
    ) -> bool {
        let mut bounded = false;
        for (i, ..) in &read.follow {
            let r = &c.runs[*i];
            if !r.ended.as_ref().is_some_and(empty) {
                continue;
            }
            let none = lost(&given_checks(c, r, rules), NO_END);
            if let Some(counted) = r.lost.as_ref().filter(|l| l.not_run.is_empty()) {
                // Named now, so the follow-up that takes it over is not
                // read as counted for it.
                let x = line.candidate_mut(&c.id).expect("judged candidate");
                x.runs[*i].lost = Some(LostRun {
                    not_run: none,
                    ..counted.clone()
                });
                continue;
            }
            let host = r.holder().unwrap_or(&self.peer.name).to_string();
            let system = r.system.as_deref();
            if let Some(named) = read_not_run(line, c, *i, &none, false, system, &host, now) {
                add_failed(line, &c.id, *i, named);
                bounded = true;
            }
        }
        bounded
    }

    /// For each run of candidate `id` in `follow`, by its index, ended with
    /// checks undecided, one follow-up run of its system holding only
    /// those, `follows` naming it, with no replay where any was unproven or
    /// the run it follows had none; why that run had no outcome goes with
    /// it, until its own report is read.
    fn follow_up(
        &self,
        line: &mut Line,
        id: &str,
        follow: &[(usize, Vec<String>, bool)],
        now: &str,
    ) {
        for (last, checks, unproven) in follow {
            let x = line.owner_mut(id).expect("the run's owner");
            let prev = &mut x.runs[*last];
            let lost = prev.lost.take();
            let run = SystemRun {
                system: prev.system.clone(),
                checks: checks.clone(),
                state: RunState::Open,
                place: None,
                run: None,
                no_replay: *unproven || prev.no_replay,
                declined: BTreeMap::new(),
                lost,
                opened: Some(now.to_string()),
                claim: None,
                running: None,
                ended: None,
                closed: None,
                follows: Some(*last),
                no_executor: false,
            };
            let system = run.system.clone();
            x.runs.push(run);
            let n = x.runs.len() - 1;
            let combination = x.revision.clone();
            line.log(
                now,
                Event::Opened {
                    combination,
                    system,
                    run: n,
                },
            );
        }
    }

    /// Order the queue into the branch's chain, leaving out what `awaiting`
    /// names, form every candidate of it, drop candidates it does not hold,
    /// and attribute failures.
    /// Returns the chain's candidates, whether a submission was removed,
    /// in which case the chain is arranged again, and the submissions of
    /// the chain left unformed behind a head this host lacks.
    ///
    /// While the queue's move is written, nothing is formed: the chain
    /// holds only the combinations under test or judged on the base, and
    /// those formed and not under test are dropped. Where `takes_wait`, no
    /// take of the base the branch follows is formed.
    fn arrange(
        &self,
        line: &mut Line,
        rules: &Rules,
        moving: bool,
        awaiting: &BTreeSet<u64>,
        takes_wait: bool,
        now: &str,
    ) -> Result<(Vec<String>, bool, BTreeSet<u64>)> {
        let base = line.doc.base.clone().expect("decide reads the base first");
        // What awaits an approval is out of the chain: nothing of it is
        // formed, tested or landed (design.md D3).
        let ord = line.order(Some(&base), false, awaiting);
        let mut removed = false;
        // The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
        // the entries a hold on a key holds stay queued out of the chain,
        // with each entry after one of them; every other entry is formed,
        // and tested once, as any is, so work that changes the check's
        // inputs can land and end the hold.
        let mut left_out = line.kept_by_hold();
        // So do those that wait on a fault of the branch's own policy, so
        // work that mends it is formed without them.
        if let Some(h) = &line.doc.gate_held {
            left_out.extend(&h.ids);
        }
        // A branch holds one take of its base under test and one waiting:
        // a take behind another take of the base is formed into no
        // combination, and waits; so does every take while the branch's
        // own work is in its base's queue
        // (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
        let follows = crate::takes::followed(&line.doc, Some(rules));
        let mut take_ahead = false;
        let mut chain_ids = Vec::new();
        for &id in &ord.chain {
            let s = line.sub(id)?;
            let take = follows
                .as_deref()
                .is_some_and(|base| crate::takes::is_take_of(s, base));
            if left_out.contains(&id)
                || s.after.iter().any(|a| left_out.contains(a))
                || (take && (take_ahead || takes_wait))
            {
                left_out.insert(id);
            } else {
                chain_ids.push(id);
            }
            take_ahead |= take;
        }

        // Form: reuse a candidate formed on this revision with exactly these
        // submissions, form the rest.
        let mut prev = base.clone();
        let mut prefix: Vec<u64> = Vec::new();
        let mut ahead: Vec<(u64, Rev)> = Vec::new();
        let mut ids: Vec<String> = Vec::new();
        let mut unformed: BTreeSet<u64> = BTreeSet::new();
        for (k, &id) in chain_ids.iter().enumerate() {
            prefix.push(id);
            let reused = line
                .doc
                .candidates
                .iter()
                .find(|c| c.on == base && c.submissions == prefix);
            // One whose carried work no longer forms on it is obsolete,
            // formed again and never landed without that work. So is one
            // read not passed for a run no live executor took, whose
            // submissions form again from the round after the one that read
            // it, which shows it.
            let reused = match reused {
                Some(c)
                    if c.state == CandidateState::NotPassed
                        && !c.runs.iter().any(|r| {
                            r.ended.as_ref().is_some_and(|e| e.untaken && e.at == now)
                        }) =>
                {
                    None
                }
                Some(c) if self.carried(c)?.is_none() => None,
                found => found,
            };
            if moving && !reused.is_some_and(|c| c.state.pins()) {
                break;
            }
            if let Some(c) = reused {
                prev = c.revision.clone();
                ids.push(c.id.clone());
                ahead.push((id, prev.clone()));
                continue;
            }
            let head = line.sub(id)?.head.clone();
            // A head this host lacks after the round's ask ends the chain:
            // nothing holding it or behind it is formed, and nothing is
            // blamed, withdrawn or removed for it, until its host pushes it
            // (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
            if !self.seams.branch.holds(&head)? {
                unformed.extend(&chain_ids[k..]);
                break;
            }
            let _span = info_span!("sluice.form", sluice.submission = id).entered();
            match self.seams.branch.form(&prev, &head)? {
                Formed::Revision(rev) => {
                    let cid = format!("c{}", line.doc.next_candidate);
                    line.doc.next_candidate += 1;
                    line.doc.candidates.push(Candidate {
                        id: cid.clone(),
                        on: base.clone(),
                        submissions: prefix.clone(),
                        revision: rev.clone(),
                        state: CandidateState::Formed,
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
                        not_asked: Vec::new(),
                    });
                    prev = rev.clone();
                    ids.push(cid);
                    ahead.push((id, rev));
                }
                Formed::Conflict { paths } => {
                    prefix.pop();
                    let work = |id| line.sub(id).map(|s| (s.head.clone(), s.from.clone()));
                    let with = self.contested(&work, &base, &ahead, &head)?;
                    self.remove_conflict(line, id, paths, with, now)?;
                    removed = true;
                }
            }
        }

        // Drop every candidate the chain does not hold: obsolete.
        let held: BTreeSet<&String> = ids.iter().collect();
        let mut release = Vec::new();
        let mut dropped = Vec::new();
        line.doc.candidates.retain(|c| {
            let keep = held.contains(&c.id);
            if !keep {
                release.extend(self.unclosed(c));
                if c.state.under_test() {
                    dropped.push(c.id.clone());
                }
            }
            keep
        });
        for id in dropped {
            self.seams.state.unpublish_candidate(&line.branch, &id)?;
        }
        line.doc.release.extend(release);

        // Attribute: the newest submission of the first failed candidate,
        // once every candidate ahead of it has a verdict
        // (`a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`).
        for cid in &ids {
            let c = line.candidate(cid).expect("a chain's candidate").clone();
            if c.state == CandidateState::Passed {
                continue;
            }
            if c.state.failed() {
                self.blame(line, &c, rules, now)?;
                removed = true;
            }
            break;
        }
        Ok((ids, removed, unformed))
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
        let conflicts = |onto: &Rev| -> Result<bool> {
            Ok(matches!(
                self.seams.branch.form(onto, head)?,
                Formed::Conflict { .. }
            ))
        };
        let mut ids = Vec::new();
        if !conflicts(base)? {
            for (id, _) in ahead {
                let alone = self.seams.branch.form(base, &work(*id)?.0)?;
                if let Formed::Revision(r) = alone {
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

    fn remove_conflict(
        &self,
        line: &mut Line,
        id: u64,
        paths: Vec<String>,
        with: Vec<Contested>,
        now: &str,
    ) -> Result<()> {
        info!(
            monotonic_counter.sluice.conflicts = 1u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = %line.branch,
        );
        let s = line.sub_mut(id);
        s.state = State::Conflict;
        // Sent back to its submitter, where `form` found it (the design of
        // `sluice-traces-each-submission`, decision 6).
        s.sent_back = Some(SentBack {
            name: WayBack::Conflicting,
            at: now.into(),
        });
        s.conflict = Some(ConflictRecord {
            paths: paths.clone(),
            with: with.clone(),
        });
        line.log(
            now,
            Event::Conflict {
                id,
                paths: paths.clone(),
                with: with.iter().map(|c| c.id).collect(),
            },
        );
        line.push_outcome(OutboxItem {
            id: format!("{id}:conflict"),
            submission: id,
            outcome: DecidedRecord::Conflict { paths, with },
        });
        Ok(())
    }

    /// Blame the newest submission of a failed candidate, tell its session
    /// alone, and test fewer at once.
    fn blame(&self, line: &mut Line, c: &Candidate, rules: &Rules, now: &str) -> Result<()> {
        let id = c.newest();
        let _span = info_span!(
            "sluice.blame",
            sluice.branch = %line.branch,
            sluice.submission = id,
            sluice.candidate = %c.revision,
        )
        .entered();
        info!(
            monotonic_counter.sluice.culprits = 1u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = %line.branch,
        );
        let s = line.sub_mut(id);
        s.state = State::Failed;
        // Sent back to its submitter at the write's time (the design of
        // `sluice-traces-each-submission`, decision 6).
        s.sent_back = Some(SentBack {
            name: WayBack::Blamed,
            at: now.into(),
        });
        s.tested = Some(Tested {
            combination: c.revision.clone(),
            on: c.on.clone(),
            submissions: c.submissions.clone(),
        });
        s.result = Some(c.result_word().into());
        s.failed = c.failed.clone();
        s.run_logs = c.run_logs.clone();
        line.log(
            now,
            Event::Blamed {
                id,
                combination: c.revision.clone(),
            },
        );
        line.push_outcome(OutboxItem {
            id: format!("{id}:failed"),
            submission: id,
            outcome: DecidedRecord::Failed {
                failed: c.failed.iter().map(|f| f.task.clone()).collect(),
                combination: c.revision.clone(),
                submissions: c.submissions.clone(),
                timed_out: c.state == CandidateState::TimedOut,
                logs: c
                    .failed
                    .iter()
                    .filter_map(|f| {
                        f.log.clone().map(|at| TaskLog {
                            task: f.task.clone(),
                            text: at,
                        })
                    })
                    .collect(),
            },
        });
        line.doc.window = (line.doc.window / 2).clamp(1, rules.parallel);
        Ok(())
    }

    /// The revision whose tree `c` lands as: its tested revision with the
    /// work landed beside it since it was formed, in order; `None` when
    /// that work no longer forms on it.
    fn carried(&self, c: &Candidate) -> Result<Option<Rev>> {
        let mut tree = c.revision.clone();
        for head in &c.carries {
            match self.seams.branch.form(&tree, head)? {
                Formed::Revision(r) => tree = r,
                Formed::Conflict { .. } => return Ok(None),
            }
        }
        Ok(Some(tree))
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
    /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
    fn choose_beside(
        &self,
        line: &mut Line,
        rules: &Rules,
        base: &Rev,
        awaiting: &BTreeSet<u64>,
        waiting_takes: &BTreeSet<u64>,
        now: &str,
    ) -> Result<bool> {
        let passed_over = |id: &u64| awaiting.contains(id) || waiting_takes.contains(id);
        // Only an entry in no candidate, never read so, is read.
        let unread = line.subs.values().any(|s| {
            !s.state.is_out()
                && !passed_over(&s.id)
                && s.state != State::Landing
                && s.beside.is_none()
                && !line
                    .doc
                    .candidates
                    .iter()
                    .any(|c| c.on == *base && c.submissions.contains(&s.id))
        });
        if !line.doc.verified || !unread {
            return Ok(false);
        }
        // A revision whose covering verdict the records do not name, as an
        // older sluice left it, lands nothing beside: its work takes the
        // chain, whose landing names one
        // (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`).
        let Some(covering) = line.doc.covered_by.clone() else {
            return Ok(false);
        };
        let Some(policy) = self.policy_at(base)? else {
            return Ok(false);
        };
        let formed: Vec<&Candidate> = {
            let mut c: Vec<&Candidate> = line
                .doc
                .candidates
                .iter()
                .filter(|c| c.on == *base)
                .collect();
            c.sort_by_key(|c| c.submissions.len());
            c
        };
        let in_candidate: BTreeSet<u64> = formed
            .iter()
            .flat_map(|c| c.submissions.iter().copied())
            .collect();
        let mut reading: Vec<(u64, Rev)> = Vec::new();
        let stands = |c: &&&Candidate| !c.submissions.iter().any(|id| waiting_takes.contains(id));
        for c in formed.iter().filter(stands) {
            match self.carried(c)? {
                Some(tree) => reading.push((c.newest(), tree)),
                // Formed again before anything lands beside it.
                None => return Ok(false),
            }
        }
        let landed = line.landed();
        // Work that no required check reads lands beside a manual branch
        // only once an approval names its head.
        let live: Vec<crate::records::Submission> = line
            .subs
            .values()
            .filter(|s| !s.state.is_out() && s.state != State::Landing)
            .filter(|s| !passed_over(&s.id))
            .cloned()
            .collect();
        let mut tip = base.clone();
        let mut chosen: Vec<(u64, Rev, Rev)> = Vec::new();
        for sub in &live {
            if in_candidate.contains(&sub.id) || sub.beside.is_some() {
                continue;
            }
            let chosen_ids: BTreeSet<u64> = chosen.iter().map(|c| c.0).collect();
            // An entry whose after-entries have not landed waits; and of an
            // act's heads only the leading ones land beside, each after the
            // one before it.
            let before: Vec<u64> = line
                .subs
                .values()
                .filter(|o| sub.act.is_some() && o.act == sub.act && o.id < sub.id)
                .map(|o| o.id)
                .collect();
            if !sub
                .after
                .iter()
                .chain(&before)
                .all(|a| landed.contains(a) || chosen_ids.contains(a))
            {
                continue;
            }
            let ahead: Vec<&crate::records::Submission> = live
                .iter()
                .filter(|a| a.id != sub.id && !chosen_ids.contains(&a.id))
                .filter(|a| {
                    a.priority > sub.priority || (a.priority == sub.priority && a.id < sub.id)
                })
                .collect();
            // Work this host lacks, its own or an entry's ahead of it, is
            // read beside nothing: it waits in the chain for its head.
            if !self.holds_all(std::iter::once(sub).chain(ahead.iter().copied()))? {
                continue;
            }
            let read = self.read_beside(sub, &tip, &reading, &ahead, rules, &policy.tests)?;
            match read {
                Read::Chain => {}
                Read::Behind(behind, why) => {
                    line.sub_mut(sub.id).beside = Some(Beside::Behind { behind, why });
                    info!(
                        sluice.branch = %line.branch,
                        sluice.submission = sub.id,
                        "waits behind #{behind} ({why:?}) beside the queue"
                    );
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
                            ),
                        },
                    )?;
                    for (r, m) in reading.iter_mut().zip(merged) {
                        r.1 = m;
                    }
                    chosen.push((sub.id, commit.clone(), formed));
                    tip = commit;
                }
            }
        }
        if chosen.is_empty() {
            return Ok(false);
        }
        let ids: Vec<u64> = chosen.iter().map(|c| c.0).collect();
        let mut commits = Vec::new();
        for (id, commit, formed) in chosen {
            let s = line.sub_mut(id);
            s.state = State::Landing;
            s.tested = None;
            s.result = None;
            s.covered_by = Some(covering.clone());
            commits.push(LandingCommitRecord {
                id,
                commit,
                tested: formed,
            });
        }
        line.log(
            now,
            Event::Landing {
                ids: ids.clone(),
                from: base.clone(),
                to: tip.clone(),
            },
        );
        line.doc.landing = Some(LandingIntent {
            ids,
            from: base.clone(),
            to: tip,
            commits,
            beside: true,
            // The branch it lands as is covered by the verdict that covered
            // the revision it landed on
            // (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`).
            covering: Some(covering),
            refused: None,
        });
        // The round read every live entry in no candidate, so it takes
        // each in intake in, as `derive_states` does in a round that lands
        // nothing beside; each landing beside goes from intake to land
        // (the design of `sluice-traces-each-submission`, decision 3).
        line.take_in();
        Ok(true)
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
        let rules = &gate_of(c, rules);
        let reads = self.seams.tests.reads(&Reading {
            required: rules.require.clone(),
            tests: tests.clone(),
            pairs: vec![(base.clone(), c.revision.clone())],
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
        Ok(Unaffected {
            checks: rules.require.iter().filter(|c| given(c)).cloned().collect(),
            nothing_read: affected.is_empty(),
        })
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
        let Formed::Revision(on_tip) = branch.form(tip, &sub.head)? else {
            return Ok(Read::Chain);
        };
        // Work that changes the policy changes the gate; it takes the chain.
        if branch.read_file(tip, POLICY_PATH)? != branch.read_file(&on_tip, POLICY_PATH)? {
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
            if let Formed::Revision(alone) = branch.form(tip, &a.head)? {
                if let Formed::Conflict { .. } = branch.form(&alone, &sub.head)? {
                    return Ok(Read::Behind(a.id, BesideWhy::Conflict));
                }
            }
        }
        let mut merged = Vec::new();
        for (newest, tree) in formed {
            match branch.form(tree, &sub.head)? {
                Formed::Revision(m) => merged.push(m),
                Formed::Conflict { .. } => {
                    return Ok(Read::Behind(*newest, BesideWhy::Conflict));
                }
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
        rules: &Rules,
        chain: &[String],
        now: &str,
    ) -> Result<Chose> {
        let base = line.doc.base.clone().expect("decide reads the base first");
        {
            let cands: Vec<Candidate> = chain
                .iter()
                .map(|id| line.candidate(id).expect("a chain's candidate").clone())
                .collect();
            for s in line.subs.values_mut() {
                s.held = None;
            }
            let n = landable(&cands, rules.batch);
            if n == 0 {
                return Ok(Chose::Nothing);
            }
            if let Some(held) = held(&cands, n, rules.hold, now) {
                for c in cands[..n]
                    .iter()
                    .filter(|c| c.state == CandidateState::Passed)
                {
                    line.sub_mut(c.newest()).held = Some(held.clone());
                }
                return Ok(Chose::Nothing);
            }
            let deepest = &cands[n - 1];
            // On a branch whose records any host may write, a landing reads
            // its verdict again from the signed results
            // (`a-landing-reads-its-verdict-again-from-the-signed-runs`).
            if rules.signed {
                // Ask for the results of the combinations it lands, and of
                // the keys they replayed or failed, which a pass elsewhere
                // may prove.
                let landed = cands[..n]
                    .iter()
                    .fold(sluice_seams::ResultAsk::default(), |ask, c| {
                        ask.combination(&c.revision)
                    });
                let mine = self.results_for(&line.branch, &landed)?;
                let ask = mine.iter().fold(landed, |ask, r| ask.key(&r.task, &r.hash));
                let results = self.results_for(&line.branch, &ask)?;
                let judged: BTreeSet<&String> = cands[..n]
                    .iter()
                    .map(|c| {
                        if c.state == CandidateState::Passed {
                            &c.id
                        } else {
                            &deepest.id
                        }
                    })
                    .collect();
                let policy = format!("{}'s policy at {}", line.branch, base.short());
                let home = self.home_system(&base)?;
                // The list read as the run's end reads it, so a fail passed
                // over there is passed over here.
                let list = self.quarantine_list(rules);
                let tests = self.policy_at(&base)?.map(|p| p.tests);
                let mut unsigned = Vec::new();
                for id in judged {
                    let c = line.candidate(id).expect("a chain's candidate");
                    // This host's own reading, whatever the records say. One
                    // that fails rules out nothing.
                    let unaffected = || {
                        self.unaffected(line, c, &base, rules, tests.as_ref())
                            .unwrap_or_else(|e| {
                                warn!(
                                    sluice.branch = %line.branch,
                                    sluice.candidate = %c.revision,
                                    "the affected reading failed; a pass that no signed \
                                     result bears out stays unsigned: {e:#}"
                                );
                                Unaffected::default()
                            })
                    };
                    let missing = unsigned_checks(
                        c,
                        &results,
                        rules,
                        &policy,
                        home.as_deref(),
                        &list,
                        &unaffected,
                    );
                    if !missing.is_empty() {
                        unsigned.push((c.id.clone(), c.revision.clone(), missing));
                    }
                }
                if !unsigned.is_empty() {
                    // Its runs stand as written. Testing the same
                    // combination again signs nothing new, so nothing runs
                    // again: it reads failed for each check no signed
                    // result bears out, with why, and its newest entry is
                    // blamed for it
                    // (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`).
                    for (id, combination, missing) in unsigned {
                        line.log(
                            now,
                            Event::Unsigned {
                                combination,
                                checks: missing.iter().map(|f| f.task.clone()).collect(),
                            },
                        );
                        let c = line.candidate_mut(&id).expect("a chain's candidate");
                        c.state = CandidateState::Failed;
                        c.passed_at = None;
                        c.failed.extend(missing);
                    }
                    return Ok(Chose::Unsigned);
                }
            }
            let subject = self
                .policy_at(&base)?
                .map(|p| p.landing_subject)
                .unwrap_or_else(|| crate::policy::LANDING_SUBJECT.into());
            let mut parent = base.clone();
            let mut commits = Vec::new();
            for c in &cands[..n] {
                // Each names its own verdict, or under deepest first the
                // deepest candidate's, on which they land together.
                let verdict = if c.state == CandidateState::Passed {
                    c
                } else {
                    deepest
                };
                let sub = line.sub(c.newest())?.clone();
                // The tested tree with the work landed beside it.
                let tree_of = self.carried(c)?.ok_or_else(|| {
                    anyhow!(
                        "{} no longer forms with the work landed beside it",
                        c.revision
                    )
                })?;
                let commit = self.seams.branch.commit(
                    &line.branch,
                    &LandingCommit {
                        tree_of,
                        parent: parent.clone(),
                        head: sub.head.clone(),
                        message: landing_message(&subject, &line.branch, &sub, verdict, &base),
                    },
                )?;
                let s = line.sub_mut(sub.id);
                s.state = State::Landing;
                s.tested = Some(Tested {
                    combination: verdict.revision.clone(),
                    on: verdict.on.clone(),
                    submissions: verdict.submissions.clone(),
                });
                s.result = Some("passed".into());
                s.failed.clear();
                s.run_logs.clear();
                commits.push(LandingCommitRecord {
                    id: sub.id,
                    commit: commit.clone(),
                    tested: verdict.revision.clone(),
                });
                parent = commit;
            }
            // The branch it lands as is covered by the verdict its last
            // commit names, the deepest candidate's, at that commit.
            let covering = Some(CoveringVerdict {
                at: parent.clone(),
                result: deepest.result_word().into(),
                ran: deepest.ran as u64,
                replayed: deepest.replayed as u64,
            });
            let ids: Vec<u64> = commits.iter().map(|c| c.id).collect();
            line.log(
                now,
                Event::Landing {
                    ids: ids.clone(),
                    from: base.clone(),
                    to: parent.clone(),
                },
            );
            line.doc.landing = Some(LandingIntent {
                ids,
                from: base,
                to: parent,
                commits,
                beside: false,
                covering,
                refused: None,
            });
            Ok(Chose::Landing)
        }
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
        // Each part is held for the line's branch.
        let branch = &line.branch.clone();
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
            let Some(part) =
                self.seams
                    .tests
                    .hold(RunKind::Queue, branch, &rules.cost_of(&given))?
            else {
                full = true;
                break;
            };
            let place = self.next_place(line);
            parts.insert(place.clone(), part);
            let claim = rules.signed.then(|| Claim::new(&self.peer.name, now));
            let c = line.candidate_mut(&id).expect("a chain's candidate");
            c.runs[i].state = RunState::Claimed;
            c.runs[i].place = Some(place.clone());
            c.runs[i].claim = claim;
            c.runs[i].declined.remove(&self.peer.name);
            let c = c.clone();
            line.log(
                now,
                Event::Claimed {
                    combination: c.revision.clone(),
                    system: c.runs[i].system.clone(),
                    host: self.peer.name.clone(),
                    unanswered: None,
                },
            );
            line.log(
                now,
                Event::Testing {
                    combination: c.revision.clone(),
                    submissions: c.submissions.clone(),
                    place,
                },
            );
        }
        let every_known = line.doc.verified;
        for id in to_open(line, rules, chain) {
            // Its settings could not be read this round, so none of it opens.
            if waits.contains(&id) {
                continue;
            }
            // As it is with its runs open, by which they are placed.
            let mut opening = line.candidate(&id).expect("a chain's candidate").clone();
            opening.runs = open_runs(&gate_of(&opening, rules), home);
            let mut runs = opening.runs.clone();
            let mine = runs.iter().position(|r| {
                self.claimable(line, false, &opening, r, home, rules, listed, unmet, now)
            });
            // A candidate this host would run starts only with room held
            // for it. On a branch whose records are on its remote, a lead
            // with no room opens it all the same, its runs open to every
            // host the branch accepts.
            let part = match mine {
                Some(_) if full && rules.signed => None,
                Some(_) if full => break,
                Some(i) => match self.seams.tests.hold(
                    RunKind::Queue,
                    branch,
                    &rules.cost_of(&given_checks(&opening, &runs[i], rules)),
                )? {
                    Some(part) => Some(part),
                    None if rules.signed => {
                        full = true;
                        None
                    }
                    None => break,
                },
                None => None,
            };
            let mine = mine.filter(|_| part.is_some() || !rules.signed);
            let place = match mine {
                Some(i) => {
                    let place = self.next_place(line);
                    if let Some(part) = part {
                        parts.insert(place.clone(), part);
                    }
                    runs[i].state = RunState::Claimed;
                    runs[i].place = Some(place.clone());
                    runs[i].claim = rules.signed.then(|| Claim::new(&self.peer.name, now));
                    place
                }
                None => String::new(),
            };
            // Open to another host's claim only once that host can fetch it.
            let rev = line
                .candidate(&id)
                .expect("a chain's candidate")
                .revision
                .clone();
            self.offer(&line.branch, &id, &rev, &runs, rules, now)?;
            let c = line.candidate_mut(&id).expect("a chain's candidate");
            c.state = CandidateState::Testing;
            for r in &mut runs {
                r.opened = Some(now.to_string());
            }
            c.runs = runs;
            c.opened = Some(now.to_string());
            c.every_check = !every_known;
            let c = c.clone();
            // Each run opened, and the one this host took claimed.
            for (n, r) in c.runs.iter().enumerate() {
                line.log(
                    now,
                    Event::Opened {
                        combination: c.revision.clone(),
                        system: r.system.clone(),
                        run: n,
                    },
                );
                if r.state == RunState::Claimed {
                    line.log(
                        now,
                        Event::Claimed {
                            combination: c.revision.clone(),
                            system: r.system.clone(),
                            host: self.peer.name.clone(),
                            unanswered: None,
                        },
                    );
                }
            }
            line.sub_mut(c.newest()).tested = Some(Tested {
                combination: c.revision.clone(),
                on: c.on.clone(),
                submissions: c.submissions.clone(),
            });
            line.log(
                now,
                Event::Testing {
                    combination: c.revision.clone(),
                    submissions: c.submissions.clone(),
                    place,
                },
            );
        }
        Ok(parts)
    }

    /// The checkouts of `c`'s runs this host holds and has not closed,
    /// which go to the branch's places to release when its record goes.
    fn unclosed(&self, c: &Candidate) -> Vec<String> {
        c.runs
            .iter()
            .filter(|r| self.mine(r) && r.state != RunState::Closed)
            .filter_map(|r| r.place.clone())
            .collect()
    }

    /// Whether `run` is this instance's: its claim names it, or the branch
    /// keeps no claims.
    fn mine(&self, run: &SystemRun) -> bool {
        run.holder().is_none_or(|h| h == self.peer.name)
    }

    /// Whether this instance takes `run`, one of the runs `c` holds, of a
    /// combination of `line` or `asked` for: one it may take, on a host that does not
    /// wait to try the branch on that system again after a start that
    /// failed, and that meets what the branch's runs ask of it, which is
    /// looked at only here, once a round. A host that waits may take the
    /// run all the same ([`Sluice::may_claim`]), so its wait ends no run as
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
        self.may_claim(c, run, home, rules, listed)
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
    ) {
        let Some(why) = self.declines(rules, listed, unmet) else {
            return;
        };
        let why = why.as_str();
        let me = &self.peer.name;
        let mut said = Vec::new();
        let owners: Vec<RunOwner> = line
            .owners_at_work(false)
            .chain(line.owners_at_work(true))
            .collect();
        for c in owners {
            for (i, r) in c.runs.iter().enumerate() {
                if !self.may_claim(&c, r, home, rules, true)
                    || r.declined.get(me).is_some_and(|w| w == why)
                {
                    continue;
                }
                let x = line.owner_mut(&c.id).expect("an open run's owner");
                x.runs[i].declined.insert(me.clone(), why.to_string());
                said.push(Event::Declined {
                    combination: c.revision.clone(),
                    system: r.system.clone(),
                    host: me.clone(),
                    why: why.to_string(),
                });
            }
        }
        for e in said {
            line.log(now, e);
        }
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

    /// Whether this instance may take `run`, one of the runs `c` holds:
    /// open and unclaimed, of the system it is, one every check of which
    /// may run on this host by the signer it signs as, whatever room it has
    /// and whether or not it leads the branch
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`), and one whose
    /// result signed here the gate would count ([`Sluice::counts_here`]).
    fn may_claim(
        &self,
        c: &dyn HoldsRuns,
        run: &SystemRun,
        home: Option<&str>,
        rules: &Rules,
        listed: bool,
    ) -> bool {
        run.state == RunState::Open
            && run.claim.is_none()
            && self.runs_system(run, home)
            && rules.may_run_on(&placed_checks(c, run, rules), self.peer.signer.as_deref())
            && self.counts_here(run, home, rules, listed)
    }

    /// Whether the gate would count `run`'s result signed by this host: on
    /// a branch whose records are on its remote, it signs as a signer the
    /// gate trusts for what the gate needs, and `listed`, the records' word
    /// that the branch's policy at its revision lists the key it signs with
    /// for that signer ([`Sluice::key_listed`]). The signer's name alone
    /// takes nothing (`a-run-counts-only-through-a-signer-the-gate-trusts`).
    /// On any other branch, any run.
    fn counts_here(
        &self,
        run: &SystemRun,
        home: Option<&str>,
        rules: &Rules,
        listed: bool,
    ) -> bool {
        if !rules.signed {
            return true;
        }
        let Some(signer) = &self.peer.signer else {
            return false;
        };
        let Some((may_confine, _)) = rules.claims.get(signer) else {
            return false;
        };
        let system = run.system.as_deref().or(home);
        listed && (!rules.confined || *may_confine) && rules.may_claim(signer, system)
    }

    /// Whether `branch`'s policy at `tip`, the revision the round read,
    /// lists the key this host signs with for the signer it signs as, asked
    /// of the records, which hold the keys, once where a round claims
    /// (`a-run-is-taken-only-by-its-system-and-a-listed-key`). A branch
    /// whose records are the host's own files, or a host that signs
    /// nothing, asks nothing.
    fn key_listed(&self, branch: &str, tip: &Rev, rules: &Rules) -> Result<bool> {
        Ok(rules.signed
            && self.peer.signer.is_some()
            && self.seams.state.verifies_own(branch, tip)?)
    }

    /// Whether this host runs `run`'s system: any run for no system, and
    /// one for the system it is, or one of those its `[runs] systems`
    /// names.
    fn runs_system(&self, run: &SystemRun, home: Option<&str>) -> bool {
        match (&self.peer.systems, run.system.as_deref()) {
            (_, None) => true,
            (Some(list), Some(s)) => list.iter().any(|x| x == s),
            (None, Some(_)) => ours(run, home),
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
            let v: serde_json::Value = serde_json::from_slice(&beat).unwrap_or_default();
            rooms.push((
                host,
                v["signer"].as_str().map(str::to_string),
                v["system"].as_str().map(str::to_string),
                serde_json::from_value::<sluice_seams::HostRoom>(v.clone()).ok(),
            ));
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
        // What each combination cannot change, read once for the call.
        let mut read: BTreeMap<String, Unaffected> = BTreeMap::new();
        for (c, i) in open {
            // Placed and costed by the names an asked run was asked by.
            let (id, run) = (&c.id, &c.placed(i));
            let key = format!("{id}/{i}");
            seen.insert(key.clone());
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
            // The first pool that starts jobs with a runner of the run's
            // system, whose signer the gate trusts, where every check of it
            // may run, that the branch's own fault does not make unusable,
            // and that does not wait to try the branch there again.
            let unusable = self.unusable_pools(branch, &policy, &c)?;
            let pool = policy.pools.iter().find(|p| {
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
            let Some(pool) = pool else {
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
                if seconds_between(&since, now).is_none_or(|s| s <= usual as f64) {
                    continue;
                }
            }
            waits.remove(&key);
            let spared = self.spared(line, &base, rules, &policy.tests, id, i, &mut read);
            if !spared.is_empty() {
                let whole = spared.len() == run.checks.len();
                if whole && !self.passes_unrun(line, &c, i, now)? {
                    continue;
                }
                if end_spared(line, id, i, &spared, now) {
                    continue;
                }
            }
            // The job's `sluice job run` fetches the combination by its own
            // ref, so it is on the remote before the claim is written.
            self.seams
                .state
                .publish_candidate(branch, id, &c.revision)?;
            let place = self.next_place(line);
            let claim = pool_claim(&pool.name, line.doc.next_place - 1, &c.revision);
            // The claim is written first; the job is dispatched by the
            // round's perform, once the pool answers that no job of the
            // claim is there.
            let x = line.owner_mut(id).expect("an open run's owner");
            let r = &mut x.runs[i];
            r.state = RunState::Claimed;
            r.claim = Some(Claim::new(&claim, now));
            r.place = Some(place);
        }
        // A run no longer open waits for nothing. Those of the other kind,
        // the queue's or the asked, are not this look's.
        waits.retain(|key, _| seen.contains(key) || key.starts_with('a') != asked);
        if waits != kept {
            self.seams.state.keep_pool_waits(branch, &waits)?;
        }
        Ok(())
    }

    /// The checks of run `i` of `id`, bound for a pool, that no job need
    /// start for, since its combination cannot change them: what the reading
    /// of [`Sluice::unaffected`] rules out, asked once for each combination
    /// and kept in `read`. A follow-up is spared whole or not at all, since
    /// it runs every check it holds. None, asking nothing, for an asked
    /// run, a run given no check by name, one that a replay nothing proved
    /// left to run again, and one of a candidate whose runs run every check.
    /// Where the reading fails the candidate becomes such a one, so that its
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
        read: &mut BTreeMap<String, Unaffected>,
    ) -> Vec<String> {
        let Some(c) = line.candidate(id) else {
            return Vec::new();
        };
        let run = &c.runs[i];
        if c.every_check || run.checks.is_empty() || run.no_replay {
            return Vec::new();
        }
        if !read.contains_key(id) {
            match self.unaffected(line, c, base, rules, Some(tests)) {
                Ok(unaffected) => {
                    read.insert(id.to_string(), unaffected);
                }
                Err(e) => {
                    warn!(
                        sluice.branch = %line.branch,
                        sluice.candidate = %c.revision,
                        "the affected reading failed; a pool's job runs every check: {e:#}"
                    );
                    line.candidate_mut(id).expect("read above").every_check = true;
                    return Vec::new();
                }
            }
        }
        let checks = run.checks.iter();
        let spared: Vec<String> = checks
            .filter(|check| read[id].checks.contains(*check))
            .cloned()
            .collect();
        match run.follows.is_some() && spared.len() < run.checks.len() {
            true => Vec::new(),
            false => spared,
        }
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
        let undispatched: Vec<(RunOwner, usize)> = line
            .owners_at_work(asked)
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
                    self.note_pool_read(branch);
                    job
                }
                Err(e) => {
                    self.note_pool_refused(branch, &pool.name, &format!("{e:#}"));
                    continue;
                }
            };
            // A pool on GitHub alone has a setup; for any other, nothing of
            // the tree is read.
            if matches!(job, Job::None) && pool.kind.0 == "github" {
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
                    let launched = self.seams.tests.launch(&sluice_seams::Launch {
                        pool: pool.name.clone(),
                        kind: pool.kind.clone(),
                        signer,
                        runner,
                        remote: rules.remote.clone(),
                        branch: branch.to_string(),
                        candidate: c.id.clone(),
                        combination: c.revision.clone(),
                        system: run.system.clone(),
                        claim: claim.clone(),
                    });
                    match launched {
                        Ok(()) => None,
                        Err(e) if sluice_seams::unanswered(&e) => Some(format!("{e:#}")),
                        Err(e) if sluice_seams::stopped(&e) => return Err(e),
                        Err(e) => {
                            let why = format!("the forge refused its dispatch: {e:#}");
                            let host = start_failures::pool_name(&pool.name);
                            let failed = StartFailed {
                                step: StartFailed::DISPATCH.into(),
                                words: capped(&format!("{e:#}")),
                            };
                            let begun = self.update(branch, |l| {
                                let now = self.now();
                                let Some(xr) = l.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i))
                                else {
                                    return Ok(false);
                                };
                                if xr.state != RunState::Claimed || xr.holder() != Some(&claim) {
                                    return Ok(false);
                                }
                                xr.place = None;
                                let none = lost(&given_checks(&c, xr, &rules), &why);
                                let begun = note_unstarted(l, &host, &c, i, &failed, &now);
                                end_run(l, &c.id, i, with_none(&none, &now), &now);
                                Ok(begun)
                            })?;
                            if begun {
                                warn_unstarted(branch, &host, &failed);
                            }
                            return Err(e);
                        }
                    }
                }
                Job::Queued | Job::Running { .. } | Job::Ended { .. } => None,
            };
            self.update(branch, |l| {
                let now = self.now();
                let Some(x) = l.owner_mut(&c.id) else {
                    return Ok(());
                };
                let combination = x.revision.clone();
                let Some(xr) = x.runs.get_mut(i) else {
                    return Ok(());
                };
                let Some(k) = xr.claim.as_mut().filter(|k| k.by == claim) else {
                    return Ok(());
                };
                k.dispatched = Some(now.clone());
                let system = xr.system.clone();
                l.log(
                    &now,
                    Event::Claimed {
                        combination,
                        system,
                        host: claim.clone(),
                        unanswered: unanswered.clone(),
                    },
                );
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
        let begun = self.update(branch, |l| {
            let now = self.now();
            let Some(xr) = l.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i)) else {
                return Ok(false);
            };
            if xr.state != RunState::Claimed || xr.holder() != Some(claim) {
                return Ok(false);
            }
            xr.place = None;
            let none = lost(
                &given_checks(c, xr, rules),
                &format!("could not start: {why}"),
            );
            let begun = note_unstarted(l, &host, c, i, &failed, &now);
            end_run(l, &c.id, i, with_none(&none, &now), &now);
            Ok(begun)
        })?;
        if begun {
            warn_unstarted(branch, &host, &failed);
        }
        Ok(())
    }

    /// The start of the run job of the pool's job under `claim`, where it
    /// runs; `None` for any claim that is no pool's, or whose job does
    /// not run.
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
                    self.note_pool_read(branch);
                    Some(since)
                }
                Ok(_) => {
                    self.note_pool_read(branch);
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
        c: &dyn HoldsRuns,
        run: &SystemRun,
        home: Option<&str>,
        rules: &Rules,
        listed: bool,
        unmet: &Unmet,
        pools: &[crate::policy::Pool],
        now: &str,
    ) -> Result<bool> {
        if self.may_claim(c, run, home, rules, listed) && self.meets(unmet) {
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
        self.another_host_takes(run, &checks, rules, now)
    }

    /// Whether a host other than this one, and no pool, may take `run`: its
    /// sign of life has not lapsed by this host's own observation, it takes
    /// the run's system, it signs as a signer the gate trusts and lets claim
    /// that system, and it has not turned the run down.
    fn another_host_takes(
        &self,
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
            let v: serde_json::Value = serde_json::from_slice(&beat).unwrap_or_default();
            if !v["signer"]
                .as_str()
                .is_some_and(|s| trusted(s) && rules.may_run_on(checks, Some(s)))
            {
                continue;
            }
            let takes = match &run.system {
                None => true,
                Some(s) => {
                    v["system"].as_str() == Some(s.as_str())
                        || v["systems"]
                            .as_array()
                            .is_some_and(|l| l.iter().any(|x| x.as_str() == Some(s.as_str())))
                }
            };
            if takes && !self.lapsed("", &host, now, &[], None, None)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Push the combination `id` at `rev`, under test, where one of its
    /// `runs` is open with no claim and another host may take it
    /// ([`Sluice::another_host_takes`]), so that host can fetch it before
    /// it claims. A combination whose runs this host claimed, or that no
    /// other live host may take, stays in this host's clone
    /// (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).
    /// A branch whose records are this host's own pushes nothing.
    fn offer(
        &self,
        branch: &str,
        id: &str,
        rev: &Rev,
        runs: &[SystemRun],
        rules: &Rules,
        now: &str,
    ) -> Result<()> {
        if !rules.signed {
            return Ok(());
        }
        for run in runs
            .iter()
            .filter(|r| r.state == RunState::Open && r.claim.is_none())
        {
            if self.another_host_takes(run, rules, now)? {
                return self.seams.state.publish_candidate(branch, id, rev);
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
    /// before its sign job wrote the run's end, says so; any other, that
    /// its claim lapsed.
    fn lapse(
        &self,
        branch: &str,
        host: &str,
        now: &str,
        pools: &[crate::policy::Pool],
        remote: Option<&str>,
        claimed: Option<&str>,
    ) -> Result<Option<String>> {
        let lapsed = || format!("{host}'s claim lapsed");
        if let Some(rest) = host.strip_prefix("pool/") {
            let name = rest.split('/').next().unwrap_or_default();
            let Some(p) = job_pool(pools, name) else {
                // A pool the policy no longer names, or one it now names as
                // a pool of hosts, runs no job for it.
                return Ok(Some(lapsed()));
            };
            // A job that ended with no record, or none of the claim's title
            // past the sign-of-life bound since the claim, is a lapsed
            // claim (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).
            // A job the pool could not be asked of is read as it stood, and
            // lapses nothing.
            let job = match self.seams.tests.job(&p.kind, &p.runners, host, remote) {
                Ok(job) => {
                    self.note_pool_read(branch);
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
                } => Some(
                    why.unwrap_or_else(|| format!("{host}'s job ended with no record of its run")),
                ),
                Job::Ended { recorded: true, .. } => None,
                Job::None => claimed
                    .and_then(|at| seconds_between(at, now))
                    .is_none_or(|s| s >= self.peer.alive.as_secs_f64())
                    .then(lapsed),
                Job::Queued | Job::Running { .. } => None,
            });
        }
        let marker = self
            .seams
            .state
            .beats()?
            .remove(host)
            .map(|(m, _)| m)
            .unwrap_or_default();
        match self.seams.state.observed_beat(host)? {
            Some((m, since)) if m == marker => Ok(seconds_between(&since, now)
                .is_some_and(|s| s >= self.peer.alive.as_secs_f64())
                .then(lapsed)),
            _ => {
                self.seams.state.observe_beat(host, &marker, now)?;
                Ok(None)
            }
        }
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
        if !rules.signed {
            return Ok(());
        }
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
            if let Err(e) = self.seams.state.publish_head(branch, &s.head) {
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

        // This host's runs that ended, reported while its claim holds.
        self.report_mine(branch, false, &tip, &rules, home.as_deref(), &unmet.limits)?;
        self.report_asked(branch, &tip, &rules, home.as_deref(), &unmet.limits)?;
        // This host's checkouts released, and its ended runs closed, in the
        // round's one step. While one that no round has tried stands, it
        // claims and starts nothing
        // (`a-host-claims-no-run-while-a-place-it-left-stands`).
        self.release_round(branch, releases)?;
        if releases.left {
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
                        .find(|(_, r)| {
                            self.claimable(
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
            let Some((_, _, cost)) = next_of(&self.read_line(branch)?, &self.now()) else {
                break;
            };
            let Some(part) = self.seams.tests.hold(RunKind::Queue, branch, &cost)? else {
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
                let place = self.next_place(l);
                if let Some(part) = part.take() {
                    parts.insert(place.clone(), part);
                }
                let c = l.candidate_mut(&id).expect("a candidate");
                let r = &mut c.runs[i];
                r.state = RunState::Claimed;
                r.claim = Some(Claim::new(&me, &now));
                r.place = Some(place);
                r.declined.remove(&me);
                let system = r.system.clone();
                let combination = c.revision.clone();
                l.log(
                    &now,
                    Event::Claimed {
                        combination,
                        system,
                        host: me.clone(),
                        unanswered: None,
                    },
                );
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
                self.note_declined(l, &rules, home.as_deref(), listed, &unmet, &now);
                Ok(())
            })?;
        }
        self.perform_starts(branch, RunKind::Queue, Some(&unmet), parts, releases)?;
        if releases.left {
            return Ok(());
        }
        self.execute_asked(branch, &rules, home.as_deref(), listed, &unmet, releases)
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
        let mine: Vec<(RunOwner, Vec<usize>)> = self
            .read_line(branch)?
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
                // Through the handle its running wrote, and only that.
                let Some(handle) = c.runs[i].run.clone() else {
                    continue;
                };
                match self.seams.tests.progress(&handle)? {
                    Progress::Running => {}
                    Progress::Lost => {
                        // Ended with no outcome under this host's own claim,
                        // its checkout released and the run closed below.
                        self.update(branch, |l| {
                            let now = self.now();
                            let Some(r) = l.owner(&c.id).map(|x| x.runs[i].clone()) else {
                                return Ok(());
                            };
                            if r.holder() != Some(me.as_str()) || r.state != RunState::Running {
                                return Ok(());
                            }
                            l.log(
                                &now,
                                Event::Lost {
                                    combination: c.revision.clone(),
                                    not_run: Vec::new(),
                                },
                            );
                            let ended = with_none(&lost(&given_checks(&c, &r, rules), LOST), &now);
                            end_run(l, &c.id, i, ended, &now);
                            Ok(())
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
                let mut lacking = Vec::new();
                for (i, handle, report) in &finished {
                    let r = &x.runs[*i];
                    // A report under a claim this host no longer
                    // holds is never written.
                    if r.holder() != Some(me.as_str()) || r.state != RunState::Running {
                        continue;
                    }
                    let lacks =
                        self.finish_run(l, &x, *i, handle, report.clone(), rules, home, &now)?;
                    lacking.push((*i, lacks));
                }
                hold_on_lacking(l, &c.id, &lacking, &now);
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
        // `bound` stay for the leads of older sluices (design 8 of
        // `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
        // A drained host starts no run, so it shows no room: no allocation,
        // which a lead of any version counts as none, and a bound that its
        // runs fill
        // (`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).
        let room = self.seams.tests.host_room()?;
        let held = self.seams.tests.running()?.total();
        let mut beat = serde_json::json!({
            "host": self.peer.name,
            "signer": self.peer.signer,
            "system": home,
            "systems": self.peer.systems,
            "held": held,
            "at": self.now(),
        });
        if room.drained {
            beat["drained"] = true.into();
            beat["bound"] = held.into();
        } else {
            beat["bound"] = self.seams.tests.bound()?.into();
            beat["allocation"] = serde_json::to_value(room.allocation)?;
            beat["holds"] = serde_json::to_value(room.holds)?;
            beat["share"] = room.share.into();
        }
        self.seams
            .state
            .beat(&self.peer.name, beat.to_string().as_bytes())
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

    /// What `levelled` says of this host's copy, in `line`: a copy left
    /// behind is this host's entry in `copies`, logged once for each value,
    /// landing and why; one that holds the landing takes the entry out,
    /// logged when there was one. Whether `line` changed.
    fn note_copy(&self, line: &mut Line, landed: &Rev, levelled: &Levelled, now: &str) -> bool {
        let host = self.peer.name.clone();
        match levelled {
            Levelled::Itself => false,
            Levelled::Holds => {
                if line.doc.copies.remove(&host).is_none() {
                    return false;
                }
                line.log(
                    now,
                    Event::CopyLevelled {
                        host,
                        at: landed.clone(),
                    },
                );
                true
            }
            Levelled::Behind { at, why } => {
                let since = match line.doc.copies.get(&host) {
                    Some(e) if e.at == *at && e.lacks == *landed && e.why == *why => return false,
                    Some(e) => e.since.clone(),
                    None => now.to_string(),
                };
                line.log(
                    now,
                    Event::CopyBehind {
                        host: host.clone(),
                        at: at.clone(),
                        lacks: landed.clone(),
                        why: why.clone(),
                    },
                );
                line.doc.copies.insert(
                    host,
                    CopyBehind {
                        at: at.clone(),
                        lacks: landed.clone(),
                        why: why.clone(),
                        since,
                    },
                );
                true
            }
        }
    }

    /// [`Sluice::note_copy`] in a write of its own, made only when it
    /// changes the records.
    fn record_copy(&self, branch: &str, landed: &Rev, levelled: &Levelled) -> Result<()> {
        let now = self.now();
        if !self.note_copy(&mut self.read_line(branch)?, landed, levelled, &now) {
            return Ok(());
        }
        self.update(branch, |l| Ok(self.note_copy(l, landed, levelled, &now)))?;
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

    /// The name of the next place on the branch.
    fn next_place(&self, line: &mut Line) -> String {
        let place = format!("sluice/try/{}/{}", line.branch, line.doc.next_place);
        line.doc.next_place += 1;
        place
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

/// Each check of `outcomes` that has none, with why.
fn unjudged_in(outcomes: &BTreeMap<String, CheckOutcome>) -> Vec<NotRun> {
    let none = |(task, o): (&String, &CheckOutcome)| match o {
        CheckOutcome::None { why } => Some(NotRun {
            task: task.clone(),
            reason: why.clone(),
            key: None,
        }),
        _ => None,
    };
    outcomes.iter().filter_map(none).collect()
}

/// The checks run `i` of `c` left not run, `not_run`, read from its report
/// alone and no run handle; a check judged by nothing among them. `judged`
/// says a check failed on its own result or the time limit ended the
/// run. Unjudged and under the bound, the checks have no
/// outcome, the run's loss is logged, and nobody is blamed
/// (`a-check-the-run-did-not-judge-has-no-outcome`): `None`, and the
/// caller ends the run with no outcome for them, which its follow-up runs
/// again; the run keeps that `host`, the host reading it, had no outcome
/// of it, on the run's system, and each check not run with why, until its
/// follow-up's report is read. Past the bound, or judged, each check is
/// returned named with why, to be read as failed
/// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
#[allow(clippy::too_many_arguments)]
fn read_not_run(
    line: &mut Line,
    c: &RunOwner,
    i: usize,
    not_run: &[NotRun],
    judged: bool,
    system: Option<&str>,
    host: &str,
    now: &str,
) -> Option<Vec<FailedTask>> {
    let named = count_not_run(line, c, i, not_run, judged, system, host);
    if named.is_none() {
        line.log(
            now,
            Event::Lost {
                combination: c.revision.clone(),
                not_run: not_run.to_vec(),
            },
        );
    }
    named
}

/// [`read_not_run`]'s count alone, for a run whose own line says how it
/// was lost: a claim that lapsed, its executor stopping before it reported
/// or its pool losing its job before the run's record was written, counts
/// toward the runs in a row as a check that could not run does
/// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
/// Under the bound, `None`, the run keeping that `host` had no outcome of
/// it, each check with why; past it, each check named with why, to be
/// read as failed.
fn count_not_run(
    line: &mut Line,
    c: &RunOwner,
    i: usize,
    not_run: &[NotRun],
    judged: bool,
    system: Option<&str>,
    host: &str,
) -> Option<Vec<FailedTask>> {
    let x = line.owner_mut(&c.id).expect("a read candidate");
    if !judged {
        *x.not_run_runs += 1;
        if *x.not_run_runs < NOT_RUN_BOUND {
            let xr = &mut x.runs[i];
            xr.lost = Some(LostRun {
                host: host.to_string(),
                system: xr.system.clone(),
                not_run: not_run.to_vec(),
            });
            return None;
        }
    }
    Some(
        not_run
            .iter()
            .map(|n| FailedTask {
                task: n.task.clone(),
                hash: String::new(),
                log: None,
                flaky: None,
                system: system.map(str::to_string),
                not_run: Some(n.reason.clone()),
                failed_by: Vec::new(),
                unsigned: None,
                unsigned_pass: None,
                settings: Vec::new(),
            })
            .collect(),
    )
}

/// An error a start reads nothing of and passes on, ending the round: a
/// remote that could not answer, a read of it refused, or the process
/// stopped part way through the act.
pub(crate) fn passes_through(e: &anyhow::Error) -> bool {
    sluice_seams::unanswered(e) || read_refused(e).is_some() || sluice_seams::stopped(e)
}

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

/// Run `i` of `owner`, which could not start on `host`, a host or
/// `pool/<pool>`, at the step `failed` names, noted in `l` as the queue's
/// own fault with the wait it begins; whether there is one more line of it
/// to tell the operator, as it begins or its step changes
/// (`a-run-whose-gate-never-started-blames-no-one`).
fn note_unstarted(
    l: &mut Line,
    host: &str,
    owner: &RunOwner,
    i: usize,
    failed: &StartFailed,
    now: &str,
) -> bool {
    let run = &owner.runs[i];
    let first = l.doc.first_combination().cloned();
    let unstarted = start_failures::Unstarted {
        host,
        system: run.system.as_deref(),
        asked: owner.asked(),
        step: &failed.step,
        words: &failed.words,
        claimed: run.claim.as_ref().map(|c| c.at.as_str()),
        first: first.as_ref(),
    };
    let lines = start_failures::note(&mut l.doc.start_failures, &unstarted, now);
    let begun = !lines.is_empty();
    for line in lines {
        l.log(now, line);
    }
    begun
}

/// Tell the operator of what [`note_unstarted`] noted.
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

/// Whether `host`, a host or `pool/<pool>`, waits at `now` to try `line`'s
/// branch again on the system of `run`, a combination's or `asked` for.
fn waits_there(line: &Line, host: &str, run: &SystemRun, asked: bool, now: &str) -> bool {
    let first = line.doc.first_combination();
    let standing = &line.doc.start_failures;
    start_failures::waits(standing, host, run.system.as_deref(), asked, first, now).is_some()
}

/// What a run whose tests never started is named by where neither it nor
/// its gate names a check: the tests its policy's `[tests]` would have
/// run.
const UNNAMED_TESTS: &str = "[tests]";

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

/// The checks run `r`, one of those `c` holds, was given: its own, or where
/// it names none, every check the gate asks of `c` ([`gate_of`]).
fn given_checks(c: &dyn HoldsRuns, r: &SystemRun, rules: &Rules) -> Vec<String> {
    match r.checks.is_empty() {
        true => gate_of(c, rules).require,
        false => r.checks.clone(),
    }
}

/// The gate `rules` as `c` is asked for it: less each check it drops with
/// its task (`not_asked`), of which no result is asked for
/// (`a-check-dropped-with-its-task-asks-for-no-result`). Every reader of
/// what a combination needs reads this one, so none can differ.
fn gate_of(c: &dyn HoldsRuns, rules: &Rules) -> Rules {
    let mut rules = rules.clone();
    if c.not_asked().is_empty() {
        return rules;
    }
    let keep = |check: &String| !c.not_asked().contains(check);
    let mut lines = rules.require_lines.iter();
    let lines = rules
        .require
        .iter()
        .map(|check| (keep(check), lines.next()))
        .filter_map(|(kept, line)| line.copied().filter(|_| kept))
        .collect();
    rules.require.retain(keep);
    rules.require_lines = lines;
    rules
}

/// The run that `r`, one of `runs`, first follows, itself where it follows
/// none, and the tasks that the ends of the runs before it name as never
/// cached.
fn first_run<'r>(runs: &'r [SystemRun], r: &'r SystemRun) -> (&'r SystemRun, BTreeSet<&'r str>) {
    let mut first = r;
    let mut never_cached = BTreeSet::new();
    while let Some(before) = first.follows.and_then(|n| runs.get(n)) {
        first = before;
        let ended = first.ended.iter().flat_map(|e| &e.never_cached);
        never_cached.extend(ended.map(String::as_str));
    }
    (first, never_cached)
}

/// The checks whose places `r`, one of the runs `c` holds, is held to:
/// those it was given, where the run it first follows was given each of
/// them, else that run's. A follow-up names the tasks left undecided, which
/// a run may have reached through a tag of its own, and such a task's name
/// alone would say nothing of where its tag may run
/// (`a-policy-lists-where-a-check-may-run@840893b4924b`).
fn placed_checks(c: &dyn HoldsRuns, r: &SystemRun, rules: &Rules) -> Vec<String> {
    let given = given_checks(c, r, rules);
    let first = given_checks(c, first_run(c.runs(), r).0, rules);
    match given.iter().all(|c| first.contains(c)) {
        true => given,
        false => first,
    }
}

/// The pool `name` of `pools`, where sluice starts jobs for it.
fn job_pool<'p>(pools: &'p [crate::policy::Pool], name: &str) -> Option<&'p crate::policy::Pool> {
    pools.iter().find(|p| p.name == name && p.starts_jobs())
}

/// A candidate's runs read together, each run and its follow-ups as one,
/// each check by its last outcome.
#[derive(Default)]
struct RunsRead {
    /// A check failed in some run: read at once.
    failed: bool,
    /// The time limit ended some run: read at once.
    timed_out: bool,
    /// Some run ended with no live executor that may take it: read at
    /// once, with no follow-up.
    untaken: bool,
    /// Some run has not ended, or ended with checks undecided.
    waiting: bool,
    /// Each run, by its index, ended with checks undecided and followed by
    /// none: those checks, and whether any of them was unproven.
    follow: Vec<(usize, Vec<String>, bool)>,
}

/// What an affected reading rules out for one combination
/// ([`Sluice::unaffected`]); nothing by default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Unaffected {
    /// The required checks that the combination cannot change.
    checks: BTreeSet<String>,
    /// The reading named no required check at all.
    nothing_read: bool,
}

/// Why a run bound for a pool ended with no job, each of its checks passed.
pub(crate) const NOTHING_READ: &str = "its combination changes nothing it reads, so nothing ran";

/// Whether `ended` holds no outcome at all and says neither that its time
/// limit ended it nor that nothing took it.
fn empty(ended: &Ended) -> bool {
    ended.outcomes.is_empty() && !ended.timed_out && !ended.untaken
}

/// `runs` read over each run and its follow-ups. An end that holds no
/// outcome at all is undecided, whichever path wrote it: each check the run
/// was given has none, or, where it was given none by name, every check of
/// it (`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`). It is a
/// pass only for a run given no check by name where `may_plan_none`: the
/// gate names no check either, and the suite is no one command, so a run
/// that passed may have planned no task.
fn read_runs(runs: &[SystemRun], may_plan_none: bool) -> RunsRead {
    let mut read = RunsRead::default();
    let every = EVERY_CHECK.to_string();
    let nothing = CheckOutcome::None { why: NO_END.into() };
    for root in (0..runs.len()).filter(|n| runs[*n].follows.is_none()) {
        let mut chain = vec![root];
        let mut cur = root;
        while let Some(next) = runs.iter().position(|r| r.follows == Some(cur)) {
            chain.push(next);
            cur = next;
        }
        let mut last: BTreeMap<&String, &CheckOutcome> = BTreeMap::new();
        let mut done = true;
        for &n in &chain {
            // A run given every check decides again what stands for every
            // check of the run before it.
            if runs[n].checks.is_empty() {
                last.retain(|c, _| ![EVERY_CHECK, UNNAMED_TESTS].contains(&c.as_str()));
            }
            match &runs[n].ended {
                Some(e) if runs[n].state.done() => {
                    // A run its time limit ended reads as timed out,
                    // whatever of it failed.
                    read.timed_out |= e.timed_out;
                    read.untaken |= e.untaken;
                    for (check, outcome) in &e.outcomes {
                        read.failed |= *outcome == CheckOutcome::Failed && !e.timed_out;
                        last.insert(check, outcome);
                    }
                    if e.outcomes.is_empty() {
                        match runs[n].checks.is_empty() {
                            true if may_plan_none => {}
                            true => last.extend([(&every, &nothing)]),
                            false => last.extend(runs[n].checks.iter().map(|c| (c, &nothing))),
                        }
                    }
                }
                _ => done = false,
            }
        }
        if !done {
            read.waiting = true;
            continue;
        }
        let undecided: Vec<(&String, &CheckOutcome)> = last
            .into_iter()
            .filter(|(_, o)| **o != CheckOutcome::Passed)
            .collect();
        if !undecided.is_empty() {
            read.waiting = true;
            let unproven = undecided.iter().any(|(_, o)| **o == CheckOutcome::Unproven);
            // A follow-up of [`EVERY_CHECK`] is given every check, and so is
            // one of a run given none by name whose tests never started.
            let whole = |c: &String| {
                c == EVERY_CHECK || (c == UNNAMED_TESTS && runs[cur].checks.is_empty())
            };
            let checks = undecided
                .into_iter()
                .map(|(c, _)| c.clone())
                .filter(|c| !whole(c))
                .collect();
            read.follow.push((cur, checks, unproven));
        }
    }
    read
}

/// Why a run claimed and not started for want of the host's room ended
/// with no outcome.
const AT_BOUND: &str = "the host had no room for it";

/// Run `i` of candidate `cand` in `l` written ended with `ended`, and
/// closed in the same write where it holds no checkout, each logged.
fn end_run(l: &mut Line, cand: &str, i: usize, ended: Ended, now: &str) {
    // A run that decided nothing counts on each submission it held.
    if l.owner(cand).is_some_and(|x| i < x.runs.len()) {
        l.count_no_outcome(cand, &ended);
    }
    let Some(x) = l.owner_mut(cand) else {
        return;
    };
    let combination = x.revision.clone();
    let Some(xr) = x.runs.get_mut(i) else {
        return;
    };
    let why = ended.why.clone();
    xr.state = RunState::Ended;
    xr.ended = Some(ended);
    let system = xr.system.clone();
    let closes = xr.place.is_none();
    if closes {
        xr.state = RunState::Closed;
        xr.closed = Some(now.to_string());
    }
    l.log(
        now,
        Event::Ended {
            combination: combination.clone(),
            system: system.clone(),
            run: i,
            why,
        },
    );
    if closes {
        l.log(
            now,
            Event::Closed {
                combination,
                system,
                run: i,
            },
        );
    }
}

/// Run `i` of `id` in `line`, open, with the checks `spared` of it ended
/// passed with no job, saying that nothing ran and why. Where they are
/// all it holds, the run itself is ended, and `true` returned: no job
/// starts for it. Otherwise it keeps the rest, for its job, and they are
/// ended in a run of their own, of the same system.
fn end_spared(line: &mut Line, id: &str, i: usize, spared: &[String], now: &str) -> bool {
    let x = line.candidate_mut(id).expect("an open run's candidate");
    let whole = spared.len() == x.runs[i].checks.len();
    let n = match whole {
        true => i,
        false => {
            let run = &mut x.runs[i];
            run.checks.retain(|check| !spared.contains(check));
            let own = SystemRun {
                checks: spared.to_vec(),
                opened: Some(now.to_string()),
                declined: BTreeMap::new(),
                lost: None,
                ..run.clone()
            };
            let (combination, system) = (x.revision.clone(), own.system.clone());
            x.runs.push(own);
            let n = x.runs.len() - 1;
            line.log(
                now,
                Event::Opened {
                    combination,
                    system,
                    run: n,
                },
            );
            n
        }
    };
    let run = &mut line.candidate_mut(id).expect("read above").runs[n];
    // Why the run before it had no outcome is said no more, as once a
    // report is read.
    run.lost = None;
    let ended = Ended {
        at: now.to_string(),
        outcomes: spared
            .iter()
            .map(|check| (check.clone(), CheckOutcome::Passed))
            .collect(),
        timed_out: false,
        why: Some(NOTHING_READ.into()),
        untaken: false,
        never_cached: Vec::new(),
        settings: Vec::new(),
    };
    end_run(line, id, n, ended, now);
    whole
}

/// Each of `checks` with no outcome for `why`, the run having ended before
/// it reported (`a-run-whose-executor-stopped-has-no-outcome`). A run that
/// was given no check by name, on a branch that names no required check,
/// has [`EVERY_CHECK`] with no outcome, so its follow-up
/// runs every check again and a lost run is never read as passed
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
fn lost(checks: &[String], why: &str) -> Vec<NotRun> {
    let every = [EVERY_CHECK.to_string()];
    let checks = match checks.is_empty() {
        true => &every[..],
        false => checks,
    };
    checks
        .iter()
        .map(|task| NotRun {
            task: task.clone(),
            reason: why.into(),
            key: None,
        })
        .collect()
}

/// What a run that was given no check by name has with no outcome where
/// it decided nothing: every check that it runs. A run given every check
/// decides it again.
const EVERY_CHECK: &str = "every check of the run";

/// Whether `check`, as a run's end names it, stands for every check of the
/// run and is no check's name.
pub(crate) fn stands_for_every(check: &str) -> bool {
    check == EVERY_CHECK || check == UNNAMED_TESTS
}

/// The end of run `i` of `c` whose claim lapsed on `host`, each of its
/// checks in `none` with why: counted toward the runs in a row, with no
/// outcome under the bound, its follow-up holding them, and past it each
/// named failed with why, as a run whose checks could not run is
/// ([`read_not_run`]). Nothing of it is recorded under a key. With its end,
/// the checks the bound named failed, for the caller to add to the
/// candidate's ([`add_failed`]); `None` under the bound.
fn lapsed_end(
    line: &mut Line,
    c: &RunOwner,
    i: usize,
    none: &[NotRun],
    system: Option<&str>,
    host: &str,
    now: &str,
) -> (Ended, Option<Vec<FailedTask>>) {
    match count_not_run(line, c, i, none, false, system, host) {
        Some(named) => (failing(&named, now), Some(named)),
        None => (with_none(none, now), None),
    }
}

/// `failed` added to what failed under `cand`, in its run `i`.
fn add_failed(line: &mut Line, cand: &str, i: usize, failed: Vec<FailedTask>) {
    line.add_failed(cand, i, failed);
}

/// The end of a run with no outcome for each check of `none`, with why,
/// the first its cause.
fn with_none(none: &[NotRun], now: &str) -> Ended {
    Ended {
        at: now.to_string(),
        outcomes: none
            .iter()
            .map(|n| {
                (
                    n.task.clone(),
                    CheckOutcome::None {
                        why: n.reason.clone(),
                    },
                )
            })
            .collect(),
        timed_out: false,
        why: none.first().map(|n| n.reason.clone()),
        untaken: false,
        never_cached: Vec::new(),
        settings: Vec::new(),
    }
}

/// The end of a run whose checks `named` are read failed, each failed.
fn failing(named: &[FailedTask], now: &str) -> Ended {
    Ended {
        at: now.to_string(),
        outcomes: named
            .iter()
            .map(|f| (f.task.clone(), CheckOutcome::Failed))
            .collect(),
        timed_out: false,
        why: None,
        untaken: false,
        never_cached: Vec::new(),
        settings: Vec::new(),
    }
}

/// Why a run whose replays no counted pass proved ended with
/// checks undecided.
const UNPROVEN: &str = "a replay no counted pass proved";

/// Why a check that passed has no outcome, where the check profile gives no
/// words of its own for it.
const NOT_BORNE_OUT: &str = "it passed, but no signed result on this combination bears it out";

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: why a
/// check whose key names a file the combination's tree does not hold has no
/// outcome, after the check profile's words `why`.
pub fn key_held_why(why: &str) -> String {
    format!("{why}, so the branch holds until a revision of it changes the check's inputs")
}

/// Whether a run of `c` failed on files its combination has: a check read
/// failed on a key its tree bears out, or by a task that did, or the time
/// limit ended the run. A forged key's failure, and a check the bound on
/// runs in a row reads failed, which carries no key, are none.
fn failed_on_its_files(c: &Candidate) -> bool {
    let on_key = |f: &FailedTask| !f.hash.is_empty() && f.not_run.is_none() && f.unsigned.is_none();
    let by = |task: &String| c.failed.iter().any(|f| f.task == *task && on_key(f));
    c.runs
        .iter()
        .any(|r| r.ended.as_ref().is_some_and(|e| e.timed_out))
        || c.failed
            .iter()
            .any(|f| on_key(f) || f.failed_by.iter().any(by))
}

/// Whether a combination ahead of `c`, of fewer of the same entries, failed
/// and its entry is still to be blamed: `c`'s entries hold that one, which
/// a hold would take out of the chain unblamed.
fn failure_ahead(line: &Line, c: &Candidate) -> bool {
    let held = line.doc.key_held.as_ref().map_or(&[][..], |h| &h.ids);
    line.doc.candidates.iter().any(|x| {
        x.on == c.on
            && x.submissions.len() < c.submissions.len()
            && c.submissions.starts_with(&x.submissions)
            && (x.state.failed() || failed_on_its_files(x))
            && !x.submissions.iter().all(|id| held.contains(id))
    })
}

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: the
/// branch holds on what `lacking` gives, each run of candidate `id` just
/// read with its checks whose keys name a file the tree does not hold. A
/// failure is reported before a hold: where a run of the candidate failed
/// on files it has, or one ahead of it failed and is still to be blamed,
/// nothing is held. Where the branch holds, each such check's end says so.
fn hold_on_lacking(
    line: &mut Line,
    id: &str,
    lacking: &[(usize, Vec<sluice_seams::Refused>)],
    now: &str,
) {
    let Some(on) = lacking.iter().find_map(|(_, l)| l.first()) else {
        return;
    };
    let c = line.candidate(id).expect("a read candidate").clone();
    if failed_on_its_files(&c) || failure_ahead(line, &c) {
        return;
    }
    let x = line.candidate_mut(id).expect("a read candidate");
    for (i, refused) in lacking {
        let Some(ended) = x.runs[*i].ended.as_mut() else {
            continue;
        };
        for r in refused {
            if let Some(CheckOutcome::None { why }) = ended.outcomes.get_mut(&r.task) {
                *why = key_held_why(&r.why);
            }
            if ended.why.as_ref() == Some(&r.why) {
                ended.why = Some(key_held_why(&r.why));
            }
        }
    }
    hold_on_key(line, &c, on, now);
}

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: the
/// branch holds on `r`, a check of candidate `c` whose key names a file the
/// tree does not hold. A hold that stands takes `c`'s entries in; one that
/// opens is logged once, naming them.
fn hold_on_key(line: &mut Line, c: &Candidate, r: &sluice_seams::Refused, now: &str) {
    let file = r.file.clone().expect("a file the tree does not hold");
    if let Some(h) = &mut line.doc.key_held {
        for id in &c.submissions {
            if !h.ids.contains(id) {
                h.ids.push(*id);
            }
        }
        return;
    }
    line.log(
        now,
        Event::KeyHeld {
            check: r.task.clone(),
            file: file.clone(),
            combination: c.revision.clone(),
            ids: c.submissions.clone(),
        },
    );
    line.doc.key_held = Some(KeyHold {
        check: r.task.clone(),
        file,
        why: r.why.clone(),
        at: c.on.clone(),
        ids: c.submissions.clone(),
        since: now.into(),
        told: Vec::new(),
    });
}

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// each entry the branch's hold on a key keeps waiting and that was not told
/// of it is told once: its notice queued for the round's outbox, and the
/// entry kept with the hold as told, in one write. Where they are the first
/// told of it, the line the host's log says of the hold once that write
/// stands, for the branch's operator.
fn tell_of_hold(line: &mut Line, repository: &str) -> Option<String> {
    let kept = line.kept_by_hold();
    let hold = line.doc.key_held.as_mut()?;
    let first = hold.told.is_empty();
    let untold: Vec<u64> = kept
        .into_iter()
        .filter(|id| !hold.told.contains(id))
        .collect();
    if untold.is_empty() {
        return None;
    }
    hold.told.extend(&untold);
    let hold = hold.clone();
    for id in untold {
        line.push_outcome(OutboxItem {
            id: hold.notice_key(id),
            submission: id,
            outcome: hold.told_as(),
        });
    }
    first.then(|| {
        format!(
            "{repository}: {branch} holds on {check}, which read {file}, and its combination \
             does not have {file} as {check} read it: nobody is blamed, and sluice status \
             {branch} shows what waits",
            branch = line.branch,
            check = hold.check,
            file = hold.file,
        )
    })
}

/// Why a run whose results count for nothing for the branch's gate ended
/// with no outcome for them.
const UNCOUNTED: &str = "no result of it counts for the branch's gate";

/// Why a run whose executor stopped before it reported ended with
/// no outcome.
const LOST: &str = "its executor stopped before it reported";

/// Why a run whose end holds no outcome, where a pass would name one, has
/// none.
const NO_END: &str = "its run ended with no outcome for any check";

/// Each check of a run by its outcome in its end: every task its report
/// names, which are of the checks it was given alone
/// ([`Sluice::of_given`]), passed unless `v` read it failed or unproven;
/// each check with none, `none`, with why; a task whose results count for
/// nothing here with none; and each check the run was given, `given`, a
/// tag among them, passed where the run passed or its report named a task
/// of it, and otherwise none, its report holding nothing for it. Empty
/// only for a run its time limit ended, and for one that passed having
/// been given no check and planned no task.
fn outcomes_of(
    given: &[String],
    v: &verdict::Verdict,
    report: &RunReport,
    none: &[NotRun],
) -> BTreeMap<String, CheckOutcome> {
    let mut outcomes: BTreeMap<String, CheckOutcome> = BTreeMap::new();
    for t in &report.tasks {
        outcomes.insert(t.task.clone(), CheckOutcome::Passed);
    }
    for n in none {
        outcomes.insert(
            n.task.clone(),
            CheckOutcome::None {
                why: n.reason.clone(),
            },
        );
    }
    for task in &v.missing {
        outcomes.insert(
            task.clone(),
            CheckOutcome::None {
                why: UNCOUNTED.into(),
            },
        );
    }
    for u in &v.unproven {
        outcomes.insert(u.task.clone(), CheckOutcome::Unproven);
    }
    for f in &v.failed {
        outcomes.insert(f.task.clone(), CheckOutcome::Failed);
    }
    let named = !report.tasks.is_empty() || !v.failed.is_empty();
    for check in given {
        outcomes
            .entry(check.clone())
            .or_insert_with(|| match v.passed || named {
                true => CheckOutcome::Passed,
                false => CheckOutcome::None {
                    why: verdict::NO_OUTCOME.into(),
                },
            });
    }
    // A run that did not pass reads as one that did not, whatever it was
    // given.
    if !v.passed && !v.timed_out && outcomes.values().all(|o| *o == CheckOutcome::Passed) {
        outcomes.insert(
            UNNAMED_TESTS.into(),
            CheckOutcome::None {
                why: verdict::NO_OUTCOME.into(),
            },
        );
    }
    outcomes
}

/// Why a run no host turned down, with no live executor that may take it,
/// ended at the time limit.
const NO_LIVE_HOST: &str = "no host that may take it was live";

/// What a run no host took before its time limit waited for, each host
/// that turned it down, for its engine or a limit its executor cannot
/// hold, named with why.
fn waited_for(declined: &BTreeMap<String, String>) -> String {
    let hosts: Vec<String> = declined.iter().map(|(h, w)| format!("{h}: {w}")).collect();
    format!(
        "no host that could run its tests as its policy asks took them: {}",
        hosts.join("; ")
    )
}

/// Whether this host's executor takes `run`: one for any system, or for
/// the system it is.
fn ours(run: &SystemRun, home: Option<&str>) -> bool {
    match run.system.as_deref() {
        None => true,
        Some(s) => Some(s) == home,
    }
}

/// A candidate's runs, one per system its gate names for some required
/// check and per list of places its checks may run in, each holding the
/// checks that need that system and may run in those places
/// (`a-pass-on-one-system-never-stands-for-another`,
/// `a-policy-lists-where-a-check-may-run@840893b4924b`). The checks are
/// grouped by [`Rules::places_of`] first, those no `[runs_on]` key names a
/// group of their own, and the groups go in one order, that group first,
/// so a combination's runs are numbered the same on every host and a
/// policy with no `[runs_on]` opens the runs it did. Within a group, the
/// checks that need no system ride in this host's run where it has one,
/// else the first, or make a run of their own for any system when no
/// check of the group names one.
fn open_runs(rules: &Rules, home: Option<&str>) -> Vec<SystemRun> {
    let mut groups: BTreeMap<Option<BTreeSet<CheckPlace>>, Vec<String>> = BTreeMap::new();
    for check in &rules.require {
        groups
            .entry(rules.places_of(check))
            .or_default()
            .push(check.clone());
    }
    if groups.is_empty() {
        groups.insert(None, Vec::new());
    }
    groups
        .into_values()
        .flat_map(|checks| runs_by_system(rules, home, checks))
        .collect()
}

/// The runs of `checks`, which may all run in the same places: one per
/// system some of them needs, the checks that need none in this host's run
/// where it has one, else the first, or one run for any system when none
/// of them names a system.
fn runs_by_system(rules: &Rules, home: Option<&str>, checks: Vec<String>) -> Vec<SystemRun> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut any = Vec::new();
    for check in checks {
        let systems = rules.systems_of(&check);
        if systems.is_empty() {
            any.push(check.clone());
        }
        for s in systems {
            by.entry(s.clone()).or_default().push(check.clone());
        }
    }
    system_runs(home, by, any)
}

/// The runs a candidate `c` lacks under the gate `rules`, the gate in force
/// on the revision it lands onto: each required check, on each system the
/// gate names for it or on any one where it names none, that no run of `c`
/// on that system was given or ended with an outcome for, in runs grouped
/// as [`open_runs`] groups a combination's
/// (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`,
/// `a-pass-on-one-system-never-stands-for-another@d3e870c68add`). None
/// where its runs hold every one, as the runs a combination opens under the
/// same gate do.
fn lacking_runs(c: &Candidate, rules: &Rules, home: Option<&str>) -> Vec<SystemRun> {
    let rules = &gate_of(c, rules);
    let holds = |check: &str, system: Option<&str>| {
        c.runs
            .iter()
            .filter(|r| system.is_none() || r.system.as_deref() == system)
            .any(|r| {
                r.checks.iter().any(|x| x == check)
                    || r.ended
                        .as_ref()
                        .is_some_and(|e| e.outcomes.contains_key(check))
            })
    };
    type Lacking = (BTreeMap<String, Vec<String>>, Vec<String>);
    let mut groups: BTreeMap<Option<BTreeSet<CheckPlace>>, Lacking> = BTreeMap::new();
    for check in &rules.require {
        let (by, any) = groups.entry(rules.places_of(check)).or_default();
        let systems = rules.systems_of(check);
        if systems.is_empty() && !holds(check, None) {
            any.push(check.clone());
        }
        for s in systems.iter().filter(|s| !holds(check, Some(s.as_str()))) {
            by.entry(s.clone()).or_default().push(check.clone());
        }
    }
    groups
        .into_values()
        .filter(|(by, any)| !by.is_empty() || !any.is_empty())
        .flat_map(|(by, any)| system_runs(home, by, any))
        .collect()
}

/// Whether the verdict that `intent`'s last commit names, the one its
/// landing is covered by, was judged under the gate `rules` that the landed
/// revision carries: its candidate's runs hold a result for every check on
/// every system that gate requires
/// (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).
/// Not where `candidates`, the branch's as the landing found them, hold no
/// such candidate.
fn judged_under(candidates: &[Candidate], intent: &LandingIntent, rules: Option<&Rules>) -> bool {
    let Some(tested) = intent.commits.last().map(|c| &c.tested) else {
        return false;
    };
    let Some(c) = candidates.iter().find(|c| c.revision == *tested) else {
        return false;
    };
    rules.is_none_or(|rules| lacking_runs(c, rules, None).is_empty())
}

/// One run for each system `by` names, holding its checks, with the checks
/// of `any`, which need no system, in this host's run where it has one,
/// else the first; or one run for any system holding `any` where `by`
/// names none.
fn system_runs(
    home: Option<&str>,
    mut by: BTreeMap<String, Vec<String>>,
    any: Vec<String>,
) -> Vec<SystemRun> {
    let run = |system: Option<String>, checks: Vec<String>| SystemRun {
        system,
        checks,
        state: RunState::Open,
        place: None,
        run: None,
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
    };
    if by.is_empty() {
        return vec![run(None, any)];
    }
    if !any.is_empty() {
        let at = home
            .filter(|h| by.contains_key(*h))
            .map(str::to_string)
            .unwrap_or_else(|| by.keys().next().expect("a system").clone());
        let checks = by.get_mut(&at).expect("a system");
        for c in any {
            if !checks.contains(&c) {
                checks.push(c);
            }
        }
    }
    by.into_iter().map(|(s, c)| run(Some(s), c)).collect()
}

impl Sluice<'_> {
    /// Where `task`'s output in the recorded run `r` is kept, as its
    /// branch's records name it: on the candidate that ran it, or on the
    /// submission blamed for it, live or finished. A session run's is on
    /// its place, not here.
    fn kept_log(&self, line: &Line, task: &str, r: &Recorded) -> Result<Option<String>> {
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
        // The same head on the same revision is the same combination, so
        // a candidate of it may be this run's own, with nothing kept yet.
        let held = line
            .doc
            .candidates
            .iter()
            .filter(|c| &c.revision == on)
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
        let blamed = log.iter().rev().find_map(|l| match &l.event {
            Event::Blamed { id, combination } if combination == on => Some(*id),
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

/// What stands, on one combination, for a check that its run passed, as
/// [`SignedResults::stands`] reads it. The end of a run and the landing both
/// ask it, and each takes its own step on the answer.
enum Stands<'r> {
    /// A result the gate counts.
    Counted,
    /// Results by these signers alone, none of whom the policy lists.
    NotTrusted(BTreeSet<&'r str>),
    /// Results by these signers alone, whom the policy lists and the places
    /// of the task do not admit.
    NotAdmitted(BTreeSet<&'r str>),
    /// A counted signer's replay that no counted pass of its key proves.
    UnprovenReplay,
    /// A counted signer's fail alone.
    Failed,
    /// No result at all.
    None,
}

impl Stands<'_> {
    /// Whether a run's end runs the check again: nothing here stands for its
    /// pass, and another run may record what does. A result by a signer the
    /// gate does not count is no reason to, since the same host would sign
    /// the next one alike
    /// (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`).
    fn runs_again(&self) -> bool {
        match self {
            Stands::Counted | Stands::NotTrusted(_) | Stands::NotAdmitted(_) => false,
            Stands::UnprovenReplay | Stands::Failed | Stands::None => true,
        }
    }

    /// Why a landing counts no pass of the check; `None` where it counts
    /// one. `policy` names the branch and the revision its gate was read at,
    /// which trusts `trust`, and `places` are the task's.
    fn why_not(
        &self,
        policy: &str,
        trust: &str,
        places: Option<&BTreeSet<CheckPlace>>,
    ) -> Option<String> {
        let names = |by: &BTreeSet<&str>| by.iter().copied().collect::<Vec<_>>().join(", ");
        Some(match self {
            Stands::Counted => return None,
            Stands::UnprovenReplay => {
                "its signed result on this combination is a replay that no pass a signer \
                 it trusts signed for its key proves"
                    .to_string()
            }
            Stands::Failed => "its signed result on this combination failed".to_string(),
            Stands::NotAdmitted(by) => {
                let runs_in: Vec<String> = places
                    .into_iter()
                    .flatten()
                    .map(|p| p.to_string())
                    .collect();
                format!(
                    "its results on this combination are signed by {}, which its [runs_on] \
                     does not admit: it runs only in {}",
                    names(by),
                    runs_in.join(", ")
                )
            }
            Stands::NotTrusted(by) => format!(
                "its results on this combination are signed by {}, which {policy} \
                 does not trust: it trusts {trust}",
                names(by)
            ),
            Stands::None => format!(
                "no result of it on this combination is signed by a signer {policy} \
                 trusts ({trust})"
            ),
        })
    }
}

/// The signed results that the checks of one combination are read against,
/// under the branch's `rules` and its `list` of quarantined tests; `home` is
/// the host's own system, which a result that names none is read on.
struct SignedResults<'r> {
    results: &'r [ResultLine],
    combination: &'r Rev,
    rules: &'r Rules,
    home: Option<&'r str>,
    list: &'r verdict::List,
}

impl<'r> SignedResults<'r> {
    /// Whether the places of a result's task admit its signer.
    fn admitted(&self, r: &ResultLine, places: Option<&BTreeSet<CheckPlace>>) -> bool {
        r.signer
            .as_deref()
            .is_some_and(|s| self.rules.admits(places, s))
    }

    fn trusted(&self, r: &ResultLine) -> bool {
        r.signer.as_deref().is_some_and(|s| {
            let confined = r.executor.as_ref().is_some_and(|e| e.confined);
            self.rules
                .trusts_signed(s, confined, r.system_as_read(self.home))
        })
    }

    /// Whether a counted pass of `r`'s key is recorded, on this combination
    /// alone where its runner never caches it.
    fn proven(
        &self,
        r: &ResultLine,
        places: Option<&BTreeSet<CheckPlace>>,
        never_cached: bool,
    ) -> bool {
        self.results.iter().any(|p| {
            p.kind == ResultKind::Ran
                && p.outcome == Outcome::Pass
                && p.task == r.task
                && p.hash == r.hash
                && p.system_as_read(self.home) == r.system_as_read(self.home)
                && (!never_cached || p.combination == *self.combination)
                && self.trusted(p)
                && self.admitted(p, places)
        })
    }

    fn counted(
        &self,
        r: &ResultLine,
        places: Option<&BTreeSet<CheckPlace>>,
        never_cached: bool,
    ) -> bool {
        match (r.kind, r.outcome) {
            (ResultKind::Replayed, _) => self.proven(r, places, never_cached),
            (ResultKind::Ran, Outcome::Pass) => true,
            // A fail whose report names quarantined tests alone counts as a
            // pass, as the run's end read it.
            (ResultKind::Ran, Outcome::Fail) => {
                self.list.excuses(&r.task, r.tests.as_ref()).is_some()
                    || (self.rules.flaky == crate::policy::Flaky::Pass
                        && self.proven(r, places, never_cached))
            }
        }
    }

    /// The results of this combination on a run's `system`, every one where
    /// the run names none.
    fn on(&self, system: Option<&str>) -> Vec<&'r ResultLine> {
        self.results
            .iter()
            .filter(|r| r.combination == *self.combination)
            .filter(|r| system.is_none() || r.system_as_read(self.home) == system)
            .collect()
    }

    /// What of `on`, this combination's results on the run's system, stands
    /// for a pass of `task`, which runs in `places`.
    fn stands(
        &self,
        on: &[&'r ResultLine],
        task: &str,
        places: Option<&BTreeSet<CheckPlace>>,
        never_cached: bool,
    ) -> Stands<'r> {
        let signers = |of: &[&'r ResultLine]| -> BTreeSet<&'r str> {
            of.iter().filter_map(|r| r.signer.as_deref()).collect()
        };
        let of: Vec<&'r ResultLine> = on.iter().copied().filter(|r| r.task == task).collect();
        let signed: Vec<&'r ResultLine> = of.iter().copied().filter(|r| self.trusted(r)).collect();
        let mut mine = signed
            .iter()
            .filter(|r| self.admitted(r, places))
            .peekable();
        if mine.peek().is_none() {
            return match (signed.is_empty(), of.is_empty()) {
                (false, _) => Stands::NotAdmitted(signers(&signed)),
                (true, false) => Stands::NotTrusted(signers(&of)),
                (true, true) => Stands::None,
            };
        }
        let mut replayed = false;
        for r in mine {
            if self.counted(r, places, never_cached) {
                return Stands::Counted;
            }
            replayed |= r.kind == ResultKind::Replayed;
        }
        match replayed {
            true => Stands::UnprovenReplay,
            false => Stands::Failed,
        }
    }
}

/// What bears out a task's pass as a landing reads it again.
enum Borne {
    /// A signed result that the gate counts.
    Signed,
    /// This host's own reading that the combination cannot change it, with
    /// nothing signed that the gate would count.
    Unaffected,
    /// Nothing, with why.
    Not(String),
}

/// The checks of `c` the signed results do not bear out, by the last run of
/// each run and its follow-ups that read them passed, each as a failed
/// check saying why under `unsigned_pass`: a check passes only through a
/// result a signer the gate trusts signed for this very combination, read
/// as passing, a replay only through a trusted pass signed for its key on
/// its system (`a-replay-counts-only-through-a-trusted-pass-for-its-key`),
/// and either only where the places of its task admit the signer
/// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`), each
/// result on the system [`ResultLine::system_as_read`] reads for
/// `home`, the host's own, as a run's end reads it. The pass that proves a
/// replay, or that a fail is read passed for under `flaky = "pass"`, may be
/// on another commit, but for a task that an end of the run or of its
/// follow-ups names as never cached
/// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
///
/// A required check by name with no result by a signer the gate trusts and
/// its places admit passes only where `unaffected`, this host's own reading,
/// asked then and at most once, says that the combination cannot change it:
/// nothing ran of it, so nothing is signed, and nothing needs to be. A
/// signed fail and an unproven replay ask nothing. What the records say of
/// why a run ran nothing is never read.
/// A tag passes through each task its own runs named, as such a check, of
/// which a signed result bears out one at least: a result of a task they
/// never named, from another test of the same combination, weighs nothing,
/// as a task a check depends on that failed there and passed unnamed here;
/// and a required check that passed by the reading alone is no such task.
/// Where there is none, the tag passes only where that reading says that
/// the combination cannot change it, or names no required check at all.
/// `policy` names the branch
/// and the revision its gate was read at, `<branch>'s policy at
/// <revision>`, for why. Empty where they bear out every pass.
fn unsigned_checks(
    c: &Candidate,
    results: &[ResultLine],
    rules: &Rules,
    policy: &str,
    home: Option<&str>,
    list: &verdict::List,
    unaffected: &dyn Fn() -> Unaffected,
) -> Vec<FailedTask> {
    // A check the combination drops with its task is asked of no one.
    let rules = &gate_of(c, rules);
    let signed = SignedResults {
        results,
        combination: &c.revision,
        rules,
        home,
        list,
    };
    let trust = rules.trust.join(", ");
    let read = std::cell::OnceCell::new();
    let unaffected = || read.get_or_init(unaffected);
    let mut unsigned = Vec::new();
    for root in (0..c.runs.len()).filter(|n| c.runs[*n].follows.is_none()) {
        let system = c.runs[root].system.clone();
        let mut chain = vec![root];
        let mut cur = root;
        while let Some(next) = c.runs.iter().position(|r| r.follows == Some(cur)) {
            chain.push(next);
            cur = next;
        }
        let mut last: BTreeMap<&String, &CheckOutcome> = BTreeMap::new();
        let mut never_cached: BTreeSet<&str> = BTreeSet::new();
        for &n in &chain {
            if let Some(e) = &c.runs[n].ended {
                last.extend(e.outcomes.iter());
                never_cached.extend(e.never_cached.iter().map(String::as_str));
            }
        }
        let on = signed.on(system.as_deref());
        // What bears out a task's pass. Its places are read from the checks
        // the run was given, as at the run's end.
        let held = given_checks(c, &c.runs[root], rules);
        let borne = |task: &str| -> Borne {
            let places = rules.places_of_task(task, &held);
            let places = places.as_ref();
            let stands = signed.stands(&on, task, places, never_cached.contains(task));
            let Some(why) = stands.why_not(policy, &trust, places) else {
                return Borne::Signed;
            };
            let none_counts = matches!(
                stands,
                Stands::None | Stands::NotTrusted(_) | Stands::NotAdmitted(_)
            );
            let required = rules.require.iter().any(|c| c == task);
            if none_counts && required && unaffected().checks.contains(task) {
                return Borne::Unaffected;
            }
            Borne::Not(why)
        };
        // A tag, through each task its runs named that passed.
        let named: Vec<&String> = last
            .iter()
            .filter(|(check, o)| !check.starts_with('#') && ***o == CheckOutcome::Passed)
            .map(|(check, _)| *check)
            .collect();
        let why = |check: &str| -> Option<String> {
            if !check.starts_with('#') {
                return match borne(check) {
                    Borne::Not(why) => Some(why),
                    Borne::Signed | Borne::Unaffected => None,
                };
            }
            let mut by_signed = false;
            let mut unborne: Vec<String> = Vec::new();
            for t in &named {
                match borne(t) {
                    Borne::Signed => by_signed = true,
                    Borne::Unaffected => {}
                    Borne::Not(why) => unborne.push(format!("{t}: {why}")),
                }
            }
            if !unborne.is_empty() {
                return Some(unborne.join("; "));
            }
            if by_signed || unaffected().nothing_read || unaffected().checks.contains(check) {
                return None;
            }
            Some(match on.iter().any(|r| signed.trusted(r)) {
                true => "its runs named no task of it".to_string(),
                false => format!(
                    "no result of it on this combination is signed by a signer {policy} \
                     trusts ({trust})"
                ),
            })
        };
        for (check, o) in &last {
            if **o != CheckOutcome::Passed {
                continue;
            }
            if let Some(why) = why(check) {
                unsigned.push(FailedTask {
                    task: (*check).clone(),
                    hash: String::new(),
                    log: None,
                    flaky: None,
                    system: system.clone(),
                    not_run: None,
                    failed_by: Vec::new(),
                    unsigned: None,
                    unsigned_pass: Some(why),
                    settings: Vec::new(),
                });
            }
        }
    }
    unsigned
}

/// The formed candidates of `chain` whose runs open next, as far as the
/// window reaches beside those under test; under deepest first, the
/// deepest, or those it skipped once it failed.
fn to_open(line: &Line, rules: &Rules, chain: &[String]) -> Vec<String> {
    let running = line
        .doc
        .candidates
        .iter()
        .filter(|c| c.state.under_test())
        .count();
    let window = line.doc.window.saturating_sub(running);
    if window == 0 || chain.is_empty() {
        return Vec::new();
    }
    let cands: Vec<&Candidate> = chain
        .iter()
        .map(|id| line.candidate(id).expect("a chain's candidate"))
        .collect();
    let failed = cands.iter().position(|c| c.state.failed());
    let formed = |cands: &[&Candidate]| -> Vec<String> {
        cands
            .iter()
            .filter(|c| c.state == CandidateState::Formed)
            .take(window)
            .map(|c| c.id.clone())
            .collect()
    };
    if !rules.batch {
        formed(&cands)
    } else if cands.iter().any(|c| c.state.under_test())
        && (rules.hold.is_none() || failed.is_some())
    {
        // Only a branch with a hold tests the deepest beside one under
        // test, and never while a failure is found out.
        Vec::new()
    } else if let Some(f) = failed {
        // The deepest failed: test the candidates it skipped.
        formed(&cands[..f])
    } else {
        // Deepest first, as deep as the window reaches.
        let d = line.doc.window.min(cands.len());
        formed(&cands[d - 1..d])
    }
}

/// Whether `ids` are takes alone of `base`, the base the branch of `line`
/// follows, and none where it follows none: what a round forms and lands
/// asking no remote
/// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
fn takes_alone(line: &Line, base: Option<&str>, ids: &[u64]) -> bool {
    let Some(base) = base else {
        return false;
    };
    !ids.is_empty()
        && ids.iter().all(|id| {
            line.subs
                .get(id)
                .is_some_and(|s| crate::takes::is_take_of(s, base))
        })
}

/// Whether no round has tried to release `place`: no failed try of it
/// stands in `line`, and the round's step, in `releases`, did not try it.
fn never_tried(line: &Line, place: &str, releases: &Releases) -> bool {
    !releases.tried.contains(place) && !line.doc.failed_releases.iter().any(|f| f.place == place)
}

/// Whether a branch has anything a lead would do: a submission in the
/// queue, a run under test, a landing, an outcome, a place to release or a
/// take owed to a branch that follows it.
fn has_work(line: &Line) -> bool {
    line.subs.values().any(|s| !s.state.is_out())
        || line.doc.candidates.iter().any(|c| c.state.under_test())
        || line.doc.asked.iter().any(|a| !a.ended())
        || line.doc.landing.is_some()
        || !line.doc.outbox.is_empty()
        || !line.doc.release.is_empty()
        || !line.doc.owed_takes.is_empty()
}

/// Seconds from one record time to another, for a reader.
pub(crate) fn seconds_since(from: &str, to: &str) -> Option<f64> {
    seconds_between(from, to)
}

/// How much of a combination's revision a pool's claim holds: enough to
/// tell combinations apart, and short, since the claim is CodeBuild's
/// idempotency token, which holds 64 characters, its pool's name among them.
const CLAIM_REVISION: usize = 12;

/// The claim of the pool `pool` for run `n` of its branch, a run of
/// `combination`: `pool/<pool>/<n>-<revision>`. `n` counts within one
/// branch, and a pool finds a job by its claim in the whole repository, so
/// the revision keeps an older branch's job of the same number from being
/// read as this claim's
/// (`a-run-is-taken-only-by-a-written-claim@678ec5ad62ac`). The revision
/// stands in the last segment, since a pool's job, whose sluice may be
/// older, reads the pool as all that stands before the last `/`.
fn pool_claim(pool: &str, n: u64, combination: &Rev) -> String {
    let revision: String = combination.as_str().chars().take(CLAIM_REVISION).collect();
    format!("pool/{pool}/{n}-{revision}")
}

/// The pool a claim `pool/<pool>/<n>-<revision>` names; none for a host's
/// claim.
fn pool_of(claim: &str) -> Option<&str> {
    claim.strip_prefix("pool/")?.split('/').next()
}

/// Seconds from one record time to another.
fn seconds_between(from: &str, to: &str) -> Option<f64> {
    let from = chrono::DateTime::parse_from_rfc3339(from).ok()?;
    let to = chrono::DateTime::parse_from_rfc3339(to).ok()?;
    Some((to - from).num_milliseconds() as f64 / 1000.0)
}

/// How many candidates from the front of a chain may land: those that
/// passed, in order; under deepest first, everything up to the deepest
/// that passed with no failure ahead of it
/// (`a-branch-moves-only-to-a-passed-candidate-in-chain-order`).
fn landable(cands: &[Candidate], batch: bool) -> usize {
    if !batch {
        return cands
            .iter()
            .take_while(|c| c.state == CandidateState::Passed)
            .count();
    }
    let mut n = 0;
    for (i, c) in cands.iter().enumerate() {
        if c.state.failed() {
            break;
        }
        if c.state == CandidateState::Passed {
            n = i + 1;
        }
    }
    n
}

/// Whether the first `n` candidates, which may land, wait instead for the
/// deepest candidate holding them that is under test, the hold not yet run
/// from the earliest of their verdicts; and if so, for what and until when
/// (`a-passed-candidate-waits-for-a-deeper-one-no-longer-than-the-hold`).
fn held(
    cands: &[Candidate],
    n: usize,
    hold: Option<std::time::Duration>,
    now: &str,
) -> Option<Held> {
    let hold = chrono::Duration::from_std(hold?).ok()?;
    let by = cands[n..].iter().rev().find(|c| c.state.under_test())?;
    let since = cands[..n]
        .iter()
        .filter_map(|c| c.passed_at.as_deref())
        .min()?;
    let until = chrono::DateTime::parse_from_rfc3339(since).ok()? + hold;
    let now = chrono::DateTime::parse_from_rfc3339(now).ok()?;
    (now < until).then(|| Held {
        by: by.submissions.clone(),
        until: until
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    })
}

/// Each queued submission's state, read from the chain. While the queue's
/// move is written, a submission no combination holds is queued, never
/// waiting: the chain stops at what is under test, not at what it
/// waits on. So is one the chain left `unformed` behind a head the lead
/// lacks: it waits for that head, not on an entry it names. The round
/// reads every live submission, so it takes each in intake in
/// ([`Line::take_in`]).
fn derive_states(line: &mut Line, chain: &[String], moving: bool, unformed: &BTreeSet<u64>) {
    line.take_in();
    let base = line.doc.base.clone();
    let mut under_test: BTreeSet<u64> = BTreeSet::new();
    let mut own: BTreeMap<u64, CandidateState> = BTreeMap::new();
    for c in &line.doc.candidates {
        if Some(&c.on) != base.as_ref() {
            continue;
        }
        if c.state.under_test() {
            under_test.extend(c.submissions.iter().copied());
        }
        own.insert(c.newest(), c.state);
    }
    let in_chain: BTreeSet<u64> = chain
        .iter()
        .filter_map(|cid| line.candidate(cid).map(|c| c.newest()))
        .collect();
    for s in line.subs.values_mut() {
        if s.state.is_out() || s.state == State::Landing {
            continue;
        }
        // Its own candidate passed: passed, though a deeper one holding it
        // is under test, as when a hold keeps it.
        s.state = if !in_chain.contains(&s.id) {
            match moving || unformed.contains(&s.id) {
                true => State::Queued,
                false => State::Waiting,
            }
        } else if own.get(&s.id) == Some(&CandidateState::Passed) {
            State::Passed
        } else if under_test.contains(&s.id) {
            State::Testing
        } else {
            match own.get(&s.id) {
                Some(st) if st.failed() => State::Testing,
                _ => State::Queued,
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use sluice_fakes::Fakes;

    use super::*;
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
            not_asked: Vec::new(),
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
            not_asked: Vec::new(),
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

        // The landing's verdict is that of the candidate its last commit
        // names.
        let intent = LandingIntent {
            ids: vec![1],
            from: Rev::new("base"),
            to: Rev::new("landed"),
            commits: vec![LandingCommitRecord {
                id: 1,
                commit: Rev::new("landed"),
                tested: Rev::new("combination"),
            }],
            beside: false,
            covering: None,
            refused: None,
        };
        let under_old = [candidate(open_runs(&old, None))];
        let under_new = [candidate(open_runs(&new, None))];
        assert!(judged_under(&under_old, &intent, Some(&old)));
        assert!(!judged_under(&under_old, &intent, Some(&new)));
        assert!(judged_under(&under_new, &intent, Some(&new)));
        assert!(!judged_under(&[], &intent, Some(&new)));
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
            not_asked: Vec::new(),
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

        f.world.reads_every(true);
        assert_eq!(read(&line, &a).unwrap(), Unaffected::default());
        f.world.reads_every(false);
        f.world.reads_fail(Some("moon could not be equipped"));
        assert!(read(&line, &a).is_err());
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
            not_asked: Vec::new(),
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
            not_asked: Vec::new(),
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
            not_asked: Vec::new(),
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
            serde_json::from_slice(&beat.1).unwrap()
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
        assert_eq!(pool_of("pool/forge/7"), Some("forge"));
        assert_eq!(pool_of("pool/forge/7-0123456789ab"), Some("forge"));
        assert_eq!(pool_of("box"), None);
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
            s.read_line("main")
                .unwrap()
                .doc
                .outbox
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
        s.step("main").unwrap();
        assert_eq!(deliveries_in(&f, "local").len(), 1);
        assert!(outbox(&s).is_empty());
        assert!(f.world.delivered().iter().any(|n| n.id == landing));
        assert_eq!(handed_by(&f, &landing, "unit/a"), ["notice"]);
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
        s.update("main", |l| {
            let sub = l.sub_mut(one);
            sub.state = State::Landed;
            sub.landed_as = Some(head.clone());
            l.push_outcome(OutboxItem {
                id: format!("{one}:landed"),
                submission: one,
                outcome: DecidedRecord::Landed {
                    landed_as: head.clone(),
                    beside: false,
                    covered_by: None,
                },
            });
            Ok(())
        })
        .unwrap();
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
        assert!(s.read_line("main").unwrap().doc.outbox.is_empty());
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
        assert!(s.read_line("main").unwrap().doc.outbox.is_empty());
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
                &Releases::of(ReleasedBy::Lead),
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
            &mut Releases::of(ReleasedBy::Lead),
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
    /// a landing the forge refuses twice is kept on its land once, first at
    /// its first refusal, two times.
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
        assert_eq!(first, 1);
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
            (Some(Land), vec![(WayBack::RefusedPush, at(6), 2)], None)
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
        let read = line
            .candidate(&held.id)
            .expect("the combination, not passed");
        assert_eq!(read.state, CandidateState::NotPassed);
        assert!(read.runs[0].ended.as_ref().is_some_and(|e| e.untaken));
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
                &Releases::of(ReleasedBy::Lead),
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
        assert_eq!(line.doc.release, std::slice::from_ref(&place));
        let read = holding(&line, &[one]).expect("#1's combination");
        assert_eq!(read.runs[0].state, RunState::Ended);
        assert!(result_read(&s, &first.revision), "#1's run was read");
        assert!(!result_read(&s, &last.revision), "#3's run was read");
        assert_eq!(f.world.live_runs(), 2, "#2's and #3's");

        let mut releases = Releases::of(ReleasedBy::Lead);
        s.perform("main", Some(&unmet), parts, &mut releases)
            .unwrap();
        drop(lock);
        assert!(releases.outcomes.is_empty(), "{:?}", releases.outcomes);
        assert!(f.world.released_places().contains(&place));
        assert!(f.world.released_places().contains(&first_place));
        assert_eq!(f.world.live_runs(), 1, "#3's run is ended");
        let line = s.read_line("main").unwrap();
        assert!(line.doc.release.is_empty());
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

    /// Each place the branch's log says was released, in order.
    fn released_in_log(s: &Sluice<'_>) -> Vec<String> {
        Line::read_log(&s.seams.state.read("main").unwrap())
            .unwrap()
            .into_iter()
            .filter_map(|l| match l.event {
                Event::Released { place, .. } => Some(place),
                _ => None,
            })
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
        s.update("main", |l| {
            let c = l.candidate_mut(&tested.id).expect("the combination");
            let mut closed = c.runs[0].clone();
            closed.state = RunState::Closed;
            closed.run = None;
            for n in 100..140 {
                closed.place = Some(format!("sluice/try/main/{n}"));
                c.runs.push(closed.clone());
            }
            Ok(())
        })
        .unwrap();
        drop(lock);
        let before = (f.world.version("main"), released_in_log(&s).len());

        s.withdraw(one, &Requester::Operator).unwrap().unwrap();
        s.step("main").unwrap();
        let writes = f.world.version("main") - before.0;
        assert_eq!(f.world.released_places(), std::slice::from_ref(&live));
        assert_eq!(released_in_log(&s)[before.1..], [live]);
        assert_eq!(f.world.live_runs(), 0, "#1's run is ended");
        assert!(s.read_line("main").unwrap().doc.release.is_empty());
        assert_eq!(
            writes, 3,
            "the withdrawal, the round's decision and its release"
        );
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
                &Releases::of(ReleasedBy::Lead),
            )
            .unwrap()
        else {
            panic!("the round's decision is written");
        };
        let listed: BTreeSet<String> = s
            .read_line("main")
            .unwrap()
            .doc
            .release
            .into_iter()
            .collect();
        assert_eq!(listed, places);
        let before = f.world.version("main");
        let mut releases = Releases::of(ReleasedBy::Lead);
        s.release_round("main", &mut releases).unwrap();
        drop(lock);
        assert!(releases.outcomes.is_empty(), "{:?}", releases.outcomes);
        assert_eq!(f.world.version("main"), before + 1, "one write");
        let released: BTreeSet<String> = f.world.released_places().into_iter().collect();
        assert_eq!(released, places);
        assert!(s.read_line("main").unwrap().doc.release.is_empty());
        assert_eq!(released_in_log(&s).len(), 6);
    }

    /// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`:
    /// an end that holds no outcome counts once, whoever wrote it. A lapse
    /// that an older sluice wrote and counted, its run saying it was lost
    /// with no check named, is not counted again, and its follow-up's own
    /// such end is.
    #[test]
    fn an_end_with_no_outcome_counts_once_whoever_wrote_it() {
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
        let base = f.world.tip("main");
        let rules = s.gate("main", &base).unwrap();
        // Each end as the records hold it, whether it was counted as it was
        // written, and the count and the runs the judging leaves.
        for (written_counted, count, runs) in [(true, 1, 2), (false, 2, 3), (false, 3, 3)] {
            let _lock = s.seams.state.lock("main").unwrap().expect("the lock");
            s.update("main", |l| {
                let c = &mut l.doc.candidates[0];
                let id = c.id.clone();
                if written_counted {
                    c.not_run_runs += 1;
                }
                let r = c.runs.last_mut().unwrap();
                r.state = RunState::Closed;
                r.ended = Some(serde_json::from_str(r#"{"at":"t"}"#).unwrap());
                if written_counted {
                    r.lost = Some(LostRun {
                        host: "older".into(),
                        system: None,
                        not_run: Vec::new(),
                    });
                }
                s.judge(l, &id, &rules, "t")?;
                let c = &l.doc.candidates[0];
                assert_eq!((c.not_run_runs, c.runs.len()), (count, runs));
                assert_eq!(c.state == CandidateState::Failed, count == 3);
                Ok(())
            })
            .unwrap();
        }
    }

    /// The records a stopped round left with `six_under_test` under test:
    /// the runs of the first `ended` combinations ended, their checkouts
    /// still made, and the last `listed` combinations dropped, their
    /// checkouts listed for release. The checkouts of each, in order.
    fn leave(s: &Sluice<'_>, ended: usize, listed: usize) -> (Vec<String>, Vec<String>) {
        let _lock = s.seams.state.lock("main").unwrap().expect("the lock");
        s.update("main", |l| {
            let now = s.now();
            let of = |c: &Candidate| (c.id.clone(), c.runs[0].place.clone().expect("a place"));
            let first: Vec<_> = l.doc.candidates[..ended].iter().map(of).collect();
            for (id, _) in &first {
                end_run(
                    l,
                    id,
                    0,
                    with_none(&lost(&["#gate".into()], LOST), &now),
                    &now,
                );
            }
            let from = l.doc.candidates.len() - listed;
            let last: Vec<String> = l
                .doc
                .candidates
                .split_off(from)
                .iter()
                .map(|c| of(c).1)
                .collect();
            l.doc.release.extend(last.clone());
            Ok((first.into_iter().map(|(_, p)| p).collect(), last))
        })
        .unwrap()
    }

    /// One round's releases are one step and one write: a round that finds
    /// one ended run with its checkout made and two checkouts listed tries
    /// the ended run's first, and one write of the records holds the three
    /// `released` lines and the run closed. Asked again in the round, the
    /// step tries nothing and writes nothing.
    #[test]
    fn a_round_releases_ended_and_listed_places_in_one_write() {
        let f = Fakes::new();
        six_under_test(&f);
        let s = sluice(&f);
        for n in 0..6 {
            submit(&s, &format!("unit/{n}"));
        }
        s.step("main").unwrap();
        let (ended, listed) = leave(&s, 1, 2);
        let places = [ended, listed].concat();
        let before = f.world.version("main");

        let lock = s.seams.state.lock("main").unwrap().expect("the lock");
        let mut releases = Releases::of(ReleasedBy::Lead);
        s.release_round("main", &mut releases).unwrap();
        assert_eq!(f.world.version("main"), before + 1, "one write");
        assert_eq!(f.world.released_places(), places);
        assert_eq!(released_in_log(&s), places);
        let line = s.read_line("main").unwrap();
        assert_eq!(line.doc.candidates[0].runs[0].state, RunState::Closed);
        assert!(line.doc.release.is_empty());
        assert!(releases.ran && !releases.left && releases.outcomes.is_empty());

        s.release_round("main", &mut releases).unwrap();
        drop(lock);
        assert_eq!(f.world.version("main"), before + 1);
        assert_eq!(f.world.release_attempts().len(), 3);
    }

    /// A round has one time for every release: with each taking four
    /// seconds, a round that finds three ended runs with their checkouts
    /// and three listed ones tries three, writes once for them, starts and
    /// claims no run, and the next round tries the other three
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
        let (ended, listed) = leave(&s, 3, 3);
        let started = f.world.started().len();
        f.world.release_takes(chrono::Duration::seconds(4));
        let before = f.world.version("main");

        s.step("main").unwrap();
        assert_eq!(f.world.released_places(), ended);
        assert_eq!(f.world.version("main"), before + 1, "one write");
        assert_eq!(f.world.started().len(), started, "a run started");
        let line = s.read_line("main").unwrap();
        assert_eq!(line.doc.release, listed);
        let runs: Vec<RunState> = line
            .doc
            .candidates
            .iter()
            .flat_map(|c| &c.runs)
            .map(|r| r.state)
            .collect();
        assert_eq!(runs, [RunState::Closed; 3], "none is claimed");

        s.step("main").unwrap();
        assert_eq!(f.world.released_places(), [ended, listed].concat());
        assert!(s.read_line("main").unwrap().doc.release.is_empty());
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
        assert_eq!(
            s.read_line("main").unwrap().doc.release,
            [place.as_str()],
            "still listed"
        );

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
            [RunState::Ended, RunState::Claimed, RunState::Claimed]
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
        let listed = s.read_line("main").unwrap().doc.release;
        assert_eq!(listed.len(), 6 - released.len(), "{listed:?}");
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
        assert!(s.read_line("main").unwrap().doc.release.is_empty());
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
    /// `lead` reads the hosts' signs of life as its asks bring them, and
    /// `b`, which holds a run of `main`, shows one once, after `lead`'s
    /// minute's ask. The round at which the claim's bound passes asks
    /// `origin` once, which brings it, and lapses nothing. No round asks
    /// for the claim again until the bound passes once more; that round's
    /// ask brings nothing newer, and it lapses the claim.
    #[test]
    fn a_round_asks_once_when_a_claims_bound_passes() {
        let f = run_of_b();
        f.world.beats_by_ask(true);
        // The sign of life `lead` first reads of `b`'s, at its ask now.
        as_host(&f, "lead").step("main").unwrap();
        let rounds = |from: i64, to: i64| {
            let calls = f.world.calls();
            for second in from..=to {
                f.world.advance(chrono::Duration::seconds(1));
                if second == 80 {
                    as_host(&f, "b").round("main").unwrap();
                }
                as_host(&f, "lead").round("main").unwrap();
            }
            f.world.calls() - calls
        };
        assert_eq!(rounds(1, 89), 1, "the minute's ask alone");
        assert_eq!(rounds(90, 90), 1, "the claim's ask as its bound passes");
        assert!(!lapsed_any(&f), "the ask brought b's sign of life");
        assert_eq!(rounds(91, 179), 1, "the minute's ask alone");
        assert!(!lapsed_any(&f));
        assert_eq!(rounds(180, 180), 1, "the claim's ask as its bound passes");
        assert!(lapsed_any(&f), "nothing newer of b's: its claim lapses");
    }

    /// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life@d68023230433`:
    /// `b`'s claim on a run of `main` passes its bound, and the ask of
    /// `lead`'s round is refused. The round lapses nothing, and writes
    /// `lead`'s sign of life as a round that does not act writes it.
    #[test]
    fn a_refused_ask_lapses_no_claim() {
        let f = run_of_b();
        for _ in 1..=90 {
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
    /// life, `kept` is written each half lease, and `b`, which rounds too,
    /// takes nothing and lapses nothing.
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
        let half = chrono::Duration::seconds(150);
        for second in 1..=600 {
            f.world.advance(chrono::Duration::seconds(1));
            let beat = beat_of(&f, "lead");
            let round = as_host(&f, "lead").round("main");
            assert_eq!(round.unwrap().step, Step::Stepped, "second {second}");
            assert_ne!(beat_of(&f, "lead"), beat, "its sign of life, {second}");
            let doc = world_sluice(&f).read_line("main").unwrap().doc;
            let kept = doc.kept.as_deref().expect("kept");
            let kept = chrono::DateTime::parse_from_rfc3339(kept).unwrap();
            assert!(f.world.now() - kept.with_timezone(&Utc) <= half, "{second}");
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
    /// holds, half a lease has passed since its last `kept`, and the round
    /// that would form #2's combination behind it has its ask refused. The
    /// round writes `kept` and nothing else, and fails saying the read
    /// failed.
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
        assert_eq!(after.version, before.version + 1, "one write");
        let now = f
            .world
            .now()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        assert_eq!(after.doc.kept.as_deref(), Some(now.as_str()));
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

        /// The takes of `main` still in `branch`'s queue.
        fn takes_on(s: &Sluice<'_>, branch: &str) -> Vec<Submission> {
            s.read_line(branch)
                .unwrap()
                .subs
                .into_values()
                .filter(|t| is_take_of(t, "main") && !t.state.is_out())
                .collect()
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
                let takes = takes_on(&s, bolt);
                assert_eq!(takes.len(), 1, "{bolt}: {takes:?}");
                assert_eq!(takes[0].head, to, "{bolt}");
                assert_eq!(takes[0].state, State::Queued, "{bolt}");
            }
            assert!(s.read_line("main").unwrap().doc.owed_takes.is_empty());
            assert_eq!(
                s.read_line("bolt/w").unwrap().version,
                removed,
                "the removed bolt took"
            );
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// another step holds `bolt/x` while a submission lands on `main`,
        /// so `main`'s records owe `bolt/x` the take, as a round that
        /// stopped after the landing's write leaves them. The next round of
        /// `main` writes it, and `bolt/x` holds exactly one take of the
        /// landing, however many rounds follow.
        #[test]
        fn a_take_owed_by_a_round_that_stopped_is_written_once() {
            let (f, main) = world(BOLTS);
            let s = sluice(&f);
            assert_eq!(s.make_branch("bolt/x", "main").unwrap(), Ok(main));
            let id = submit_on(&f, &s, "bolt/x", "x");
            land(&s, "bolt/x", id);
            let id = submit_on(&f, &s, "main", "b");
            {
                let _held = s.seams.state.lock("bolt/x").unwrap().expect("its lock");
                land(&s, "main", id);
            }
            let to = f.world.tip("main");
            assert_eq!(
                s.read_line("main").unwrap().doc.owed_takes,
                [OwedTake {
                    branch: "bolt/x".into(),
                    head: to.clone(),
                }]
            );
            assert!(takes_on(&s, "bolt/x").is_empty());
            assert!(s.in_play("main").unwrap(), "an owed take is work");
            for _ in 0..3 {
                s.step("main").unwrap();
            }
            let takes = takes_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            assert_eq!(takes[0].head, to);
            assert!(s.read_line("main").unwrap().doc.owed_takes.is_empty());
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
                assert!(takes_on(&s, bolt).is_empty(), "{bolt} took");
            }
            assert!(s.read_line("main").unwrap().doc.owed_takes.is_empty());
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
            let takes = takes_on(&s, "bolt/x");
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
        /// `main` is taken into it no more, and the listing asks nothing.
        #[test]
        fn no_take_is_made_into_a_branch_that_is_over() {
            let (f, s, tip) = over();
            for path in ["a", "b"] {
                let id = submit_on(f, &s, "main", path);
                land(&s, "main", id);
                assert!(takes_on(&s, "bolt/x").is_empty(), "took {path}'s landing");
            }
            assert!(s.read_line("main").unwrap().doc.owed_takes.is_empty());
            assert_eq!(f.world.tip("bolt/x"), tip);
            let (fetches, calls) = (f.world.fetches(), f.world.calls());
            let main = f.world.tip("main");
            assert!(s.following("main", &main).unwrap().is_empty());
            assert_eq!((f.world.fetches(), f.world.calls()), (fetches, calls));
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
                assert_eq!(takes_on(&s, "bolt/x").len(), 1, "{own}");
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
            let takes = takes_on(&s, "bolt/x");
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
            assert!(takes_on(&s, "bolt/x").is_empty());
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
            assert_eq!(takes_on(&s, "bolt/x").len(), 1);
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
            let two = takes_on(&s, "bolt/x")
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
            let takes = takes_on(&s, "bolt/x");
            assert_eq!(takes.len(), 1, "{takes:?}");
            (f, s, nine, both, takes[0].id)
        }

        /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
        /// submission 9, `bolt/x` by name, is under test on `main` behind
        /// 8. Once 8 lands, `bolt/x`'s take of it waits in no combination;
        /// once 9 lands, the take is withdrawn `by` `landing`, `bolt/x` has
        /// not moved, and it is removed into `main`. Where another step
        /// holds `bolt/x` as 9 lands, `bolt/x`'s next round withdraws it so.
        #[test]
        fn a_take_waits_while_its_branch_is_submitted_to_its_base() {
            for busy in [false, true] {
                let (f, s, nine, both, take) = submitted_to_its_base();
                let bolt = f.world.tip("bolt/x");
                s.round("bolt/x").unwrap();
                let line = s.read_line("bolt/x").unwrap();
                assert_eq!(line.sub(take).unwrap().state, State::Waiting, "busy {busy}");
                assert!(
                    line.doc.candidates.is_empty(),
                    "busy {busy}: {:?}",
                    line.doc.candidates
                );
                f.world.complete(&both.revision);
                {
                    let _held = busy.then(|| s.seams.state.lock("bolt/x").unwrap().unwrap());
                    land(&s, "main", nine);
                }
                if busy {
                    assert_eq!(takes_on(&s, "bolt/x").len(), 1, "withdrawn while busy");
                    s.round("bolt/x").unwrap();
                }
                let withdrawn = s.state_on("bolt/x", take).unwrap().unwrap();
                assert_eq!(withdrawn.state, State::Withdrawn, "busy {busy}");
                assert_eq!(withdrawn.withdrawn.unwrap().by, "landing", "busy {busy}");
                assert!(takes_on(&s, "bolt/x").is_empty(), "busy {busy}");
                assert_eq!(f.world.tip("bolt/x"), bolt, "busy {busy}: bolt/x moved");
                assert_eq!(s.remove_branch("bolt/x", "main").unwrap(), Ok(bolt));
            }
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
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
            assert_eq!(line.sub(take).unwrap().state, State::Waiting);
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
        /// (`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`).
        /// 9 lands while another step holds `bolt/x`, so that landing
        /// withdraws nothing there. `main` holds `bolt/x`'s landing, and the
        /// next round of `bolt/x` withdraws the take still queued `by`
        /// `landing`.
        #[test]
        fn a_take_into_a_bolt_its_base_landed_is_withdrawn() {
            let (f, s, nine, both, take) = submitted_to_its_base();
            f.world.complete(&both.revision);
            {
                let _held = s.seams.state.lock("bolt/x").unwrap().expect("its lock");
                land(&s, "main", nine);
            }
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

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
        /// while `bolt/x`'s take of `main` is queued, a submit of `bolt/x`
        /// by name to `main` is refused, naming the take, and `main`'s
        /// records are not written.
        #[test]
        fn a_branch_is_refused_at_its_base_while_its_take_is_queued() {
            let (_, s, take) = taken(BOLTS);
            let version = s.read_line("main").unwrap().version;
            assert_eq!(
                by_name(&s, "bolt/x", "main"),
                Err(take_open(take, State::Queued))
            );
            assert_eq!(s.read_line("main").unwrap().version, version);
            assert!(!bolt_submitted(&s));
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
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

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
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

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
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
            assert_eq!(line.sub(take).unwrap().state, State::Waiting);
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

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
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

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`,
        /// `several-heads-submitted-as-one-act-are-taken-all-or-none`: with
        /// `bolt/x`'s take of `main` open, one submit to `main` naming a
        /// worktree on `bolt/x` and one on `unit/a` is refused whole, naming
        /// the worktree on `bolt/x`.
        #[test]
        fn a_group_naming_a_branch_whose_take_is_open_is_refused_whole() {
            let (f, s, take) = taken(BOLTS);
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
            };
            assert_eq!(
                s.submit_group(&req).unwrap().map(|a| a.len()),
                Err(vec![("bolt/x".into(), take_open(take, State::Queued))])
            );
            assert_eq!(s.read_line("main").unwrap().version, version);
        }

        /// `a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@1b6be39ada65`:
        /// a submission to `main` has passed and lands next, and `bolt/x`
        /// follows `main` with a landing of its own and no take. Beside a
        /// submit of `bolt/x` by name to `main`, between its numbering and
        /// its write, another process's round of `main` lands that
        /// submission and writes its take into `bolt/x`: the submit is
        /// refused at its write, naming the take, and `main`'s records hold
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
            f.world.after_allocating(move |world, _| {
                if once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    return;
                }
                let beside = Fakes::of(world.clone());
                world_sluice(&beside).step("main").unwrap();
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
            assert_eq!(refused, Err(take_open(takes[0].id, State::Queued)));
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
                let takes = takes_on(&s, bolt);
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
