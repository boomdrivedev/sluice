//! `sluice job`, a pool's job as `sluice.yml` runs it, in five commands.
//!
//! - `setup` names the setup that the pool's machines install before the
//!   checks, or for a sign job what that job installs.
//! - `run`, in the run job, starts the run that the job's inputs state, or a
//!   pull request's head, and leaves what it reported and what proves its
//!   keys for the sign job in a directory. It reads and writes no record and
//!   holds no key. It keeps its checkout for the job's own steps.
//! - `release` releases that checkout after them
//!   (`a-pools-job-releases-its-checkout-before-it-ends`).
//! - `sign`, in the sign job, keeps of that report only what the tree of the
//!   combination bears out, running nothing of it, pushes the files of the
//!   checks that passed by the push of its workflow's own commit, and writes
//!   what sluice's action signs
//!   (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
//! - `bundle` says whether the bundle that sluice's action made is one that
//!   the host that leads the branch can record, before the job leaves it.
//!
//! The host that leads the branch records it from there, [`record_ended`].
//! `docs/pool-hand-over.md` states each document.

use std::cell::RefCell;
use std::io::{Read as _, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use sluice_core::machine::report::GONE;
use sluice_core::policy::{Policy, Pool};
use sluice_core::step::GivenRun;
use sluice_core::{Clock, JobRead, JobStart, Seams, Sluice, Started, Unsigned};
use sluice_seams::{
    Enforced, NotRun, Outcome, Progress, Rev, RunHandle, RunReport, StartFailed, Tests,
};

use crate::pool_hand_over::{
    self as documents, FailedStart, HandOver, Of, RunEnd, RunInputs, SignedRun, Start, Unstarted,
    FILES, PROOF,
};
use crate::profiles::checks::{Asked, Gone, Handed};
use crate::run_push::{self, Pushed};
use crate::signing::address::Address;
use crate::signing::runs::bundled_run;
use crate::signing::statement::{Claims, Held, Run, RunResult};
use crate::{JobCommand, Pause, FAILED, INTERNAL, STOPPED};
use weir_resident::children::Halt;

pub mod codebuild;
mod failed;

/// What the words of a start that failed begin with.
const COULD_NOT_START: &str = "could not start: ";

/// Why a run that its machine stopped has no report.
const JOB_STOPPED: &str = "the job was stopped before its run ended";

/// Why a run whose executor went away has no report.
const EXECUTOR_STOPPED: &str = "the run's executor stopped before it reported";

/// Why a run whose runner had no room for it did not start.
const NO_ROOM: &str = "the runner had no room for the run";

/// Why a run whose report the sign job signed nothing of ended so.
const NOTHING_SIGNED: &str = "the sign job signed no key the combination's tree bears out";

/// Why a check that a signed result says nothing of has no result.
const UNSIGNED: &str = "the sign job signed no outcome for it";

/// How long a pool says that a run's signed result is gone before the run is
/// lost: it is asked again once this is over.
const GONE_FOR: std::time::Duration = std::time::Duration::from_secs(60);

/// The most bytes read of a bundle that sluice's action made: more than a
/// record holds of one.
const BUNDLE_MOST: u64 = 4 * 1024 * 1024;

/// The file of a sign job's directory that sluice's action signs, as it is:
/// the run's statement.
pub const STATEMENT: &str = "statement.json";

/// One `sluice job` command.
///
/// A pool's job runs on a machine no sluice host serves, in a checkout
/// that holds none of sluice's refs and may hold no revision of the branch
/// whose policy names its remote: a GitHub runner's checks out one
/// revision. It reads and writes no record
/// ([`crate::profiles::no_records::NoRecords`]). Every command but `release` asks each remote of that checkout once, first,
/// and reads the branch from what that ask brought, since a read fetches
/// nothing
/// (`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`).
/// `release` reads only the checkout the job kept.
pub fn run(
    command: JobCommand,
    seams: Seams<'_>,
    host: &dyn crate::exec::Host,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> Result<i32> {
    if !matches!(command, JobCommand::Release { .. }) {
        seams.branch.ask_every_remote()?;
    }
    let s = Sluice::new(seams, clock).as_peer(host.peer());
    match command {
        JobCommand::Run {
            event,
            head,
            branch,
            system,
            out: dir,
            checkout: kept,
            // Read before the repository is bound, by `bound_instance`.
            machine: _,
            // Begun before it is, by [`codebuild::Build::begin`].
            codebuild: _,
        } => {
            let work = match (event, head, branch, dir) {
                (Some(event), None, None, Some(dir)) => Work::Given {
                    given: Box::new(Given::of_event(&s, &event)?),
                    dir,
                },
                (None, Some(head), Some(branch), None) => Work::Head {
                    head: Rev::new(head),
                    branch,
                    system,
                },
                _ => bail!("sluice job run: give --event with --out, or --head with --branch"),
            };
            let Some(kept) = kept else {
                bail!("sluice job run: give --checkout");
            };
            work.run(seams, host, clock, pause, Some(&kept), out)
        }
        JobCommand::Setup {
            branch,
            event,
            head,
            sign,
            json,
        } => {
            let under_test = match (event, branch) {
                (Some(event), _) if sign => {
                    let given = Given::of_event(&s, &event)?;
                    UnderTest::Own(Own::here(&s)?, given.pool.name)
                }
                (Some(event), _) => UnderTest::Given(Box::new(Given::of_event(&s, &event)?)),
                (None, Some(branch)) => UnderTest::Head { head, branch },
                (None, None) => bail!("sluice job setup: give --event or --branch"),
            };
            setup(&s, host, &under_test, json, out)
        }
        JobCommand::Release {
            checkout: kept,
            // Read before the repository is bound, by `bound_instance`.
            machine: _,
        } => release(seams.checkout, &kept, out),
        JobCommand::Sign {
            event,
            from,
            out: dir,
            codebuild: _,
        } => {
            let (Some(event), Some(from), Some(dir)) = (event, from, dir) else {
                bail!("sluice job sign: give --event, --from and --out");
            };
            let given = Given::of_event(&s, &event)?;
            sign(&s, &given, &Own::here(&s)?, &from, &dir, clock, out)
        }
        JobCommand::Bundle {
            event,
            bundle,
            files,
        } => {
            let given = Given::of_event(&s, &event)?;
            hand_over(&s, host, &given, &bundle, files.as_deref(), out)
        }
    }
}

/// A claimed run as its job was given it, with the policy and the pool that
/// decide it, read at the base that the run names
/// (`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`).
struct Given {
    start: Start,
    policy: Policy,
    pool: Pool,
}

impl Given {
    /// The run that `event`, the event that started this workflow run,
    /// gives. Refused where the branch on the remote does not hold the base
    /// it names, so no policy but one that landed decides a run, and where
    /// that policy names no such pool on GitHub.
    fn of_event(s: &Sluice<'_>, event: &Path) -> Result<Given> {
        let start = Start::of_event(event)?;
        let RunInputs { branch, base, .. } = &start.run;
        let tip = base_of(s, branch)?;
        if !s
            .seams()
            .branch
            .contains(&tip, base)
            .with_context(|| format!("reading whether {branch} holds {base}"))?
        {
            bail!("the run's base {base} is no revision of {branch}, which is at {tip}");
        }
        let policy = s
            .policy_at(base)?
            .with_context(|| format!("{branch}'s revision {base} has no policy"))?;
        let name = pool_of_claim(&start.claim)?;
        let pool = pool_on_github(&policy, branch, Some(name))
            .map_err(anyhow::Error::msg)?
            .clone();
        let runner = &start.runner;
        let named = match &start.run.system {
            Some(system) => pool.runners.get(system) == Some(runner),
            None => pool.runners.values().any(|r| r == runner),
        };
        if !named {
            bail!("[pools.{name}] names no runner {runner} for the run's system at {base}");
        }
        Ok(Given {
            start,
            policy,
            pool,
        })
    }

    /// The commit the checks run on, fetched by its combination's ref where
    /// this machine lacks it.
    fn tree(&self, s: &Sluice<'_>) -> Result<&Rev> {
        let RunInputs {
            branch,
            combination,
            revision,
            ..
        } = &self.start.run;
        let at = s.seams().branch;
        if at.holds(revision)? {
            return Ok(revision);
        }
        let Some(id) = combination else {
            bail!("the run's revision {revision} is not in the repository");
        };
        s.seams().state.fetch_candidate(branch, id)?;
        if !at.holds(revision)? {
            bail!("the combination {id} of {branch} is not at the run's revision {revision}");
        }
        Ok(revision)
    }

    /// Whether the run was given `task`. A run given no check by name runs
    /// every test that the policy names. The tasks that a `#tag` holds are
    /// known only by running the tree's own runner, which a sign job never
    /// does. So a run given one holds every task, and the host that leads
    /// the branch leaves out what the tag does not hold.
    fn holds(&self, task: &str) -> bool {
        let checks = &self.start.run.checks;
        checks.is_empty() || checks.iter().any(|c| c == task || c.starts_with('#'))
    }

    fn ran<'a>(&'a self, executor: &'a Enforced) -> Ran<'a> {
        let run = &self.start.run;
        Ran {
            branch: &run.branch,
            revision: &run.revision,
            system: run.system.as_deref(),
            claim: &self.start.claim,
            executor,
        }
    }

    fn of(&self) -> Of<'_> {
        let run = &self.start.run;
        Of {
            claim: &self.start.claim,
            branch: &run.branch,
            revision: &run.revision,
            system: run.system.as_deref(),
            checks: &run.checks,
            bases: std::slice::from_ref(&run.base),
            sinces: run.since.as_slice(),
        }
    }
}

/// The commit that this job's workflow runs from, `GITHUB_SHA`, and the
/// policy there. What a sign job runs, what it installs and where its
/// credentials go come from it alone. Where it has no policy, or one that does
/// not name the run's pool, the sign job installs and pushes nothing, and
/// signs what ran on a runner that it takes ([`Own::takes`]). The run's inputs say what the run was
/// asked, and the policy at their base what its gate asks.
struct Own {
    at: Rev,
    policy: Option<Policy>,
}

impl Own {
    fn here(s: &Sluice<'_>) -> Result<Own> {
        let at = Rev::new(github("GITHUB_SHA")?);
        if !s.seams().branch.holds(&at)? {
            bail!("the workflow runs from {at}, which is not in the repository");
        }
        let policy = s.policy_at(&at)?;
        Ok(Own { at, policy })
    }

    /// Refuses `start` where this commit has a policy and no pool on GitHub of
    /// it, by whatever name, names the start's runner for the run's system:
    /// what is signed as a system's ran on a machine that this commit names for
    /// it. With no policy here, the one at the run's base decides
    /// ([`Given::of_event`]).
    fn takes(&self, start: &Start) -> Result<()> {
        let Some(policy) = &self.policy else {
            return Ok(());
        };
        let system = start.run.system.as_deref();
        let names = |p: &Pool| {
            let mut runners = p.runners.iter();
            p.kind.0 == "github"
                && runners.any(|(s, r)| *r == start.runner && system.is_none_or(|of| of == s))
        };
        if !policy.pools.iter().any(names) {
            bail!(
                "no pool on GitHub at {} names the runner {} for {}; nothing is signed",
                self.at,
                start.runner,
                system.unwrap_or("any system")
            );
        }
        Ok(())
    }

    /// Its policy, where that names `pool` on GitHub.
    fn policy_of(&self, pool: &str) -> Option<&Policy> {
        let named = |p: &&Policy| pool_on_github(p, "the workflow", Some(pool)).is_ok();
        self.policy.as_ref().filter(named)
    }
}

/// What GitHub says of this job in its variable `name`.
fn github(name: &str) -> Result<String> {
    crate::caller::var(name)
        .filter(|v| !v.is_empty())
        .with_context(|| format!("{name} is not set, so this is no job of a workflow run"))
}

/// The address of the repository that this job's workflow runs in, as GitHub
/// names it to the job, and never as the run's inputs do. The host that leads
/// the branch reads the same from its remote.
fn repository() -> Result<Option<Address>> {
    let (server, name) = (github("GITHUB_SERVER_URL")?, github("GITHUB_REPOSITORY")?);
    Ok(Address::of_remote(&format!("{server}/{name}")))
}

/// What a run job runs.
enum Work {
    /// The claimed run its inputs state, whose hand-over is left in `dir`.
    Given { given: Box<Given>, dir: PathBuf },
    /// A pull request's head, which nothing signs or records: its job shows
    /// what it came to
    /// (`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`).
    Head {
        head: Rev,
        branch: String,
        system: Option<String>,
    },
}

impl Work {
    /// Run it to its end, and keep its checkout, named in `kept`; with no
    /// `kept`, the checkout is released, and what was started in it ended.
    fn run(
        &self,
        seams: Seams<'_>,
        host: &dyn crate::exec::Host,
        clock: &dyn Clock,
        pause: &dyn Pause,
        kept: Option<&Path>,
        out: &mut dyn Write,
    ) -> Result<i32> {
        // On a pool that starts jobs, the run enters the setup that its tree names
        // for the pool, in place of `[tests] toolchain`
        // (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`).
        let s = Sluice::new(seams, clock).as_peer(host.peer());
        let entering = match self.toolchain(&s, host)? {
            Toolchain::Policy => None,
            Toolchain::Setup(argv) => Some(entering::Entering::new(seams.tests, argv)),
            Toolchain::Unread(why) => return self.unstarted(StartFailed::SETUP, &why, out),
        };
        let seams = Seams {
            tests: entering.as_ref().map_or(seams.tests, |e| e as &dyn Tests),
            ..seams
        };
        let s = Sluice::new(seams, clock).as_peer(host.peer());
        let run = match self.start(&s)? {
            Ok(Started::Running(run)) => run,
            Ok(Started::AtBound) => return self.unstarted(StartFailed::ROOM, NO_ROOM, out),
            Ok(Started::Refused(refused)) => return self.refused(refused, out),
            Ok(Started::NotRun { failed, .. }) => {
                return self.unstarted(&failed.step, &failed.words, out)
            }
            Ok(Started::Unmade(why)) => return self.unstarted(StartFailed::CHECKOUT, &why, out),
            Ok(Started::NothingAsked(why)) => return self.nothing_asked(&why, out),
            Err(why) => return self.unstarted(StartFailed::START, &why, out),
        };
        let stopped = std::cell::Cell::new(false);
        // Read while the checkout stands, and said last.
        let red = RefCell::new(None);
        let ended = (|| loop {
            match seams.tests.progress(&run)? {
                Progress::Running => {
                    if !pause.pause() {
                        stopped.set(true);
                        self.lost(JOB_STOPPED, out)?;
                        return Ok(STOPPED);
                    }
                }
                Progress::Lost => return self.lost(EXECUTOR_STOPPED, out),
                Progress::Finished(report) => {
                    *red.borrow_mut() = why_red(seams.tests, &run, &report);
                    return self.reported(seams.tests, &run, &report, out);
                }
            }
        })();
        // The checkout the job made is kept, with its ports and scratch,
        // whatever its run came to, for the job's own steps, and named in
        // `kept` for `sluice job release`
        // (`a-pools-job-releases-its-checkout-before-it-ends`). Stopped, it
        // is released at once, everything started in it ended first, by the
        // release the policy names
        // (`a-release-ends-everything-started-in-its-place`), and no file is
        // written. A release that fails is said, and decides nothing of the
        // run's outcome.
        let place = self.place();
        let left = seams.checkout.path(&place).and_then(|path| {
            match (path, kept) {
                (Some(path), Some(kept)) if !stopped.get() => {
                    keep_checkout(kept, &path, &place, out)?;
                }
                _ => {
                    release_checkout(seams.checkout, &place, "sluice job run", out)?;
                }
            }
            Ok(())
        });
        if let Some(red) = red.take() {
            out.write_all(red.as_bytes())?;
        }
        left?;
        ended
    }

    /// Start it, or why nothing was started.
    fn start(&self, s: &Sluice<'_>) -> Result<std::result::Result<Started, String>> {
        match self {
            Work::Given { given, .. } => {
                let run = &given.start.run;
                s.start_given(&GivenRun {
                    claim: &given.start.claim,
                    branch: &run.branch,
                    base: &run.base,
                    combination: run.combination.as_deref(),
                    revision: &run.revision,
                    checks: &run.checks,
                    since: run.since.as_ref(),
                    always: &run.always,
                    system: run.system.as_deref(),
                    no_replay: run.no_replay,
                })
                .map(Ok)
            }
            // A head's run holds only the checks that may run in the
            // branch's pool on GitHub, the pool `sluice job setup` finds for
            // it (`a-policy-lists-where-a-check-may-run@840893b4924b`).
            Work::Head {
                head,
                branch,
                system,
            } => match head_pool(s, branch)? {
                Ok(pool) => s.start_head(branch, head, system.as_deref(), &pool).map(Ok),
                Err(why) => Ok(Err(why)),
            },
        }
    }

    /// What equips it: on a pool on GitHub, the setup that the tree under
    /// test names for the pool, in place of `[tests] toolchain`, read as
    /// `sluice job setup` reads it, so the run enters the setup that the
    /// action installed. A head whose branch has no one pool on GitHub keeps
    /// `[tests]` as the policy writes it, and the run's start then refuses
    /// it.
    fn toolchain(&self, s: &Sluice<'_>, host: &dyn crate::exec::Host) -> Result<Toolchain> {
        let (tree, pool) = match self {
            Work::Given { given, .. } => (given.tree(s)?, given.pool.name.clone()),
            Work::Head { head, branch, .. } => match head_pool(s, branch)? {
                Ok(pool) => (head, pool),
                Err(_) => return Ok(Toolchain::Policy),
            },
        };
        let setup = match s.setup_at(tree, &pool)? {
            Ok(setup) => setup,
            Err(why) => return Ok(Toolchain::Unread(why)),
        };
        // A chain of several commands runs in the bash that sources the
        // run's toolchain, named on the PATH the run keeps, the job's.
        let bash =
            || -> Result<PathBuf> { Ok(crate::profiles::checks::runs_bash(&host.programs()?)?) };
        Ok(Toolchain::Setup(sluice_setup::entering(&setup, bash)?))
    }

    /// The name of the place that its checkout is.
    fn place(&self) -> String {
        match self {
            Work::Given { given, .. } => sluice_core::step::given_place(&given.start.claim),
            Work::Head { head, .. } => sluice_core::step::head_place(head),
        }
    }

    /// It started none of its checks, since its start failed at `step`. A
    /// claimed run says so in its hand-over and its job ends with success,
    /// so its sign job runs and the host that leads the branch learns why
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    fn unstarted(&self, step: &str, words: &str, out: &mut dyn Write) -> Result<i32> {
        let words = words.strip_prefix(COULD_NOT_START).unwrap_or(words);
        match self {
            Work::Given { given, dir } => {
                writeln!(out, "sluice job run: {COULD_NOT_START}{words}")?;
                let failed = FailedStart {
                    step: step.into(),
                    words: words.into(),
                };
                leave(dir, given, RunEnd::Unstarted(Unstarted::Failed(failed)))
            }
            Work::Head { .. } => {
                writeln!(out, "sluice job run: {COULD_NOT_START}{words}")?;
                Ok(INTERNAL)
            }
        }
    }

    /// Its tree fails the settings check for `refused`, so it started none
    /// of its checks. No start of the pool's failed.
    fn refused(
        &self,
        refused: Vec<sluice_seams::SettingsRefusal>,
        out: &mut dyn Write,
    ) -> Result<i32> {
        match self {
            Work::Given { given, dir } => {
                writeln!(out, "sluice job run: {}", settings_words(&refused))?;
                leave(dir, given, RunEnd::Unstarted(Unstarted::Settings(refused)))
            }
            Work::Head { .. } => {
                writeln!(out, "sluice job run: {}", settings_words(&refused))?;
                Ok(INTERNAL)
            }
        }
    }

    /// The branch asks nothing of its pool, as `why` says. A head's job says
    /// so and ends with success: nothing ran, and nothing is signed or counts
    /// as passed (`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`).
    /// A claimed run holds the checks its claim names, so it could not start.
    fn nothing_asked(&self, why: &str, out: &mut dyn Write) -> Result<i32> {
        match self {
            Work::Given { .. } => self.unstarted(StartFailed::START, why, out),
            Work::Head { .. } => {
                writeln!(out, "sluice job run: {why}, so no check ran")?;
                Ok(0)
            }
        }
    }

    /// It started and was lost, for `why`. A claimed run leaves nothing: its
    /// job fails, nothing is signed, and its claim lapses
    /// (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).
    fn lost(&self, why: &str, out: &mut dyn Write) -> Result<i32> {
        writeln!(out, "sluice job run: no report: {why}")?;
        Ok(INTERNAL)
    }

    /// It ran, and reported `report`. A claimed run's job ends with success
    /// even where a check failed, since the sign job signs that too; a
    /// head's fails, since only the job shows it.
    fn reported(
        &self,
        tests: &dyn Tests,
        run: &RunHandle,
        report: &RunReport,
        out: &mut dyn Write,
    ) -> Result<i32> {
        match self {
            Work::Given { given, dir } => {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("making the job's directory {}", dir.display()))?;
                tests.keep_proof(run, report, &dir.join(PROOF))?;
                let untaken = tests.keep_files(run, report, &dir.join(FILES))?;
                // A pass whose files cannot be taken has no outcome, and the
                // sign job, which has the report alone, reads why there.
                let mut report = report.clone();
                report
                    .tasks
                    .retain(|t| !untaken.iter().any(|n| n.task == t.task));
                report.not_run.extend(untaken);
                shown(&report, out)?;
                leave(dir, given, RunEnd::Reported(Box::new(report)))
            }
            Work::Head { .. } => {
                shown(report, out)?;
                let passed = report.tasks.iter().all(|t| t.outcome == Outcome::Pass)
                    && report.missing.is_empty()
                    && report.not_run.is_empty()
                    && report.failed_by.is_empty()
                    && !report.timed_out;
                Ok(if passed { 0 } else { FAILED })
            }
        }
    }
}

