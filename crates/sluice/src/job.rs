//! `sluice job`, a pool's job as `sluice.yml` runs it: `setup` names the
//! setup the pool's machines install before the checks; `run`, in the run
//! job, starts the run its claim holds, or a pull request's head, and hands
//! what it reported and what proves its keys to the sign job in a
//! directory, recording nothing, writing no state and holding no key, and
//! keeps its checkout for the job's own steps, which `release` releases
//! after them (`a-pools-job-releases-its-checkout-before-it-ends`); `sign`,
//! in the sign job, keeps of that report only the keys the combination's
//! tree bears out, running nothing of it, and writes the subjects and the
//! predicate `actions/attest` signs
//! (`a-launched-run-runs-in-one-job-and-is-signed-in-another`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use anyhow::{bail, Context, Result};
use sluice_core::{Clock, JobStart, Seams, Sluice, Started, Unsigned};
use sluice_seams::{
    Carried, Changes, Guard, Progress, ReadRefused, ResultAsk, Rev, RunHandle, RunLogs, RunReport,
    Snapshot, StartFailed, State, TaskProgress, Written,
};

use crate::profiles::checks::Handed;
use crate::{JobCommand, Pause, FAILED, INTERNAL, STOPPED};

pub mod codebuild;

/// The file of a run job's directory holding its run's report, as JSON.
pub const REPORT: &str = "report.json";

/// The directory of a run job's directory holding what proves its keys, in
/// the check profile's own form.
pub const PROOF: &str = "proof";

/// The file of a run job's directory saying why it holds no report.
pub const WHY: &str = "why";

/// The file of a run job's directory naming the step its run's start failed
/// at, on one line, beside [`WHY`], where the run could not start.
pub const STEP: &str = "step";

/// The file of a run job's directory holding what its tree's settings check
/// refused, beside [`WHY`], which says it in words: no signed word, so the
/// host that leads the branch reads the tree itself before it blames for it.
pub const SETTINGS: &str = "settings.json";

/// What the words of a start that failed begin with in [`WHY`].
const COULD_NOT_START: &str = "could not start: ";

/// The start that failed which `dir`, a run job's directory whose `why`
/// says that its run could not start, names: the step in `step`, or `start`
/// where it names none that sluice knows, as an older sluice's job, and
/// the step's own words.
fn failed_start(dir: &Path, why: &str) -> StartFailed {
    let named = std::fs::read_to_string(dir.join(STEP)).unwrap_or_default();
    let step = StartFailed::OF_A_JOB
        .into_iter()
        .find(|step| *step == named.trim())
        .unwrap_or(StartFailed::START);
    let why = why.trim();
    StartFailed {
        step: step.into(),
        words: why.strip_prefix(COULD_NOT_START).unwrap_or(why).into(),
    }
}

/// Why a run job's run that started holds no report: its executor stopped
/// before it reported, or its job was stopped before the run ended. Each is
/// a run that was lost, which counts toward the runs in a row
/// (`a-run-whose-executor-stopped-has-no-outcome`); every other why a run
/// job gives says its tests never began, which counts toward nothing
/// (`a-run-whose-gate-never-started-blames-no-one`).
const EXECUTOR_STOPPED: &str = "the run's executor stopped before it reported";
const JOB_STOPPED: &str = "the job was stopped before its run ended";

/// Why a run whose job handed over no report and no why has no outcome: a
/// lapsed claim (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).
const KEPT_NO_REPORT: &str = "the run job kept no report";

/// Whether a run job's `why` says its run started and was lost, by its
/// first line, below which a release that failed adds its own.
fn lost(why: &str) -> bool {
    matches!(
        why.lines().next().map(str::trim),
        Some(EXECUTOR_STOPPED | JOB_STOPPED)
    )
}

/// The files of a sign job's directory `actions/attest` reads: the
/// subjects, as `sha256sum` writes them, the predicate, and its type.
pub const SUBJECTS: &str = "subjects";
pub const PREDICATE: &str = "predicate.json";
pub const PREDICATE_TYPE: &str = "predicate-type";

