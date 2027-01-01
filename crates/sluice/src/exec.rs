//! `sluice exec`: a session's own run of its checks, or of a command, in
//! its worktree. It counts against the host's bound, the worktree's ports
//! and the branch's executor and limits, and ends with its process group; a
//! run of the checks in a clean worktree is recorded under its keys.

use std::any::Any;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_core::overview::OrderFrom;
use sluice_core::release::{ReleaseOutcome, Releasing};
use sluice_core::session::{
    path_of, Abandoned, Elsewhere, Finished, Recorded, SessionPlan, SessionRefusal, SessionStart,
    SessionWork, Uncounted,
};
use sluice_core::{Clock, Forecast, Sluice};
use sluice_seams::{
    AtBound, Outcome, Place, Progress, Released, Rev, RunHandle, RunOutcome, RunReport, Session,
    Source, TaskProgress,
};

use crate::profiles::fetches::CopyAge;
use crate::scrub::Scrub;
use crate::sessions::SessionRun;
use crate::telemetry;
use crate::told::{self, Kind};
use crate::words;
use crate::{Pause, Pushers, CONFLICT, FAILED, LANDED, STOPPED};

/// What `sluice exec` needs of the host beyond the seams: the reserve,
/// the host's records of its session runs and their lock, and a run's
/// directory. The count a run starts under is the check seam's.
pub trait Host {
    /// The part of the bound session runs never use, kept for
    /// submissions' runs.
    fn reserved(&self) -> usize;
    /// Why the system gives no home for the account that sluice runs as, so
    /// its credentials there may not be kept from a check; `None` where it
    /// gives one.
    fn no_account_home(&self) -> Option<String> {
        None
    }
    /// The child call a command's own programs run through: `sluice
    /// host`'s, where every command but a pool's job runs.
    fn programs(&self) -> anyhow::Result<crate::programs::Programs>;
    /// How this host reaches AWS, as its settings say; none where they name
    /// no `[aws]`.
    fn aws(&self) -> Result<Option<Box<dyn crate::profiles::codebuild::aws::Reach>>> {
        Ok(None)
    }
    /// sluice's host process, as this command asks it: through its socket,
    /// or, in the host process's own tasks and the tests' host, in place.
    fn host_process(&self) -> &dyn crate::host_process::HostProcess;
    /// Each run of `branch` a pool's job holds whose run ended with its
    /// sign job done, recorded by this host from the signed result that the
    /// job left with its workflow run, before the branch's round reads its
    /// claims
    /// (`the-leading-host-records-a-pools-signed-result@493f8781b50e`): what
    /// it said, one line each. A host with no pool it can ask records none.
    fn record_pool_ends(&self, _s: &Sluice<'_>, _branch: &str) -> Vec<String> {
        Vec::new()
    }
    /// This host among the hosts of a branch whose records are on its
    /// remote: its name and the lease it waits out.
    fn peer(&self) -> sluice_core::Peer {
        sluice_core::Peer::default()
    }
    /// `dir` as the worktree's canonical path, the key of its session runs.
    fn worktree(&self, dir: &str) -> Result<String>;
    /// The top of the git worktree that holds `dir`, canonical as
    /// [`Host::worktree`] gives a path, where the repository keeps what
    /// equips it; `None` where `dir` is in no worktree.
    fn working_copy(&self, dir: &str) -> Result<Option<String>> {
        self.worktree(dir).map(Some)
    }
    /// On macOS, each process that still has its working folder in
    /// `worktree`, but for the one that asks and what it descends from: once
    /// a release ended what sluice started there, what a person started by
    /// hand. None on a host that cannot tell.
    fn standing_in(&self, _worktree: &str) -> Vec<crate::runs::left::Running> {
        Vec::new()
    }
    /// The host's lock over its session runs' records, held until dropped.
    fn lock_sessions(&self) -> Result<Box<dyn Any>>;
    /// Record `run` as running, under the lock `held`.
    fn begin_session(&self, held: &dyn Any, run: &SessionRun) -> Result<()>;
    /// The worktree's session run has ended.
    fn end_session(&self, worktree: &str) -> Result<()>;
    /// Keep `tasks` on the worktree's running session run, in the
    /// host's state.
    fn session_tasks(&self, worktree: &str, tasks: &[TaskProgress]) -> Result<()>;
    /// Where a run's output and result are kept, when on this host.
    fn run_dir(&self, run: &RunHandle) -> Option<PathBuf>;
    /// End a run's process group now.
    fn end_run(&self, run: &RunHandle) -> Result<()>;
    /// `rev` as the repository's full revision, or `None` when it names
    /// none.
    fn revision(&self, rev: &str) -> Result<Option<String>>;
    /// The host's name, as its runs are recorded under.
    fn name(&self) -> String;
    /// The repository, as the path of its common git directory.
    fn repository(&self) -> Result<String>;
    /// The age of this host's copy of each of the repository's remotes,
    /// as the host keeps it, read with no process: what the overview gives
    /// in `copies`. None where the host keeps no repository of its own.
    fn copies(&self) -> Result<Vec<crate::profiles::fetches::CopyAge>> {
        Ok(Vec::new())
    }
    /// Whether `repository`, a common git directory as [`Host::repository`]
    /// names it, is gone from the host: what ends a watch of it.
    fn repository_gone(&self, repository: &str) -> bool;
    /// Every branch tip the host holds, its own and each remote's tracking
    /// branch as last fetched, each once, with nothing fetched and no
    /// process started: what whether the repository has sluice rests on.
    fn tips(&self) -> Result<Vec<Rev>>;
    /// Whether any of `tips`, as [`Host::tips`] read them, has the policy
    /// file, with no process started: where none has and no branch has
    /// records, the repository has no sluice.
    fn holds_policy(&self, tips: &[Rev]) -> Result<bool>;
    /// Start a pass of `sluice run`, a watch tick or a wait's read:
    /// what the host's profiles keep by revision and the last did not use
    /// is forgotten.
    fn next_pass(&self) {}
    /// The version of sluice this process is, as its package names it,
    /// which a reader names and the pools pin; `None` where its package
    /// names none
    /// (`a-tool-reads-its-version-from-the-package-that-installed-it`).
    fn version(&self) -> Option<&crate::version::Version> {
        crate::version::own()
    }
    /// The repository's default branch, its HEAD, with its revision here:
    /// whose policy orders the
    /// overview (`the-overview-orders-branches-by-the-default-branchs-policy`).
    /// `None` when HEAD names no branch.
    fn default_branch(&self) -> Result<Option<OrderFrom>>;
}

pub struct Exec<'a> {
    pub branch: String,
    pub worktree: String,
    /// The command after `--`; empty runs the checks.
    pub command: Vec<String>,
    pub json: bool,
    /// Release the worktree once the run ends.
    pub release: bool,
    pub host: &'a dyn Host,
    /// Where each branch lives: the remote whose copy it is read from, and
    /// what to say when it cannot be read.
    pub pushers: &'a dyn Pushers,
    pub clock: &'a dyn Clock,
    pub pause: &'a dyn Pause,
}

/// The next step after a refusal over the branch: see which there are.
fn overview() -> [String; 1] {
    ["sluice overview".to_string()]
}

/// Write human text: to stderr when stdout is the JSON document's, as
/// sluice says a line there, which `sluice host` sends its client.
fn say(out: &mut dyn Write, json: bool, text: &str) -> Result<()> {
    if json {
        telemetry::say(text);
    } else {
        writeln!(out, "{text}")?;
    }
    Ok(())
}

/// How the release of a place whose working copy was gone went, as a
/// line says it.
pub fn gone_release(ran: bool, failed: Option<&str>) -> String {
    match (ran, failed) {
        (_, Some(f)) => format!("its release failed once from its scratch directory: {f}"),
        (true, None) => "its release ran once from its scratch directory".into(),
        (false, None) => "it had no release to run".into(),
    }
}