/// How `given`'s run ended, left in `dir` for its sign job.
fn leave(dir: &Path, given: &Given, end: RunEnd) -> Result<i32> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("making the job's directory {}", dir.display()))?;
    HandOver {
        claim: given.start.claim.clone(),
        platform: crate::instance::this_platform(),
        end,
    }
    .write(dir)?;
    Ok(0)
}

/// Why `report`, of `run`, is red, for the end of the job's log; `None` where
/// nothing failed. An output that cannot be read is said there, and changes
/// neither the job's exit nor its hand-over.
fn why_red(tests: &dyn Tests, run: &RunHandle, report: &RunReport) -> Option<String> {
    let logs = tests.logs(run, &failed::tasks(report)).ok();
    let scrub = crate::scrub::Scrub::here().ok();
    failed::words(report, logs.as_ref(), scrub.as_ref())
}

/// What `report` says of each check, a line each.
fn shown(report: &RunReport, out: &mut dyn Write) -> Result<()> {
    for t in &report.tasks {
        let how = match t.outcome {
            Outcome::Pass => "passed",
            Outcome::Fail => "failed",
        };
        writeln!(out, "{how}: {}", t.task)?;
    }
    for n in &report.not_run {
        writeln!(out, "without a result: {}: {}", n.task, n.reason)?;
    }
    for task in &report.missing {
        writeln!(out, "without a result: {task}")?;
    }
    if report.timed_out {
        writeln!(out, "the run was ended by its time limit")?;
    }
    Ok(())
}