/// One `sluice job` command.
///
/// A pool's job runs on a machine no sluice host serves, in a checkout
/// that holds none of sluice's refs and may hold no revision of the branch
/// whose policy names its remote: a GitHub runner's checks out one
/// revision, and a CodeBuild sign build's repository is empty. Every
/// command but `release` asks each remote of that checkout once, first,
/// and reads the branch, its records and the run its claim holds from what
/// that ask brought, since a read fetches nothing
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
    match command {
        JobCommand::Run {
            claim,
            head,
            branch,
            system,
            out: dir,
            checkout: kept,
            // Read before the repository is bound, by `bound_instance`.
            machine: _,
        } => {
            let unwritten = Unwritten::over(seams.state);
            // On a pool on GitHub, the run enters the setup that its tree
            // names for the pool, in place of `[tests] toolchain`
            // (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`).
            let reading = Sluice::new(
                Seams {
                    state: &unwritten,
                    ..seams
                },
                clock,
            )
            .as_peer(host.peer());
            let under_test = UnderTest::of(claim.as_deref(), head.as_deref());
            let entering = match pool_toolchain(&reading, host, &branch, under_test)? {
                Toolchain::Policy => None,
                Toolchain::Setup(argv) => Some(entering::Entering::new(seams.tests, argv)),
                Toolchain::Unread(why) => {
                    let why = format!("{COULD_NOT_START}{why}");
                    return no_report(&dir, &why, Some(StartFailed::SETUP), out);
                }
            };
            let seams = Seams {
                tests: entering
                    .as_ref()
                    .map_or(seams.tests, |e| e as &dyn sluice_seams::Tests),
                ..seams
            };
            let (tests, checkout) = (seams.tests, seams.checkout);
            let stopped = std::cell::Cell::new(false);
            let s = Sluice::new(
                Seams {
                    state: &unwritten,
                    ..seams
                },
                clock,
            )
            .as_peer(host.peer());
            let started = match (&claim, &head) {
                (Some(claim), None) => {
                    let mut releases = Vec::new();
                    s.start_claimed(&branch, claim, &mut releases)?
                        .ok_or_else(|| {
                            format!("no run of {branch} waits for its job under {claim}")
                        })
                }
                // A head's run holds only the checks that may run in the
                // branch's pool on GitHub, the pool `sluice job setup` finds
                // for it (`a-policy-lists-where-a-check-may-run@840893b4924b`).
                (None, Some(head)) => match head_pool(&s, &branch)? {
                    Ok(pool) => {
                        Ok(s.start_head(&branch, &Rev::new(head), system.as_deref(), &pool)?)
                    }
                    Err(why) => Err(why),
                },
                _ => bail!("sluice job run: give --claim or --head, not both"),
            };
            let run = match started {
                Ok(Started::Running(run)) => run,
                Ok(Started::AtBound) => {
                    let why = "the runner had no room for the run";
                    return no_report(&dir, why, Some(StartFailed::ROOM), out);
                }
                Ok(Started::Refused(refused)) => return refused_settings(&dir, &refused, out),
                Ok(Started::NotRun { why, failed }) => {
                    return no_report(&dir, &why, Some(&failed.step), out)
                }
                Ok(Started::Unmade(why)) => {
                    return no_report(&dir, &why, Some(StartFailed::CHECKOUT), out)
                }
                Err(why) => return no_report(&dir, &why, Some(StartFailed::START), out),
            };
            let ended = (|| loop {
                match tests.progress(&run)? {
                    Progress::Running => {
                        if !pause.pause() {
                            stopped.set(true);
                            no_report(&dir, JOB_STOPPED, None, out)?;
                            return Ok(STOPPED);
                        }
                    }
                    Progress::Lost => return no_report(&dir, EXECUTOR_STOPPED, None, out),
                    Progress::Finished(report) => {
                        return hand_over(&dir, tests, &run, &report, out);
                    }
                }
            })();
            // The checkout the job made is kept, with its ports and scratch,
            // whatever its run came to, for the job's own steps, and named in
            // `kept` for `sluice job release`
            // (`a-pools-job-releases-its-checkout-before-it-ends`). Stopped,
            // it is released at once, everything started in it ended first,
            // by the release the policy names
            // (`a-release-ends-everything-started-in-its-place`), and no file
            // is written. A release that fails is said, and decides nothing
            // of the run's outcome.
            let place = match (&claim, &head) {
                (Some(claim), _) => s
                    .seams()
                    .state
                    .read(&branch)
                    .and_then(|snap| sluice_core::line::Line::load(&branch, snap))?
                    .runs()
                    .find(|(_, _, r)| r.holder() == Some(claim.as_str()))
                    .and_then(|(_, _, r)| r.place.clone()),
                (None, Some(head)) => Some(sluice_core::step::head_place(&Rev::new(head))),
                (None, None) => None,
            };
            if let Some(place) = place {
                match checkout.path(&place)? {
                    Some(path) if !stopped.get() => keep_checkout(&kept, &path, &place, out)?,
                    _ => {
                        release_checkout(checkout, &place, Some(&dir), "sluice job run", out)?;
                    }
                }
            }
            ended
        }
        JobCommand::Setup {
            branch,
            claim,
            head,
            json,
        } => {
            let unwritten = Unwritten::over(seams.state);
            let s = Sluice::new(
                Seams {
                    state: &unwritten,
                    ..seams
                },
                clock,
            )
            .as_peer(host.peer());
            let under_test = UnderTest::of(claim.as_deref(), head.as_deref());
            setup(&s, host, &branch, under_test, json, out)
        }
        JobCommand::Release {
            checkout: kept,
            out: dir,
            // Read before the repository is bound, by `bound_instance`.
            machine: _,
        } => release(seams.checkout, &kept, dir.as_deref(), out),
        JobCommand::Sign {
            claim,
            head,
            build,
            branch,
            system,
            from,
            out: dir,
        } => {
            let unwritten = Unwritten::over(seams.state);
            let s = Sluice::new(
                Seams {
                    state: &unwritten,
                    ..seams
                },
                clock,
            )
            .as_peer(host.peer());
            if let Some(build) = &build {
                let chain = host.aws(&crate::instance::Aws::default());
                return codebuild::sign(&s, build, &dir, clock, &chain, out);
            }
            let (Some(branch), Some(from)) = (branch, from) else {
                bail!("sluice job sign: give --branch and --from, or --build");
            };
            let target = match (&claim, &head) {
                (Some(claim), None) => claimed(&s, &branch, claim)?,
                (None, Some(head)) => Signed {
                    base: base_of(&s, &branch)?,
                    revision: Rev::new(head),
                    system: system.clone(),
                    claim: None,
                },
                _ => bail!("sluice job sign: give --claim or --head, not both"),
            };
            sign(&s, &branch, &target, &from, &dir, clock, out)
        }
        JobCommand::Record {
            claim,
            head,
            build,
            branch,
            bundle,
            from,
        } => {
            let s = Sluice::new(seams, clock).as_peer(host.peer());
            if let Some(build) = &build {
                let from = from.ok_or_else(|| anyhow::anyhow!("--build needs --from"))?;
                let chain = host.aws(&crate::instance::Aws::default());
                return codebuild::record(&s, build, &from, &chain, out);
            }
            let Some(branch) = branch else {
                bail!("sluice job record: give --branch, or --build");
            };
            match (claim, head, bundle) {
                (Some(claim), None, bundle) => {
                    let handed = Handed {
                        report: from,
                        bundle,
                        refused: None,
                        at: actions_run(),
                    };
                    record(&s, &branch, &claim, &handed, out)
                }
                (None, Some(head), Some(bundle)) => {
                    record_head(&s, &branch, &Rev::new(head), &bundle, out)
                }
                _ => bail!("sluice job record: give --claim, or --head with --bundle"),
            }
        }
    }
}

