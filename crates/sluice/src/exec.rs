//! `sluice exec`: a session's own run of its checks, or of a command, in
//! its worktree. It counts against the host's bound, the worktree's ports
//! and the branch's executor and limits, and ends with its process group; a
//! run of the checks in a clean worktree is recorded under its keys.

use std::any::Any;
use std::io::Write;
use std::path::PathBuf;

use anyhow::Result;
use sluice_core::overview::OrderFrom;
use sluice_core::release::{ReleaseOutcome, Releasing};
use sluice_core::session::{
    path_of, Abandoned, Recorded, SessionPlan, SessionRefusal, SessionStart, SessionWork,
};
use sluice_core::{Clock, Forecast, Sluice};
use sluice_seams::{
    AtBound, Outcome, Place, Progress, Released, Rev, RunHandle, RunOutcome, RunReport, Session,
    Source, TaskProgress,
};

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
    /// The child call a command's own programs run through: `sluice
    /// host`'s, where every command but a pool's job runs.
    fn programs(&self) -> anyhow::Result<crate::programs::Programs>;
    /// How a command reaches AWS for a CodeBuild pool: as the host's
    /// `[aws]` settings, `settings`, name it.
    fn aws(&self, settings: &crate::instance::Aws) -> crate::profiles::codebuild::sdk::Chain {
        crate::profiles::codebuild::sdk::Chain::of(settings)
    }

    /// sluice's host process, as this command asks it: through its socket,
    /// or, in the host process's own tasks and the tests' host, in place.
    fn host_process(&self) -> &dyn crate::host_process::HostProcess;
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
    /// The version of sluice this process is, which a reader names.
    fn version(&self) -> &str {
        crate::VERSION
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
    /// Where each branch lives, to say so when it cannot be read.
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
            Releasing::Released | Releasing::Accepted(_) => continue,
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
                Releasing::Released | Releasing::Accepted(_) => return None,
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

impl Exec<'_> {
    pub fn run(&self, s: &Sluice<'_>, out: &mut dyn Write) -> Result<i32> {
        let code = self.exec(s, out)?;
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
                let text = crate::no_branch(&self.branch, self.pushers)?;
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
        // The branch's tests on a host that lacks what they ask of it, a
        // container engine, are refused, nothing run or recorded
        // (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`); a
        // command after `--` is the session's own.
        if self.command.is_empty() {
            if let Some(why) = s.session_unmet(&plan)? {
                let text = format!(
                    "refused: {why}; {}'s tests \
                     ask for one ([executor] docker = true)",
                    self.branch
                );
                told::tell(out, json, Kind::Refused, &text, &[])?;
                return Ok(CONFLICT);
            }
        }
        // A session's place whose worktree is gone is released by the next
        // run on the host, before this one
        // counts (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
        tell_abandoned(out, json, &s.release_abandoned()?)?;
        crate::preview::tell_dropped(out, json, &s.release_unusable_previews()?)?;
        // Told before it runs whether its head would form if submitted now.
        // It decides nothing
        // (`a-forecast-forms-what-a-submit-would-and-changes-nothing`), so
        // one that cannot be formed is passed over, and the run goes on
        // either way.
        let forecast = s.session_forecast(&plan, &session).ok().flatten();
        if let Some(f) = &forecast {
            if matches!(f.forecast, Forecast::Conflict { .. }) {
                say(out, json, &crate::forecast_text(&f.forecast, &self.branch))?;
            }
        }
        let forecast = forecast.as_ref().map(crate::forecast_json);
        let command = (!self.command.is_empty()).then(|| shell_line(&self.command));
        let work = s.session_work(&plan, &session, command.as_deref())?;
        say(out, json, &opening(&work, &self.branch, &plan.base))?;
        // Where the worktree's own changes are read from.
        let since = match &work {
            SessionWork::Checks { since, .. } => since.clone(),
            SessionWork::Command(_) | SessionWork::Again(_) => None,
        };

        let mut told = crate::host_process::room::Told::default();
        let Some((place, run)) =
            self.start(s, out, &plan, &worktree, &session, &work, &mut told)?
        else {
            say(out, json, "stopped: nothing ran")?;
            return Ok(STOPPED);
        };
        let ports: Vec<(&String, &String)> = place
            .env
            .iter()
            .filter(|(k, _)| k.starts_with("SLUICE_PORT_"))
            .collect();
        if !ports.is_empty() {
            let p: Vec<String> = ports.iter().map(|(k, v)| format!("{k}={v}")).collect();
            say(out, json, &format!("ports: {}", p.join(" ")))?;
        }
        let report = match self.follow(s, out, &worktree, &session, &place, &run, &work)? {
            Followed::Finished(r) => r,
            Followed::Stopped => {
                say(out, json, "stopped: the run was ended; nothing recorded")?;
                return Ok(STOPPED);
            }
            Followed::Lost => {
                self.finish(
                    out,
                    None,
                    &[],
                    false,
                    None,
                    &place.env,
                    since.as_ref(),
                    forecast.as_ref(),
                    FAILED,
                )?;
                return Ok(FAILED);
            }
        };

        // Recorded only when the worktree holds exactly its
        // head (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`),
        // and only a run of the checks; never a run that hit its time
        // limit. Told as the core read it: a check that did not pass, after
        // which the host lost what the run asked of it, is told as not run.
        let started = SessionStart {
            place: place.clone(),
            run: run.clone(),
        };
        let mut finished =
            s.finish_session(&plan, &session, &started, command.is_some(), &report)?;
        // A replay no pass the gate counts proved runs again, here, with no
        // replay, waiting for room as the first run did
        // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`); the
        // two runs are told as one.
        if !finished.unproven.is_empty() {
            unkept(
                finished
                    .unkept
                    .take()
                    .map_or(Ok(()), |e| Err(anyhow::anyhow!(e))),
            );
            let again =
                SessionWork::Again(finished.unproven.iter().map(|u| u.task.clone()).collect());
            say(out, json, &opening(&again, &self.branch, &plan.base))?;
            let mut told = crate::host_process::room::Told::default();
            let Some((place, run)) =
                self.start(s, out, &plan, &worktree, &session, &again, &mut told)?
            else {
                say(out, json, "stopped: the replays were not run again")?;
                return Ok(STOPPED);
            };
            let report = match self.follow(s, out, &worktree, &session, &place, &run, &again)? {
                Followed::Finished(r) => r,
                Followed::Stopped => {
                    say(
                        out,
                        json,
                        "stopped: the run again was ended; nothing of it recorded",
                    )?;
                    return Ok(STOPPED);
                }
                Followed::Lost => {
                    self.finish(
                        out,
                        None,
                        &[],
                        false,
                        None,
                        &place.env,
                        since.as_ref(),
                        forecast.as_ref(),
                        FAILED,
                    )?;
                    return Ok(FAILED);
                }
            };
            finished = s.finish_again(
                &plan,
                &session,
                &SessionStart { place, run },
                &report,
                &finished,
            )?;
        }
        let report = finished.report;
        // Told before the place can be released, while the runner's records
        // in it stand.
        spans(seams.tests, &run, &self.branch, &report);
        self.summary(out, &report, command.is_some())?;
        unkept(finished.unkept.map_or(Ok(()), |e| Err(anyhow::anyhow!(e))));
        let recorded = match finished.recorded {
            Recorded::Written(n) => {
                let head = session.head.short();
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
                say(
                    out,
                    json,
                    &changed_text(&session.head, moved_to.as_ref(), &paths),
                )?;
                false
            }
            Recorded::Nothing => false,
        };
        let code = match &command {
            Some(_) => self
                .host
                .run_dir(&run)
                .and_then(|d| crate::runs::ended(&d).ok().flatten())
                .and_then(|e| (!e.timed_out).then_some(e.exit).flatten())
                .unwrap_or(if passed(&report) { LANDED } else { FAILED }),
            None if passed(&report) => LANDED,
            None => FAILED,
        };
        let missing = report.missing.clone();
        self.finish(
            out,
            Some(&report),
            &missing,
            recorded,
            Some(report.timed_out),
            &place.env,
            since.as_ref(),
            forecast.as_ref(),
            code,
        )?;
        Ok(code)
    }

    /// Room for a run of `work` asked of the host process, which holds the
    /// host's bound for every repository, waiting in its order while it
    /// says why; a start refused at the bound asks again. The run is
    /// started and kept on the host's records of its session runs. `None`
    /// where Ctrl-C gave the room or the wait back, nothing started.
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
    ) -> Result<Option<(Place, RunHandle)>> {
        let json = self.json;
        let here = crate::host_process::Here {
            s,
            host: self.host,
            pulls: &(),
            clock: self.clock,
        };
        loop {
            let mut holding = self.host.host_process().hold(
                &here,
                sluice_seams::RunKind::Session,
                worktree,
                &self.branch,
            )?;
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
                if !self.pause.pause() {
                    return Ok(None);
                }
            };
            drop(holding);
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
                    return Ok(Some((place, run)));
                }
                Err(e) if e.downcast_ref::<AtBound>().is_some() => {
                    if let Some(words) = told.first(crate::host_process::room::Why::AtBound) {
                        say(out, json, words)?;
                    }
                    if !self.pause.pause() {
                        return Ok(None);
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// A started run followed to its end: its output as it comes and its
    /// tasks as they go, kept on its record. Ctrl-C ends it, and a run
    /// ended so, or lost, is left on the worktree as it ended.
    #[allow(clippy::too_many_arguments)]
    fn follow(
        &self,
        s: &Sluice<'_>,
        out: &mut dyn Write,
        worktree: &str,
        session: &Session,
        place: &Place,
        run: &RunHandle,
        work: &SessionWork,
    ) -> Result<Followed> {
        let json = self.json;
        let seams = s.seams();
        let command = work.command().is_some();
        let log = self.host.run_dir(run).map(|d| d.join("out.log"));
        let mut shown = 0usize;
        // Under `--json`, the log's lines go to stderr as sluice says a
        // line there, a line not yet ended held until it is.
        let mut held = String::new();
        let mut show = |out: &mut dyn Write, last: bool| -> Result<()> {
            let bytes = log.as_ref().and_then(|l| std::fs::read(l).ok());
            if let Some(bytes) = bytes.filter(|b| b.len() > shown) {
                let text = String::from_utf8_lossy(&bytes[shown..]).into_owned();
                shown = bytes.len();
                match json {
                    true => held.push_str(&text),
                    false => {
                        out.write_all(text.as_bytes())?;
                        out.flush()?;
                    }
                }
            }
            if json {
                while let Some(at) = held.find('\n') {
                    telemetry::say(&held[..at]);
                    held.drain(..=at);
                }
                if last && !held.is_empty() {
                    telemetry::say(&std::mem::take(&mut held));
                }
            }
            Ok(())
        };
        let mut kept: Vec<TaskProgress> = Vec::new();
        let progress = loop {
            let p = seams.tests.progress(run)?;
            let ended = !matches!(p, Progress::Running);
            show(out, ended)?;
            if ended {
                break p;
            }
            // Where its tasks have got, kept on its record for a person to
            // read. They decide nothing, so one that cannot be read or kept
            // is passed over.
            if let Ok(tasks) = seams.tests.tasks(run) {
                if tasks != kept && self.host.session_tasks(worktree, &tasks).is_ok() {
                    kept = tasks;
                }
            }
            if !self.pause.pause() {
                self.host.end_run(run)?;
                self.host.end_session(worktree)?;
                unkept(s.session_ended(&place.name, &session.head, command, RunOutcome::Stopped));
                return Ok(Followed::Stopped);
            }
        };
        self.host.end_session(worktree)?;
        match progress {
            Progress::Finished(r) => Ok(Followed::Finished(r)),
            _ => {
                unkept(s.session_ended(&place.name, &session.head, command, RunOutcome::Lost));
                say(
                    out,
                    json,
                    "lost: the run's supervisor stopped before it reported",
                )?;
                Ok(Followed::Lost)
            }
        }
    }

    fn summary(&self, out: &mut dyn Write, report: &RunReport, command: bool) -> Result<()> {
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
                &format!("  {}", words::failed_by(&f.task, &f.by)),
            )?;
        }
        if !report.missing.is_empty() {
            say(
                out,
                json,
                &format!("not run: {}", report.missing.join(", ")),
            )?;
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
        since: Option<&Rev>,
        forecast: Option<&serde_json::Value>,
        code: i32,
    ) -> Result<()> {
        if !self.json {
            return Ok(());
        }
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
        writeln!(
            out,
            "{}",
            crate::json::line(&serde_json::json!({
                "branch": self.branch,
                "since": since.map(Rev::as_str),
                "tasks": tasks,
                "dependencies": dependencies,
                "failed_by": report.map(|r| r.failed_by.as_slice()).unwrap_or_default(),
                "missing": missing,
                "not_run": report.map(|r| r.not_run.as_slice()).unwrap_or_default(),
                "timed_out": timed_out.unwrap_or(false),
                "ports": ports,
                "forecast": forecast,
                "exit": code,
            }))
        )?;
        Ok(())
    }
}