/// Why a tree that the settings check refused for `refused` ran nothing.
fn settings_words(refused: &[sluice_seams::SettingsRefusal]) -> String {
    let said: Vec<String> = refused.iter().map(ToString::to_string).collect();
    format!("the tree fails the settings check: {}", said.join("; "))
}

/// The run and the executor that a signed result is of.
struct Ran<'a> {
    branch: &'a str,
    revision: &'a Rev,
    system: Option<&'a str>,
    claim: &'a str,
    executor: &'a Enforced,
}

/// `ran`'s run on `platform`, in the repository at `repository`, as a pool's
/// sign job signs it, with its `results`.
fn run_of(
    ran: Ran<'_>,
    repository: Option<Address>,
    platform: String,
    results: Vec<RunResult>,
    clock: &dyn Clock,
) -> Run {
    let e = ran.executor;
    let held = Held {
        memory: e.memory,
        network: e.network,
        docker: e.docker,
        grant: e.grant.clone(),
    };
    Run {
        repository,
        results,
        claims: Claims {
            executor: e.kind.clone(),
            confined: e.confined,
            system: ran.system.unwrap_or_default().into(),
        },
        platform,
        branch: ran.branch.into(),
        combination: ran.revision.clone(),
        claim: Some(ran.claim.into()),
        at: clock
            .now()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        held: (held != Held::default()).then_some(held),
    }
}

/// `sluice job sign --event <file> --from <artifact> --out <dir>`: what the
/// run job left in `from`, the artifact as GitHub gives it, read as data and
/// none of it run. The results that the tree of the run's revision bears out
/// are written in `dir` as sluice's action signs them, with what the host
/// that leads the branch needs beside them, or with why the run started
/// nothing (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
///
/// It signs the result of its own attempt, whatever else is known of the
/// combination: the leading host alone leaves out a result that came late.
#[allow(clippy::too_many_arguments)]
fn sign(
    s: &Sluice<'_>,
    given: &Given,
    own: &Own,
    from: &Path,
    dir: &Path,
    clock: &dyn Clock,
    out: &mut dyn Write,
) -> Result<i32> {
    own.takes(&given.start)?;
    let (tests, revision) = (s.seams().tests, given.tree(s)?);
    let repository = repository()?;
    let signed = statement(
        tests, given, own, revision, repository, from, dir, clock, out,
    )?;
    let path = dir.join(STATEMENT);
    std::fs::write(&path, signed.to_sign()?)
        .with_context(|| format!("writing {}", path.display()))?;
    writeln!(
        out,
        "signs {} results that the tree of {revision} bears out",
        signed.run.results.len()
    )?;
    Ok(0)
}

/// What a pool's sign job signs of the run `given`, of the repository at
/// `repository`: the results in `from`, the archive that the run job left,
/// that the tree of `revision` bears out, or why the run started nothing. The
/// files that they name are left in the folder [`FILES`] of `dir`. One code
/// makes it for each kind of pool, and `own` is the commit whose policy the
/// job goes by.
#[allow(clippy::too_many_arguments)]
fn statement(
    tests: &dyn Tests,
    given: &Given,
    own: &Own,
    revision: &Rev,
    repository: Option<Address>,
    from: &Path,
    dir: &Path,
    clock: &dyn Clock,
    out: &mut dyn Write,
) -> Result<SignedRun> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("making the job's directory {}", dir.display()))?;
    let unpacked = tempfile::tempdir_in(dir).context("making a folder for the run's artifact")?;
    let artifact = unpacked.path().join("artifact");
    let zip = std::fs::File::open(from).with_context(|| format!("reading {}", from.display()))?;
    documents::unpack(zip, &artifact)?;
    let HandOver { platform, end, .. } = HandOver::read_in(&artifact, &given.start.claim)?;
    Ok(match end {
        RunEnd::Unstarted(why) => {
            let kind = given.policy.limits.executor.as_deref().unwrap_or("open");
            let none = Enforced {
                kind: kind.into(),
                confined: false,
                processors: None,
                memory: None,
                network: None,
                docker: false,
                grant: None,
            };
            let run = run_of(given.ran(&none), repository, platform, Vec::new(), clock);
            SignedRun::unstarted(run, &given.start.run, why)
        }
        RunEnd::Reported(report) => {
            let proof = tests.proven_from(
                &artifact.join(PROOF),
                &artifact.join(FILES),
                revision,
                &given.policy.tests,
                &report,
            )?;
            let (mut results, mut left) =
                documents::results_of(&report, &proof, &|task| given.holds(task));
            let files = artifact.join(FILES);
            for dropped in documents::keep_files(&files, &mut results)? {
                writeln!(out, "not handed over: {dropped}")?;
            }
            // The base can be any branch's, and a runner of one command bears
            // out every key, so the policy of the workflow's own commit holds
            // the key of each file too.
            let named = |r: &RunResult| !r.files.is_empty();
            if let Some(policy) = own.policy.as_ref().filter(|_| results.iter().any(named)) {
                let proof = tests.proven_from(
                    &artifact.join(PROOF),
                    &files,
                    revision,
                    &policy.tests,
                    &report,
                )?;
                let (kept, refused) = std::mem::take(&mut results)
                    .into_iter()
                    .partition(|r| !named(r) || proof.proven.contains(&r.check));
                results = kept;
                for r in &refused {
                    for name in r.files.keys() {
                        std::fs::remove_file(files.join(name))
                            .with_context(|| format!("removing {name}"))?;
                    }
                    left.push(documents::left_by(r, &proof));
                }
            }
            for n in &left {
                writeln!(out, "not signed: {}: {}", n.task, n.reason)?;
            }
            if results.iter().any(named) {
                let handed = dir.join(FILES);
                std::fs::rename(&files, &handed)
                    .with_context(|| format!("leaving the files in {}", handed.display()))?;
            }
            let run = run_of(
                given.ran(&report.executor),
                repository,
                platform,
                results,
                clock,
            );
            SignedRun::reported(run, &given.start.run, left, &report)
        }
    })
}