/// What a pool's job on GitHub runs, whose tree names the job's setup
/// (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12).
#[derive(Clone, Copy)]
enum UnderTest<'a> {
    /// The combination of the run this claim holds, or the landed revision
    /// that checks are asked for at.
    Claim(&'a str),
    /// A pull request's head.
    Head(&'a str),
    /// The commit checked out in the folder the command runs in, where
    /// sluice's action checks a pull request's head out.
    Here,
}

impl<'a> UnderTest<'a> {
    fn of(claim: Option<&'a str>, head: Option<&'a str>) -> Self {
        match (claim, head) {
            (Some(claim), _) => Self::Claim(claim),
            (None, Some(head)) => Self::Head(head),
            (None, None) => Self::Here,
        }
    }

    /// The name of the claim's pool, or none for a head, whose pool is the
    /// branch's one pool on GitHub.
    fn pool(self) -> Result<Option<&'a str>> {
        match self {
            Self::Claim(claim) => pool_of_claim(claim).map(Some),
            Self::Head(_) | Self::Here => Ok(None),
        }
    }

    /// The revision of the tree, a claim's combination fetched by its own
    /// ref where this machine lacks it; or why there is none.
    fn tree(
        self,
        s: &Sluice<'_>,
        host: &dyn crate::exec::Host,
        branch: &str,
    ) -> Result<std::result::Result<Rev, String>> {
        match self {
            Self::Claim(claim) => {
                let state = s.seams().state;
                let line = sluice_core::line::Line::load(branch, state.read(branch)?)?;
                let Some((c, _)) = held_under(&line, claim) else {
                    return Ok(Err(format!("no run of {branch} is held under {claim}")));
                };
                if !s.seams().branch.holds(&c.revision)? {
                    state.fetch_candidate(branch, &c.id)?;
                }
                Ok(Ok(c.revision))
            }
            Self::Head(head) => Ok(Ok(Rev::new(head))),
            Self::Here => Ok(host
                .revision("HEAD")?
                .map(Rev::new)
                .ok_or_else(|| "no commit is checked out here; give --claim or --head".into())),
        }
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

/// What a run of `branch` is equipped by: on a pool on GitHub, the claim's
/// pool or for a head the branch's one pool on GitHub, the setup that the
/// tree under test names for it, in place of `[tests] toolchain`. A
/// CodeBuild pool's run keeps `[tests]` as the policy writes it, with
/// nothing read of its tree, and so does a claim that holds no run, which
/// the run's start then refuses. Read as `sluice job setup` reads it, so
/// the run enters the setup the action installed.
fn pool_toolchain(
    s: &Sluice<'_>,
    host: &dyn crate::exec::Host,
    branch: &str,
    under_test: UnderTest<'_>,
) -> Result<Toolchain> {
    let Ok(name) = under_test.pool() else {
        return Ok(Toolchain::Policy);
    };
    let at = base_of(s, branch)?;
    let Some(policy) = s.policy_at(&at)? else {
        return Ok(Toolchain::Policy);
    };
    let Ok(pool) = pool_on_github(&policy, branch, name) else {
        return Ok(Toolchain::Policy);
    };
    let Ok(tree) = under_test.tree(s, host, branch)? else {
        return Ok(Toolchain::Policy);
    };
    let setup = match s.setup_at(&tree, &pool.name)? {
        Ok(setup) => setup,
        Err(why) => return Ok(Toolchain::Unread(why)),
    };
    // A chain of several commands runs in the bash that sources the run's
    // toolchain, named on the PATH the run keeps, the job's.
    let bash = || -> Result<std::path::PathBuf> {
        Ok(crate::profiles::checks::runs_bash(&host.programs()?)?)
    };
    Ok(Toolchain::Setup(sluice_setup::entering(&setup, bash)?))
}

mod entering {
    //! A check seam whose runs start with `[tests] toolchain` in place of
    //! the policy's, every other ask its inner seam's.

    use std::collections::BTreeMap;
    use std::path::Path;

    use anyhow::Result;
    use sluice_seams::{
        DeclaredCost, Equip, Equipped, Found, HostRoom, HostRun, Job, KeptOutTask, Launch, Limits,
        Listed, Listing, Part, Platform, Progress, Proof, Reading, Reads, Refusals, Rev, RunHandle,
        RunKind, RunLogs, RunReport, RunRequest, Running, Setting, Settings, SettingsRefusal,
        TaskProgress, TasksHeld, TasksOf, Tests, WorkflowsOf,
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

        fn proven_from(
            &self,
            dir: &Path,
            revision: &Rev,
            tests: &Settings,
            report: &RunReport,
        ) -> Result<Proof> {
            self.inner.proven_from(dir, revision, tests, report)
        }

        fn session_runs(&self) -> Result<Vec<HostRun>> {
            self.inner.session_runs()
        }

        fn logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
            self.inner.logs(run, tasks)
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

/// The run a signed record's statement holds, read without verifying it:
/// the readers of the signer's runs verify it
/// (`a-run-counts-only-through-a-signer-the-gate-trusts`). A Sigstore
/// bundle's, or a `kms` signer's DSSE envelope's.
fn bundled_run(bytes: &[u8]) -> Result<crate::signing::statement::Run> {
    use crate::signing::statement::Statement;
    let text = std::str::from_utf8(bytes).context("the bundle is no JSON")?;
    let v: serde_json::Value = serde_json::from_str(text).context("the bundle is no JSON")?;
    if v.get("dsseEnvelope").is_none() && v.get("payloadType").is_some() {
        let envelope: crate::signing::dsse::Envelope =
            serde_json::from_value(v).context("the record is no DSSE envelope")?;
        return Ok(Statement::from_envelope(&envelope)
            .context("the envelope's statement is no run's")?
            .predicate);
    }
    let statement = crate::profiles::github::keyless::statement_of(text)?;
    let st: Statement = serde_json::from_value(statement)
        .context("the bundle's statement is no run's")
        .and_then(Statement::checked)?;
    Ok(st.predicate)
}

/// The signer of `branch`'s pool `pool`, or of its one pool on GitHub where
/// `pool` is `None`, from its policy at `at`.
fn pool_signer(s: &Sluice<'_>, branch: &str, at: &Rev, pool: Option<&str>) -> Result<String> {
    let policy = s
        .policy_at(at)?
        .ok_or_else(|| anyhow::anyhow!("{branch}'s revision {at} has no policy"))?;
    let mut on_github = policy
        .pools
        .iter()
        .filter(|p| pool.map_or(p.kind.0 == "github", |n| p.name == n));
    match (on_github.next(), on_github.next()) {
        (Some(p), None) => Ok(p.signer.clone()),
        (None, _) => bail!(
            "{branch}'s policy names no pool {}",
            pool.unwrap_or("on GitHub")
        ),
        (Some(_), Some(_)) => bail!("{branch}'s policy names more than one pool on GitHub"),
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
            "{branch}'s policy names more than one pool on GitHub; give the run's --claim"
        )),
    }
}

/// `sluice job setup`: the setups that the tree under test names for the
/// pool of its claim, or for `branch`'s one pool on GitHub, resolved by
/// sluice's setup crate with that same tree, so sluice's action installs
/// each from the release and digest the crate holds before the checks, and
/// reads no policy itself
/// (`a-tools-action-reads-the-policy-from-the-tool`,
/// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`). Each setup is
/// answered in order, with each release it installs, the command that
/// enters it, or the earlier setup that gives it. Which pool it is, and
/// every other part of the pool, stays `branch`'s current revision's, so no
/// submission changes the checks that judge it
/// (`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`).
/// Where the policy names no such pool, the claim holds no run, the tree's
/// setup cannot be read, or the tree names a version the crate holds no
/// release of, it prints nothing, says why and exits 1.
fn setup(
    s: &Sluice<'_>,
    host: &dyn crate::exec::Host,
    branch: &str,
    under_test: UnderTest<'_>,
    json: bool,
    out: &mut dyn Write,
) -> Result<i32> {
    type Found = (String, Rev, Vec<&'static sluice_setup::Setup>);
    let found = (|| -> Result<std::result::Result<Found, String>> {
        let name = match under_test.pool() {
            Ok(name) => name,
            Err(e) => return Ok(Err(format!("{e:#}"))),
        };
        let at = base_of(s, branch)?;
        let Some(policy) = s.policy_at(&at)? else {
            return Ok(Err(format!("{branch}'s revision {at} has no policy")));
        };
        let pool = match pool_on_github(&policy, branch, name) {
            Ok(pool) => pool.name.clone(),
            Err(why) => return Ok(Err(why)),
        };
        let tree = match under_test.tree(s, host, branch)? {
            Ok(tree) => tree,
            Err(why) => return Ok(Err(why)),
        };
        Ok(s.setup_at(&tree, &pool)?.map(|setup| (pool, tree, setup)))
    })()?;
    let (pool, tree, setup) = match found {
        Ok(found) => found,
        Err(why) => {
            crate::telemetry::error(&format!("sluice: {why}"));
            return Ok(FAILED);
        }
    };
    // A file of the tree under test, the one whose policy names the setup.
    // A read the branch seam could not make is kept, and fails the command
    // once the crate is done.
    let unread = RefCell::new(None);
    let read = |path: &str| match s.seams().branch.read_file(&tree, path) {
        Ok(bytes) => bytes.map(|b| String::from_utf8_lossy(&b).into_owned()),
        Err(e) => {
            unread.borrow_mut().get_or_insert(e);
            None
        }
    };
    let names: Vec<&str> = setup.iter().map(|s| s.name).collect();
    let resolved = sluice_setup::resolve(&names, read);
    if let Some(e) = unread.into_inner() {
        return Err(e.context(format!("reading the tree at {tree}")));
    }
    let resolved = match resolved {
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

/// Where a signed record of `run` of `combination` is kept among its
/// signer's runs: by its combination, its system and its own digest.
fn record_path(combination: &Rev, system: Option<&str>, bytes: &[u8]) -> String {
    format!(
        "{combination}/{}/{}.json",
        system.filter(|s| !s.is_empty()).unwrap_or("any"),
        &crate::profiles::remote_refs::sha256_hex(bytes)[..16]
    )
}

/// A pull request's head run's bundle, added among the pool's signer's
/// runs, where its results count by key once read
/// (`a-pull-requests-head-run-counts-by-its-key`); no state is written,
/// since a head's run is no combination's.
fn record_head(
    s: &Sluice<'_>,
    branch: &str,
    head: &Rev,
    bundle: &Path,
    out: &mut dyn Write,
) -> Result<i32> {
    let bytes = std::fs::read(bundle)
        .with_context(|| format!("reading the bundle {}", bundle.display()))?;
    let run = bundled_run(&bytes)?;
    if run.claim.is_some() || run.combination != *head {
        bail!(
            "the bundle is of {} under {}, not of the head {head} under no claim",
            run.combination,
            run.claim.as_deref().unwrap_or("no claim")
        );
    }
    let at = base_of(s, branch)?;
    let signer = pool_signer(s, branch, &at, None)?;
    let system = Some(run.claims.system.as_str());
    let path = record_path(head, system, &bytes);
    s.seams().state.add_signed(branch, &signer, &path, &bytes)?;
    writeln!(
        out,
        "added {signer}'s {} signed results of the head {head}",
        run.results.len()
    )?;
    Ok(0)
}

/// The end of the run `claim` holds, as its sign job left it, `handed`:
/// its bundle, where it signed one, added to the pool's signer's runs, then
/// the run written ended, from the bundle's results, and closed in one
/// write; with no bundle, ended with no outcome, saying why the signed
/// result was refused where it was, and else why nothing was signed. A run
/// whose job handed over no report and no why, a lapsed claim, or whose
/// why says its run started and was lost, counts toward the runs in a row,
/// its words naming where the pool keeps its log
/// (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`); one whose why
/// says its tests never began counts toward nothing
/// and is kept as the pool's fault, with the step the job names in `step`
/// (`a-run-whose-gate-never-started-blames-no-one`). Where the claim no
/// longer holds the run, nothing is written and the record is refused
/// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`); where it
/// lapses between the two, the bundle stays among the signer's runs, which
/// a run's keys count by alone (`a-signers-run-records-are-only-added-to`).
/// The sign job's record and the leading host's end the run through this
/// one end (`the-leading-host-records-a-pools-signed-result`).
fn record(
    s: &Sluice<'_>,
    branch: &str,
    claim: &str,
    handed: &Handed,
    out: &mut dyn Write,
) -> Result<i32> {
    let bundle = handed.bundle.as_deref();
    let from = handed.report.as_deref();
    let refused = handed.refused.as_deref();
    let snap = s.seams().state.read(branch)?;
    let line = sluice_core::line::Line::load(branch, snap)?;
    let Some((c, r)) = held_under(&line, claim) else {
        writeln!(
            out,
            "sluice job record: {claim} no longer holds a run of {branch}; nothing is recorded"
        )?;
        return Ok(FAILED);
    };
    // Each check of the run job's report that the sign job left out, since
    // the combination's tree does not bear out its key, judged again here
    // as it judged it, by the combination's tree alone, so that check is
    // left without a result rather than lost.
    let ran = from.map(handed_dir).filter(|d| d.join(REPORT).exists());
    let kept = match &ran {
        Some(dir) => Some(kept(s, branch, &claimed(s, branch, claim)?, dir)?),
        None => None,
    };
    let left = kept.as_ref().map(|k| k.left.clone()).unwrap_or_default();
    let planned_none = kept
        .as_ref()
        .is_some_and(|k| passed_with_no_task(&k.report));
    let start = handed_start(bundle.is_some() || ran.is_some(), from);
    let (signed, why, unsigned) = match bundle {
        Some(path) => {
            let bytes = std::fs::read(path)
                .with_context(|| format!("reading the bundle {}", path.display()))?;
            let run = bundled_run(&bytes)?;
            if run.claim.as_deref() != Some(claim) || run.combination != c.revision {
                bail!(
                    "the bundle is of {} under {}, not of {claim}'s run of {}",
                    run.combination,
                    run.claim.as_deref().unwrap_or("no claim"),
                    c.revision
                );
            }
            let base = line
                .doc
                .base
                .clone()
                .ok_or_else(|| anyhow::anyhow!("{branch}'s records hold no revision yet"))?;
            let pool = pool_of_claim(claim)?;
            let signer = pool_signer(s, branch, &base, Some(pool))?;
            let path = record_path(&c.revision, r.system.as_deref(), &bytes);
            s.seams().state.add_signed(branch, &signer, &path, &bytes)?;
            let signed: Vec<sluice_core::SignedResult> = run
                .results
                .iter()
                .map(|r| sluice_core::SignedResult {
                    check: r.check.clone(),
                    outcome: r.outcome,
                    replayed: r.replayed,
                })
                .collect();
            (
                signed,
                "the sign job signed no outcome for it".to_string(),
                Unsigned::Uncounted,
            )
        }
        None if refused.is_some() => (
            Vec::new(),
            refused.unwrap_or_default().to_string(),
            Unsigned::Uncounted,
        ),
        None if planned_none => (
            Vec::new(),
            NOTHING_SIGNED.to_string(),
            Unsigned::PlannedNone,
        ),
        None if ran.is_some() => (Vec::new(), NOTHING_SIGNED.to_string(), Unsigned::Uncounted),
        None => {
            let dir = from.map(handed_dir);
            let why = dir.as_deref().and_then(handed_why);
            let refused = dir.as_deref().and_then(handed_settings);
            let unsigned = match (why.as_deref(), refused) {
                (Some(_), Some(refused)) => Unsigned::Settings(refused),
                (None, _) => Unsigned::Lost,
                (Some(why), None) if lost(why) => Unsigned::Lost,
                (Some(_), None) => Unsigned::Uncounted,
            };
            let why = why.unwrap_or_else(|| KEPT_NO_REPORT.into());
            let why = match (&handed.at, &unsigned) {
                (Some(at), Unsigned::Lost) => format!("{}; its log is at {at}", why.trim_end()),
                _ => why,
            };
            (Vec::new(), why, unsigned)
        }
    };
    let read = sluice_core::JobRead {
        report: kept.as_ref().map(|k| &k.report),
        at: handed.at.as_deref(),
        start: start.as_start(),
    };
    if !s.end_read(branch, claim, &signed, &left, &why, unsigned, read)? {
        writeln!(
            out,
            "sluice job record: {claim}'s claim lapsed before its run's end was written"
        )?;
        return Ok(FAILED);
    }
    let passed = signed
        .iter()
        .filter(|r| !r.replayed && r.outcome == sluice_seams::Outcome::Pass)
        .count();
    writeln!(
        out,
        "ended {claim}'s run of {}: {passed} of {} signed results passed",
        c.revision,
        signed.len()
    )?;
    for n in &left {
        writeln!(out, "left without a result: {}: {}", n.task, n.reason)?;
    }
    Ok(0)
}

/// The `why` of a run job's directory, where it says one.
fn handed_why(dir: &Path) -> Option<String> {
    let why = std::fs::read_to_string(dir.join(WHY)).ok()?;
    (!why.trim().is_empty()).then_some(why)
}

/// What a run job's hand-over says of its run's start, as [`JobStart`]
/// holds it for the record.
#[derive(Debug, PartialEq, Eq)]
enum HandedStart {
    Unsaid,
    Started,
    Failed(StartFailed),
}

impl HandedStart {
    fn as_start(&self) -> JobStart<'_> {
        match self {
            HandedStart::Unsaid => JobStart::Unsaid,
            HandedStart::Started => JobStart::Started,
            HandedStart::Failed(failed) => JobStart::Failed(failed),
        }
    }
}

/// What the run job that handed over `from`, where it did, says of its
/// run's start: it started where it reported or its results were signed,
/// `ran`, or its `why` says that it was lost, and could not start for any
/// other why. With neither, nothing says; nor does a tree the settings check
/// refused, which is no fault of the pool.
fn handed_start(ran: bool, from: Option<&Path>) -> HandedStart {
    if ran {
        return HandedStart::Started;
    }
    let Some(dir) = from.map(handed_dir) else {
        return HandedStart::Unsaid;
    };
    match handed_why(&dir) {
        None => HandedStart::Unsaid,
        Some(_) if handed_settings(&dir).is_some() => HandedStart::Unsaid,
        Some(why) if lost(&why) => HandedStart::Started,
        Some(why) => HandedStart::Failed(failed_start(&dir, &why)),
    }
}

/// The host that leads `branch` records each run of it that a pool's job
/// holds whose run ended with its sign job done, from what the job left
/// on its run, as `sluice job record` would have from the sign job
/// (`the-leading-host-records-a-pools-signed-result`): no repository keeps
/// a key of sluice's App for it. Each run is asked of its pool through
/// `checks`, the policy at the branch's revision naming the pool and its
/// signer; a run still going, one whose sign job did not succeed, which
/// lapses as a job ended with no record, and a pool whose own jobs record
/// are passed over. What it said, each run's end or why it could not be
/// recorded this time, one line each; a run that could not be recorded is
/// asked again at the next round.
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
        let into = tempfile::tempdir().context("making a folder for a pool's hand-over")?;
        let handed = match checks.handed(
            &pool.kind,
            &signer.identity,
            &claim,
            remote.as_deref(),
            into.path(),
        ) {
            Ok(Some(handed)) => handed,
            Ok(None) => continue,
            Err(e) => {
                said.push(format!(
                    "{claim}'s run of {branch} could not be read from its pool: {e:#}"
                ));
                continue;
            }
        };
        let mut out: Vec<u8> = Vec::new();
        let recorded = record(s, branch, &claim, &handed, &mut out);
        let at = handed
            .at
            .as_deref()
            .map(|at| format!(" (its log is at {at})"))
            .unwrap_or_default();
        match recorded {
            Ok(_) => said.extend(
                String::from_utf8_lossy(&out)
                    .lines()
                    .map(|l| format!("{l}{at}")),
            ),
            Err(e) => said.push(format!(
                "{claim}'s run of {branch} could not be recorded{at}: {e:#}"
            )),
        }
    }
    Ok(said)
}

/// Where GitHub keeps the log of the workflow run this command runs in, as
/// GitHub Actions names that run to each of its jobs: the run whose run job
/// the sign job's record ends. `None` outside a workflow run.
fn actions_run() -> Option<String> {
    let var = |name| crate::caller::var(name).filter(|v| !v.is_empty());
    Some(format!(
        "{}/{}/actions/runs/{}",
        var("GITHUB_SERVER_URL")?,
        var("GITHUB_REPOSITORY")?,
        var("GITHUB_RUN_ID")?
    ))
}

/// Why a run whose report the sign job signed nothing of ended so.
const NOTHING_SIGNED: &str = "the sign job signed no key the combination's tree bears out";

/// Whether `report` passed and names no task at all, its runner having
/// planned none, so there is nothing of it to sign.
fn passed_with_no_task(report: &RunReport) -> bool {
    !report.timed_out
        && report.tasks.is_empty()
        && report.dependencies.is_empty()
        && report.missing.is_empty()
        && report.not_run.is_empty()
        && report.failed_by.is_empty()
}

/// Why a check of the run job's report that nothing it handed over proves
/// was left out, where the check profile gave no why of its own.
const UNPROVEN_KEY: &str = "nothing the run job handed over proves its key";

/// What a sign job keeps of a run job's report, read from `from`, the run
/// job's directory: `results`, each key the tree of `target.revision` bears
/// out by the proof the job kept, and `left`, each check of the report it
/// keeps no result of, with why.
struct Kept {
    report: RunReport,
    results: Vec<crate::signing::statement::RunResult>,
    refused: Vec<sluice_seams::Refused>,
    unkept: Vec<sluice_seams::NotRun>,
    left: Vec<sluice_seams::NotRun>,
}

/// [`Kept`] of the report in `from`, judged by the policy at
/// `target.base`, running nothing of the combination.
fn kept(s: &Sluice<'_>, branch: &str, target: &Signed, from: &Path) -> Result<Kept> {
    use crate::signing::statement::RunResult;
    let report: RunReport = serde_json::from_slice(
        &std::fs::read(from.join(REPORT)).context("reading the run job's report")?,
    )
    .context("the run job's report")?;
    let policy = s
        .policy_at(&target.base)?
        .ok_or_else(|| anyhow::anyhow!("{branch}'s revision {} has no policy", target.base))?;
    let proof =
        s.seams()
            .tests
            .proven_from(&from.join(PROOF), &target.revision, &policy.tests, &report)?;
    let proven = |t: &&sluice_seams::TaskResult| proof.proven.contains(&t.task);
    // A task a check depends on is signed only where it failed it
    // (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
    let failed_by = |t: &&sluice_seams::TaskResult| t.outcome == sluice_seams::Outcome::Fail;
    let results: Vec<RunResult> = report
        .tasks
        .iter()
        .filter(proven)
        .chain(report.dependencies.iter().filter(proven).filter(failed_by))
        .map(|t| RunResult {
            check: t.task.clone(),
            key: t.hash.clone(),
            outcome: t.outcome,
            replayed: matches!(t.source, sluice_seams::Source::Replayed { .. }),
            files: BTreeMap::new(),
            took_ms: t.took_ms,
            attempts: t.attempts,
            // Signed with the outcome; a replay records no test.
            tests: match t.source {
                sluice_seams::Source::Ran { .. } => t
                    .tests
                    .as_ref()
                    .map(sluice_core::records::RecordedTests::of),
                sluice_seams::Source::Replayed { .. } => None,
            },
            // Signed with the outcome; a replay measured nothing.
            figures: match t.source {
                sluice_seams::Source::Ran { .. } => t.figures.clone(),
                sluice_seams::Source::Replayed { .. } => Default::default(),
            },
        })
        .collect();
    let left = report
        .tasks
        .iter()
        .filter(|t| !proof.proven.contains(&t.task))
        .map(|t| {
            let why = proof
                .refused
                .iter()
                .find(|r| r.task == t.task)
                .map(|r| r.why.clone())
                .or_else(|| {
                    proof
                        .unkept
                        .iter()
                        .find(|u| u.task == t.task)
                        .map(|u| u.reason.clone())
                })
                .unwrap_or_else(|| UNPROVEN_KEY.into());
            sluice_seams::NotRun {
                task: t.task.clone(),
                reason: why,
                key: Some(t.hash.clone()),
            }
        })
        .collect();
    Ok(Kept {
        report,
        results,
        refused: proof.refused,
        unkept: proof.unkept,
        left,
    })
}

/// What a sign job signs for: the combination's revision, or a head's,
/// the branch's revision whose policy it reads, the run's system and its
/// claim.
struct Signed {
    base: Rev,
    revision: Rev,
    system: Option<String>,
    claim: Option<String>,
}

/// `branch`'s current revision, whose gate a head's run is held to
/// (`a-branchs-gate-is-read-from-its-current-revision`).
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

/// The run `claim` holds on `branch`, read from its records, the
/// combination fetched by its own ref: never what the run job says of it.
fn claimed(s: &Sluice<'_>, branch: &str, claim: &str) -> Result<Signed> {
    let snap = s.seams().state.read(branch)?;
    let line = sluice_core::line::Line::load(branch, snap)?;
    let base = line
        .doc
        .base
        .clone()
        .ok_or_else(|| anyhow::anyhow!("{branch}'s records hold no revision yet"))?;
    let (c, r) = held_under(&line, claim)
        .ok_or_else(|| anyhow::anyhow!("no run of {branch} is held under {claim}"))?;
    s.seams().state.fetch_candidate(branch, &c.id)?;
    Ok(Signed {
        base,
        revision: c.revision.clone(),
        system: r.system.clone(),
        claim: Some(claim.to_string()),
    })
}

/// The run job's directory under `from`: `from` itself where it holds the
/// report or says why it holds none, else its one directory that does, as
/// a download of one artifact by pattern leaves it.
fn handed_dir(from: &Path) -> std::path::PathBuf {
    let holds = |d: &Path| d.join(REPORT).exists() || d.join(WHY).exists();
    if holds(from) {
        return from.to_path_buf();
    }
    let inner: Vec<_> = std::fs::read_dir(from)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && holds(p))
        .collect();
    match &inner[..] {
        [one] => one.clone(),
        _ => from.to_path_buf(),
    }
}

/// The keys of the run job's report the tree of `target.revision` bears
/// out, by the proof the job kept, with nothing of the combination run
/// (`a-launched-run-runs-in-one-job-and-is-signed-in-another`), written as
/// the subjects and the run's predicate for `actions/attest`; a report
/// that is missing, or whose every key is refused, writes no subjects, and
/// the record that follows ends the run with no outcome or with what was signed.
fn sign(
    s: &Sluice<'_>,
    branch: &str,
    target: &Signed,
    from: &Path,
    dir: &Path,
    clock: &dyn Clock,
    out: &mut dyn Write,
) -> Result<i32> {
    use crate::signing::statement::RUN_PREDICATE;
    let from = handed_dir(from);
    std::fs::create_dir_all(dir)
        .with_context(|| format!("making the job's directory {}", dir.display()))?;
    let _ = std::fs::remove_file(dir.join(SUBJECTS));
    if !from.join(REPORT).exists() {
        let why = std::fs::read_to_string(from.join(WHY))
            .unwrap_or_else(|_| "the run job handed over nothing".into());
        writeln!(out, "sluice job sign: nothing to sign: {why}")?;
        return Ok(0);
    }
    let Kept {
        report,
        results,
        refused,
        unkept,
        ..
    } = kept(s, branch, target, &from)?;
    for r in &refused {
        writeln!(out, "not signed: {} ({}): {}", r.task, r.key, r.why)?;
    }
    for u in &unkept {
        writeln!(out, "not signed: {}: {}", u.task, u.reason)?;
    }
    if results.is_empty() {
        writeln!(out, "sluice job sign: no key the tree bears out")?;
        return Ok(0);
    }
    let statement = statement_of(branch, target, &report, results, clock);
    let subjects: String = statement
        .subject
        .iter()
        .map(|s| format!("{}  {}\n", s.digest["sha256"], s.name))
        .collect();
    std::fs::write(
        dir.join(PREDICATE),
        serde_json::to_vec(&statement.predicate)?,
    )?;
    std::fs::write(dir.join(PREDICATE_TYPE), RUN_PREDICATE)?;
    std::fs::write(dir.join(SUBJECTS), subjects)?;
    writeln!(
        out,
        "signs {} keys the tree of {} bears out",
        statement.subject.len(),
        target.revision
    )?;
    Ok(0)
}

/// The statement a pool's job signs of `report`'s `results` for `target`,
/// as the run's executor held it.
fn statement_of(
    branch: &str,
    target: &Signed,
    report: &RunReport,
    results: Vec<crate::signing::statement::RunResult>,
    clock: &dyn Clock,
) -> crate::signing::statement::Statement {
    use crate::signing::statement::{Claims, Held, Run, Statement};
    let e = &report.executor;
    let held = Held {
        memory: e.memory,
        network: e.network,
        docker: e.docker,
        grant: e.grant.clone(),
    };
    Statement::of(Run {
        results,
        claims: Claims {
            executor: e.kind.clone(),
            confined: e.confined,
            system: target.system.clone().unwrap_or_default(),
        },
        branch: branch.to_string(),
        combination: target.revision.clone(),
        claim: target.claim.clone(),
        at: clock
            .now()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        held: (held != Held::default()).then_some(held),
        pushed: None,
    })
}

/// The run's report, and what proves its keys, kept in `dir` for the sign job.
fn hand_over(
    dir: &Path,
    tests: &dyn sluice_seams::Tests,
    run: &RunHandle,
    report: &RunReport,
    out: &mut dyn Write,
) -> Result<i32> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("making the job's directory {}", dir.display()))?;
    tests.keep_proof(run, report, &dir.join(PROOF))?;
    std::fs::write(dir.join(REPORT), serde_json::to_vec_pretty(report)?)?;
    let (passed, failed): (Vec<_>, Vec<_>) = report
        .tasks
        .iter()
        .partition(|t| t.outcome == sluice_seams::Outcome::Pass);
    writeln!(
        out,
        "{} passed, {} failed, {} without a result; its report is in {}",
        passed.len(),
        failed.len(),
        report.missing.len() + report.not_run.len(),
        dir.join(REPORT).display()
    )?;
    Ok(0)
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
/// `command`'s output and, beside the report, in the hand-over's `why`
/// where `dir` is given. Whether it was.
fn release_checkout(
    checkout: &dyn sluice_seams::Checkout,
    place: &str,
    dir: Option<&Path>,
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
            if let Some(dir) = dir {
                std::fs::create_dir_all(dir)
                    .with_context(|| format!("making the job's directory {}", dir.display()))?;
                let mut file = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join(WHY))?;
                writeln!(file, "{why}")?;
            }
            Ok(false)
        }
    }
}