/// Say what a round or a run freed because its worktree no longer exists,
/// and how its stored release went.
pub fn tell_abandoned(out: &mut dyn Write, json: bool, released: &[Abandoned]) -> Result<()> {
    for a in released {
        let text = match &a.error {
            Some(e) => format!(
                "could not free {}, whose worktree no longer exists: {e}",
                a.worktree
            ),
            None => format!(
                "freed {}: it no longer exists; {}; its runs ended, its ports free",
                a.worktree,
                gone_release(a.ran, a.failed.as_deref())
            ),
        };
        say(out, json, &text)?;
    }
    Ok(())
}

/// What a round or a run freed because its worktree no longer exists, as
/// a JSON document lists it.
pub fn abandoned_json(released: &[Abandoned]) -> Vec<serde_json::Value> {
    released
        .iter()
        .map(|a| {
            serde_json::json!({
                "worktree": a.worktree,
                "branch": a.branch,
                "freed": a.freed,
                "ran": a.ran,
                "failed": a.failed,
                "error": a.error,
            })
        })
        .collect()
}

/// Say what a round did with each combination's checkout whose
/// release failed, was held, or whose working copy was gone. A held
/// checkout is said once, on the round that held it; the rounds after try
/// it no more and say nothing of it.
pub fn tell_releases(out: &mut dyn Write, json: bool, releases: &[ReleaseOutcome]) -> Result<()> {
    for r in releases {
        let name = &r.place;
        let text = match &r.how {
            Releasing::Released | Releasing::NothingRun | Releasing::Accepted(_) => continue,
            Releasing::Gone { ran, failed } => format!(
                "freed {name}: it no longer exists; {}; its runs ended, its ports free",
                gone_release(*ran, failed.as_deref())
            ),
            Releasing::Failed { failed, tries, of } => {
                format!("could not release {name} (try {tries} of {of}): {failed}")
            }
            Releasing::Held { failed, tries } => format!(
                "{name} is held: its release failed {tries} times: {failed}. \
                 `sluice release {name}` runs it again; `sluice release {name} --accept-failure` frees it without"
            ),
        };
        say(out, json, &text)?;
    }
    Ok(())
}

/// What a round did with the checkouts whose release failed, was held or
/// found gone, as a JSON document lists it.
pub fn releases_json(releases: &[ReleaseOutcome]) -> Vec<serde_json::Value> {
    releases
        .iter()
        .filter_map(|r| {
            let (how, failed, tries) = match &r.how {
                Releasing::Released | Releasing::NothingRun | Releasing::Accepted(_) => {
                    return None
                }
                Releasing::Gone { failed, .. } => ("gone", failed.as_ref(), None),
                Releasing::Failed { failed, tries, .. } => ("failed", Some(failed), Some(tries)),
                Releasing::Held { failed, tries } => ("held", Some(failed), Some(tries)),
            };
            let mut doc = serde_json::json!({
                "place": r.place,
                "branch": r.branch,
                "release": how,
                "failed": failed,
                "tries": tries,
            });
            if let Releasing::Gone { ran, .. } = &r.how {
                doc["ran"] = (*ran).into();
            }
            Some(doc)
        })
        .collect()
}

/// What `sluice release` did: the worktree, whether it held anything to
/// release, whether its failure was accepted, and what failed when its
/// release did.
pub struct Release {
    pub worktree: String,
    pub released: bool,
    pub accepted: bool,
    pub failed: Option<String>,
}

/// `argv` as one `sh -c` command line, each word quoted where it needs it.
pub fn shell_line(argv: &[String]) -> String {
    argv.iter()
        .map(|a| {
            if !a.is_empty()
                && a.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./:=@%+,".contains(c))
            {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', r"'\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// On the exec's span, the command's in its caller's trace
/// (`a-command-nests-its-span-under-its-callers-trace-context`), the branch
/// and how many of the report's checks ran and were replayed, as a
/// verdict's holds them; and beneath it a `sluice.check` span for each
/// check the run ran whose runner gave its start and end, over those times.
/// A check answered from an earlier run ran nothing and has none. Telemetry
/// decides nothing: an exec under no span asks nothing, and times that
/// cannot be read send no span.
fn spans(tests: &dyn sluice_seams::Tests, run: &RunHandle, branch: &str, report: &RunReport) {
    let span = tracing::Span::current();
    if span.is_disabled() {
        return;
    }
    let ran: Vec<&sluice_seams::TaskResult> = report
        .tasks
        .iter()
        .filter(|t| matches!(t.source, Source::Ran { .. }))
        .collect();
    span.record("sluice.branch", branch);
    span.record("sluice.ran", ran.len() as u64);
    span.record("sluice.replayed", (report.tasks.len() - ran.len()) as u64);
    let Ok(timed) = tests.timed(run) else {
        return;
    };
    let at = |time: &Option<String>| {
        chrono::DateTime::parse_from_rfc3339(time.as_deref()?)
            .ok()
            .map(std::time::SystemTime::from)
    };
    let checks: Vec<telemetry::Check> = ran
        .iter()
        .filter_map(|t| {
            let timed = timed.iter().find(|x| x.target == t.task)?;
            Some(telemetry::Check {
                task: t.task.clone(),
                outcome: match t.outcome {
                    Outcome::Pass => "pass",
                    Outcome::Fail => "fail",
                },
                started: at(&timed.started)?,
                ended: at(&timed.ended)?,
            })
        })
        .collect();
    telemetry::checks(&span, &checks);
}

/// Where a `sluice exec` that `sluice host` runs had got when the host
/// process handed over: what the next host process needs to follow its
/// run on from there, as the run passes to it
/// (`sluices-runs-end-with-its-host-process@8c04415934c9`). The image that
/// hands over writes it and the next one, of a newer sluice, reads it, so
/// a field added later is read with its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carried {
    /// The worktree, as its canonical path.
    pub worktree: String,
    /// The branch's revision whose policy the run is held to.
    pub base: Rev,
    /// The worktree as it was when the command began, which what the run
    /// records is read against.
    pub session: Session,
    /// What the run runs: the checks or the command, or the replays the
    /// first run left unproven, run again.
    pub work: SessionWork,
    /// Where the worktree's own changes are read from.
    #[serde(default)]
    pub since: Option<Rev>,
    /// What the forecast said, as the JSON document gives it.
    #[serde(default)]
    pub forecast: Option<serde_json::Value>,
    /// The age of this host's copy of the remote the branch is on, as the
    /// run read the branch from it; `None` for a branch in this host's own
    /// refs, and for a run an older image passed on, which kept none.
    #[serde(default)]
    pub copy: Option<CopyAge>,
    /// The first run, finished, where `work` runs its replays again.
    #[serde(default)]
    pub first: Option<FirstRun>,
    /// The gate's checks the run leaves out, each with where it runs, as
    /// the JSON document gives them
    /// (`a-branchs-gate-is-its-policys@644db2454dbc`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<LeftOut>,
    /// Where it is: waiting for room, or following its run.
    pub at: At,
}

/// A required check a worktree's run leaves out, and where it runs: the
/// places the policy's `[runs_on]` lets it run in, none of them this host, or
/// else the systems the gate requires it on, none of them this host's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    pub check: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub places: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<String>,
}

impl LeftOut {
    /// Each check `plan` leaves out of a worktree's run.
    fn of(plan: &SessionPlan) -> Vec<LeftOut> {
        plan.left_out()
            .into_iter()
            .map(|(check, elsewhere)| match elsewhere {
                Elsewhere::Places(places) => LeftOut {
                    check,
                    places: places.iter().map(ToString::to_string).collect(),
                    systems: Vec::new(),
                },
                Elsewhere::Systems(systems) => LeftOut {
                    check,
                    places: Vec::new(),
                    systems,
                },
            })
            .collect()
    }

    /// `left out: <check> runs only in <places>`, or `runs only on
    /// <systems>`.
    fn line(&self) -> String {
        match self.places.is_empty() {
            false => format!(
                "left out: {} runs only in {}",
                self.check,
                self.places.join(", ")
            ),
            true => format!(
                "left out: {} runs only on {}",
                self.check,
                self.systems.join(", ")
            ),
        }
    }

    /// Why a run that leaves out every one of `left` runs nothing here.
    fn none_here(left: &[LeftOut]) -> &'static str {
        let pools = left.iter().any(|l| !l.places.is_empty());
        let systems = left.iter().any(|l| l.places.is_empty());
        match (pools, systems) {
            (true, false) => "ran nothing: every required check runs only in a pool",
            (false, _) => "ran nothing: every required check runs only on another system",
            (true, true) => {
                "ran nothing: every required check runs only in a pool or on another system"
            }
        }
    }
}

/// A session's first run, finished, whose replays run again: its place
/// and run, which its end is told by, and what it left.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstRun {
    pub place: Place,
    pub run: RunHandle,
    pub finished: Finished,
}