/// `sluice job bundle --event <file> --bundle <file> [--files <folder>]`: the
/// last step before a signed result is handed over. It holds the bundle that
/// sluice's action made to what the host that leads the branch can record
/// ([`check_bundle`]), then pushes the run's files with it.
fn hand_over(
    s: &Sluice<'_>,
    host: &dyn crate::exec::Host,
    given: &Given,
    bundle: &Path,
    files: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32> {
    let signed = check_bundle(given, repository()?.as_ref(), bundle)?;
    let named = crate::signing::runs::files_of(&signed)?.len();
    if named > 0 {
        push_files(s, host, given, &Own::here(s)?, &signed, files, out)?;
    }
    writeln!(
        out,
        "the signed result of {}'s run can be recorded",
        given.start.claim
    )?;
    Ok(0)
}

/// Push the files that the signed result `signed` names, taken from `files`,
/// the folder that `sluice job sign` left them in, by the command that the
/// policy of the job's `own` commit names; nothing where that names none. The
/// command runs in a checkout of that commit. A push that fails is an error,
/// so its run is not handed over
/// (`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`).
fn push_files(
    s: &Sluice<'_>,
    host: &dyn crate::exec::Host,
    given: &Given,
    own: &Own,
    signed: &sluice_seams::SignedRun,
    files: Option<&Path>,
    out: &mut dyn Write,
) -> Result<()> {
    let Some((policy, cache)) = own
        .policy_of(&given.pool.name)
        .and_then(|p| Some((p, p.cache.as_ref()?)))
    else {
        return Ok(());
    };
    let Some(files) = files else {
        bail!(
            "the run made files, and the policy at {} names a push of them: give the folder \
             {FILES}/ that `sluice job sign` left with --files",
            own.at
        );
    };
    let programs = host.programs()?;
    let push = |folder: &Path, place: &sluice_seams::Place| {
        let (within, halt) = (run_push::WITHIN, Halt::default());
        run_push::push(&programs, &cache.push, folder, place, within, &halt)
    };
    PushedBy {
        checkout: s.seams().checkout,
        claim: &given.start.claim,
        at: &own.at,
        settings: &policy.checkout,
        by: "sluice job bundle",
        push: &push,
    }
    .push(signed, files, out)
}

/// The push of a run's files by a pool's job.
struct PushedBy<'a> {
    checkout: &'a dyn sluice_seams::Checkout,
    claim: &'a str,
    /// The commit that the push runs in a checkout of, with its policy's
    /// settings of a checkout.
    at: &'a Rev,
    settings: &'a sluice_seams::Settings,
    /// The command that pushes, for its words.
    by: &'a str,
    /// Pushes the folder that it is given, in the checkout.
    push: &'a dyn Fn(&Path, &sluice_seams::Place) -> Pushed,
}

impl PushedBy<'_> {
    /// Push the files that `signed` names, taken from `files`.
    fn push(
        &self,
        signed: &sluice_seams::SignedRun,
        files: &Path,
        out: &mut dyn Write,
    ) -> Result<()> {
        let files = files
            .canonicalize()
            .with_context(|| format!("reading {}", files.display()))?;
        let beside = files.parent().unwrap_or(&files);
        let made = tempfile::tempdir_in(beside).context("making the folder of the push")?;
        let folder = made.path().join("push");
        let count = run_push::folder(&files, signed, &folder, run_push::MOST)
            .context("pushing the run's files")?;
        let name = format!("{}/push", sluice_core::step::given_place(self.claim));
        let pushed = self
            .checkout
            .materialize(&name, self.at, self.settings)
            .and_then(|place| match (self.push)(&folder, &place) {
                Pushed::Done => Ok(()),
                Pushed::Failed(words) => bail!("{words}"),
                Pushed::Stopped => bail!("it was stopped"),
            })
            .context("pushing the run's files");
        release_checkout(self.checkout, &name, self.by, out)?;
        pushed?;
        writeln!(out, "pushed {count} files")?;
        Ok(())
    }
}

/// The bundle in the file `bundle`, which sluice's action made, as the host
/// that leads the branch can record it. Refused where it is of another run
/// than the one this job was given, or of another repository than the one at
/// `repository`, and where its proof is larger than a
/// record holds, with its size.
fn check_bundle(
    given: &Given,
    repository: Option<&Address>,
    bundle: &Path,
) -> Result<sluice_seams::SignedRun> {
    let mut bytes = Vec::new();
    std::fs::File::open(bundle)
        .and_then(|f| f.take(BUNDLE_MOST).read_to_end(&mut bytes))
        .with_context(|| format!("reading {}", bundle.display()))?;
    let signed = SignedRun::of_statement(&documents::statement_in(&bytes)?)?;
    signed.run.is_of_repository(repository, false)?;
    signed.is_of(&given.of())?;
    bundled_run(&given.pool.signer, &bytes)
}

/// Whose tree names a job's setup
/// (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12).
enum UnderTest {
    /// The run that the job's inputs state, for its run job.
    Given(Box<Given>),
    /// The commit that a sign job's workflow runs from, for the pool of the
    /// run, by its name.
    Own(Own, String),
    /// A pull request's head, or with none the commit checked out in the
    /// folder the command runs in, where sluice's action checks a pull
    /// request's head out; and the branch it lands on, whose one pool on
    /// GitHub it runs in.
    Head {
        head: Option<String>,
        branch: String,
    },
}

impl UnderTest {
    /// Whether it is a sign job's own commit, which does not name the pool.
    fn names_no_pool(&self) -> bool {
        matches!(self, Self::Own(own, pool) if own.policy_of(pool).is_none())
    }

    /// The pool and the tree, or why there is none.
    fn read(
        &self,
        s: &Sluice<'_>,
        host: &dyn crate::exec::Host,
    ) -> Result<std::result::Result<(String, Rev), String>> {
        let (head, branch) = match self {
            Self::Given(given) => return Ok(Ok((given.pool.name.clone(), given.tree(s)?.clone()))),
            Self::Own(own, pool) => return Ok(Ok((pool.clone(), own.at.clone()))),
            Self::Head { head, branch } => (head, branch),
        };
        let pool = match head_pool(s, branch)? {
            Ok(pool) => pool,
            Err(why) => return Ok(Err(why)),
        };
        let tree = match head {
            Some(head) => Some(head.clone()),
            None => host.revision("HEAD")?,
        };
        Ok(tree
            .map(|tree| (pool, Rev::new(tree)))
            .ok_or_else(|| "no commit is checked out here; give --event or --head".into()))
    }
}

/// What equips a job's run.
enum Toolchain {
    /// `[tests] toolchain`, as the branch's policy writes it.
    Policy,
    /// The setup crate's one command for the tree's chain of setups, each
    /// entered inside the ones before it, or none where no setup of it has
    /// a command or the tree names no setup.
    Setup(Option<Vec<String>>),
    /// Nothing: the tree's setup cannot be read, and why.
    Unread(String),
}

mod entering {
    //! A check seam whose runs start with `[tests] toolchain` in place of
    //! the policy's, every other ask its inner seam's.

    use std::collections::BTreeMap;
    use std::path::Path;

    use anyhow::Result;
    use sluice_seams::{
        DeclaredCost, Equip, Equipped, Found, HostRoom, HostRun, Job, KeptOutTask, Launch, Limits,
        Listed, Listing, NotRun, Part, Platform, Progress, Proof, Reading, Reads, Refusals, Rev,
        RunHandle, RunKind, RunLogs, RunReport, RunRequest, Running, Setting, Settings,
        SettingsRefusal, TaskProgress, TasksHeld, TasksOf, Tests, WorkflowsOf,
    };