/// The checkout `sluice job run` kept, named on `file`'s second line,
/// released after the job's own steps by the release the policy names, its
/// ports and scratch freed, and `file` removed
/// (`a-pools-job-releases-its-checkout-before-it-ends`). A release that
/// fails is said, and in `dir`'s `why` where given, exiting 1 with `file`
/// kept, and decides nothing of the run's outcome; with no `file`, nothing
/// is released.
fn release(
    checkout: &dyn sluice_seams::Checkout,
    file: &Path,
    dir: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32> {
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
    if !release_checkout(checkout, place, dir, "sluice job release", out)? {
        return Ok(FAILED);
    }
    std::fs::remove_file(file).with_context(|| format!("removing {}", file.display()))?;
    Ok(0)
}

/// A run job whose run reported nothing says why in `dir`, which the sign
/// job records as a run that ended with no outcome, and beside it `step`,
/// the step its start failed at, where it could not start.
fn no_report(dir: &Path, why: &str, step: Option<&str>, out: &mut dyn Write) -> Result<i32> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("making the job's directory {}", dir.display()))?;
    std::fs::write(dir.join(WHY), why)?;
    if let Some(step) = step {
        std::fs::write(dir.join(STEP), format!("{step}\n"))?;
    }
    writeln!(out, "sluice job run: no report: {why}")?;
    Ok(INTERNAL)
}