/// Where a `sluice exec` is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum At {
    /// Waiting for room in the host's bound, having said why.
    Waiting {
        told: crate::host_process::room::Told,
    },
    /// Following its run.
    Running(Following),
}

/// A run being followed: its place and run, how much of its output its
/// client has been sent, and its tasks as last kept on its record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Following {
    pub place: Place,
    pub run: RunHandle,
    /// The bytes of the run's output sent so far.
    #[serde(default)]
    pub shown: usize,
    /// The output's line not yet ended, and what a secret may begin in,
    /// held until the rest is printed.
    #[serde(default)]
    pub held: String,
    #[serde(default)]
    pub tasks: Vec<TaskProgress>,
}

impl Following {
    fn of(place: Place, run: RunHandle) -> Following {
        Following {
            place,
            run,
            shown: 0,
            held: String::new(),
            tasks: Vec::new(),
        }
    }
}

/// The error a `sluice exec` ends with where the host process that runs
/// it hands over at one of its pauses: where it had got, which the next
/// host process follows on from. Nothing of its run ends.
#[derive(Debug)]
pub struct HandedOver(pub Box<Carried>);

/// The error a `sluice exec` ends with where its caller stopped it while it
/// only waited for the store, and was answered then: nobody hears it, and it
/// does nothing more on the worktree, which may have a newer run.
#[derive(Debug)]
pub struct Parted;

impl std::fmt::Display for Parted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("its caller was answered before its results were recorded")
    }
}

impl std::error::Error for Parted {}

impl std::fmt::Display for HandedOver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the host process hands over, and passes on the run of {}",
            self.0.worktree
        )
    }
}

impl std::error::Error for HandedOver {}

/// How a run's start went.
enum Started {
    Run(Place, RunHandle),
    /// Ctrl-C gave the room or the wait back, nothing started.
    Stopped,
    /// The host process hands over: nothing started.
    HandedOver,
}