    pub(super) struct Entering<'a> {
        inner: &'a dyn Tests,
        /// The command each run's toolchain step runs, or none for no
        /// toolchain step.
        toolchain: Option<Vec<String>>,
    }

    impl<'a> Entering<'a> {
        pub(super) fn new(inner: &'a dyn Tests, toolchain: Option<Vec<String>>) -> Self {
            Self { inner, toolchain }
        }

        /// `tests` with its toolchain this seam's.
        fn entered(&self, tests: &Settings) -> Settings {
            let mut tests = tests.clone();
            match &self.toolchain {
                Some(argv) => {
                    tests.insert("toolchain".into(), Setting::List(argv.clone()));
                }
                None => {
                    tests.remove("toolchain");
                }
            }
            tests
        }

        /// `listing` with its toolchain this seam's.
        fn listing(&self, listing: &Listing) -> Listing {
            Listing {
                tests: self.entered(&listing.tests),
                ..listing.clone()
            }
        }
    }

    impl Tests for Entering<'_> {
        fn start(&self, request: &RunRequest, part: Part) -> Result<RunHandle> {
            let request = RunRequest {
                tests: self.entered(&request.tests),
                listing: request.listing.as_ref().map(|l| self.listing(l)),
                ..request.clone()
            };
            self.inner.start(&request, part)
        }

        fn equip(&self, equip: &Equip) -> Result<Equipped> {
            self.inner.equip(equip)
        }

        fn hold(&self, kind: RunKind, branch: &str, cost: &DeclaredCost) -> Result<Option<Part>> {
            self.inner.hold(kind, branch, cost)
        }

        fn hold_take(
            &self,
            branch: &str,
            goes_last: &sluice_seams::GoesLast,
            cost: &DeclaredCost,
        ) -> Result<Option<Part>> {
            self.inner.hold_take(branch, goes_last, cost)
        }

        fn progress(&self, run: &RunHandle) -> Result<Progress> {
            self.inner.progress(run)
        }

        fn found(&self, place: &str) -> Result<Option<Found>> {
            self.inner.found(place)
        }

        fn unmet(&self, limits: &Limits) -> Result<Option<String>> {
            self.inner.unmet(limits)
        }

        fn switched(&self, run: &RunHandle) -> Result<Option<String>> {
            self.inner.switched(run)
        }

        fn refused(&self, run: &RunHandle) -> Result<Refusals> {
            self.inner.refused(run)
        }

        fn bound(&self) -> Result<usize> {
            self.inner.bound()
        }

        fn cannot_ask(&self, kind: &str, pool: &str, remote: Option<&str>) -> Option<String> {
            self.inner.cannot_ask(kind, pool, remote)
        }

        fn platform(&self) -> Result<Platform> {
            self.inner.platform()
        }

        fn launch(&self, launch: &Launch) -> Result<()> {
            self.inner.launch(launch)
        }

        fn job(
            &self,
            kind: &(String, Setting),
            runners: &BTreeMap<String, String>,
            claim: &str,
            remote: Option<&str>,
        ) -> Result<Job> {
            self.inner.job(kind, runners, claim, remote)
        }

        fn wake(&self, kind: &(String, Setting), branch: &str, remote: Option<&str>) -> Result<()> {
            self.inner.wake(kind, branch, remote)
        }

        fn running(&self) -> Result<Running> {
            self.inner.running()
        }

        fn host_room(&self) -> Result<HostRoom> {
            self.inner.host_room()
        }

        fn proven(&self, run: &RunHandle, report: &RunReport) -> Result<Proof> {
            self.inner.proven(run, report)
        }

        fn keep_proof(&self, run: &RunHandle, report: &RunReport, dir: &Path) -> Result<()> {
            self.inner.keep_proof(run, report, dir)
        }

        fn keep_files(
            &self,
            run: &RunHandle,
            report: &RunReport,
            dir: &Path,
        ) -> Result<Vec<NotRun>> {
            self.inner.keep_files(run, report, dir)
        }

        fn files(
            &self,
            run: &RunHandle,
            report: &RunReport,
        ) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
            self.inner.files(run, report)
        }

        fn end(
            &self,
            run: &RunHandle,
            ending: &sluice_seams::RunEnding<'_>,
        ) -> Result<sluice_seams::Ending> {
            self.inner.end(run, ending)
        }

        fn proven_from(
            &self,
            dir: &Path,
            files: &Path,
            revision: &Rev,
            tests: &Settings,
            report: &RunReport,
        ) -> Result<Proof> {
            self.inner.proven_from(dir, files, revision, tests, report)
        }

        fn session_runs(&self) -> Result<Vec<HostRun>> {
            self.inner.session_runs()
        }

        fn logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
            self.inner.logs(run, tasks)
        }

        fn whole_logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
            self.inner.whole_logs(run, tasks)
        }

        fn tasks(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
            self.inner.tasks(run)
        }

        fn timed(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
            self.inner.timed(run)
        }

        fn kept_out(
            &self,
            worktree: &Path,
            tests: &Settings,
            required: &[String],
        ) -> Result<Vec<KeptOutTask>> {
            self.inner.kept_out(worktree, tests, required)
        }

        fn reads(&self, reading: &Reading) -> Result<Vec<Reads>> {
            self.inner.reads(&Reading {
                tests: self.entered(&reading.tests),
                listing: reading.listing.as_ref().map(|l| self.listing(l)),
                ..reading.clone()
            })
        }

        fn tasks_of(&self, of: &TasksOf) -> Result<BTreeMap<String, TasksHeld>> {
            self.inner.tasks_of(&TasksOf {
                tests: self.entered(&of.tests),
                ..of.clone()
            })
        }

        fn workflows(&self, of: &WorkflowsOf) -> Result<Vec<SettingsRefusal>> {
            self.inner.workflows(of)
        }

        fn listed(&self, at: &Rev, listing: &Listing) -> Result<Listed> {
            self.inner.listed(at, &self.listing(listing))
        }

        fn listed_in(&self, worktree: &Path, listing: &Listing) -> Result<Listed> {
            self.inner.listed_in(worktree, &self.listing(listing))
        }

        fn one_command(&self, tests: &Settings) -> Result<bool> {
            self.inner.one_command(tests)
        }
    }
}

/// The pool a claim names: `<pool>` of `pool/<pool>/<n>-<revision>`.
fn pool_of_claim(claim: &str) -> Result<&str> {
    claim
        .strip_prefix("pool/")
        .and_then(|rest| rest.rsplit_once('/'))
        .map(|(pool, _)| pool)
        .ok_or_else(|| anyhow::anyhow!("{claim} is no pool's claim"))
}

/// The name of `branch`'s one pool on GitHub, which a pull request's head
/// runs in, read from its policy at its current revision as
/// [`pool_on_github`] finds it for `sluice job setup`; else why there is
/// none.
fn head_pool(s: &Sluice<'_>, branch: &str) -> Result<std::result::Result<String, String>> {
    let at = base_of(s, branch)?;
    let Some(policy) = s.policy_at(&at)? else {
        return Ok(Err(format!("{branch}'s revision {at} has no policy")));
    };
    Ok(pool_on_github(&policy, branch, None).map(|p| p.name.clone()))
}

/// `branch`'s pool on GitHub in `policy`: the one named `name`, or with no
/// name its one pool on GitHub, as a pull request's head finds it; else
/// why the policy names no such pool.
fn pool_on_github<'p>(
    policy: &'p sluice_core::policy::Policy,
    branch: &str,
    name: Option<&str>,
) -> std::result::Result<&'p sluice_core::policy::Pool, String> {
    let mut on_github = policy
        .pools
        .iter()
        .filter(|p| p.kind.0 == "github" && name.is_none_or(|n| p.name == n));
    match (on_github.next(), on_github.next()) {
        (Some(p), None) => Ok(p),
        (None, _) => Err(match name {
            Some(n) => format!("{branch}'s policy names no pool {n} on GitHub"),
            None => format!("{branch}'s policy names no pool on GitHub"),
        }),
        (Some(_), Some(_)) => Err(format!(
            "{branch}'s policy names more than one pool on GitHub; give the run's --event"
        )),
    }
}

/// `sluice job setup`: the setups that the tree under test names for the
/// pool of its claim, or for the branch's one pool on GitHub, resolved by
/// sluice's setup crate with that same tree, so sluice's action installs
/// each from the release and digest the crate holds before the checks, and
/// reads no policy itself
/// (`a-tools-action-reads-the-policy-from-the-tool`,
/// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`). Each setup is
/// answered in order, with each release it installs, the command that
/// enters it, or the earlier setup that gives it. Which pool it is, and
/// every other part of the pool, stays the branch's own, at the base of a
/// claimed run and else at its current revision, so no submission changes
/// the checks that judge it
/// (`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`). A sign
/// job runs none of the tree under test, and installs what the commit that
/// its workflow runs from names, [`Own`].
/// Where the policy names no such pool, the tree's setup cannot be read, or
/// the tree names a version the crate holds no release of, it prints
/// nothing, says why and exits 1.
fn setup(
    s: &Sluice<'_>,
    host: &dyn crate::exec::Host,
    under_test: &UnderTest,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    type Found = (String, Rev, Vec<&'static sluice_setup::Setup>);
    let found: std::result::Result<Found, String> = match under_test.read(s, host)? {
        Ok((pool, tree)) if under_test.names_no_pool() => Ok((pool, tree, Vec::new())),
        Ok((pool, tree)) => s.setup_at(&tree, &pool)?.map(|setup| (pool, tree, setup)),
        Err(why) => Err(why),
    };
    let (pool, tree, setup) = match found {
        Ok(found) => found,
        Err(why) => {
            crate::telemetry::error(&format!("sluice: {why}"));
            return Ok(FAILED);
        }
    };
    let resolved = match resolved(s, &tree, &setup)? {
        Ok(resolved) => resolved,
        Err(why) => {
            crate::telemetry::error(&format!("sluice: the tree at {tree}: {why}"));
            return Ok(FAILED);
        }
    };
    if json {
        /// The answer, its keys in this order.
        #[derive(serde::Serialize)]
        struct Answer<'a> {
            pool: &'a str,
            setup: &'a [sluice_setup::Resolved],
        }
        let answer = Answer {
            pool: &pool,
            setup: &resolved,
        };
        writeln!(out, "{}", serde_json::to_string(&answer)?)?;
    } else {
        for setup in &resolved {
            writeln!(out, "{setup}")?;
        }
    }
    Ok(0)
}