/// A run job whose tree fails the settings check hands over what was
/// `refused` in `dir`, with why, in place of a report: no task of it
/// started, and nothing of it is signed.
fn refused_settings(
    dir: &Path,
    refused: &[sluice_seams::SettingsRefusal],
    out: &mut dyn Write,
) -> Result<i32> {
    let said: Vec<String> = refused.iter().map(ToString::to_string).collect();
    let why = format!("the tree fails the settings check: {}", said.join("; "));
    let status = no_report(dir, &why, None, out)?;
    std::fs::write(dir.join(SETTINGS), serde_json::to_vec(refused)?)?;
    Ok(status)
}

/// The refusals of the settings check a run job handed over in `dir`; none
/// where it handed over none, or a file that does not read as them.
fn handed_settings(dir: &Path) -> Option<Vec<sluice_seams::SettingsRefusal>> {
    let bytes = std::fs::read(dir.join(SETTINGS)).ok()?;
    let refused: Vec<sluice_seams::SettingsRefusal> = serde_json::from_slice(&bytes).ok()?;
    (!refused.is_empty()).then_some(refused)
}

/// The variables a sign job's record names sluice's app by, from the
/// `sluice` environment: its id, and its private key's text.
pub const APP_ID_VAR: &str = "SLUICE_APP_ID";
pub const APP_KEY_VAR: &str = "SLUICE_APP_KEY";