/// `sluice release`: release the session's place of the worktree `dir`, at
/// its session's or driver's asking, since sluice never releases a
/// session's place itself
/// (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
/// Where sluice holds a place for `dir`, the release command is the
/// policy's, read from its branch's current revision; only when the branch
/// cannot be read is it the one the last run carried, and the output says
/// so. A release that fails leaves the place held with what failed
/// (`a-failed-release-holds-its-place-and-never-its-branch`); with
/// `accept`, the place is freed with nothing run and the worktree left.
///
/// Where sluice holds nothing for it, the worktree released is the top of
/// the git worktree that holds `dir`, by the same path: the release
/// command is the one the repository's default branch's policy names at
/// its current revision, run with no ports, and nothing is kept for the
/// worktree once it answers
/// (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process`),
/// so `sluice release` runs it again when asked again. It says `nothing to
/// release` only where that policy names no release command, or where `dir`
/// is in no worktree of the repository; a default branch or a policy that
/// cannot be read fails it.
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
                let freed = s.accept_session(&worktree)?;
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
        return nothing(out, &worktree);
    }
    say(
        out,
        json,
        &format!("released {worktree}: its runs ended, the release command run, its ports free"),
    )?;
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
    use super::{changed_text, opening};
    use sluice_core::session::SessionWork;
    use sluice_seams::Rev;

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