/// What `setup`, the setups that the tree `tree` names, installs, or why the
/// tree's own files name nothing that can be.
fn resolved(
    s: &Sluice<'_>,
    tree: &Rev,
    setup: &[&'static sluice_setup::Setup],
) -> Result<std::result::Result<Vec<sluice_setup::Resolved>, String>> {
    // A file of the tree under test, the one whose policy names the setup.
    // A read the branch seam could not make is kept, and fails the command
    // once the crate is done.
    let unread = RefCell::new(None);
    let read = |path: &str| match s.seams().branch.read_file(tree, path) {
        Ok(bytes) => bytes.map(|b| String::from_utf8_lossy(&b).into_owned()),
        Err(e) => {
            unread.borrow_mut().get_or_insert(e);
            None
        }
    };
    let names: Vec<&str> = setup.iter().map(|s| s.name).collect();
    let resolved = sluice_setup::resolve(&names, read);
    match unread.into_inner() {
        Some(e) => Err(e.context(format!("reading the tree at {tree}"))),
        None => Ok(resolved.map_err(|why| why.to_string())),
    }
}

/// The host that leads `branch` records each run of it that a pool's job
/// holds whose run ended with its sign job done, from the signed result that
/// the job left with its workflow run
/// (`the-leading-host-records-a-pools-signed-result@493f8781b50e`): no
/// repository keeps a key of sluice's App for it. Each run is asked of its
/// pool through
/// `checks`, the policy at the branch's revision naming the pool and its
/// signer; a run still going, one whose sign job did not succeed, which
/// lapses as a job ended with no record, and a pool of hosts, whose machines
/// record their own runs, are passed over. What it said, each run's end or why it could not be
/// recorded this time, one line each; a run that could not be recorded is
/// asked again at the next round. What a pool answered in place of a result
/// is in the branch's status from the first time. A run whose result is gone,
/// also when it is asked for again [`GONE_FOR`] later, is lost. One that the
/// pool refuses to this host waits, blaming nobody, until the right is there or
/// the work is withdrawn, and so does one whose pool gives no answer.
pub fn record_ended(
    s: &Sluice<'_>,
    checks: &crate::profiles::checks::Checks,
    branch: &str,
) -> Result<Vec<String>> {
    // A branch whose records cannot be read is the round's to say, which
    // reads them next (`a-branch-that-cannot-be-read-is-refused-alone`).
    let Ok(snap) = s.seams().state.read(branch) else {
        return Ok(Vec::new());
    };
    let Ok(line) = sluice_core::line::Line::load(branch, snap) else {
        return Ok(Vec::new());
    };
    let claims: Vec<String> = line
        .runs()
        .filter(|(_, _, r)| r.state.held())
        .filter_map(|(_, _, r)| r.holder())
        .filter(|h| h.starts_with("pool/"))
        .map(String::from)
        .collect();
    s.note_results_read(branch, |claim| claims.iter().any(|c| c == claim));
    let Some(base) = line.doc.base.clone().filter(|_| !claims.is_empty()) else {
        return Ok(Vec::new());
    };
    let Ok(Some(policy)) = s.policy_at(&base) else {
        return Ok(Vec::new());
    };
    let Ok(remote) = policy.remote_of(branch) else {
        return Ok(Vec::new());
    };
    let mut said = Vec::new();
    for claim in claims {
        let Some(pool) = pool_of_claim(&claim)
            .ok()
            .and_then(|name| policy.pools.iter().find(|p| p.name == name))
        else {
            continue;
        };
        let Some(signer) = policy.signers.get(&pool.signer) else {
            continue;
        };
        // The machines of a pool of hosts record their runs themselves.
        if !pool.starts_jobs() {
            continue;
        }
        let Some((owner, held)) = held_under(&line, &claim) else {
            continue;
        };
        let gives = s.gives(&line, &owner, &held)?;
        let asked = Asked {
            kind: &pool.kind,
            signer: &signer.identity,
            runners: &pool.runners,
            remote: remote.as_deref(),
            of: Of {
                claim: &claim,
                branch,
                revision: &owner.revision,
                system: held.system.as_deref(),
                checks: &gives.checks,
                bases: &gives.bases,
                sinces: &gives.sinces,
            },
        };
        // The one place that a signature starts from: a read of the branch
        // starts nothing.
        let read = checks.sign(&asked).and_then(|()| checks.handed(&asked));
        let handed = match read {
            Ok(handed) => {
                s.note_results_read(branch, |c| c != claim);
                match handed {
                    Some(handed) => handed,
                    None => continue,
                }
            }
            Err(e) => {
                let why = format!("{e:#}");
                said.push(format!(
                    "{claim}'s run of {branch} could not be read from its pool: {why}"
                ));
                if s.note_result_unread(branch, &claim, &why, e.is::<Gone>(), GONE_FOR)? {
                    let why = format!("{GONE}{why}");
                    let read = JobRead::default();
                    if s.end_read(branch, &claim, &[], &[], &why, Unsigned::Refused, read)? {
                        said.push(format!("{claim}'s run of {branch} is lost: {why}"));
                    }
                }
                continue;
            }
        };
        let at = handed
            .at
            .as_deref()
            .map(|at| format!(" (its log is at {at})"))
            .unwrap_or_default();
        let to = Recorded {
            branch,
            claim: &claim,
            signer: &pool.signer,
            revision: &owner.revision,
        };
        // By the policy that the job pushed by, and never by its own word.
        // One that cannot be read is read again.
        let pushed = match &handed.commit {
            Some(commit) => {
                match s.pool_pushed(&signer.identity, commit, &pool.name, remote.as_deref()) {
                    Ok(pushed) => Some(pushed),
                    Err(e) => {
                        said.push(format!(
                        "{claim}'s run of {branch} could not be recorded: whether it pushed its \
                         files is not known: {e:#}"
                    ));
                        continue;
                    }
                }
            }
            None => None,
        };
        match record(s, &to, &handed, pushed) {
            Ok(lines) => said.extend(lines.into_iter().map(|l| format!("{l}{at}"))),
            Err(e) => said.push(format!(
                "{claim}'s run of {branch} could not be recorded{at}: {e:#}"
            )),
        }
    }
    Ok(said)
}

/// The run that a signed result is recorded for, as the branch's records
/// hold it, and the signer it is kept under.
struct Recorded<'a> {
    branch: &'a str,
    claim: &'a str,
    signer: &'a str,
    revision: &'a Rev,
}

/// The end of a pool's run, from what its sign job left: the run ended and
/// closed in one commit, which records each result that the sign job signed
/// and its signature beside them, where it signed any. A sign job that ended with success
/// and left no result that counts ends the run too, with no outcome and
/// saying why, since no later read of its pool would answer otherwise. What
/// it said, one line each.
/// `pushed` says whether the run pushed the files that its results name.
fn record(
    s: &Sluice<'_>,
    to: &Recorded<'_>,
    handed: &Handed,
    pushed: Option<bool>,
) -> Result<Vec<String>> {
    let Recorded {
        branch,
        claim,
        signer,
        revision,
    } = to;
    let mut said = Vec::new();
    // What a landing verifies again, whole. One that no record can hold ends
    // the run, since no later read of it would be smaller.
    let signature = match &handed.signed {
        Ok(got) if !got.run.run.results.is_empty() => match bundled_run(signer, &got.bundle) {
            Ok(signature) => Some(signature),
            Err(e) => {
                let why = format!("{e:#}");
                let read = JobRead {
                    at: handed.at.as_deref(),
                    ..JobRead::default()
                };
                s.end_read(branch, claim, &[], &[], &why, Unsigned::Refused, read)?;
                return Ok(vec![format!("{claim}'s run of {revision} is lost: {why}")]);
            }
        },
        Ok(_) | Err(_) => None,
    };
    let (signed, left, why, unsigned, report, failed) = match &handed.signed {
        Ok(got) => {
            let run = &got.run;
            let signed = run.signed();
            let why = match &run.told.unstarted {
                Some(Unstarted::Failed(f)) => format!("{COULD_NOT_START}{}", f.words),
                Some(Unstarted::Settings(refused)) => settings_words(refused),
                None if signed.is_empty() => NOTHING_SIGNED.into(),
                None => UNSIGNED.into(),
            };
            (
                signed,
                run.told.left.clone(),
                why,
                run.unsigned(),
                run.report(),
                run.failed_start(),
            )
        }
        Err(why) => {
            said.push(format!("{claim}'s run of {revision}: {why}"));
            let none: Vec<NotRun> = Vec::new();
            // Its job ended and no later one is read otherwise, so it counts
            // toward the runs in a row, as a job that kept no record does.
            (Vec::new(), none, why.clone(), Unsigned::Lost, None, None)
        }
    };
    let names_files = match &handed.signed {
        Ok(got) => got.run.run.results.iter().any(|r| !r.files.is_empty()),
        Err(_) => false,
    };
    let read = JobRead {
        report: report.as_ref(),
        at: handed.at.as_deref(),
        start: match (&failed, &report) {
            (Some(failed), _) => JobStart::Failed(failed),
            (None, Some(_)) => JobStart::Started,
            (None, None) => JobStart::Unsaid,
        },
        signature: signature.as_ref(),
        files_pushed: pushed.filter(|_| names_files),
    };
    if !s.end_read(branch, claim, &signed, &left, &why, unsigned, read)? {
        said.push(format!(
            "{claim}'s claim lapsed before the end of its run was written"
        ));
        return Ok(said);
    }
    let passed = signed
        .iter()
        .filter(|r| !r.replayed && r.outcome == Outcome::Pass)
        .count();
    said.push(format!(
        "ended {claim}'s run of {revision}: {passed} of {} signed results passed",
        signed.len()
    ));
    let left = left.iter();
    said.extend(left.map(|n| format!("left without a result: {}: {}", n.task, n.reason)));
    Ok(said)
}

/// `branch`'s current revision, whose gate a head's run is held to
/// (`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`).
fn base_of(s: &Sluice<'_>, branch: &str) -> Result<Rev> {
    s.seams()
        .branch
        .fetch(branch)?
        .ok_or_else(|| anyhow::anyhow!("no branch {branch}"))
}

/// The run `claim` holds in `line`, with what it tests: a combination, or
/// a landed revision that checks are asked for at.
fn held_under(
    line: &sluice_core::line::Line,
    claim: &str,
) -> Option<(sluice_core::line::RunOwner, sluice_core::records::SystemRun)> {
    let (id, i) = line
        .runs()
        .find(|(_, _, r)| r.holder() == Some(claim) && r.state.held())
        .map(|(id, i, _)| (id.to_string(), i))?;
    let owner = line.owner(&id)?;
    let run = owner.runs[i].clone();
    Some((owner, run))
}