/// `instance`, where it names no app, given the app the sign job's
/// environment names, its key kept in a file only this user reads for the
/// command's life, so `sluice job record` writes the branch's records as
/// sluice; as it was where the environment names none.
pub fn with_app_from_env(
    mut instance: crate::instance::Instance,
) -> Result<crate::instance::Instance> {
    use std::os::unix::fs::OpenOptionsExt;
    let key = std::env::var(APP_KEY_VAR).unwrap_or_default();
    if instance.forge.is_some() || key.trim().is_empty() {
        return Ok(instance);
    }
    let app_id: u64 = std::env::var(APP_ID_VAR)
        .with_context(|| format!("{APP_KEY_VAR} is set, and {APP_ID_VAR} names no app"))?
        .trim()
        .parse()
        .with_context(|| format!("{APP_ID_VAR} is no app's id"))?;
    let path = std::env::temp_dir().join(format!("sluice-app-{}.pem", std::process::id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("keeping the app's key in {}", path.display()))?;
    file.write_all(key.as_bytes())?;
    instance.forge = Some(crate::instance::Forge {
        app_id,
        source: crate::instance::Source::Key(path),
        discovery: crate::instance::DISCOVERY,
    });
    Ok(instance)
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

/// A branch's records as a pool's run job reads them: read through, and
/// written nowhere. What a start writes is held here for the rest of the
/// command and goes no further, so the job holds the records only as they
/// were read; whatever is recorded or kept is dropped.
pub struct Unwritten<'a> {
    inner: &'a dyn State,
    written: RefCell<BTreeMap<String, Snapshot>>,
}

impl<'a> Unwritten<'a> {
    pub fn over(inner: &'a dyn State) -> Self {
        Unwritten {
            inner,
            written: RefCell::new(BTreeMap::new()),
        }
    }

    fn overlaid(&self, branch: &str, read: impl FnOnce() -> Result<Snapshot>) -> Result<Snapshot> {
        match self.written.borrow().get(branch) {
            Some(s) => Ok(s.clone()),
            None => read(),
        }
    }
}

impl State for Unwritten<'_> {
    fn lock<'b>(&'b self, branch: &str) -> Result<Option<Box<dyn Guard + 'b>>> {
        self.inner.lock(branch)
    }

    fn wait_lock<'b>(&'b self, branch: &str) -> Result<Box<dyn Guard + 'b>> {
        self.inner.wait_lock(branch)
    }

    fn read(&self, branch: &str) -> Result<Snapshot> {
        self.overlaid(branch, || self.inner.read(branch))
    }

    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        self.overlaid(branch, || self.inner.read_held(branch))
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        self.inner.stale(branch)
    }

    fn refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        self.inner.refusal(branch)
    }

    fn intake_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        self.inner.intake_refusal(branch)
    }

    fn pool_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        self.inner.pool_refusal(branch)
    }

    fn beats(&self) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
        self.inner.beats()
    }

    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        self.inner.observed_beat(host)
    }

    fn observed(&self, branch: &str) -> Result<Option<(u64, String)>> {
        self.inner.observed(branch)
    }

    fn held_pushed(&self, branch: &str) -> Result<Option<String>> {
        self.inner.held_pushed(branch)
    }

    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>> {
        self.inner.pool_waits(branch)
    }

    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()> {
        self.inner.keep_pool_waits(branch, waits)
    }

    fn fetch_work(&self, branch: &str) -> Result<()> {
        self.inner.fetch_work(branch)
    }

    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        self.inner.fetch_candidate(branch, id)
    }

    fn carry(&self, _branch: &str) -> Result<Carried> {
        Ok(Carried::default())
    }

    fn closed_homes(&self, branch: &str) -> Result<Vec<String>> {
        self.inner.closed_homes(branch)
    }

    fn read_in(&self, branch: &str, home: &str) -> Result<Snapshot> {
        self.inner.read_in(branch, home)
    }

    fn read_finished_in(&self, branch: &str, home: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.inner.read_finished_in(branch, home, name)
    }

    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.inner.read_finished(branch, name)
    }

    fn read_finished_held(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.inner.read_finished_held(branch, name)
    }

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        self.inner.read_all_finished(branch)
    }

    /// Held here, onto the records as read, and written nowhere.
    fn write(&self, branch: &str, read_at: u64, changes: Changes) -> Result<Written> {
        let mut snap = self.read(branch)?;
        if snap.version != read_at {
            return Ok(Written::Refused);
        }
        for (path, bytes) in changes.put {
            snap.files.insert(path, bytes);
        }
        for (path, bytes) in changes.append {
            snap.files.entry(path).or_default().extend(bytes);
        }
        for path in changes.remove {
            snap.files.remove(&path);
        }
        snap.version += 1;
        let version = snap.version;
        self.written.borrow_mut().insert(branch.to_string(), snap);
        Ok(Written::Written(version))
    }

    fn branches(&self) -> Result<Vec<String>> {
        self.inner.branches()
    }

    fn allocate_id(&self, branch: &str) -> Result<u64> {
        bail!("a pool's run job numbers nothing of {branch}")
    }

    fn results_for(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        self.inner.results_for(branch, ask)
    }

    fn verifies_own(&self, branch: &str, at: &Rev) -> Result<bool> {
        self.inner.verifies_own(branch, at)
    }

    fn record_results(&self, _lines: &[u8]) -> Result<()> {
        Ok(())
    }

    fn keep_logs(&self, _branch: &str, _candidate: &str, logs: &RunLogs) -> Result<RunLogs> {
        Ok(logs.clone())
    }

    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        self.inner.progress(branch)
    }

    fn put_progress(
        &self,
        _branch: &str,
        _candidate: &str,
        _tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        Ok(())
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

    /// What a run job hands over says whether its run started, for each row
    /// of the table that the record reads by: the step is the one it names,
    /// `start` where it names none or one that is not in the list, and the
    /// words those of `why` alone.
    #[test]
    fn a_hand_over_says_whether_its_run_started() {
        let words = "proto install: could not be run: No such file or directory";
        let not = format!("{COULD_NOT_START}{words}");
        let failed = |step: &str, words: &str| {
            HandedStart::Failed(StartFailed {
                step: step.into(),
                words: words.into(),
            })
        };
        let lost = |why: &str| format!("{why}\nits checkout p was not released: no such place");
        let rows = [
            (true, None, None, HandedStart::Started),
            (true, Some(not.clone()), Some("equip"), HandedStart::Started),
            (
                false,
                Some(EXECUTOR_STOPPED.into()),
                None,
                HandedStart::Started,
            ),
            (false, Some(lost(JOB_STOPPED)), None, HandedStart::Started),
            (
                false,
                Some(not.clone()),
                Some("equip\n"),
                failed("equip", words),
            ),
            (
                false,
                Some("the runner had no room for the run".into()),
                Some("room"),
                failed("room", "the runner had no room for the run"),
            ),
            (
                false,
                Some(not.clone()),
                Some("setup"),
                failed("setup", words),
            ),
            (false, Some(not.clone()), None, failed("start", words)),
            (false, Some(not), Some("dispatch"), failed("start", words)),
            (false, None, None, HandedStart::Unsaid),
            (
                false,
                Some(" \n".into()),
                Some("equip"),
                HandedStart::Unsaid,
            ),
        ];
        for (ran, why, step, says) in rows {
            let dir = tempfile::tempdir().unwrap();
            if let Some(why) = &why {
                std::fs::write(dir.path().join(WHY), why).unwrap();
            }
            if let Some(step) = step {
                std::fs::write(dir.path().join(STEP), step).unwrap();
            }
            let read = handed_start(ran, Some(dir.path()));
            assert_eq!(read, says, "{ran} {why:?} {step:?}");
        }
        assert_eq!(handed_start(false, None), HandedStart::Unsaid);
        // A tree its settings check refused: no start of the pool's failed.
        let dir = tempfile::tempdir().unwrap();
        let refused = [sluice_seams::SettingsRefusal::default()];
        refused_settings(dir.path(), &refused, &mut Vec::new()).unwrap();
        assert_eq!(handed_start(false, Some(dir.path())), HandedStart::Unsaid);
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
            "--claim",
            "pool/forge/3",
            "--branch",
            "main",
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
                "--claim",
                "pool/forge/3",
                "--branch",
                "main",
                "--out",
                "run",
                "--checkout",
                "checkout",
                "--own-machine",
            ];
            let release = ["job", "release", "--checkout", "checkout", "--out", "run"];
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
    /// `setup`, `sign` and `record` run no check and no release command, so
    /// each refuses the flag, and binds the instance as the host's settings
    /// read it
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
    /// `a-launched-run-runs-in-one-job-and-is-signed-in-another@f2ca38c4e15a`).
    #[test]
    fn only_run_and_release_take_the_runs_own_machine() {
        let host = Instance::from_text("", None, 4, 4, HostMemory::all(16 << 30), None).unwrap();
        let commands: [&[&str]; 3] = [
            &["job", "setup", "--branch", "main"],
            &[
                "job",
                "sign",
                "--claim",
                "pool/forge/3",
                "--branch",
                "main",
                "--from",
                "run",
                "--out",
                "sign",
            ],
            &[
                "job",
                "record",
                "--claim",
                "pool/forge/3",
                "--branch",
                "main",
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