impl Exec<'_> {
    /// The command, or where `carried` names one, the run a host process
    /// that handed over passed on, followed on from where it had got.
    pub fn run(
        &self,
        s: &Sluice<'_>,
        carried: Option<Carried>,
        out: &mut dyn Write,
    ) -> Result<i32> {
        let code = match carried {
            None => self.exec(s, out)?,
            Some(carried) => self.resume(s, carried, out)?,
        };
        if self.release && code != CONFLICT {
            release(s, self.host, &self.worktree, false, self.json, out)?;
        }
        Ok(code)
    }

    fn exec(&self, s: &Sluice<'_>, out: &mut dyn Write) -> Result<i32> {
        let seams = s.seams();
        let json = self.json;
        let worktree = match self.host.worktree(&self.worktree) {
            Ok(w) => w,
            Err(e) => {
                let text = format!("refused: {} is not a worktree: {e:#}", self.worktree);
                told::tell(out, json, Kind::Refused, &text, &[])?;
                return Ok(CONFLICT);
            }
        };
        let session = match seams.driver.session(&worktree) {
            Ok(x) => x,
            Err(e) => {
                let text = format!("refused: {} is not a worktree: {e:#}", self.worktree);
                told::tell(out, json, Kind::Refused, &text, &[])?;
                return Ok(CONFLICT);
            }
        };
        let plan: SessionPlan = match s.session_plan(&self.branch)? {
            Ok(p) => p,
            Err(SessionRefusal::NoBranch) => {
                let text = not_held(self.host, self.pushers, &self.branch)?;
                told::tell(out, json, Kind::Refused, &text, &overview())?;
                return Ok(CONFLICT);
            }
            Err(SessionRefusal::NotManaged) => {
                let text = format!(
                    "refused: no [branches] table in .config/sluice.toml on {} names it",
                    self.branch
                );
                told::tell(out, json, Kind::Refused, &text, &overview())?;
                return Ok(CONFLICT);
            }
        };
        // The worktree's run holds the gate's checks that may run on this
        // host by the signer it signs as
        // (`a-branchs-gate-is-its-policys@c9ed6f99ab85`). It is on this
        // host, of this host's system, so it leaves out each check the
        // policy keeps to places this host is none of
        // (`a-policy-lists-where-a-check-may-run@840893b4924b`) and each the
        // gate requires only on other systems; where it leaves out every
        // required check, nothing runs here.
        let left_out = match self.command.is_empty() {
            true => LeftOut::of(&plan),
            false => Vec::new(),
        };
        let none_here = !left_out.is_empty() && plan.held().is_empty();
        // Nothing runs on a host that cannot keep its credentials from a
        // run, a command after `--` among it
        // (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`).
        if !none_here {
            if let Some(why) = s.session_unheld()? {
                told::tell(out, json, Kind::Refused, &format!("refused: {why}"), &[])?;
                return Ok(CONFLICT);
            }
        }
        // The branch's tests on a host that lacks what they ask of it, a
        // container engine, are refused, nothing run or recorded
        // (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`); a
        // command after `--` is the session's own.
        if self.command.is_empty() && !none_here {
            if let Some(why) = s.session_unmet(&plan)? {
                let text = format!(
                    "refused: {why}; {}'s tests \
                     ask for one ([executor] docker = true)",
                    self.branch
                );
                told::tell(out, json, Kind::Refused, &text, &[])?;
                return Ok(CONFLICT);
            }
            // The branch's checks on a host whose signer the branch trusts
            // but may not claim this host's system are refused, nothing run
            // or recorded, since its gate would count none of their passes
            // (`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`);
            // a command records nothing, and is never refused for it.
            if let Some(u) = s.session_uncounted(&plan)? {
                let text = uncounted_text(&u, &self.branch);
                told::tell(out, json, Kind::Refused, &text, &[])?;
                return Ok(CONFLICT);
            }
        }
        // The branch was read from this host's copy of its remote, with
        // nothing fetched: said first, with how old the copy is
        // (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
        // item 2).
        let copy = copy_of(self.host, self.pushers, &self.branch)?;
        if let Some(copy) = &copy {
            say(out, json, &copy_line(&self.branch, &plan.base, copy))?;
        }
        // A session's place whose worktree is gone is released by the next
        // run on the host, before this one
        // counts (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
        tell_abandoned(out, json, &s.release_abandoned()?)?;
        crate::preview::tell_dropped(out, json, &s.release_unusable_previews()?)?;
        // Told before it runs whether its head would form if submitted now.
        // It decides nothing
        // (`a-forecast-forms-what-a-submit-would-and-changes-nothing`), so
        // one that cannot be formed, as on work this host lacks, which it
        // does not fetch, is passed over, and the run goes on either way.
        let forecast = s.session_forecast(&plan, &session).ok().flatten();
        if let Some(f) = &forecast {
            if matches!(f.forecast, Forecast::Conflict { .. }) {
                say(out, json, &crate::forecast_text(f, &self.branch))?;
            }
        }
        let forecast = forecast.as_ref().map(crate::forecast_json);
        let command = (!self.command.is_empty()).then(|| shell_line(&self.command));
        let work = s.session_work(&plan, &session, command.as_deref())?;
        for l in &left_out {
            say(out, json, &l.line())?;
        }
        // Where the worktree's own changes are read from.
        let since = match &work {
            SessionWork::Checks { since, .. } => since.clone(),
            SessionWork::Command(_) | SessionWork::Again(_) => None,
        };
        let carried = Carried {
            worktree,
            base: plan.base.clone(),
            session,
            work,
            since,
            forecast,
            copy,
            first: None,
            left_out,
            at: At::Waiting {
                told: Default::default(),
            },
        };
        if none_here {
            say(out, json, LeftOut::none_here(&carried.left_out))?;
            self.finish(
                out,
                None,
                &[],
                false,
                None,
                &Default::default(),
                &carried,
                LANDED,
                (&[], None),
            )?;
            return Ok(LANDED);
        }
        say(out, json, &opening(&carried.work, &self.branch, &plan.base))?;
        self.carry_on(s, out, &plan, carried)
    }

    /// The run a host process that handed over passed on, followed on from
    /// where it had got, held to the plan of the branch's revision it
    /// started under.
    fn resume(&self, s: &Sluice<'_>, carried: Carried, out: &mut dyn Write) -> Result<i32> {
        let plan = match s.session_plan_at(&self.branch, carried.base.clone())? {
            Ok(plan) => plan,
            Err(_) => anyhow::bail!(
                "{} at {} names no policy for its run, which the host process took in a \
                 hand-over",
                self.branch,
                carried.base.short()
            ),
        };
        self.carry_on(s, out, &plan, carried)
    }

    /// The run of `c.work`, from where `c` says it is: room asked for, the
    /// run followed, and what it finished with recorded, the replays it
    /// left unproven run again. Where the host process hands over at a
    /// pause, it ends with [`HandedOver`], where it had got.
    ///
    /// Where the run again never finished, what the first run ran itself is
    /// recorded all the same.
    fn carry_on(
        &self,
        s: &Sluice<'_>,
        out: &mut dyn Write,
        plan: &SessionPlan,
        mut c: Carried,
    ) -> Result<i32> {
        let ended = self.to_its_end(s, out, plan, &mut c);
        let goes_on = matches!(&ended, Err(e) if e.is::<HandedOver>());
        if let Some(mut first) = c.first.filter(|_| !goes_on) {
            if !first.finished.unrecorded.is_empty() {
                let mut answer = match &ended {
                    Ok(code) => self.parting(&c.session.head, None, *code),
                    Err(e) => crate::host_process::reads::failed(&format!("{e:#}"), self.json),
                };
                if ended.is_err() {
                    answer.stderr.push(self.not_yet(&c.session.head));
                }
                self.pause.may_part(answer);
            }
            let recorded = s.record_rest(plan, &c.session.head, &mut first.finished);
            if self.pause.parted() {
                return Err(unheard(&first.finished.recorded));
            }
            if recorded {
                // The run ended already, whoever still hears this.
                let _ = self.recorded(out, &c.session.head, first.finished.recorded);
            }
        }
        ended
    }

    fn to_its_end(
        &self,
        s: &Sluice<'_>,
        out: &mut dyn Write,
        plan: &SessionPlan,
        c: &mut Carried,
    ) -> Result<i32> {
        let json = self.json;
        let command = !self.command.is_empty();
        loop {
            let again = c.first.is_some();
            let mut following = match &mut c.at {
                At::Running(following) => following.clone(),
                At::Waiting { told } => {
                    match self.start(s, out, plan, &c.worktree, &c.session, &c.work, told)? {
                        Started::Run(place, run) => {
                            if !again {
                                self.ports(out, &place)?;
                            }
                            Following::of(place, run)
                        }
                        Started::Stopped => {
                            let words = match again {
                                false => "stopped: nothing ran",
                                true => "stopped: the replays were not run again",
                            };
                            say(out, json, words)?;
                            return Ok(STOPPED);
                        }
                        Started::HandedOver => return Err(HandedOver(Box::new(c.clone())).into()),
                    }
                }
            };
            let followed = self.follow(s, out, &c.worktree, &c.session, &c.work, &mut following)?;
            let report = match followed {
                Followed::Finished(r) => r,
                Followed::Stopped => {
                    let words = match again {
                        false => "stopped: the run was ended; nothing recorded",
                        true => "stopped: the run again was ended; nothing of it recorded",
                    };
                    say(out, json, words)?;
                    return Ok(STOPPED);
                }
                Followed::Lost => {
                    self.finish(
                        out,
                        None,
                        &[],
                        false,
                        None,
                        &following.place.env,
                        c,
                        FAILED,
                        (&[], None),
                    )?;
                    return Ok(FAILED);
                }
                Followed::HandedOver => {
                    c.at = At::Running(following);
                    return Err(HandedOver(Box::new(c.clone())).into());
                }
            };
            // Recorded only when the worktree holds exactly its
            // head (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`),
            // and only a run of the checks; never a run that hit its time
            // limit. Told as the core read it: a check that did not pass, after
            // which the host lost what the run asked of it, is told as not run.
            let started = SessionStart {
                place: following.place.clone(),
                run: following.run.clone(),
            };
            let (place, run, finished) = match c.first.clone() {
                None => {
                    let mut finished =
                        s.read_session(plan, &c.session, &started, command, &report)?;
                    // A replay no pass the gate counts proved runs again, here,
                    // with no replay, waiting for room as the first run did
                    // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`);
                    // the two runs are told as one.
                    if !finished.unproven.is_empty() {
                        unkept(
                            finished
                                .unkept
                                .take()
                                .map_or(Ok(()), |e| Err(anyhow::anyhow!(e))),
                        );
                        let again = SessionWork::Again(
                            finished.unproven.iter().map(|u| u.task.clone()).collect(),
                        );
                        let opening = opening(&again, &self.branch, &plan.base);
                        c.work = again;
                        c.first = Some(FirstRun {
                            place: following.place,
                            run: following.run,
                            finished,
                        });
                        c.at = At::Waiting {
                            told: Default::default(),
                        };
                        say(out, json, &opening)?;
                        continue;
                    }
                    (following.place, following.run, finished)
                }
                Some(first) => {
                    let finished =
                        s.read_run_again(plan, &c.session, &started, &report, &first.finished)?;
                    c.first = None;
                    (first.place, first.run, finished)
                }
            };
            return self.conclude(s, out, plan, c, &place, &run, finished);
        }
    }

    /// The ports a run's place holds, said once it starts.
    fn ports(&self, out: &mut dyn Write, place: &Place) -> Result<()> {
        let ports: Vec<String> = place
            .env
            .iter()
            .filter(|(k, _)| k.starts_with("SLUICE_PORT_"))
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        if !ports.is_empty() {
            say(out, self.json, &format!("ports: {}", ports.join(" ")))?;
        }
        Ok(())
    }

    /// What a finished run is told with, by its first run, `place` and
    /// `run`: its summary, what it recorded, and its exit. The store may keep
    /// it waiting, so the summary comes before the store is given anything.
    #[allow(clippy::too_many_arguments)]
    fn conclude(
        &self,
        s: &Sluice<'_>,
        out: &mut dyn Write,
        plan: &SessionPlan,
        c: &Carried,
        place: &Place,
        run: &RunHandle,
        mut finished: Finished,
    ) -> Result<i32> {
        let json = self.json;
        let command = !self.command.is_empty();
        let report = finished.report.clone();
        // Told before the place can be released, while the runner's records
        // in it stand.
        spans(s.seams().tests, run, &self.branch, &report);
        let told = self.summary(out, &report, command, &finished.quarantined);
        // The list could not be read, so each failure counted, and that is
        // said with the run.
        let told = told.and_then(|()| match &finished.quarantine_unread {
            Some(why) => say(out, json, &words::quarantine_unread(why)),
            None => Ok(()),
        });
        let told = told.and_then(|()| Ok(out.flush()?));
        let code = match command {
            true => self
                .host
                .run_dir(run)
                .and_then(|d| crate::runs::ended(&d).ok().flatten())
                .and_then(|e| (!e.timed_out).then_some(e.exit).flatten())
                .unwrap_or(if passed(&report) { LANDED } else { FAILED }),
            false if passed(&report) => LANDED,
            false => FAILED,
        };
        let missing = report.missing.clone();
        let (quarantined, unread) = (
            finished.quarantined.clone(),
            finished.quarantine_unread.clone(),
        );
        let document = |recorded: bool| {
            self.document(
                Some(&report),
                &missing,
                recorded,
                Some(report.timed_out),
                &place.env,
                c,
                code,
                (&quarantined, unread.as_deref()),
            )
        };
        let head = &c.session.head;
        if !finished.unrecorded.is_empty() {
            let answer = self.parting(head, Some(document(false)), code);
            self.pause.may_part(answer);
        }
        // Recorded though nobody hears it any more.
        let recorded = s.record_rest(plan, head, &mut finished);
        if self.pause.parted() {
            return Err(unheard(&finished.recorded));
        }
        if recorded {
            s.leave_recorded(plan, &c.session, &place.name, &mut finished);
        }
        told?;
        unkept(finished.unkept.map_or(Ok(()), |e| Err(anyhow::anyhow!(e))));
        let recorded = self.recorded(out, head, finished.recorded)?;
        if json {
            writeln!(out, "{}", crate::json::line(&document(recorded)))?;
        }
        Ok(code)
    }

    /// What a caller is told that stops the command while the store has not
    /// taken the results of its run at `head` yet.
    fn not_yet(&self, head: &Rev) -> String {
        let mut words = format!(
            "not recorded yet: the store has not taken the results for {}; sluice host goes on \
             recording them",
            head.short()
        );
        if self.release {
            words += "; the worktree is not released: run sluice release in it";
        }
        words
    }

    /// The answer for that caller: those words, `document` where the command
    /// has one, and the exit `code` of the checks.
    fn parting(
        &self,
        head: &Rev,
        document: Option<serde_json::Value>,
        code: i32,
    ) -> crate::host_process::protocol::Output {
        let words = self.not_yet(head);
        let (stdout, stderr) = match (self.json, document) {
            (false, _) => (format!("{words}\n"), Vec::new()),
            (true, None) => (String::new(), vec![words]),
            (true, Some(mut document)) => {
                document["not_recorded_yet"] = serde_json::json!(words);
                (format!("{}\n", crate::json::line(&document)), vec![words])
            }
        };
        crate::host_process::protocol::Output {
            stdout,
            stderr,
            code,
            pass: None,
        }
    }

    /// Says what was recorded of a run at `head`, and whether all of it was.
    fn recorded(&self, out: &mut dyn Write, head: &Rev, recorded: Recorded) -> Result<bool> {
        let json = self.json;
        Ok(match recorded {
            Recorded::Written(n) => {
                let head = head.short();
                let text = match n {
                    0 => format!("recorded already under their keys for {head}"),
                    1 => format!("recorded 1 result under its key for {head}"),
                    n => format!("recorded {n} results under their keys for {head}"),
                };
                say(out, json, &text)?;
                true
            }
            Recorded::NotClean => {
                say(out, json, "not recorded: worktree is not clean")?;
                false
            }
            Recorded::Changed { moved_to, paths } => {
                say(out, json, &changed_text(head, moved_to.as_ref(), &paths))?;
                false
            }
            Recorded::Refused { kept, why } => {
                let text = match kept {
                    0 => format!("not recorded: {why}"),
                    1 => format!("not all recorded, 1 result stands: {why}"),
                    n => format!("not all recorded, {n} results stand: {why}"),
                };
                say(out, json, &text)?;
                false
            }
            Recorded::Nothing => false,
        })
    }

    /// Room for a run of `work` asked of the host process, which holds the
    /// host's bound for every repository, waiting in its order while it
    /// says why; a start refused at the bound asks again, in the place it
    /// had. The run is
    /// started and kept on the host's records of its session runs. Nothing
    /// starts where Ctrl-C gave the room or the wait back, or where the
    /// host process hands over.
    #[allow(clippy::too_many_arguments)]
    fn start(
        &self,
        s: &Sluice<'_>,
        out: &mut dyn Write,
        plan: &SessionPlan,
        worktree: &str,
        session: &Session,
        work: &SessionWork,
        told: &mut crate::host_process::room::Told,
    ) -> Result<Started> {
        let json = self.json;
        let here = crate::host_process::Here {
            s,
            host: self.host,
            pulls: &(),
            clock: self.clock,
        };
        // The run counts for its whole worktree in the host's line, whichever
        // of its folders it is asked from; everything else keeps the folder.
        let top = self.host.working_copy(worktree)?;
        // Kept until the run has started, so a refused start waits where it
        // stood in the line.
        let mut holding = self.host.host_process().hold(
            &here,
            &crate::host_process::protocol::PartAsk {
                kind: sluice_seams::RunKind::Session,
                place: top.unwrap_or_else(|| worktree.to_string()),
                branch: self.branch.clone(),
                cost: plan.cost_of(work),
            },
        )?;
        loop {
            let part = loop {
                match holding.next(std::time::Duration::from_millis(100))? {
                    Some(crate::host_process::Holds::Held(part)) => break part,
                    Some(crate::host_process::Holds::Waiting(why)) => {
                        if let Some(words) = told.first(why) {
                            say(out, json, words)?;
                        }
                    }
                    None => {}
                }
                if self.pause.handing_over() {
                    return Ok(Started::HandedOver);
                }
                if !self.pause.pause() {
                    return Ok(Started::Stopped);
                }
            };
            let _guard = s.seams().state.wait_lock(&self.branch)?;
            match s.start_session(plan, worktree, &session.head, work, part) {
                Ok(started) => {
                    let (place, run) = (started.place, started.run);
                    let held = self.host.lock_sessions()?;
                    self.host.begin_session(
                        held.as_ref(),
                        &SessionRun {
                            worktree: worktree.to_string(),
                            place: place.name.clone(),
                            branch: self.branch.clone(),
                            pid: std::process::id(),
                            started: self
                                .clock
                                .now()
                                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                            run_dir: self.host.run_dir(&run).unwrap_or_default(),
                            command: work.command().map(str::to_string),
                            tasks: Vec::new(),
                        },
                    )?;
                    return Ok(Started::Run(place, run));
                }
                Err(e) if e.downcast_ref::<AtBound>().is_some() => {
                    if let Some(words) = told.first(crate::host_process::room::Why::Full) {
                        say(out, json, words)?;
                    }
                    if self.pause.handing_over() {
                        return Ok(Started::HandedOver);
                    }
                    if !self.pause.pause() {
                        return Ok(Started::Stopped);
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// A started run followed to its end, from where `following` says it
    /// got: its output as it comes and its tasks as they go, kept on its
    /// record and in `following`. Ctrl-C ends it, and a run ended so, or
    /// lost, is left on the worktree as it ended. Where the host process
    /// hands over, it stops following at its next pause, its output sent
    /// so far, and the run goes on.
    fn follow(
        &self,
        s: &Sluice<'_>,
        out: &mut dyn Write,
        worktree: &str,
        session: &Session,
        work: &SessionWork,
        following: &mut Following,
    ) -> Result<Followed> {
        let json = self.json;
        let seams = s.seams();
        let command = work.command().is_some();
        let run = following.run.clone();
        let dir = self.host.run_dir(&run);
        let log = dir.as_ref().map(|d| d.join("out.log"));
        let mut scrub = Scrub::of_run(dir.as_deref());
        let progress = loop {
            let p = seams.tests.progress(&run)?;
            let ended = !matches!(p, Progress::Running);
            // Its own shell writes what its toolchain gave it once it has
            // entered it, which can be after this began to follow.
            if scrub.is_err() {
                scrub = Scrub::of_run(dir.as_deref());
            }
            show(out, json, log.as_deref(), &scrub, following, ended)?;
            if ended {
                break p;
            }
            // Where its tasks have got, kept on its record for a person to
            // read. They decide nothing, so one that cannot be read or kept
            // is passed over.
            if let Ok(tasks) = seams.tests.tasks(&run) {
                if tasks != following.tasks && self.host.session_tasks(worktree, &tasks).is_ok() {
                    following.tasks = tasks;
                }
            }
            if self.pause.handing_over() {
                return Ok(Followed::HandedOver);
            }
            if !self.pause.pause() {
                self.host.end_run(&run)?;
                show(out, json, log.as_deref(), &scrub, following, true)?;
                self.host.end_session(worktree)?;
                unkept(s.session_ended(
                    &following.place.name,
                    &session.head,
                    command,
                    RunOutcome::Stopped,
                ));
                return Ok(Followed::Stopped);
            }
        };
        self.host.end_session(worktree)?;
        match progress {
            Progress::Finished(r) => Ok(Followed::Finished(r)),
            _ => {
                unkept(s.session_ended(
                    &following.place.name,
                    &session.head,
                    command,
                    RunOutcome::Lost,
                ));
                say(
                    out,
                    json,
                    "lost: the run's supervisor stopped before it reported",
                )?;
                Ok(Followed::Lost)
            }
        }
    }

    fn summary(
        &self,
        out: &mut dyn Write,
        report: &RunReport,
        command: bool,
        quarantined: &[sluice_core::verdict::QuarantinedCheck],
    ) -> Result<()> {
        let json = self.json;
        if report.timed_out {
            return say(out, json, "timed out");
        }
        // No outcome (`a-check-the-run-did-not-judge-has-no-outcome`), so
        // nothing of it is recorded.
        for n in &report.not_run {
            say(
                out,
                json,
                &format!("could not run: {}: {}", n.task, n.reason),
            )?;
        }
        if command {
            return Ok(());
        }
        // A task a check was failed by failed as a check does, and the
        // check it failed is named after it, never as not
        // run (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
        let failed: Vec<&str> = report
            .tasks
            .iter()
            .chain(&report.dependencies)
            .filter(|t| t.outcome == Outcome::Fail)
            .map(|t| t.task.as_str())
            .collect();
        if !failed.is_empty() {
            say(out, json, &format!("failed: {}", failed.join(", ")))?;
        }
        for f in &report.failed_by {
            say(
                out,
                json,
                &format!("  {}", words::failed_by(&f.task, &f.by, 0)),
            )?;
        }
        if !report.missing.is_empty() {
            say(
                out,
                json,
                &format!("not run: {}", report.missing.join(", ")),
            )?;
        }
        // Each check passed over its quarantined tests' failures, named
        // with them, as the gate reads it.
        for q in quarantined {
            say(out, json, &words::quarantined_check(&q.task, &q.tests))?;
        }
        if passed(report) {
            let n = report.tasks.len();
            let tasks = if n == 1 { "task" } else { "tasks" };
            // The replays among them, counted where there are any.
            let replayed = report
                .tasks
                .iter()
                .filter(|t| matches!(t.source, sluice_seams::Source::Replayed { .. }))
                .count();
            match replayed {
                0 => say(out, json, &format!("passed: {n} {tasks}"))?,
                k => say(out, json, &format!("passed: {n} {tasks} ({k} replayed)"))?,
            }
        }
        if !report.not_run.is_empty() {
            say(
                out,
                json,
                "nothing was recorded for a test that could not run: once the host can run it, run again",
            )?;
        }
        // What the sandbox refused the run, beside its fails, which
        // stand (`a-fail-stands-whatever-the-sandbox-refused`).
        if let Some(words) = &report.refused {
            say(out, json, words)?;
        }
        // What the sandbox refused could not be read, so the run was read
        // as refused nothing, and that is said with the run.
        if let Some(why) = &report.refusals_unread {
            say(out, json, &words::refusals_unread(why))?;
        }
        Ok(())
    }

    /// `--json`: the one document on stdout.
    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        out: &mut dyn Write,
        report: Option<&RunReport>,
        missing: &[String],
        recorded: bool,
        timed_out: Option<bool>,
        env: &std::collections::BTreeMap<String, String>,
        c: &Carried,
        code: i32,
        (quarantined, quarantine_unread): (&[sluice_core::verdict::QuarantinedCheck], Option<&str>),
    ) -> Result<()> {
        if self.json {
            let document = self.document(
                report,
                missing,
                recorded,
                timed_out,
                env,
                c,
                code,
                (quarantined, quarantine_unread),
            );
            writeln!(out, "{}", crate::json::line(&document))?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn document(
        &self,
        report: Option<&RunReport>,
        missing: &[String],
        recorded: bool,
        timed_out: Option<bool>,
        env: &std::collections::BTreeMap<String, String>,
        c: &Carried,
        code: i32,
        (quarantined, quarantine_unread): (&[sluice_core::verdict::QuarantinedCheck], Option<&str>),
    ) -> serde_json::Value {
        let results = |of: &[sluice_seams::TaskResult]| -> Vec<serde_json::Value> {
            of.iter()
                .map(|t| {
                    serde_json::json!({
                        "task": t.task,
                        "hash": t.hash,
                        "outcome": t.outcome,
                        "recorded": recorded && matches!(t.source, sluice_seams::Source::Ran { .. }),
                        "replayed": matches!(t.source, sluice_seams::Source::Replayed { .. }),
                    })
                })
                .collect()
        };
        let tasks = results(report.map(|r| r.tasks.as_slice()).unwrap_or_default());
        // Each task a check was failed by, as `tasks` has a check, and
        // each check so failed; neither is in `missing`.
        let dependencies = results(
            report
                .map(|r| r.dependencies.as_slice())
                .unwrap_or_default(),
        );
        let ports: serde_json::Map<String, serde_json::Value> = env
            .iter()
            .filter(|(k, _)| k.starts_with("SLUICE_PORT_"))
            .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
            .collect();
        let mut doc = serde_json::json!({
                "branch": self.branch,
                "since": c.since.as_ref().map(Rev::as_str),
                "tasks": tasks,
                "dependencies": dependencies,
                "failed_by": report.map(|r| r.failed_by.as_slice()).unwrap_or_default(),
                "missing": missing,
                "not_run": report.map(|r| r.not_run.as_slice()).unwrap_or_default(),
                "timed_out": timed_out.unwrap_or(false),
                "ports": ports,
                "forecast": c.forecast,
                "copy": c.copy,
                "left_out": c.left_out,
                "exit": code,
        });
        // Each check passed over its quarantined tests, and why the list
        // could not be read, where there are.
        if !quarantined.is_empty() {
            doc["quarantined"] = serde_json::json!(quarantined);
        }
        if let Some(why) = quarantine_unread {
            doc["quarantine_unread"] = serde_json::json!(why);
        }
        doc
    }
}

/// The end of a run whose caller was answered before `recorded` came: only
/// the host's log still says where its results were refused.
fn unheard(recorded: &Recorded) -> anyhow::Error {
    if let Recorded::Refused { kept, why } = recorded {
        tracing::warn!(kept, "a run's results were not all recorded: {why}");
    }
    Parted.into()
}

/// `sluice release`: release the session's place of the worktree `dir`, at
/// its session's or driver's asking, since sluice never releases a
/// session's place itself
/// (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
/// Where sluice holds a place for `dir`, the release command is the
/// policy's, read from its branch's current revision as this host last
/// fetched it, with nothing fetched; only when the branch cannot be read is
/// it the one the last run carried, and the output says so. A release that
/// fails leaves the place held with what failed
/// (`a-failed-release-holds-its-place-and-never-its-branch`); with
/// `accept`, the place is freed with nothing run and the worktree left.
///
/// Where sluice holds nothing for it, the worktree released is the top of
/// the git worktree that holds `dir`, by the same path: the release
/// command is the one the repository's default branch's policy names at
/// its current revision as this host last fetched it, run with no ports,
/// and nothing is kept for the worktree once it answers
/// (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process`),
/// so `sluice release` runs it again when asked again. It says `nothing to
/// release` only where that policy names no release command, or where `dir`
/// is in no worktree of the repository; a default branch or a policy that
/// cannot be read fails it.
///
/// On macOS, what a person started in the worktree by hand is never ended.
/// Where it still has the worktree as its folder once the release is done,
/// it is named after the answer, by its number and its program, and nobody is
/// told to end what they did not start
/// (`an-agent-ends-only-the-processes-it-started@0512a79835ee`).
pub fn release(
    s: &Sluice<'_>,
    host: &dyn Host,
    dir: &str,
    accept: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<Release> {
    let seams = s.seams();
    let nothing = |out: &mut dyn Write, worktree: &str| -> Result<Release> {
        say(out, json, "nothing to release")?;
        Ok(Release {
            worktree: worktree.to_string(),
            released: false,
            accepted: false,
            failed: None,
        })
    };
    let still = |out: &mut dyn Write, worktree: &str| -> Result<()> {
        let found = host.standing_in(worktree);
        if found.is_empty() {
            return Ok(());
        }
        say(
            out,
            json,
            &format!(
                "still running in {worktree}, started by no run that sluice knows: {}. They may be a \
                 person's, another agent's or your own helpers: {}, and leave the worktree in \
                 place while the others run",
                crate::runs::left::said(&found),
                crate::runs::left::ONLY_YOURS
            ),
        )
    };
    // A folder that has gone has nothing to release.
    let Ok(named) = host.worktree(dir) else {
        return nothing(out, dir);
    };
    let (worktree, adopted) = match seams.checkout.adopted(&named)? {
        Some(a) => (named, Some(a)),
        None => match host.working_copy(dir)? {
            None => return nothing(out, dir),
            Some(top) => {
                let adopted = seams.checkout.adopted(&top)?;
                (top, adopted)
            }
        },
    };
    let failed = |out: &mut dyn Write, worktree: String, failed: String| -> Result<Release> {
        say(
            out,
            json,
            &format!("could not release {worktree}: {failed}"),
        )?;
        Ok(Release {
            worktree,
            released: false,
            accepted: false,
            failed: Some(failed),
        })
    };
    let (name, policy) = match &adopted {
        Some(adopted) => {
            if accept {
                let freed = s.accept_session(&worktree, crate::BY_HAND)?;
                host.end_session(&worktree)?;
                if freed {
                    say(
                        out,
                        json,
                        &format!(
                            "freed {worktree} without its release command: its runs ended, its ports free; the worktree stays"
                        ),
                    )?;
                }
                still(out, &worktree)?;
                return Ok(Release {
                    worktree,
                    released: freed,
                    accepted: freed,
                    failed: None,
                });
            }
            let branch = &adopted.branch;
            let policy = match s.release_policy(branch) {
                Ok(p) => Some(p),
                Err(e) => {
                    say(
                        out,
                        json,
                        &format!(
                            "{branch} cannot be read ({e:#}): running the release command saved with the last run"
                        ),
                    )?;
                    None
                }
            };
            (adopted.name.clone(), policy)
        }
        // `--accept-failure` frees a hold, and sluice holds nothing here.
        None if accept => return nothing(out, &worktree),
        None => {
            // sluice holds nothing that names the branch the worktree was
            // taken off, so the default branch's policy releases it, read
            // at its current revision.
            let Some(default) = host.default_branch()? else {
                return failed(
                    out,
                    worktree,
                    "the repository's HEAD names no branch whose policy names its release command"
                        .into(),
                );
            };
            let branch = default.branch;
            match s.release_policy(&branch) {
                Ok(p) => (format!("{}{worktree}", crate::runs::SESSION), Some(p)),
                Err(e) => {
                    return failed(
                        out,
                        worktree,
                        format!(
                            "{branch} cannot be read ({e:#}), so its release command is not known"
                        ),
                    )
                }
            }
        }
    };
    let released = match seams.checkout.release_session(&name, policy.as_ref()) {
        Ok(r) => r,
        Err(e) => {
            let words = format!("{e:#}");
            // The one under way says how it went, and holds the place where
            // it fails. One whose failure was accepted is freed by who
            // accepted it.
            if sluice_seams::release_under_way(&e) || sluice_seams::release_accepted(&e) {
                return failed(out, worktree, words);
            }
            let then = match adopted {
                Some(_) => "it keeps its ports until `sluice release` runs again, or `sluice release --accept-failure` frees it without",
                None => "sluice holds nothing for it: `sluice release` runs its release command again",
            };
            say(
                out,
                json,
                &format!("could not release {worktree}: {words}\n{then}"),
            )?;
            return Ok(Release {
                worktree,
                released: false,
                accepted: false,
                failed: Some(words),
            });
        }
    };
    let nothing_run = matches!(released, Released::Nothing);
    if adopted.is_some() || !nothing_run {
        host.end_session(&worktree)?;
    }
    if nothing_run {
        let release = nothing(out, &worktree)?;
        still(out, &worktree)?;
        return Ok(release);
    }
    say(
        out,
        json,
        &format!("released {worktree}: its runs ended, the release command run, its ports free"),
    )?;
    still(out, &worktree)?;
    Ok(Release {
        worktree,
        released: true,
        accepted: false,
        failed: None,
    })
}

/// Why a run in a worktree that changed while it ran was not
/// recorded (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`):
/// the commit it moved to, and up to five of the paths beyond its head,
/// which a check may have written itself.
pub fn changed_text(
    head: &sluice_seams::Rev,
    moved_to: Option<&sluice_seams::Rev>,
    paths: &[String],
) -> String {
    let mut parts = Vec::new();
    if let Some(to) = moved_to {
        parts.push(format!(
            "the worktree moved from {} to {} while the run ran",
            head.short(),
            to.short()
        ));
    }
    if !paths.is_empty() {
        let mut named = paths
            .iter()
            .take(5)
            .map(|p| path_of(p))
            .collect::<Vec<_>>()
            .join(", ");
        if paths.len() > 5 {
            named.push_str(&format!(" and {} more", paths.len() - 5));
        }
        parts.push(format!(
            "after the run of {} the worktree holds {named} beyond its head; \
             these may be the checks' own output, and if so, list them in .gitignore",
            head.short()
        ));
    }
    if parts.is_empty() {
        parts.push(format!(
            "the worktree could not be read after the run of {}",
            head.short()
        ));
    }
    format!("not recorded: {}", parts.join("; "))
}

/// How a run followed to its end ended.
enum Followed {
    Finished(RunReport),
    /// Ctrl-C ended it.
    Stopped,
    /// Its supervisor stopped before it reported, as said.
    Lost,
    /// The host process hands over, and the run goes on.
    HandedOver,
}

/// The run's output its client has not been sent yet, from its log, sent as
/// it comes, each line once it is whole, or under `--json` as sluice says a
/// line on stderr. It is cleaned by `scrub`, [`Scrub::of_run`], so what a
/// secret may begin in is held in `following` until its end is printed, or
/// until the `last` look
/// (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). Where a
/// secret is not known, the last look says why and where the output is kept.
fn show(
    out: &mut dyn Write,
    json: bool,
    log: Option<&Path>,
    scrub: &std::result::Result<Scrub, &str>,
    following: &mut Following,
    last: bool,
) -> Result<()> {
    let bytes = log.and_then(|l| std::fs::read(l).ok());
    if let Some(bytes) = bytes.filter(|b| b.len() > following.shown) {
        let text = String::from_utf8_lossy(&bytes[following.shown..]).into_owned();
        following.shown = bytes.len();
        following.held.push_str(&text);
    }
    let scrub = match scrub {
        Ok(scrub) => scrub,
        Err(why) => {
            let unsaid = last && !std::mem::take(&mut following.held).is_empty();
            return match log.filter(|_| unsaid) {
                Some(log) => say(out, json, &format!("{why} It is kept at {}", log.display())),
                None => Ok(()),
            };
        }
    };
    let whole = match last {
        true => following.held.len(),
        false => scrub.whole(&following.held),
    };
    if whole > 0 {
        let printed: String = following.held.drain(..whole).collect();
        let text = scrub.scrub(&printed);
        match json {
            true => {
                let text = text.strip_suffix('\n').unwrap_or(&text);
                text.split('\n').for_each(telemetry::say);
            }
            false => {
                out.write_all(text.as_bytes())?;
                out.flush()?;
            }
        }
    }
    match scrub.left().filter(|_| last && following.shown > 0) {
        Some(left) => say(out, json, &left),
        None => Ok(()),
    }
}

/// The age of this host's copy of the remote `branch` is on, by the route
/// [`Pushers`] gives it, as an entry of the overview's `copies`; `None` for
/// a branch in this host's own refs. A remote the host keeps no age of is
/// one never fetched on this host.
pub(crate) fn copy_of(
    host: &dyn Host,
    pushers: &dyn Pushers,
    branch: &str,
) -> Result<Option<CopyAge>> {
    let Some(pusher) = pushers.pusher(branch)? else {
        return Ok(None);
    };
    let copy = host
        .copies()?
        .into_iter()
        .find(|c| c.remote == pusher.remote);
    Ok(Some(copy.unwrap_or(CopyAge {
        remote: pusher.remote,
        ..CopyAge::default()
    })))
}

/// The refusal of `branch` where a read of it, which fetched nothing, found
/// no revision: for a branch on a remote, that this host's copy of the
/// remote holds no such branch, with how old the copy is, since a read that
/// did not fetch cannot tell that the remote lacks it; for one in this
/// host's own refs, that there is none
/// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
/// item 2).
pub(crate) fn not_held(host: &dyn Host, pushers: &dyn Pushers, branch: &str) -> Result<String> {
    Ok(match copy_of(host, pushers, branch)? {
        Some(copy) => format!(
            "refused: this host's copy of {} holds no {branch}: {}",
            copy.remote,
            copy.words()
        ),
        None => format!("refused: no branch {branch}"),
    })
}

/// The refusal of a run of `branch`'s checks on a host whose signer the
/// branch trusts but may not claim its system: one form for a signer with
/// `systems = []`, another for one whose `systems` lack this host's. A
/// signer naming systems may claim a run on a host the policy names no
/// system for, so the second form always has this host's system.
fn uncounted_text(u: &Uncounted, branch: &str) -> String {
    let signer = &u.signer;
    match u.home.as_deref().filter(|_| !u.systems.is_empty()) {
        None => format!(
            "refused: this host signs as {signer}, which {branch}'s policy lets claim no \
             system (systems = []), so {branch}'s gate would count none of its passes; a \
             host where agents run their checks signs as a signer that names its system \
             ([signing] signer)"
        ),
        Some(home) => format!(
            "refused: this host signs as {signer}, which {branch}'s policy lets claim only \
             {}, not {home}, the system this host is, so {branch}'s gate would count none of \
             its passes; name {home} in [signers.{signer}] systems, or sign as a signer that \
             names it ([signing] signer)",
            u.systems.join(", ")
        ),
    }
}

/// The line that says `branch` was read at `revision` from this host's
/// `copy`, and how old the copy is, in the overview's words.
pub(crate) fn copy_line(branch: &str, revision: &Rev, copy: &CopyAge) -> String {
    format!(
        "read {branch} at {} from this host's copy: {}",
        revision.short(),
        copy.words()
    )
}

/// What a run says it runs, first: a command, the replays it runs again,
/// or where the worktree's own changes are read from, the merge base of
/// its head on the branch, and the branch's revision where it moved on
/// past it.
fn opening(work: &SessionWork, branch: &str, base: &Rev) -> String {
    match work {
        SessionWork::Command(c) => format!("running {c}"),
        SessionWork::Again(checks) => format!(
            "replayed with no result sluice recorded: {}; running them again",
            checks.join(", ")
        ),
        SessionWork::Checks { since: None, .. } => format!(
            "running every required check: the worktree's head shares no history with {branch}"
        ),
        SessionWork::Checks {
            since: Some(since), ..
        } => {
            let mut line = format!(
                "running the checks the worktree's own changes affect since {} on {branch}",
                since.short()
            );
            if since != base {
                line.push_str(&format!(", now at {}", base.short()));
            }
            line
        }
    }
}

/// A result that could not be kept on the worktree is said on stderr,
/// and changes neither the run's exit nor what it printed.
fn unkept(kept: Result<()>) {
    if let Err(e) = kept {
        telemetry::say(&format!(
            "warning: the run's result could not be kept on the worktree: {e:#}"
        ));
    }
}

/// Every check the run named reported and passed, within its time limit;
/// a check failed by a task it depends on is no
/// pass (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
fn passed(report: &RunReport) -> bool {
    !report.timed_out && report.not_run.is_empty() && !report.failed()
}

#[cfg(test)]
mod tests {
    use super::{changed_text, opening, show, Following};
    use crate::scrub::{Scrub, NOT_SHOWN};
    use sluice_core::session::SessionWork;
    use sluice_seams::Rev;

    /// A run's output is sent as it comes with no secret the host gives its
    /// runs, one printed in two parts among them, and where the host's
    /// settings do not read the words say where it is kept.
    #[test]
    fn a_runs_output_is_sent_with_no_secret_of_the_hosts() {
        crate::in_kit(|kit, _| {
            let log = kit.state().join("out.log");
            let place = sluice_seams::Place {
                name: "session/a".into(),
                path: kit.state().to_path_buf(),
                tmp: kit.state().to_path_buf(),
                env: Default::default(),
            };
            let run = sluice_seams::RunHandle("session/a#1".into());
            let given = [("CACHE_PASSWORD".to_string(), "made-up-by-this-test".into())];
            let scrub = Ok(Scrub::with(std::iter::empty(), given.into_iter()));
            let mut following = Following::of(place.clone(), run.clone());
            let mut sent = Vec::new();
            for (printed, last, all) in [
                ("one\nlogin made-up-", false, "one\n"),
                (
                    "one\nlogin made-up-by-this-test\ntw",
                    false,
                    "one\nlogin [redacted]\n",
                ),
                (
                    "one\nlogin made-up-by-this-test\ntwo",
                    true,
                    "one\nlogin [redacted]\ntwo",
                ),
            ] {
                std::fs::write(&log, printed).unwrap();
                show(&mut sent, false, Some(&log), &scrub, &mut following, last).unwrap();
                assert_eq!(String::from_utf8_lossy(&sent), all);
            }

            let unread = Err(NOT_SHOWN);
            let mut following = Following::of(place, run);
            let mut sent = Vec::new();
            for last in [false, true] {
                show(&mut sent, false, Some(&log), &unread, &mut following, last).unwrap();
            }
            assert_eq!(
                String::from_utf8_lossy(&sent),
                format!("{NOT_SHOWN} It is kept at {}\n", log.display())
            );
        })
    }

    /// A worktree behind its branch, and no history in common: a run opens
    /// with where the worktree left its branch, and the branch's revision
    /// where it moved on past it; a head that shares no history with the
    /// branch runs every required check, and says
    /// so (`an-uncovered-revision-runs-every-required-check`).
    #[test]
    fn a_run_opens_with_where_the_worktree_left_its_branch() {
        let (cut, now) = (Rev("1a2b3c4d5e".into()), Rev("9f8e7d6c5b".into()));
        let checks = |since: Option<&Rev>| SessionWork::Checks {
            since: since.cloned(),
            beyond: Vec::new(),
        };
        assert_eq!(
            opening(&checks(Some(&cut)), "bolt/x", &cut),
            "running the checks the worktree's own changes affect since 1a2b3c4 on bolt/x"
        );
        assert_eq!(
            opening(&checks(Some(&cut)), "bolt/x", &now),
            "running the checks the worktree's own changes affect since 1a2b3c4 on bolt/x, \
             now at 9f8e7d6"
        );
        assert_eq!(
            opening(&checks(None), "bolt/x", &now),
            "running every required check: the worktree's head shares no history with bolt/x"
        );
        assert_eq!(
            opening(&SessionWork::Again(vec!["a:test".into()]), "bolt/x", &now),
            "replayed with no result sluice recorded: a:test; running them again"
        );
    }

    /// A run not recorded because its worktree changed names what
    /// changed, up to five paths, and says a check may have written them.
    #[test]
    fn a_changed_worktree_is_named_without_blame() {
        let head = Rev("1a2b3c4d5e".into());
        let paths: Vec<String> = (1..=7).map(|n| format!("out/{n}.log")).collect();
        assert_eq!(
            changed_text(&head, None, &paths),
            "not recorded: after the run of 1a2b3c4 the worktree holds out/1.log, out/2.log, \
             out/3.log, out/4.log, out/5.log and 2 more beyond its head; these may be the \
             checks' own output, and if so, list them in .gitignore"
        );
        assert_eq!(
            changed_text(&head, None, &["?? out/1.log".to_string()]),
            changed_text(&head, None, &paths[..1]),
            "the status git puts before a path is left out"
        );
        assert_eq!(
            changed_text(&head, None, &paths[..1]),
            "not recorded: after the run of 1a2b3c4 the worktree holds out/1.log beyond its \
             head; these may be the checks' own output, and if so, list them in .gitignore"
        );
        assert_eq!(
            changed_text(&head, Some(&Rev("9f8e7d6c5b".into())), &[]),
            "not recorded: the worktree moved from 1a2b3c4 to 9f8e7d6 while the run ran"
        );
        assert_eq!(
            changed_text(&head, None, &[]),
            "not recorded: the worktree could not be read after the run of 1a2b3c4"
        );
    }
}