/// The checkout `place` at `path`, kept for the job's own steps, named in
/// `file`, its path on the first line and its place's name on the second.
fn keep_checkout(file: &Path, path: &Path, place: &str, out: &mut dyn Write) -> Result<()> {
    if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).with_context(|| format!("making {}", parent.display()))?;
    }
    std::fs::write(file, format!("{}\n{place}\n", path.display()))
        .with_context(|| format!("writing {}", file.display()))?;
    writeln!(
        out,
        "kept its checkout {place} at {} for the job's own steps; `sluice job release --checkout {}` releases it",
        path.display(),
        file.display()
    )?;
    Ok(())
}

/// The run's checkout `place` released, or why it was not, said in
/// `command`'s output. Whether it was.
fn release_checkout(
    checkout: &dyn sluice_seams::Checkout,
    place: &str,
    command: &str,
    out: &mut dyn Write,
) -> Result<bool> {
    match checkout.release(place) {
        Ok(()) => {
            writeln!(out, "released its checkout {place}")?;
            Ok(true)
        }
        Err(e) => {
            let why = format!("its checkout {place} was not released: {e:#}");
            writeln!(out, "{command}: {why}")?;
            Ok(false)
        }
    }
}

/// The checkout `sluice job run` kept, named on `file`'s second line,
/// released after the job's own steps by the release the policy names, its
/// ports and scratch freed, and `file` removed
/// (`a-pools-job-releases-its-checkout-before-it-ends`). A release that
/// fails is said, exiting 1 with `file` kept, and decides nothing of the
/// run's outcome; with no `file`, nothing is released.
fn release(checkout: &dyn sluice_seams::Checkout, file: &Path, out: &mut dyn Write) -> Result<i32> {
    let named = match std::fs::read_to_string(file) {
        Ok(named) => named,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            writeln!(
                out,
                "sluice job release: {} names no checkout kept; nothing is released",
                file.display()
            )?;
            return Ok(0);
        }
        Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
    };
    let place = named
        .lines()
        .nth(1)
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .ok_or_else(|| anyhow::anyhow!("{} names no place on its second line", file.display()))?;
    if !release_checkout(checkout, place, "sluice job release", out)? {
        return Ok(FAILED);
    }
    std::fs::remove_file(file).with_context(|| format!("removing {}", file.display()))?;
    Ok(0)
}

/// The instance a pool's job binds, from its parsed `command`: on the run's
/// own machine for each `sluice job` command given `--own-machine`, `run`
/// and `release`, which sluice's action states on a machine the job service
/// made for the one run, so a checkout's release runs under the executor
/// its checks ran under; and `instance` as it is for every other command
/// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
/// `a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`).
pub fn bound_instance(
    command: Option<&crate::Command>,
    instance: crate::instance::Instance,
) -> crate::instance::Instance {
    match command {
        Some(crate::Command::Job { command }) if command.own_machine() => {
            crate::instance::Instance {
                machine: crate::instance::Machine::RunsOwn,
                ..instance
            }
        }
        _ => instance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::{HostMemory, Instance, Machine};
    use clap::Parser as _;

    /// The command `words` parse to after `sluice`.
    fn parsed(words: &[&str]) -> crate::Cli {
        crate::Cli::try_parse_from(std::iter::once("sluice").chain(words.iter().copied())).unwrap()
    }

    /// A sign job leaves no bundle but one of the run it was given, and none
    /// whose proof is larger than a record holds: it fails with the size.
    #[test]
    fn a_bundle_of_another_run_or_too_large_a_one_is_refused() {
        use base64::Engine as _;
        let policy = Policy::parse(
            "[branches.main]\nremote = \"origin\"\n\
             \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
             \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
             signer = \"forge\"\n\
             runners = { linux-x64 = \"ubuntu-24.04\" }\n\
             \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n",
        )
        .unwrap();
        let rev = |c: &str| Rev::new(c.repeat(40));
        let given = Given {
            start: Start {
                claim: "pool/forge/8-bbbbbbbbbbbb".into(),
                runner: "ubuntu-24.04".into(),
                run: RunInputs {
                    branch: "main".into(),
                    base: rev("a"),
                    combination: Some("c8".into()),
                    revision: rev("b"),
                    checks: vec!["#gate".into()],
                    since: None,
                    always: Vec::new(),
                    system: Some("linux-x64".into()),
                    no_replay: false,
                },
            },
            pool: policy.pools[0].clone(),
            policy,
        };
        let none = Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        };
        let own = given.start.claim.as_str();
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("bundle.json");
        let shop = crate::signing::statement::tests::shop();
        let checked_in = |here: &Address, claim: &str, proof: usize| {
            let why = Unstarted::Failed(FailedStart {
                step: StartFailed::ROOM.into(),
                words: NO_ROOM.into(),
            });
            let ran = Ran {
                claim,
                ..given.ran(&none)
            };
            let linux = "x86_64-linux".to_string();
            let run = run_of(
                ran,
                Some(shop.clone()),
                linux,
                Vec::new(),
                &sluice_core::SystemClock,
            );
            let signed = SignedRun::unstarted(run, &given.start.run, why);
            let payload =
                base64::engine::general_purpose::STANDARD.encode(signed.to_sign().unwrap());
            let held = serde_json::json!({
                "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
                "dsseEnvelope": {
                    "payload": payload,
                    "payloadType": "application/vnd.in-toto+json",
                    "signatures": [{ "sig": "c2ln" }],
                },
                "verificationMaterial": "x".repeat(proof),
            });
            std::fs::write(&bundle, held.to_string()).unwrap();
            check_bundle(&given, Some(here), &bundle)
                .map(|_| ())
                .map_err(|e| format!("{e:#}"))
        };
        let checked = |claim: &str, proof: usize| checked_in(&shop, claim, proof);
        assert_eq!(checked(own, 9_000), Ok(()));
        let why = checked("pool/forge/9-bbbbbbbbbbbb", 9_000).unwrap_err();
        assert!(why.contains("pool/forge/9"), "{why}");
        let site = Address::parse("https://github.com/acme/site").unwrap();
        let why = checked_in(&site, own, 9_000).unwrap_err();
        assert!(why.contains("https://github.com/acme/shop"), "{why}");
        let why = checked(own, 60_000).unwrap_err();
        assert!(why.contains("characters, more than 64,000"), "{why}");
    }

    /// A claim's pool is all that stands before its last `/`, whether its
    /// last segment is a number, as an older sluice wrote it, or a number
    /// and its combination's revision.
    #[test]
    fn a_claims_name_gives_its_pool() {
        for claim in ["pool/forge/8", "pool/forge/8-54675ae01234"] {
            assert_eq!(pool_of_claim(claim).unwrap(), "forge", "{claim}");
        }
        assert!(pool_of_claim("build-1").is_err());
    }

    /// What the inner seam of [`entering::Entering`] was asked of a tree's
    /// settings, each with the toolchain it was asked under.
    #[derive(Default)]
    struct Asked(std::sync::Mutex<Vec<(&'static str, Option<sluice_seams::Setting>)>>);

    impl Asked {
        fn ask(&self, what: &'static str, tests: &sluice_seams::Settings) {
            let under = tests.get("toolchain").cloned();
            self.0.lock().unwrap().push((what, under));
        }
    }

    impl sluice_seams::Tests for Asked {
        fn one_command(&self, _: &sluice_seams::Settings) -> Result<bool> {
            unreachable!()
        }
        fn start(
            &self,
            request: &sluice_seams::RunRequest,
            _: sluice_seams::Part,
        ) -> Result<sluice_seams::RunHandle> {
            self.ask("start", &request.tests);
            self.ask("start's list", &request.listing.as_ref().unwrap().tests);
            Ok(sluice_seams::RunHandle("run".into()))
        }
        fn workflows(
            &self,
            of: &sluice_seams::WorkflowsOf,
        ) -> Result<Vec<sluice_seams::SettingsRefusal>> {
            assert!(of.tree.tree.file("ci.yml")?.is_none());
            assert_eq!(of.landed().count(), 1);
            Ok(vec![sluice_seams::SettingsRefusal {
                file: of.tree.pools[0].name.clone(),
                ..Default::default()
            }])
        }
        fn listed(
            &self,
            at: &Rev,
            listing: &sluice_seams::Listing,
        ) -> Result<sluice_seams::Listed> {
            self.ask("listed", &listing.tests);
            Ok(sluice_seams::Listed::Refused(at.to_string()))
        }
        fn listed_in(
            &self,
            worktree: &std::path::Path,
            listing: &sluice_seams::Listing,
        ) -> Result<sluice_seams::Listed> {
            self.ask("listed_in", &listing.tests);
            let at = worktree.display().to_string();
            Ok(sluice_seams::Listed::Refused(at))
        }
        fn tasks_of(
            &self,
            of: &sluice_seams::TasksOf,
        ) -> Result<std::collections::BTreeMap<String, sluice_seams::TasksHeld>> {
            self.ask("tasks_of", &of.tests);
            let held = sluice_seams::TasksHeld::itself(&of.required[0]);
            Ok([(of.required[0].clone(), held)].into())
        }
        fn reads(&self, reading: &sluice_seams::Reading) -> Result<Vec<sluice_seams::Reads>> {
            self.ask("reads", &reading.tests);
            self.ask("reads' list", &reading.listing.as_ref().unwrap().tests);
            Ok(vec![sluice_seams::Reads::Every])
        }
        fn hold(
            &self,
            _: sluice_seams::RunKind,
            _: &str,
            _: &sluice_seams::DeclaredCost,
        ) -> Result<Option<sluice_seams::Part>> {
            unreachable!()
        }
        fn hold_take(
            &self,
            _: &str,
            _: &sluice_seams::GoesLast,
            _: &sluice_seams::DeclaredCost,
        ) -> Result<Option<sluice_seams::Part>> {
            unreachable!()
        }
        fn progress(&self, _: &sluice_seams::RunHandle) -> Result<sluice_seams::Progress> {
            unreachable!()
        }
        fn found(&self, _: &str) -> Result<Option<sluice_seams::Found>> {
            unreachable!()
        }
        fn unmet(&self, _: &sluice_seams::Limits) -> Result<Option<String>> {
            unreachable!()
        }
        fn switched(&self, _: &sluice_seams::RunHandle) -> Result<Option<String>> {
            unreachable!()
        }
        fn refused(&self, _: &sluice_seams::RunHandle) -> Result<sluice_seams::Refusals> {
            unreachable!()
        }
        fn bound(&self) -> Result<usize> {
            unreachable!()
        }
        fn platform(&self) -> Result<sluice_seams::Platform> {
            unreachable!()
        }
        fn running(&self) -> Result<sluice_seams::Running> {
            unreachable!()
        }
        fn host_room(&self) -> Result<sluice_seams::HostRoom> {
            unreachable!()
        }
        fn proven(
            &self,
            _: &sluice_seams::RunHandle,
            _: &sluice_seams::RunReport,
        ) -> Result<sluice_seams::Proof> {
            unreachable!()
        }
        fn session_runs(&self) -> Result<Vec<sluice_seams::HostRun>> {
            unreachable!()
        }
        fn logs(&self, _: &sluice_seams::RunHandle, _: &[String]) -> Result<sluice_seams::RunLogs> {
            unreachable!()
        }
        fn whole_logs(
            &self,
            _: &sluice_seams::RunHandle,
            _: &[String],
        ) -> Result<sluice_seams::RunLogs> {
            unreachable!()
        }
        fn tasks(&self, _: &sluice_seams::RunHandle) -> Result<Vec<sluice_seams::TaskProgress>> {
            unreachable!()
        }
        fn timed(&self, _: &sluice_seams::RunHandle) -> Result<Vec<sluice_seams::TaskProgress>> {
            unreachable!()
        }
    }

    /// A pool's job asks each question of the settings check of the seam it
    /// wraps, never the trait's own answer, which would pass every tree; and
    /// each list under the pool's toolchain, in place of the policy's.
    #[test]
    fn a_pools_entering_forwards_each_settings_question() {
        use sluice_seams::{Listed, Listing, Setting, Settings, Tests as _};
        let toolchain = |argv: &str| Setting::List(vec![argv.to_string()]);
        let tests = Settings::from([("toolchain".into(), toolchain("devenv"))]);
        let listing = Listing {
            entries: vec!["#gate".into()],
            tests: tests.clone(),
        };
        let asked = Asked::default();
        let pool = entering::Entering::new(&asked, Some(vec!["pool".into()]));

        let pools = [sluice_seams::PoolRead {
            name: "forge".into(),
            kind: ("github".into(), Setting::Text(String::new())),
            runners: Default::default(),
        }];
        let files = sluice_fakes::Files::default();
        let read = sluice_seams::TreeRead {
            pools: pools.into(),
            tree: &files,
        };
        let of = sluice_seams::WorkflowsOf {
            tree: read.clone(),
            own: Some(read),
            cut_from: None,
            followed: None,
        };
        let refused = pool.workflows(&of).unwrap();
        assert_eq!(refused[0].file, "forge");
        let at = Rev::new("abc");
        let listed = pool.listed(&at, &listing).unwrap();
        assert_eq!(listed, Listed::Refused("abc".into()));
        let there = pool.listed_in(std::path::Path::new("/w"), &listing);
        assert_eq!(there.unwrap(), Listed::Refused("/w".into()));
        let of = sluice_seams::TasksOf {
            required: vec!["#gate".into()],
            tests: tests.clone(),
            at: at.clone(),
            run_alone: false,
        };
        let held = pool.tasks_of(&of).unwrap();
        assert_eq!(held["#gate"], sluice_seams::TasksHeld::itself("#gate"));
        let reading = sluice_seams::Reading {
            required: Vec::new(),
            tests: tests.clone(),
            pairs: vec![(at.clone(), at)],
            listing: Some(listing),
        };
        pool.reads(&reading).unwrap();
        let names = ["listed", "listed_in", "tasks_of", "reads", "reads' list"];
        assert_eq!(
            *asked.0.lock().unwrap(),
            names.map(|what| (what, Some(toolchain("pool"))))
        );
    }

    /// `sluice job run --own-machine` binds its instance on the run's own
    /// machine, so the checks and the release command it binds hold the
    /// policy's sandbox by the machine; the same run with no flag, and every
    /// other command, binds the instance as the host's settings read it
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@03356528fbc2`).
    #[test]
    fn a_job_run_on_its_own_machine_binds_its_instance_so() {
        let host = Instance::from_text("", None, 4, 4, HostMemory::all(16 << 30), None).unwrap();
        let machine =
            |words: &[&str]| bound_instance(parsed(words).command.as_ref(), host.clone()).machine;
        let run = [
            "job",
            "run",
            "--event",
            "event.json",
            "--out",
            "run",
            "--checkout",
            "checkout",
        ];
        let own = [&run[..], &["--own-machine"]].concat();
        assert_eq!(machine(&own), Machine::RunsOwn);
        let bound = bound_instance(parsed(&own).command.as_ref(), host.clone());
        assert_eq!(
            bound,
            Instance {
                machine: Machine::RunsOwn,
                ..host.clone()
            }
        );
        assert_eq!(machine(&run), Machine::Shared);
        let release = ["job", "release", "--checkout", "checkout"];
        assert_eq!(machine(&release), Machine::Shared);
        assert_eq!(machine(&["status"]), Machine::Shared);
        assert_eq!(bound_instance(None, host.clone()).machine, Machine::Shared);
    }

    /// `sluice job release --own-machine` binds the instance that `sluice job
    /// run --own-machine` bound, on the run's own machine, and the checkout's
    /// release command it builds runs with no sandbox around it, as the run's
    /// checks did; with no flag the release binds the instance as the host's
    /// settings read it, and where sluice builds the sandbox its release
    /// command runs in it
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
    /// `a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`).
    #[test]
    fn a_job_release_on_its_own_machine_binds_its_instance_so() {
        use sluice_seams::{Limits, Network, Place, Setting, Settings};
        crate::in_kit(|kit, programs| {
            let host =
                Instance::from_text("", None, 4, 4, HostMemory::all(16 << 30), None).unwrap();
            let bound =
                |words: &[&str]| bound_instance(parsed(words).command.as_ref(), host.clone());
            let run = [
                "job",
                "run",
                "--event",
                "event.json",
                "--out",
                "run",
                "--checkout",
                "checkout",
                "--own-machine",
            ];
            let release = ["job", "release", "--checkout", "checkout"];
            let own = [&release[..], &["--own-machine"]].concat();
            assert_eq!(bound(&own), bound(&run), "the instance the run bound");
            assert_eq!(bound(&own).machine, Machine::RunsOwn);
            assert_eq!(bound(&release), host, "as the host's settings read it");

            // The release command each binding builds, under a policy naming
            // the sandbox and a release command.
            let dir = kit.state().join("job-release-own-machine");
            let place = Place {
                name: "pool//checkout".into(),
                path: dir.join("w"),
                tmp: dir.join("tmp"),
                env: std::collections::BTreeMap::new(),
            };
            let tests = Settings::from([("release".into(), Setting::Text("scripts/down".into()))]);
            let limits = Limits {
                executor: Some("sandbox".into()),
                network: Some(Network::Allowed),
                ..Limits::default()
            };
            let released = |words: &[&str], into: &str| {
                let instance = bound(words);
                crate::profiles::checks::release_request(
                    &place,
                    &tests,
                    &limits,
                    instance.machine,
                    instance.jobs(),
                    &instance.caches,
                    &Default::default(),
                    &dir.join(into),
                    &programs,
                )
                .unwrap()
                .expect("the policy names a release")
                .release
                .expect("a release command")
            };
            let open = released(&own, "own");
            assert!(!open.iter().any(|a| a.contains("sandbox-exec")), "{open:?}");
            assert!(!dir.join("own/sandbox.sb").exists());
            if cfg!(target_os = "macos") {
                let shared = released(&release, "shared");
                assert_eq!(shared[0], "/usr/bin/sandbox-exec", "{shared:?}");
                assert!(dir.join("shared/sandbox.sb").exists());
            }
        })
    }

    /// Only `sluice job run` and `sluice job release` take `--own-machine`:
    /// `setup`, `sign` and `push` run no check and no release command, so
    /// each refuses the flag, and binds the instance as the host's settings
    /// read it
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
    /// `a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
    #[test]
    fn only_run_and_release_take_the_runs_own_machine() {
        let host = Instance::from_text("", None, 4, 4, HostMemory::all(16 << 30), None).unwrap();
        let commands: [&[&str]; 3] = [
            &["job", "setup", "--branch", "main"],
            &[
                "job",
                "sign",
                "--event",
                "event.json",
                "--from",
                "run.zip",
                "--out",
                "sign",
            ],
            &[
                "job",
                "bundle",
                "--event",
                "event.json",
                "--bundle",
                "bundle.json",
            ],
        ];
        for words in commands {
            let own = [words, &["--own-machine"]].concat();
            let refused = crate::Cli::try_parse_from(std::iter::once("sluice").chain(own))
                .expect_err("no machine taken");
            assert_eq!(
                refused.kind(),
                clap::error::ErrorKind::UnknownArgument,
                "{words:?}"
            );
            let bound = bound_instance(parsed(words).command.as_ref(), host.clone());
            assert_eq!(bound, host, "{words:?}");
        }
    }
}
