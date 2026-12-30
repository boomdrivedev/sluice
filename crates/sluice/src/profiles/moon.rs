//! The `moon` runner: which required tasks a candidate affects, `moon
//! exec` of exactly those in its place, and what moon's run report says
//! of each (`the-moon-runner-runs-the-affected-tasks-in-ci-mode`).
//! moon 2.6 or later.
//!
//! The project and task graph is read from the place, which holds the
//! candidate; every moon command gets the run's environment, so of `MOON_*`
//! in sluice's own only moon's home and what [`MOONS_PLUGINS_FROM`] names
//! reach it, and stdin from `/dev/null`, but the affected reading of a run's plan, which is handed the files the run
//! changed on its stdin.
//!
//! A required task moon skipped is read through the dependencies the plan
//! kept (`a-task-that-failed-a-check-fails-it-under-its-own-key`). moon's
//! run report names no edge of its graph, so the plan keeps each target's
//! dependencies at any depth from the `moon query tasks` it reads, leaving
//! out a `cleanup` one, which moon runs after its task and never skips the
//! task for. A target moon skipped for a task it depends on that ran and
//! failed is failed by that task, whose result the report gives under its
//! own key; one skipped for a task that exited as `[tests] not_run` names, or
//! that a signal ended, is not run; any other is left without a result. In a run its time limit
//! ended nothing is read through a dependency.
//!
//! Before any moon command, the working copy is equipped by the check
//! profile's one sequence ([`super::checks::Equipping`],
//! `every-working-copy-is-equipped-by-one-sequence`): the repository's
//! toolchain, then the steps [`Moon::steps`] gives, each outside the
//! executor with the repository's toolchain sourced: `proto install` where
//! the working copy has a `.prototools` (the file listing the exact version
//! of each tool the repository uses, moon among them), `moon --version`, and
//! `moon setup`. moon cannot run until it is installed, and nothing is
//! installed inside the executor. A working copy moon is only asked a
//! question in is equipped up to the version check; one moon runs a task in,
//! through the setup.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Output;

use anyhow::{anyhow, bail, Context as _, Result};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde_json::Value;
use sluice_seams::{
    CheckFigures, EquipStep, FailedBy, KeptOutTask, Listed, NotRun, Outcome, Reads, Rev, RunDetail,
    Source, TaskProgress, TaskResult, TaskState, TasksHeld, Through,
};

use super::checks::{
    cold_tests, failed, judged, not_run_reason, printed, signalled_reason, why, Context, Plan,
};

/// The run report, relative to the place.
const REPORT: &str = ".moon/cache/runReport.json";

/// What starts each of moon's checkpoint lines in a run's output.
const CHECKPOINT: &str = "\u{25AE}\u{25AE}\u{25AE}\u{25AE} ";

/// The variable moon names a task's target in, in the environment of each
/// process it runs for that task.
pub(crate) const CHECK_VARIABLE: &str = "MOON_TARGET";

/// Where a tool fetches its own plugins from, by the variables that say so.
#[derive(Debug, PartialEq, Eq)]
pub struct PluginsFrom {
    /// The variable that names their owner at the registry.
    pub owner_in: &'static str,
    /// The owner that sluice names where the environment names none.
    pub owner: &'static str,
    /// The variable that, as [`BY_ADDRESS`], has the tool download each
    /// plugin from its release's own address, and ask no registry.
    pub by_address: &'static str,
}

/// What [`PluginsFrom::by_address`] is set to. On macOS the tools' client of
/// the registry checks a certificate by asking the service that holds the
/// computer's keys, which no run reaches; the client that downloads the tools
/// themselves asks no such service
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
pub(crate) const BY_ADDRESS: &str = "true";

/// Where moon fetches its own plugins from, given to each run whose checks
/// moon runs and whose environment names no other: `ghcr.io/moonrepo`, the
/// default of moon 2.6, serves them no more. The owner can go once the moon
/// that repositories pin asks at the new address by itself.
pub(crate) const MOONS_PLUGINS_FROM: PluginsFrom = PluginsFrom {
    owner_in: "MOON_BUILTIN_REGISTRY_NAMESPACE",
    owner: "titon",
    by_address: "MOON_PLUGINS_USE_URL_DIST",
};

/// The same for proto's own plugins, given where `proto install` is one of
/// the steps that equip the run's working copy. The owner can go once the
/// proto that repositories pin, and the one that sluice's setup installs, ask
/// at the new address by themselves.
pub(crate) const PROTOS_PLUGINS_FROM: PluginsFrom = PluginsFrom {
    owner_in: "PROTO_BUILTIN_REGISTRY_NAMESPACE",
    owner: "titon",
    by_address: "PROTO_PLUGINS_USE_URL_DIST",
};

/// The oldest moon the runner reads: 2.6 added `wait` and `cleanup`
/// dependencies, which a repository's checks use to bring up what they
/// need (`checks-bring-up-what-they-need-in-their-place`).
const FLOOR: (u64, u64) = (2, 6);

pub struct Moon;

/// Whether `working_copy` pins its tools in a `.prototools`, which proto
/// installs before moon is asked anything.
fn pins_its_tools(working_copy: &Path) -> bool {
    working_copy.join(".prototools").exists()
}

/// One of the runner's steps of equipping a working copy, the name
/// its record gives it, with how far an equip goes before it is run.
pub struct Step {
    pub name: &'static str,
    pub through: Through,
    pub run: fn(&Moon, &Context, &str) -> EquipStep,
}

/// A task as `moon query tasks` lists it.
struct Task {
    tags: Vec<String>,
    /// Whether moon runs it in its CI mode (`runInCI`).
    in_ci: bool,
    /// Whether moon caches it at all: false where its `cache` is `false`.
    cached: bool,
    /// The tasks it depends on directly, every one of its `deps` but a
    /// `cleanup` one, which moon runs after it and never skips it for.
    deps: Vec<String>,
    /// Its test reports: each of its `outputFiles` whose name ends in
    /// `.xml`, a path from the workspace root. A glob among its outputs
    /// names no report (design.md of the change
    /// `the-gate-quarantines-a-flaky-test-that-keeps-running`, decision 1).
    reports: Vec<String>,
    /// Whether it declares outputs, a file, a folder or a glob, so that a
    /// pass of it makes files. moon archives the log of a task that
    /// declares none, which is no file of it.
    makes_files: bool,
}

/// What a run's report says of its required checks.
#[derive(Debug, Default)]
pub struct Read {
    /// The results of the checks the run judged.
    pub tasks: Vec<TaskResult>,
    /// The checks it did not judge, a check whose dependency could not run
    /// among them.
    pub not_run: Vec<NotRun>,
    /// The checks a signal ended, and those moon skipped for a task one
    /// ended, which the run did not judge either
    /// (`a-check-the-run-did-not-judge-has-no-outcome`). Apart from
    /// `not_run`, since a run its time limit or the memory killer ended
    /// says so of them itself.
    pub signalled: Vec<NotRun>,
    /// The result of each task a check of `failed_by` was failed by that
    /// is no check of the run, each once.
    pub dependencies: Vec<TaskResult>,
    /// The checks moon skipped for a task they depend on that ran and
    /// failed.
    pub failed_by: Vec<FailedBy>,
    /// What moon says of the run
    /// (`a-runners-own-figures-are-shown-and-never-read`).
    pub detail: Option<RunDetail>,
}

/// What the moon runner asks of a working copy before any run: moon's
/// queries, and the files git says differ between two revisions. [`Moon`]
/// asks them of the place ([`InPlace`]); a unit gives their answers as
/// moon and git print them.
pub trait Asks {
    /// What `moon <args>` printed on its output, with `env` beside the
    /// run's environment and `input` on its stdin where it is given.
    fn moon(&self, args: &[&str], env: &[(&str, &str)], input: Option<&[u8]>) -> Result<Vec<u8>>;
    /// The files that differ between the revisions `base` and `head`.
    fn changed(&self, base: &str, head: &str) -> Result<Vec<String>>;
}

/// The asks of the place `cx` names: moon there with the toolchain sourced
/// and the run's environment, and git there.
pub struct InPlace<'a, 'b>(pub &'a Context<'b>);

impl Asks for InPlace<'_, '_> {
    fn moon(&self, args: &[&str], env: &[(&str, &str)], input: Option<&[u8]>) -> Result<Vec<u8>> {
        Moon.command(self.0, args, env, input)
    }

    fn changed(&self, base: &str, head: &str) -> Result<Vec<String>> {
        changed_files(&self.0.request.place.path, base, head)
    }
}

/// Asks that make the unfiltered `moon query tasks` once, so the settings
/// check's list and the plan or reading after it read one answer.
pub struct ListedOnce<'a> {
    asks: &'a dyn Asks,
    listed: std::cell::OnceCell<Vec<u8>>,
}

impl<'a> ListedOnce<'a> {
    pub fn new(asks: &'a dyn Asks) -> ListedOnce<'a> {
        ListedOnce {
            asks,
            listed: std::cell::OnceCell::new(),
        }
    }
}

impl Asks for ListedOnce<'_> {
    fn moon(&self, args: &[&str], env: &[(&str, &str)], input: Option<&[u8]>) -> Result<Vec<u8>> {
        if args != ["query", "tasks"] || !env.is_empty() || input.is_some() {
            return self.asks.moon(args, env, input);
        }
        if let Some(listed) = self.listed.get() {
            return Ok(listed.clone());
        }
        let listed = self.asks.moon(args, env, input)?;
        Ok(self.listed.get_or_init(|| listed).clone())
    }

    fn changed(&self, base: &str, head: &str) -> Result<Vec<String>> {
        self.asks.changed(base, head)
    }
}

/// A program that ran and failed: its command, how it ended, and what it
/// printed on its error stream.
#[derive(Debug)]
pub struct Exited {
    pub command: String,
    pub status: std::process::ExitStatus,
    pub stderr: String,
}

impl std::fmt::Display for Exited {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} exited {}: {}",
            self.command, self.status, self.stderr
        )
    }
}

impl std::error::Error for Exited {}

impl Exited {
    /// Its words, where the program itself ran and refused what it was
    /// asked; `None` where a signal ended it or its shell found no such
    /// program to start, which say nothing of what it was asked.
    fn refused(&self) -> Option<String> {
        let code = self.status.code()?;
        if matches!(code, 126 | 127) {
            return None;
        }
        Some(match self.stderr.is_empty() {
            true => format!("moon exited {code} and said nothing"),
            false => self.stderr.clone(),
        })
    }
}

impl Moon {
    /// Which of `entries` no task gives, by moon's list of every task: a tag
    /// is given where some task carries it, a task where it is in the list,
    /// one moon keeps out of its CI mode among them. moon refusing to list
    /// them is told in its words; one that could not be started is an error.
    pub fn listed_by(&self, asks: &dyn Asks, entries: &[String]) -> Result<Listed> {
        let tasks = match self.tasks(asks, Affected::All) {
            Ok(tasks) => tasks,
            Err(e) => {
                let words = e
                    .chain()
                    .find_map(|c| c.downcast_ref::<Exited>())
                    .and_then(Exited::refused);
                return words.map(Listed::Refused).ok_or(e);
            }
        };
        let given = |entry: &str| match entry.strip_prefix('#') {
            Some(tag) => tasks.values().any(|t| t.tags.iter().any(|t| t == tag)),
            None => tasks.contains_key(entry),
        };
        Ok(Listed::Given {
            missing: entries.iter().filter(|e| !given(e)).cloned().collect(),
        })
    }

    /// What `cx`'s request runs: the required tasks its candidate affects, and
    /// those of them that always run, moon and git asked through `asks`.
    pub fn plan_by(&self, cx: &Context, asks: &dyn Asks) -> Result<Plan> {
        let request = cx.request;
        let place = &request.place.path;
        let cold = cold_tests(&request.tests)?;
        let tasks = self.tasks(asks, Affected::All)?;
        let mut wanted = BTreeSet::new();
        for r in &request.required {
            match r.strip_prefix('#') {
                Some(tag) => wanted.extend(
                    tasks
                        .iter()
                        .filter(|(_, task)| task.tags.iter().any(|t| t == tag))
                        .map(|(t, _)| t.clone()),
                ),
                None => {
                    wanted.insert(r.clone());
                }
            }
        }
        // What the run changed since `since`, an ancestor of its
        // revision, read once, with the paths a worktree holds beyond its
        // revision; every required task when there is no `since`, or when
        // a setting every check reads changed (`own_setting`). moon is
        // handed the files rather than the range; a project's own
        // `moon.yml` affects that project's tasks and what depends on
        // them (`a-projects-own-moon-yml-affects-that-projects-checks`).
        if let Some(since) = &request.since {
            let mut changed = asks.changed(since.as_str(), request.revision.as_str())?;
            for path in &request.beyond {
                if !changed.contains(path) {
                    changed.push(path.clone());
                }
            }
            if !changed.iter().any(|p| own_setting(p)) {
                let mut affected: BTreeSet<String> = self
                    .tasks(asks, Affected::Files(&changed))?
                    .into_keys()
                    .collect();
                affected.extend(self.settings_affect(asks, &tasks, &changed)?);
                wanted.retain(|t| affected.contains(t) || request.always.contains(t));
            }
        }
        let targets: Vec<String> = wanted.into_iter().collect();
        // The run report names no edge of the graph, so the plan
        // keeps what each target depends on, for the reading to find the
        // task a skipped target was skipped for.
        let deps = dependencies(&tasks, &targets);
        // The test reports of each target and each task one depends on, for
        // the reading once the run ends.
        let reports = targets
            .iter()
            .chain(deps.values().flatten())
            .filter_map(|t| {
                let task = tasks.get(t).filter(|task| !task.reports.is_empty())?;
                Some((t.clone(), task.reports.clone()))
            })
            .collect();
        // moon runs in its CI mode, which runs no task the repository keeps
        // out of CI; each such target reads missing.
        let kept_out: Vec<String> = kept_out(&tasks, &request.required)
            .into_iter()
            .map(|k| k.task)
            .filter(|t| targets.contains(t))
            .collect();
        let never_cached = never_cached(&tasks, &targets, &deps);
        // A report left in the place is not this run's.
        match std::fs::remove_file(place.join(REPORT)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        // What a signed run hands over was made in its own checkout.
        let own_store = request.signed
            && (targets.iter()).any(|t| tasks.get(t).is_some_and(|task| task.makes_files));
        if targets.is_empty() {
            return Ok(Plan {
                argv: None,
                targets,
                holds_processors: true,
                stamps: Vec::new(),
                own_store,
                kept_out,
                never_cached,
                cold: false,
                deps,
                reports,
            });
        }
        let cold = holds_cold(&tasks, &targets, &cold);
        let argv = exec_argv(&targets, cx.jobs, request.replay, crate::telemetry::on());
        let mut argv: Vec<&str> = argv.iter().map(String::as_str).collect();
        if own_store {
            argv.splice(0..0, ["/bin/sh", "-c", OWN_STORE, "sh"]);
        }
        Ok(Plan {
            argv: Some(cx.run_argv(&argv)),
            targets,
            holds_processors: true,
            // proto stamps each toolchain it runs as used.
            stamps: vec![".last-used"],
            own_store,
            kept_out,
            never_cached,
            cold,
            deps,
            reports,
        })
    }

    /// Which of the required checks moon keeps out of its CI mode in the
    /// place, read as `plan` reads them, before any run, by `moon query tasks`
    /// in a working copy equipped up to the version check. Runs no task.
    pub fn kept_out(&self, cx: &Context) -> Result<Vec<KeptOutTask>> {
        let tasks = self.tasks(&InPlace(cx), Affected::All)?;
        Ok(kept_out(&tasks, &cx.request.required))
    }

    /// For each change of `pairs`, the required tasks it affects,
    /// dependents included, read by `moon query tasks --affected` in the
    /// place, which holds the first change's second revision; every task
    /// for a change to a setting of moon's own, and for a change whose
    /// first revision differs from the place's in one, since the graph
    /// the place holds is then not that change's. Runs no task. moon and git
    /// are asked through `asks`.
    pub fn reads_by(
        &self,
        cx: &Context,
        asks: &dyn Asks,
        pairs: &[(Rev, Rev)],
    ) -> Result<Vec<Reads>> {
        let at = cx.request.revision.as_str();
        let tasks = self.tasks(asks, Affected::All)?;
        let mut wanted = BTreeSet::new();
        for r in &cx.request.required {
            match r.strip_prefix('#') {
                Some(tag) => wanted.extend(
                    tasks
                        .iter()
                        .filter(|(_, task)| task.tags.iter().any(|t| t == tag))
                        .map(|(t, _)| t.clone()),
                ),
                None => {
                    wanted.insert(r.clone());
                }
            }
        }
        let mut reads = Vec::new();
        for (from, to) in pairs {
            // The files that differ between the two trees, as a run's plan
            // hands them to moon: neither has to be an ancestor of the other.
            let changed = asks.changed(from.as_str(), to.as_str())?;
            let own = |files: &[String]| files.iter().any(|p| own_setting(p));
            if own(&changed) || own(&asks.changed(from.as_str(), at)?) {
                reads.push(Reads::Every);
                continue;
            }
            let mut affected: BTreeSet<String> = self
                .tasks(asks, Affected::Files(&changed))?
                .into_keys()
                .collect();
            affected.extend(self.settings_affect(asks, &tasks, &changed)?);
            reads.push(Reads::Checks(
                wanted
                    .iter()
                    .filter(|t| affected.contains(*t))
                    .cloned()
                    .collect(),
            ));
        }
        Ok(reads)
    }

    /// The tasks each of `required` holds in the place `cx` is equipped
    /// in: a task its own one, a tag each task moon tags with it, in
    /// moon's order; of what a run runs alone, those moon has and does not
    /// keep out of its CI mode.
    pub fn tasks_of(
        &self,
        cx: &Context,
        required: &[String],
        run_alone: bool,
    ) -> Result<BTreeMap<String, TasksHeld>> {
        self.tasks_of_by(&InPlace(cx), required, run_alone)
    }

    /// [`Moon::tasks_of`], moon asked through `asks`.
    pub fn tasks_of_by(
        &self,
        asks: &dyn Asks,
        required: &[String],
        run_alone: bool,
    ) -> Result<BTreeMap<String, TasksHeld>> {
        let tasks = self.tasks(asks, Affected::All)?;
        Ok(required
            .iter()
            .map(|check| {
                let named: Vec<String> = match check.strip_prefix('#') {
                    Some(tag) => tasks
                        .iter()
                        .filter(|(_, task)| task.tags.iter().any(|t| t == tag))
                        .map(|(t, _)| t.clone())
                        .collect(),
                    None if run_alone && !tasks.contains_key(check) => Vec::new(),
                    None => vec![check.clone()],
                };
                let (kept_out, held): (Vec<_>, Vec<_>) = named
                    .into_iter()
                    .partition(|t| run_alone && tasks.get(t).is_some_and(|t| !t.in_ci));
                let makes_files = held
                    .iter()
                    .filter(|t| tasks.get(*t).is_some_and(|t| t.makes_files))
                    .cloned()
                    .collect();
                let held = TasksHeld {
                    tasks: held,
                    kept_out,
                    makes_files,
                };
                (check.clone(), held)
            })
            .collect())
    }

    /// What a task printed, as moon keeps it in the place: `stdout.log`
    /// and `stderr.log` in its state directory (`state_dir`). `None` when
    /// moon kept neither, as for a task it never ran.
    pub fn log(&self, place: &Path, target: &str) -> Option<Vec<u8>> {
        let dir = state_dir(place, target)?;
        let mut text = Vec::new();
        for stream in ["stdout", "stderr"] {
            if let Ok(b) = std::fs::read(dir.join(format!("{stream}.log"))) {
                if !b.is_empty() {
                    text.extend(format!("--- {stream} ---\n").into_bytes());
                    text.extend(b);
                    if !text.ends_with(b"\n") {
                        text.push(b'\n');
                    }
                }
            }
        }
        (!text.is_empty()).then_some(text)
    }

    /// Each required target's result from moon's run report: a task that
    /// ran, `Ran` with its outcome; one answered from the cache, `Replayed`;
    /// one that failed with an exit `not_run` names, not run; one a signal
    /// ended, signalled. A target with
    /// no result of its own is read through `deps`, what the plan kept of
    /// each target's dependencies: failed by the tasks it depends on that
    /// ran and failed, then not run where one could not run, then no result
    /// (`an-outcome-is-observed-and-a-replay-says-it-is-one`). With them,
    /// what moon says of the run.
    pub fn read(
        &self,
        place: &Path,
        targets: &[String],
        deps: &BTreeMap<String, Vec<String>>,
        not_run: &[i32],
        host: &str,
    ) -> Result<Read> {
        let report = match std::fs::read(place.join(REPORT)) {
            Ok(b) => b,
            // Ended before moon wrote it, or nothing was run.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Read::default()),
            Err(e) => return Err(e.into()),
        };
        let report: Value = serde_json::from_slice(&report).context("reading moon's run report")?;
        Ok(read_report(&report, targets, deps, not_run, host))
    }

    /// Fill each ran result of `results` with what its task's test reports
    /// say of its tests, each of `reports` that names it read in `place`
    /// only where it was last written at or after `started_ms`
    /// (milliseconds since the epoch), so a report an earlier run left in
    /// a reused place is no report. A replay, a task that declares no
    /// report, and one whose every report is older than the run, or absent,
    /// is left with none (design.md of the change
    /// `the-gate-quarantines-a-flaky-test-that-keeps-running`, decision 1).
    pub fn tests(
        &self,
        place: &Path,
        reports: &BTreeMap<String, Vec<String>>,
        started_ms: i64,
        results: &mut [TaskResult],
    ) {
        for result in results {
            if !matches!(result.source, Source::Ran { .. }) {
                continue;
            }
            let Some(paths) = reports.get(&result.task) else {
                continue;
            };
            let mut read = Vec::new();
            let mut unread = None;
            let mut unwritten = None;
            for path in paths {
                let file = place.join(path);
                let written = std::fs::metadata(&file).and_then(|m| m.modified());
                let written = match written {
                    Ok(at) => at,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        unwritten = Some(path);
                        continue;
                    }
                    Err(e) => {
                        unread = Some(format!("{path} could not be read: {e}"));
                        break;
                    }
                };
                let ms = written
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
                    .unwrap_or(0);
                if ms < started_ms {
                    unwritten = Some(path);
                    continue;
                }
                match std::fs::read_to_string(&file) {
                    Ok(content) => read.push((path.as_str(), content)),
                    Err(e) => {
                        unread = Some(format!("{path} could not be read: {e}"));
                        break;
                    }
                }
            }
            result.tests = match unread {
                Some(why) => Some(sluice_seams::TaskTests::Unread { why }),
                None if read.is_empty() => None,
                // The task ended before it wrote them all, so what the others
                // name is not all that it ran.
                None if unwritten.is_some() => unwritten.map(|path| {
                    let why = format!("the run did not write {path}");
                    sluice_seams::TaskTests::Unread { why }
                }),
                None => Some(junit::read(read.iter().map(|(p, c)| (*p, c.as_str())))),
            };
        }
    }

    /// Give each ran result of `results` what its task's processes
    /// measured, as the run's supervisor kept it in `measured`: the task's
    /// CPU time and peak memory, or, where the host hid its processes'
    /// environments, the reason it has none and the run's own figures. A
    /// replay ran nothing here, and a task no reading saw is left with
    /// none.
    pub fn figures(&self, measured: &crate::runs::Measured, results: &mut [TaskResult]) {
        for result in results {
            if !matches!(result.source, Source::Ran { .. }) {
                continue;
            }
            result.figures = match (measured.checks.get(&result.task), &measured.unmeasured) {
                (_, Some(why)) => CheckFigures {
                    unmeasured: Some(why.clone()),
                    run_cpu_ms: measured.figures.map(|f| f.cpu_ms),
                    run_peak_memory: measured.figures.map(|f| f.peak_memory),
                    ..CheckFigures::default()
                },
                (Some(f), None) => CheckFigures {
                    cpu_ms: Some(f.cpu_ms),
                    peak_memory: Some(f.peak_memory),
                    ..CheckFigures::default()
                },
                (None, None) => CheckFigures::default(),
            };
        }
    }

    /// Where each of `targets` has got in a run still going, started at
    /// `started_ms` (milliseconds since the epoch), from what moon writes as
    /// it goes. A task's end is its run record, `lastRun.json` in its state
    /// directory (`state_dir`) in the place, written at or after the run's
    /// start; its start, its time and whether it was answered from the cache
    /// are moon's checkpoints in the run's output. A running task started
    /// when its start checkpoint was printed: the first of `times`, the
    /// output's length and the time as it grew, to reach that line's end
    /// (`a-runs-output-is-timed-as-it-arrives`). Never a result: the run
    /// report is.
    pub fn progress(
        &self,
        place: &Path,
        output: &[u8],
        times: &[(u64, String)],
        targets: &[String],
        started_ms: i64,
    ) -> Vec<TaskProgress> {
        let marks = checkpoints(output);
        targets
            .iter()
            .map(|target| {
                let mark = marks.get(target.as_str());
                let ended = last_run(place, target).filter(|r| r.at >= started_ms);
                let Some(r) = ended else {
                    let printed = mark.and_then(|m| m.start).and_then(|end| {
                        times
                            .iter()
                            .find(|(len, _)| *len >= end)
                            .and_then(|(_, at)| chrono::DateTime::parse_from_rfc3339(at).ok())
                            .map(|at| timestamp(at.timestamp_millis()))
                    });
                    return TaskProgress {
                        target: target.clone(),
                        state: if mark.is_some() {
                            TaskState::Running
                        } else {
                            TaskState::Waiting
                        },
                        started: printed,
                        ended: None,
                        exit: None,
                    };
                };
                let cached = mark.is_some_and(|m| m.cached);
                let state = match (cached, r.exit) {
                    (true, _) => TaskState::Replayed,
                    (false, 0) => TaskState::Passed,
                    (false, _) => TaskState::Failed,
                };
                let took = mark.and_then(|m| m.took).filter(|_| !cached);
                TaskProgress {
                    target: target.clone(),
                    state,
                    started: took.map(|ms| timestamp(r.at - ms)),
                    ended: Some(timestamp(r.at)),
                    exit: (!cached).then_some(r.exit),
                }
            })
            .collect()
    }

    /// Which of `targets` the time limit cut off, in a run started at
    /// `started_ms` that it ended at `limit_ms` (milliseconds since the
    /// epoch). One cut off started in the run, by its result, its run record
    /// or its start checkpoint, and has no run record from before the limit:
    /// moon reads one it ended as failed when it caught the signal and
    /// exited, as `bun test` does, and as skipped when it died of it. A
    /// replay ran nothing, so none is cut off.
    pub fn cut_off(
        &self,
        place: &Path,
        output: &[u8],
        targets: &[String],
        results: &[TaskResult],
        started_ms: i64,
        limit_ms: i64,
    ) -> Vec<String> {
        let marks = checkpoints(output);
        targets
            .iter()
            .filter(|target| {
                let result = results.iter().find(|r| &r.task == *target);
                if result.is_some_and(|r| matches!(r.source, Source::Replayed { .. })) {
                    return false;
                }
                let ended = last_run(place, target)
                    .map(|r| r.at)
                    .filter(|at| *at >= started_ms);
                if ended.is_some_and(|at| at < limit_ms) {
                    return false;
                }
                result.is_some() || ended.is_some() || marks.contains_key(target.as_str())
            })
            .cloned()
            .collect()
    }

    /// The runner's steps of equipping `working_copy`, in the order
    /// they run, after the toolchain: `proto install` where it has a
    /// `.prototools`, and `moon --version`, before moon is asked anything;
    /// then `moon setup`, before moon runs a task, which only the fetch
    /// of a run held from the network follows
    /// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
    pub fn steps(&self, working_copy: &Path) -> Vec<Step> {
        Moon::sequence(pins_its_tools(working_copy))
    }

    /// Where the plugins of each tool that this runner runs for
    /// `working_copy` come from, by the variables that say so: moon's, and
    /// proto's where [`Moon::steps`] calls proto.
    pub fn plugins_from(&self, working_copy: &Path) -> Vec<PluginsFrom> {
        let mut from = vec![MOONS_PLUGINS_FROM];
        if pins_its_tools(working_copy) {
            from.push(PROTOS_PLUGINS_FROM);
        }
        from
    }

    /// [`Moon::steps`] of a working copy that pins its tools or not.
    pub fn sequence(pinned: bool) -> Vec<Step> {
        let mut steps = Vec::new();
        if pinned {
            steps.push(Step {
                name: "proto install",
                through: Through::Reading,
                run: Moon::install,
            });
        }
        steps.push(Step {
            name: "moon --version",
            through: Through::Reading,
            run: Moon::check_version,
        });
        steps.push(Step {
            name: "moon setup",
            through: Through::Running,
            run: Moon::setup,
        });
        steps
    }

    /// The tool versions the place's `.prototools` lists, installed. Only
    /// the repository's own file is read, not the user's global one.
    fn install(&self, cx: &Context, name: &str) -> EquipStep {
        let argv = ["proto", "install", "--config-mode", "upwards"];
        self.step(cx, name, &argv).0
    }

    /// The workspace's toolchains, installed in the place, outside the
    /// executor, where a download and a write to the user's home are
    /// allowed: the run inside only uses them.
    fn setup(&self, cx: &Context, name: &str) -> EquipStep {
        self.step(cx, name, &["moon", "setup"]).0
    }

    /// `argv` run as [`Moon::run`] runs it, as the step `name`, with
    /// what it printed where it could be run.
    fn step(&self, cx: &Context, name: &str, argv: &[&str]) -> (EquipStep, Option<Output>) {
        let out = match self.spawn(cx, argv, &[], None) {
            Ok(out) => out,
            Err(e) => return (failed(name, &format!("could not be run: {e}"), ""), None),
        };
        let step = match (why(out.status), registry_refused(&out.stderr)) {
            (Some(ended), Some(reason)) => failed(
                name,
                &format!("{ended}; {reason}"),
                &printed(&[&out.stdout, &out.stderr]),
            ),
            _ => judged(name, &out),
        };
        (step, Some(out))
    }

    fn command(
        &self,
        cx: &Context,
        args: &[&str],
        env: &[(&str, &str)],
        input: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        let mut argv = vec!["moon"];
        argv.extend(args);
        self.run(cx, &argv, env, input)
    }

    fn run(
        &self,
        cx: &Context,
        argv: &[&str],
        env: &[(&str, &str)],
        input: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        let out = self
            .spawn(cx, argv, env, input)
            .with_context(|| format!("running {}", cx.argv(argv).join(" ")))?;
        if !out.status.success() {
            let argv = cx.argv(argv);
            let said = String::from_utf8_lossy(&out.stderr);
            let said = match registry_refused(&out.stderr) {
                Some(reason) => format!("{reason}: {}", said.trim()),
                None => said.trim().to_string(),
            };
            return Err(Exited {
                command: argv.join(" "),
                status: out.status,
                stderr: cx.cleaned(&said),
            }
            .into());
        }
        Ok(out.stdout)
    }

    /// `argv` in the place with the toolchain sourced, the run's
    /// environment and `env` its own, and stdin `input` where it is given,
    /// else `/dev/null`.
    fn spawn(
        &self,
        cx: &Context,
        argv: &[&str],
        env: &[(&str, &str)],
        input: Option<&[u8]>,
    ) -> std::io::Result<Output> {
        let argv = cx.argv(argv);
        let mut command = cx.programs.command(&argv[0]);
        command
            .args(&argv[1..])
            .current_dir(&cx.request.place.path)
            .env_clear()
            .envs(cx.env)
            .envs(env.iter().copied());
        match input {
            None => cx.programs.output("equip", command),
            Some(input) => cx.programs.output_with("equip", command, input.to_vec()),
        }
    }

    /// The moon the toolchain puts first, refused below `FLOOR`. Its
    /// reasons are its own and quote what it printed on its output, so
    /// only its error stream follows them.
    fn check_version(&self, cx: &Context, name: &str) -> EquipStep {
        let (step, out) = self.step(cx, name, &["moon", "--version"]);
        let Some(out) = out.filter(|_| step.passed) else {
            return step;
        };
        match refused_version(&out.stdout) {
            Some(reason) => failed(name, &reason, &printed(&[&out.stderr])),
            None => step,
        }
    }

    /// The tasks a changed project's own `moon.yml` affects among `changed`:
    /// every task of that project, and every task that depends on one of
    /// them at any depth, by the `deps` of `tasks`. moon reads such a file
    /// as affecting a task only where the task names it as an input, so the
    /// projects are read by `moon query projects`, asked only where a
    /// `moon.yml` changed
    /// (`a-projects-own-moon-yml-affects-that-projects-checks`).
    fn settings_affect(
        &self,
        asks: &dyn Asks,
        tasks: &BTreeMap<String, Task>,
        changed: &[String],
    ) -> Result<BTreeSet<String>> {
        let dirs: BTreeSet<&str> = changed
            .iter()
            .filter_map(|p| match p.as_str() {
                "moon.yml" => Some("."),
                p => p.strip_suffix("/moon.yml"),
            })
            .collect();
        if dirs.is_empty() {
            return Ok(BTreeSet::new());
        }
        let out = asks.moon(&["query", "projects"], &[], None)?;
        let json: Value = serde_json::from_slice(&out).context("reading moon query projects")?;
        let projects: BTreeSet<&str> = json["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["source"].as_str().is_some_and(|s| dirs.contains(s)))
            .filter_map(|p| p["id"].as_str())
            .collect();
        Ok(own_and_dependents(tasks, &projects))
    }

    /// The tasks moon knows in the place, with their tags, or those
    /// `affected` names as affected, dependents included.
    fn tasks(&self, asks: &dyn Asks, affected: Affected) -> Result<BTreeMap<String, Task>> {
        let mut args = vec!["query", "tasks"];
        if !matches!(affected, Affected::All) {
            args.extend(["--affected", "--downstream", "deep"]);
        }
        let out = match affected {
            Affected::All => asks.moon(&args, &[], None)?,
            // moon reads no file it is handed from an empty list, as from
            // an empty diff; it is asked nothing.
            Affected::Files([]) => return Ok(BTreeMap::new()),
            Affected::Files(files) => {
                let input = serde_json::to_vec(&serde_json::json!({ "files": files }))?;
                asks.moon(&args, &[], Some(&input))?
            }
        };
        let json: Value = serde_json::from_slice(&out).context("reading moon query tasks")?;
        Ok(query_tasks(&json))
    }
}

/// Which of moon's tasks [`Moon::tasks`] reads.
enum Affected<'a> {
    /// Every task moon knows.
    All,
    /// Those the files that a change alters affect, handed to moon on its stdin
    /// as `{"files": [...]}`.
    Files(&'a [String]),
}

/// Every task a `moon query tasks` document lists, by its target.
fn query_tasks(json: &Value) -> BTreeMap<String, Task> {
    let mut tasks = BTreeMap::new();
    for project in json["tasks"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
    {
        for task in project.as_object().into_iter().flat_map(|o| o.values()) {
            let Some(target) = task["target"].as_str() else {
                continue;
            };
            let tags = task["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str().map(String::from))
                .collect();
            // `runInCI` is a boolean or, since moon 2, a word: `skip`
            // and `false` keep a task out of CI; any other runs it.
            let run_in_ci = &task["options"]["runInCI"];
            let in_ci = !(run_in_ci == &Value::Bool(false) || run_in_ci.as_str() == Some("skip"));
            let deps = task["deps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(dependency)
                .collect();
            // moon gives `outputFiles` and `outputGlobs` as maps whose keys
            // are paths from the workspace root, and leaves out an empty one.
            let makes_files = ["outputFiles", "outputGlobs"]
                .iter()
                .any(|of| task[*of].as_object().is_some_and(|o| !o.is_empty()));
            let reports = task["outputFiles"]
                .as_object()
                .into_iter()
                .flat_map(|o| o.keys())
                .filter(|path| path.ends_with(".xml"))
                .cloned()
                .collect();
            tasks.insert(
                target.to_string(),
                Task {
                    tags,
                    in_ci,
                    cached: task["options"]["cache"] != Value::Bool(false),
                    deps,
                    reports,
                    makes_files,
                },
            );
        }
    }
    tasks
}

/// The task one item of a task's `deps` names, as `moon query tasks` prints
/// it: a target, or an object's `target`. `None` for a `cleanup` one, which
/// moon runs after its task and never skips the task for, and for an item of
/// any other shape, which names nothing sluice reads, so a target skipped
/// for it stays missing.
fn dependency(item: &Value) -> Option<String> {
    match item {
        Value::String(target) => Some(target.clone()),
        Value::Object(o) if o.get("type").and_then(Value::as_str) != Some("cleanup") => {
            o.get("target")?.as_str().map(String::from)
        }
        _ => None,
    }
}

/// Each of `targets`' dependencies at any depth of the graph, each once,
/// sorted; a target with none is left out. A cycle ends where it comes back,
/// and no target is its own dependency.
fn dependencies(
    tasks: &BTreeMap<String, Task>,
    targets: &[String],
) -> BTreeMap<String, Vec<String>> {
    targets
        .iter()
        .filter_map(|target| {
            let mut seen = BTreeSet::new();
            let mut next: Vec<&str> = vec![target];
            while let Some(t) = next.pop() {
                for d in tasks.get(t).into_iter().flat_map(|task| &task.deps) {
                    if d != target && seen.insert(d.clone()) {
                        next.push(d);
                    }
                }
            }
            (!seen.is_empty()).then(|| (target.clone(), seen.into_iter().collect()))
        })
        .collect()
}

/// The `targets`, and the tasks of `deps` they depend on, that moon never
/// caches, each once, sorted. A task that only depends on one is not named.
fn never_cached(
    tasks: &BTreeMap<String, Task>,
    targets: &[String],
    deps: &BTreeMap<String, Vec<String>>,
) -> Vec<String> {
    let named: BTreeSet<&String> = targets
        .iter()
        .chain(deps.values().flatten())
        .filter(|t| tasks.get(*t).is_some_and(|task| !task.cached))
        .collect();
    named.into_iter().cloned().collect()
}

/// Every task of `projects`, by the project its target names before its last
/// `:`, and every task that depends on one of them at any depth.
fn own_and_dependents(
    tasks: &BTreeMap<String, Task>,
    projects: &BTreeSet<&str>,
) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = tasks
        .keys()
        .filter(|t| {
            t.rsplit_once(':')
                .is_some_and(|(project, _)| projects.contains(project))
        })
        .cloned()
        .collect();
    loop {
        let more: Vec<String> = tasks
            .iter()
            .filter(|(t, task)| !found.contains(*t) && task.deps.iter().any(|d| found.contains(d)))
            .map(|(t, _)| t.clone())
            .collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// The tasks `required` names, by name or through a tag they carry, that
/// moon keeps out of its CI mode, each with the entry that names it: its own
/// name before the first tag. `plan` and `Moon::kept_out` both read them so,
/// so the two cannot differ.
fn kept_out(tasks: &BTreeMap<String, Task>, required: &[String]) -> Vec<KeptOutTask> {
    tasks
        .iter()
        .filter(|(_, task)| !task.in_ci)
        .filter_map(|(target, task)| {
            let entry = required.iter().find(|r| *r == target).or_else(|| {
                required.iter().find(|r| {
                    r.strip_prefix('#')
                        .is_some_and(|tag| task.tags.iter().any(|t| t == tag))
                })
            })?;
            Some(KeptOutTask {
                task: target.clone(),
                entry: entry.clone(),
            })
        })
        .collect()
}

/// moon's run of `targets` in its CI mode, carrying on past a failure, on
/// the run's share of the cores, `jobs`; with `--otel` where sluice sends
/// telemetry, since moon reads no parent trace and the run's resource
/// attributes tie its spans to the round, its metrics off by the run's
/// environment (`a-runs-checks-get-traces-and-logs-and-never-metrics`); and
/// with `--force` where the gate may not replay
/// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
fn exec_argv(targets: &[String], jobs: usize, replay: bool, otel: bool) -> Vec<String> {
    let mut argv = vec!["moon".to_string()];
    if otel {
        argv.push("--otel".into());
    }
    argv.push("exec".into());
    argv.extend(targets.iter().cloned());
    argv.extend(["--ci", "--on-failure", "continue", "--concurrency"].map(String::from));
    argv.push(jobs.to_string());
    if !replay {
        argv.push("--force".into());
    }
    argv
}

/// Whether any of `targets` is a test `cold` names, by its own name
/// or by a tag it carries, as `[tests] cold` names them.
fn holds_cold(tasks: &BTreeMap<String, Task>, targets: &[String], cold: &[String]) -> bool {
    targets.iter().any(|target| {
        cold.iter().any(|c| match c.strip_prefix('#') {
            Some(tag) => tasks
                .get(target)
                .is_some_and(|task| task.tags.iter().any(|t| t == tag)),
            None => c == target,
        })
    })
}

/// Whether `path` is a setting every check reads: moon's workspace
/// configuration, the versions proto installs, a file the toolchain a place
/// enters is set up from, at the repository's root, or the branch's policy.
/// A change to one changes what every check runs with, so it reads every
/// check. A project's own `moon.yml` is none: it affects that project's
/// tasks and what depends on them ([`Moon::settings_affect`]).
fn own_setting(path: &str) -> bool {
    const TOOLCHAIN: [&str; 11] = [
        ".prototools",
        "devenv.nix",
        "devenv.yaml",
        "devenv.lock",
        "flake.nix",
        "flake.lock",
        ".envrc",
        ".tool-versions",
        "mise.toml",
        "rust-toolchain",
        "rust-toolchain.toml",
    ];
    path.starts_with(".moon/")
        || path.ends_with("/.prototools")
        || path == sluice_core::policy::POLICY_PATH
        || TOOLCHAIN.contains(&path)
}

/// Why proto or moon, whose error stream is `stderr`, could not fetch a plugin
/// from a registry on macOS, and what the repository can write instead; `None`
/// for any other failure. Its client of a registry checks a certificate by
/// asking the system's key store, which no run reaches
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`), and its
/// other downloads don't. The tool wraps its words in a frame, so they are
/// read without it.
fn registry_refused(stderr: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(stderr);
    let words: Vec<&str> = text
        .split_whitespace()
        .filter(|w| !w.chars().all(|c| "│├╰─▶×".contains(c)))
        .collect();
    let said = words.join(" ");
    if !said.contains("bad certificate format") {
        return None;
    }
    let (_, after) = said.split_once("Failed to load plugin from ")?;
    let (plugin, _) = after.split_once(" registry.")?;
    Some(format!(
        "the plugin {plugin} comes from a registry, and on macOS no run can fetch a plugin \
         from one, since that needs the system's key store. In the file that names the plugin, \
         `.prototools` for proto or `.moon/toolchains.yml` for moon, write the https:// address \
         of its .wasm file in place of the registry's"
    ))
}

/// Why the version check refuses what `moon --version` printed
/// on its output, quoting it: a version it cannot read, or one below
/// `FLOOR`; `None` where the runner reads it.
fn refused_version(stdout: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(stdout);
    let text = text.trim();
    match parse_version(text) {
        None => Some(format!("moon --version said {text:?}")),
        Some(version) if version < FLOOR => Some(format!(
            "{text} is below moon {}.{}, the oldest the moon runner reads",
            FLOOR.0, FLOOR.1
        )),
        Some(_) => None,
    }
}

/// `moon 2.6.1` → `(2, 6)`.
fn parse_version(text: &str) -> Option<(u64, u64)> {
    let v = text.split_whitespace().nth(1)?;
    let mut parts = v.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// A file of `revision`'s tree, read as moon reads a task's input to hash
/// it: a tracked symlink by the content of the file it names, followed
/// within the tree, as git's `--follow-symlinks` does
/// (`a-keys-input-that-the-tree-holds-as-a-link-is-read-as-the-file-it-names`).
/// `None` when the tree has no such file, or the path, followed, is no file
/// of the tree: a link out of it, one that names nothing, a loop or a
/// directory, none of which the tree bears out. A reader of many files reads
/// them through one [`Tree`].
pub fn file_at(place: &Path, revision: &str, path: &str) -> Option<Vec<u8>> {
    Tree::new(place, revision).file(path)
}

/// `revision`'s tree in a place, each file read as [`file_at`] reads it,
/// by gix with no process started: a proof reads every input of every key
/// it walks, and a git started for each was most of `sluice daemon`'s time
/// on deneb on 2026-11-27. The repository is opened and the tree found
/// once. A path is walked a folder at a time, a link on the way followed
/// as `git cat-file --follow-symlinks` follows one: its target read from
/// the link's own folder, at most [`LINKS`] of them, and a target that is
/// absolute or climbs out of the tree no file of it.
pub struct Tree {
    place: PathBuf,
    revision: String,
    found: std::cell::OnceCell<Option<(gix::Repository, gix::ObjectId)>>,
}

/// The most links a path is followed through, as git's
/// `GET_TREE_ENTRY_FOLLOW_SYMLINKS_MAX_LINKS`: past it, a loop.
const LINKS: usize = 40;

impl Tree {
    pub fn new(place: &Path, revision: &str) -> Tree {
        Tree {
            place: place.to_path_buf(),
            revision: revision.to_string(),
            found: std::cell::OnceCell::new(),
        }
    }

    /// The file at `path`, followed within the tree, as [`file_at`] says.
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        use gix::object::tree::EntryKind;
        let (repo, root) = self
            .found
            .get_or_init(|| {
                let repo = gix::open(&self.place).ok()?;
                let tree = repo
                    .rev_parse_single(self.revision.as_str())
                    .ok()?
                    .object()
                    .ok()?
                    .peel_to_tree()
                    .ok()?
                    .id;
                Some((repo, tree))
            })
            .as_ref()?;
        // The folders walked down to where the walk stands, the root first,
        // and the parts of the path still to walk, the next last.
        let mut folders = vec![*root];
        let mut rest: Vec<Vec<u8>> = parts(path.as_bytes());
        let mut links = 0;
        while let Some(part) = rest.pop() {
            match part.as_slice() {
                b"." => continue,
                b".." => {
                    folders.pop();
                    if folders.is_empty() {
                        return None;
                    }
                    continue;
                }
                _ => {}
            }
            let folder = repo.find_tree(*folders.last()?).ok()?;
            let entry = folder.find_entry(part.as_slice())?;
            match entry.kind() {
                EntryKind::Tree => folders.push(entry.object_id()),
                EntryKind::Blob | EntryKind::BlobExecutable => {
                    return match rest.is_empty() {
                        true => Some(entry.object().ok()?.detach().data),
                        false => None,
                    };
                }
                EntryKind::Link => {
                    links += 1;
                    let target = entry.object().ok()?.detach().data;
                    if links > LINKS || target.starts_with(b"/") {
                        return None;
                    }
                    rest.extend(parts(&target));
                }
                EntryKind::Commit => return None,
            }
        }
        // The path ends at a folder.
        None
    }
}

/// The parts of `path` between its `/`s, the first last, an empty one
/// left out.
fn parts(path: &[u8]) -> Vec<Vec<u8>> {
    path.split(|b| *b == b'/')
        .filter(|p| !p.is_empty())
        .rev()
        .map(<[u8]>::to_vec)
        .collect()
}

/// The files that differ between two revisions, as `git diff --name-only
/// --no-renames` names them, read with gix in the place's repository with no
/// git: each file added, deleted or changed, a move as its two paths.
fn changed_files(place: &Path, base: &str, head: &str) -> Result<Vec<String>> {
    use gix::bstr::ByteSlice as _;
    let repo = gix::open(place)
        .with_context(|| format!("opening the repository at {}", place.display()))?;
    let tree = |rev: &str| -> Result<gix::Tree<'_>> {
        repo.rev_parse_single(rev)
            .with_context(|| format!("reading {rev}"))?
            .object()?
            .peel_to_tree()
            .with_context(|| format!("reading {rev}'s tree"))
    };
    let (old, new) = (tree(base)?, tree(head)?);
    let mut options = gix::diff::Options::default();
    options.track_path().track_rewrites(None);
    let changes = repo
        .diff_tree_to_tree(&old, &new, options)
        .with_context(|| format!("the files that differ between {base} and {head}"))?;
    Ok(changes
        .iter()
        .filter(|c| !c.entry_mode().is_tree())
        .map(|c| c.location().to_str_lossy().into_owned())
        .collect())
}

/// One task's action in a run report: a `RunTask(…)`, or a
/// `RunPersistentTask(…)`, a helper a check waits on.
struct Action<'a> {
    target: &'a str,
    persistent: bool,
    status: Option<&'a str>,
    /// moon skips no dependent for a failure it allows.
    allow_failure: bool,
    hash: Option<String>,
    hydrated: bool,
    /// The last try's exit: a retried task's last try is the one that
    /// judged it.
    exit: Option<i32>,
    /// The last try's status: `timed-out` where the task's own time limit
    /// ended it, which gives no exit either.
    tried: Option<&'a str>,
    tries: usize,
    took_ms: Option<u64>,
}

impl<'a> Action<'a> {
    fn of(action: &'a Value) -> Option<Action<'a>> {
        let label = action["label"].as_str()?;
        let (inner, persistent) = match label.strip_prefix("RunTask(") {
            Some(l) => (l, false),
            None => (label.strip_prefix("RunPersistentTask(")?, true),
        };
        let inner = inner.strip_suffix(')')?;
        let ops = action["operations"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let op = |kind: &str| {
            ops.iter()
                .find(|o| o["meta"]["type"].as_str() == Some(kind))
        };
        let executions = || {
            ops.iter()
                .filter(|o| o["meta"]["type"].as_str() == Some("task-execution"))
        };
        Some(Action {
            target: action["node"]["params"]["target"].as_str().unwrap_or(inner),
            persistent,
            status: action["status"].as_str(),
            allow_failure: action["allowFailure"].as_bool() == Some(true),
            hash: op("hash-generation").and_then(|o| o["meta"]["hash"].as_str().map(String::from)),
            hydrated: op("output-hydration")
                .is_some_and(|o| o["status"].as_str() == Some("cached")),
            exit: executions()
                .next_back()
                .and_then(|o| o["meta"]["exitCode"].as_i64())
                .and_then(|c| i32::try_from(c).ok()),
            tried: executions().next_back().and_then(|o| o["status"].as_str()),
            tries: executions().count(),
            took_ms: report_ms(&action["duration"]),
        })
    }

    fn result(&self, hash: String, outcome: Outcome, replayed: bool, host: &str) -> TaskResult {
        TaskResult {
            took_ms: self.took_ms,
            attempts: u32::try_from(self.tries).ok().filter(|n| *n > 0),
            tests: None,
            task: self.target.to_string(),
            hash,
            outcome,
            source: if replayed {
                Source::Replayed { from_run_at: None }
            } else {
                Source::Ran {
                    host: host.to_string(),
                }
            },
            figures: Default::default(),
        }
    }

    /// The exit `not_run` names that this failed with, where moon read it
    /// as no failure it allows.
    fn could_not_run(&self, not_run: &[i32]) -> Option<i32> {
        (self.status == Some("failed") && !self.allow_failure)
            .then_some(self.exit)
            .flatten()
            .filter(|c| not_run.contains(c))
    }

    /// Why this was not judged, where a signal ended its last try: moon
    /// gives a fail with no exit, or with the exit a shell between them
    /// gives for the signal. A task its own time limit ended is a fail,
    /// and so is every other exit.
    fn signalled(&self) -> Option<String> {
        if self.status != Some("failed") || self.tried != Some("failed") {
            return None;
        }
        signalled_reason(
            self.exit,
            "moon reports a fail with no exit, as for a check that a signal ended",
        )
    }

    /// It ran and failed, with a hash, a failure moon allows not and one
    /// that could not run or that a signal ended not.
    fn failed(&self, not_run: &[i32]) -> bool {
        self.status == Some("failed")
            && !self.allow_failure
            && self.hash.is_some()
            && self.could_not_run(not_run).is_none()
            && self.signalled().is_none()
    }
}

/// What a run report says of `targets`, and of the run. Only `RunTask(…)`
/// actions are checks: a `wait` dependency's `RunPersistentTask(…)` is a
/// helper. A target moon skipped, with no result of its own and not one that
/// failed with an exit `not_run` names or that a signal ended, is read
/// through its dependencies in `deps`, both kinds of action alike: failed by
/// those that ran and failed, each that is no target giving its result to
/// `dependencies` once; otherwise not run, naming the first that could not
/// run; otherwise signalled, naming the first that a signal ended; otherwise
/// left without a result. A target the report does not name as skipped, one moon
/// keeps out of its CI mode among them, was skipped for nothing it depends
/// on, and an empty `deps`, as a run its time limit ended is read with,
/// reads nothing through a dependency.
fn read_report(
    report: &Value,
    targets: &[String],
    deps: &BTreeMap<String, Vec<String>>,
    not_run: &[i32],
    host: &str,
) -> Read {
    let actions: Vec<Action> = report["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Action::of)
        .collect();
    let mut read = Read {
        detail: run_detail(report),
        ..Read::default()
    };
    for a in actions
        .iter()
        .filter(|a| !a.persistent && targets.iter().any(|t| t == a.target))
    {
        let Some(hash) = &a.hash else {
            continue;
        };
        let (outcome, replayed) = match a.status {
            Some("passed") => (Outcome::Pass, a.hydrated),
            Some("failed") => match a.exit.filter(|c| not_run.contains(c)) {
                Some(code) => {
                    read.not_run.push(NotRun {
                        task: a.target.to_string(),
                        reason: not_run_reason(code),
                        key: None,
                        file: None,
                    });
                    continue;
                }
                None => match a.signalled() {
                    Some(reason) => {
                        read.signalled.push(NotRun {
                            task: a.target.to_string(),
                            reason,
                            key: None,
                            file: None,
                        });
                        continue;
                    }
                    None => (Outcome::Fail, false),
                },
            },
            Some("cached" | "cached-from-remote") => (Outcome::Pass, true),
            _ => continue,
        };
        read.tasks
            .push(a.result(hash.clone(), outcome, replayed, host));
    }
    for target in targets {
        let judged = read.tasks.iter().any(|t| &t.task == target)
            || read.not_run.iter().any(|n| &n.task == target)
            || read.signalled.iter().any(|n| &n.task == target);
        let skipped = actions
            .iter()
            .rfind(|a| !a.persistent && a.target == target)
            .is_some_and(|a| a.status == Some("skipped"));
        let Some(of) = deps.get(target).filter(|_| skipped && !judged) else {
            continue;
        };
        let theirs: Vec<&Action> = of
            .iter()
            .filter_map(|d| actions.iter().rfind(|a| a.target == d))
            .collect();
        let failed: Vec<&&Action> = theirs.iter().filter(|a| a.failed(not_run)).collect();
        if !failed.is_empty() {
            for a in &failed {
                let Some(hash) = &a.hash else {
                    continue;
                };
                let listed = targets.iter().any(|t| t == a.target)
                    || read.dependencies.iter().any(|d| d.task == a.target);
                if !listed {
                    read.dependencies
                        .push(a.result(hash.clone(), Outcome::Fail, false, host));
                }
            }
            read.failed_by.push(FailedBy {
                task: target.clone(),
                by: failed.iter().map(|a| a.target.to_string()).collect(),
            });
            continue;
        }
        if let Some((a, code)) = theirs
            .iter()
            .find_map(|a| a.could_not_run(not_run).map(|c| (a, c)))
        {
            read.not_run.push(NotRun {
                task: target.clone(),
                reason: format!(
                    "its dependency {} could not run: {}",
                    a.target,
                    not_run_reason(code)
                ),
                key: None,
                file: None,
            });
            continue;
        }
        if let Some((a, why)) = theirs
            .iter()
            .filter(|a| !a.allow_failure)
            .find_map(|a| a.signalled().map(|w| (a, w)))
        {
            read.signalled.push(NotRun {
                task: target.clone(),
                reason: format!("its dependency {} has no outcome: {why}", a.target),
                key: None,
                file: None,
            });
        }
    }
    // In target order, whatever order moon ran them in.
    read.tasks.sort_by(|a, b| a.task.cmp(&b.task));
    read.not_run.sort_by(|a, b| a.task.cmp(&b.task));
    read.signalled.sort_by(|a, b| a.task.cmp(&b.task));
    read.dependencies.sort_by(|a, b| a.task.cmp(&b.task));
    read.failed_by.sort_by(|a, b| a.task.cmp(&b.task));
    read
}

/// What moon's run report says of the whole run, `None` when it says nothing
/// of it.
fn run_detail(report: &Value) -> Option<RunDetail> {
    let context = &report["context"];
    // moon 2 names them `changedFiles`; moon 1 named them `touchedFiles`.
    let changed = context["changedFiles"]
        .as_array()
        .or(context["touchedFiles"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|f| f.as_str().map(String::from))
        .collect();
    let d = RunDetail {
        took_ms: report_ms(&report["duration"]),
        estimate_ms: report_ms(&report["comparisonEstimate"]["duration"]),
        changed,
    };
    (!d.is_empty()).then_some(d)
}

/// A duration as moon's report writes it, `{"secs": 2, "nanos": 3000000}`,
/// in milliseconds.
fn report_ms(v: &Value) -> Option<u64> {
    let secs = v["secs"].as_u64()?;
    let nanos = v["nanos"].as_u64().unwrap_or(0);
    Some(secs * 1000 + nanos / 1_000_000)
}

/// A task's run record as moon writes it when the task ends.
struct LastRun {
    exit: i32,
    /// `lastRunTime`, milliseconds since the epoch.
    at: i64,
}

fn last_run(place: &Path, target: &str) -> Option<LastRun> {
    let path = state_dir(place, target)?.join("lastRun.json");
    let v: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    Some(LastRun {
        exit: i32::try_from(v.get("exitCode")?.as_i64()?).ok()?,
        at: v.get("lastRunTime")?.as_i64()?,
    })
}

/// Where moon keeps a task's run record and logs in a place:
/// `.moon/cache/states/<project>/<task>/`, each id made a file name as
/// moon 2.6's `encode_component` makes it: `@` and `*` dropped, `/` and
/// `:` made `-`, and `-` and `.` trimmed from either end. So
/// `cdk/archetypes:test` keeps its in `cdk-archetypes/test/`. `None` for
/// what is no target.
fn state_dir(place: &Path, target: &str) -> Option<PathBuf> {
    let encode = |id: &str| {
        let mut out = String::with_capacity(id.len());
        for c in id.chars() {
            match c {
                '@' | '*' => {}
                '/' | ':' => out.push('-'),
                c => out.push(c),
            }
        }
        out.trim_matches(['-', '.']).to_string()
    };
    let (project, task) = target.split_once(':')?;
    Some(
        place
            .join(".moon/cache/states")
            .join(encode(project))
            .join(encode(task)),
    )
}

/// What moon's checkpoints said of one task: `▮▮▮▮ a:test (f8bf095b)` as
/// it starts, `▮▮▮▮ a:test (1s 65ms, f8bf095b)` as it ends, and
/// `▮▮▮▮ b:test (cached, b7d5ce19)` for a task answered from the cache,
/// which has no start line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mark {
    cached: bool,
    /// How long it took, in milliseconds, once it ended.
    took: Option<i64>,
    /// Where its start line ends in the output, through its newline.
    start: Option<u64>,
}

/// Each task moon's checkpoints name in a run's output. A task's own
/// output is prefixed with its target, so no line of it is a checkpoint.
fn checkpoints(output: &[u8]) -> BTreeMap<String, Mark> {
    let mut out: BTreeMap<String, Mark> = BTreeMap::new();
    let mut end = 0;
    for line in output.split(|b| *b == b'\n') {
        end = (end + line.len() + 1).min(output.len());
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        if !line.contains('\u{25AE}') {
            continue;
        }
        let plain = plain(line);
        let Some(rest) = plain.strip_prefix(CHECKPOINT) else {
            continue;
        };
        let rest = rest.trim_end();
        let Some((target, inner)) = rest.split_once(" (") else {
            continue;
        };
        let Some(inner) = inner.strip_suffix(')') else {
            continue;
        };
        let parts: Vec<&str> = inner.split(", ").collect();
        let mark = out.entry(target.to_string()).or_default();
        if parts.contains(&"cached") {
            mark.cached = true;
        }
        if let Some(took) = parts.iter().find_map(|p| duration_ms(p)) {
            mark.took = Some(took);
        } else if !mark.cached && mark.start.is_none() {
            mark.start = Some(end as u64);
        }
    }
    out
}

/// A text with its colour codes taken out: an escape, `[`, and
/// everything up to its final letter.
pub(crate) fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// One of moon's durations, `2m 3s`, `1s 65ms` or `1ms`, in milliseconds.
fn duration_ms(text: &str) -> Option<i64> {
    let mut total = 0.0;
    for word in text.split(' ') {
        let at = word.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
        let n: f64 = word[..at].parse().ok()?;
        total += n * match &word[at..] {
            "ms" => 1.0,
            "s" => 1_000.0,
            "m" => 60_000.0,
            "h" => 3_600_000.0,
            _ => return None,
        };
    }
    Some(total.round() as i64)
}

fn timestamp(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// A manifest a key needs is missing from the store, the key's own or a
/// dependency's at any depth, so the run kept no proof of the key. `task` is
/// the task whose manifest is missing, `key` its key. Every other failure of
/// [`Walk::check`] is a key the tree does not bear out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoManifest {
    pub task: String,
    pub key: String,
}

impl std::fmt::Display for NoManifest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: no manifest for {}", self.task, self.key)
    }
}

impl std::error::Error for NoManifest {}

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`:
/// a key's manifest, the task's own or a dependency's, names an input
/// `path` that the combination's tree does not hold: absent from the tree,
/// or held there with other content. No submission's work makes a file the
/// tree lacks, so such a key holds the branch rather than blaming anyone.
/// `task` is the task whose manifest names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotHeld {
    pub task: String,
    pub path: String,
    /// Whether the tree holds `path` at all, with other content.
    pub differs: bool,
}

impl std::fmt::Display for NotHeld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.differs {
            true => write!(f, "{}: {} is not what the tree holds", self.task, self.path),
            false => write!(f, "{}: {} is not in the tree", self.task, self.path),
        }
    }
}

impl std::error::Error for NotHeld {}

/// The marks moon 2.6.1's `dep_hash_input` gives a dependency in a hash
/// manifest's `deps` in place of a key: `ignored`, its default for a
/// dependency with no outputs; `passthrough`, for an edge the graph
/// ignores or a dependency that passed through; and `outputs` and
/// `outputs-passthrough`, for one whose outputs are among the task's
/// inputs, which the manifest's inputs then name.
pub const DEPENDENCY_MARKS: [&str; 4] =
    ["ignored", "passthrough", "outputs", "outputs-passthrough"];

/// Whether `key` is moon's key for `task` on the tree `tree` reads, over
/// the store `blob` reads ([`Walk::check`]): the units' one check.
#[cfg(test)]
fn check_key(
    key: &str,
    task: &str,
    blob: &dyn Fn(&str) -> Option<Vec<u8>>,
    tree: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<()> {
    Walk::new(blob, tree).check(key, task)
}

/// The check of each key of one run, over one store and one tree
/// ([`Walk::check`]): a manifest walked whole and borne out is not walked
/// again for another key that depends on it, and each input of the tree is
/// read and hashed once, however many manifests name it.
pub struct Walk<'a> {
    blob: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    tree: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    borne: std::cell::RefCell<BTreeSet<(String, String)>>,
    /// Each key read whose manifest declares outputs.
    makes: std::cell::RefCell<BTreeSet<String>>,
    sums: std::cell::RefCell<BTreeMap<String, Option<String>>>,
}

impl<'a> Walk<'a> {
    pub fn new(
        blob: &'a dyn Fn(&str) -> Option<Vec<u8>>,
        tree: &'a dyn Fn(&str) -> Option<Vec<u8>>,
    ) -> Walk<'a> {
        Walk {
            blob,
            tree,
            borne: Default::default(),
            makes: Default::default(),
            sums: Default::default(),
        }
    }

    /// Whether `key` is moon's key for `task` on the combination's tree,
    /// checked without running anything. moon keeps each task's hash
    /// manifest in its blob store under its key, the key the sha256 of the
    /// manifest; the manifest names the task, every input with the sha256 of
    /// its content, and each dependency's key or one of the four marks moon
    /// 2.6.1's `dep_hash_input` writes for a dependency that gives the task
    /// no key ([`DEPENDENCY_MARKS`]), which names no manifest and is walked
    /// no further. Any other value that is not a key is refused. The walk's
    /// `blob` reads the store, and its `tree` a path of the combination's
    /// tree. A signer signs only keys this passes. Where a manifest the walk
    /// needs is missing, it fails with [`NoManifest`]; where a manifest
    /// names an input the tree does not hold, with [`NotHeld`].
    pub fn check(&self, key: &str, task: &str) -> Result<()> {
        self.go(key, task, 0)
    }

    /// Whether the task whose manifest is under `key` declares outputs, as
    /// the manifest says, so that its pass makes files: false for a key that
    /// [`Walk::check`] has not read, or whose manifest is missing or another
    /// task's.
    pub fn makes_files(&self, key: &str) -> bool {
        self.makes.borrow().contains(key)
    }

    /// The sha256 of the tree's file at `path`, read once.
    fn sum(&self, path: &str) -> Option<String> {
        if let Some(sum) = self.sums.borrow().get(path) {
            return sum.clone();
        }
        let sum = (self.tree)(path).map(|held| sha256_hex(&held));
        self.sums.borrow_mut().insert(path.to_string(), sum.clone());
        sum
    }

    fn go(&self, key: &str, task: &str, depth: usize) -> Result<()> {
        if depth > 64 {
            bail!("{task}: dependencies deeper than any graph");
        }
        if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("{task}: {key:?} is no key");
        }
        let walked = (key.to_string(), task.to_string());
        if self.borne.borrow().contains(&walked) {
            return Ok(());
        }
        let bytes = (self.blob)(key).ok_or_else(|| NoManifest {
            task: task.to_string(),
            key: key.to_string(),
        })?;
        if sha256_hex(&bytes) != key {
            bail!("{task}: the manifest under {key} does not hash to it");
        }
        let manifest: Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("{task}: the manifest under {key}"))?;
        let m = &manifest[0];
        if m["target"].as_str() != Some(task) {
            bail!("{task}: the manifest under {key} is {}'s", m["target"]);
        }
        if m["outputs"].as_array().is_some_and(|o| !o.is_empty()) {
            self.makes.borrow_mut().insert(key.to_string());
        }
        let inputs = m["inputs"]
            .as_object()
            .ok_or_else(|| anyhow!("{task}: the manifest names no inputs"))?;
        for (path, sum) in inputs {
            let not_held = |differs| NotHeld {
                task: task.to_string(),
                path: path.clone(),
                differs,
            };
            let held = self.sum(path).ok_or_else(|| not_held(false))?;
            if Some(held.as_str()) != sum.as_str() {
                return Err(not_held(true).into());
            }
        }
        if let Some(deps) = m["deps"].as_object() {
            for (dep, k) in deps {
                match k.as_str() {
                    Some(mark) if DEPENDENCY_MARKS.contains(&mark) => {}
                    Some(k) => self.go(k, dep, depth + 1)?,
                    None => bail!("{task}: dependency {dep} has no key"),
                }
            }
        }
        self.borne.borrow_mut().insert(walked);
        Ok(())
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// moon's blob store under `store`: `<2>/<62>` of a key.
pub fn blob_in(store: &Path, key: &str) -> Option<Vec<u8>> {
    if key.len() < 3 || !key.is_ascii() {
        return None;
    }
    std::fs::read(store.join("blobs").join(&key[..2]).join(&key[2..])).ok()
}

/// What a store a manifest is missing from says of itself, read from the
/// store after the run with nothing run, never from what moon printed. The
/// first that holds is the one given, ordered so it names first what the
/// host must change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreFact {
    /// The store is not a directory.
    Absent,
    /// The user sluice runs as cannot write the store's `blobs`, or the
    /// store where it holds no `blobs`.
    Unwritable { user: String },
    /// The user sluice runs as cannot write the key's shard of `blobs`.
    ShardUnwritable { user: String },
    /// No key of the run's tasks and dependencies has a blob in either
    /// store the run's moon could keep it in.
    NoneKept,
    /// Some key of the run's has a blob there.
    OthersKept,
}

impl std::fmt::Display for StoreFact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreFact::Absent => f.write_str("which does not exist"),
            StoreFact::Unwritable { user } => write!(f, "which {user} cannot write"),
            StoreFact::ShardUnwritable { user } => {
                write!(f, "a directory of which {user} cannot write")
            }
            StoreFact::NoneKept => f.write_str("where moon kept none of the run's manifests"),
            StoreFact::OthersKept => f.write_str("where moon kept others of the run's manifests"),
        }
    }
}

/// [`StoreFact`] of `store`, for the manifest under `key` it lacks, where
/// `kept` of the keys of the run's tasks and dependencies have a blob in
/// either store the run's moon could keep it in. Whether the user sluice
/// runs as can write a directory is `access(2)`'s answer for this
/// process, the open executor's run being its child under its user.
pub fn store_fact(store: &Path, key: &str, kept: usize) -> StoreFact {
    use nix::unistd::{access, AccessFlags};
    if !store.is_dir() {
        return StoreFact::Absent;
    }
    let writes = |dir: &Path| access(dir, AccessFlags::W_OK).is_ok();
    let blobs = store.join("blobs");
    let top = if blobs.is_dir() { &blobs } else { store };
    if !writes(top) {
        return StoreFact::Unwritable { user: user() };
    }
    if key.is_ascii() && key.len() >= 2 {
        let shard = blobs.join(&key[..2]);
        if shard.is_dir() && !writes(&shard) {
            return StoreFact::ShardUnwritable { user: user() };
        }
    }
    if kept == 0 {
        StoreFact::NoneKept
    } else {
        StoreFact::OthersKept
    }
}

/// The name of the user sluice runs as, as `access(2)` reads it, else its
/// uid.
fn user() -> String {
    let uid = nix::unistd::getuid();
    match nix::unistd::User::from_uid(uid) {
        Ok(Some(u)) => u.name,
        _ => uid.to_string(),
    }
}

/// Where moon keeps the blobs and hash manifests of a run in `checkout`
/// whose command starts in `env`, found as moon 2.6.1 finds it
/// (`crates/app/src/session.rs`, `get_cache_engine`), and never from where
/// the host's `[[caches]]` says. `env` is the environment as the command
/// sees it, `[tests] toolchain` sourced
/// ([`super::checks::Context::command_env`]): a toolchain that sets
/// `MOON_HOME` moves moon's home, as sluice's own devenv does. With moon's
/// shared worktree setting on in a linked worktree, it is the repository's
/// base checkout's `.moon/cache` when the base holds `.moon`, else
/// `cache/shared` under moon's home; otherwise, the base checkout itself
/// among it, the checkout's own `.moon/cache`.
pub fn store(checkout: &Path, env: &BTreeMap<String, String>) -> PathBuf {
    // moon's working directory is the checkout, resolved.
    let checkout = checkout
        .canonicalize()
        .unwrap_or_else(|_| checkout.to_path_buf());
    let own = checkout.join(".moon/cache");
    if !shares_worktree_cache(&checkout, env) {
        return own;
    }
    let Ok(repo) = gix::discover(&checkout) else {
        return own;
    };
    if !matches!(repo.kind(), gix::repository::Kind::LinkedWorkTree) {
        return own;
    }
    // `get_repository_root`: the common directory, or its parent when it
    // is a `.git`.
    let mut root = lexical(repo.common_dir());
    if root.ends_with(".git") {
        root.pop();
    }
    let work = lexical(repo.workdir().unwrap_or(repo.git_dir()));
    if root.join(".moon").exists() && root != work {
        root.join(".moon/cache")
    } else {
        moon_home(&checkout, env).join("cache/shared")
    }
}

/// Where moon keeps a run's task archives in `checkout`, the workspace's own
/// `.moon/cache/outputs` whatever its shared worktree setting (moon 2.6.1),
/// a link there leading wherever the repository's toolchain points it. The
/// sandbox opens it where it resolves.
pub fn archives(checkout: &Path) -> PathBuf {
    checkout.join(".moon/cache/outputs")
}

/// Whether moon's archive of a task keeps what the task printed as `name`.
fn is_log(name: &str) -> bool {
    name.starts_with(".moon/cache/states/")
        && (name.ends_with("/stdout.log") || name.ends_with("/stderr.log"))
}

/// The most bytes of an archive's header that says more of the entry after
/// it, a name past 100 bytes among them.
const HEADER_MOST: u64 = 1 << 20;

/// Write moon's archive `from` of a task to `to` without the log that moon
/// keeps in it, so that no registry holds what a check printed
/// (`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`, point 2).
/// One archive gives the same bytes each time. A file that is not compressed
/// is no archive of moon's, holds no log of it and is written as it is.
pub fn without_log(mut from: impl std::io::Read, mut to: impl std::io::Write) -> Result<()> {
    let mut first = Vec::new();
    from.by_ref().take(2).read_to_end(&mut first)?;
    let mut whole = first.as_slice().chain(from);
    if first != [0x1f, 0x8b] {
        std::io::copy(&mut whole, &mut to)?;
        return Ok(());
    }
    let mut tar = GzDecoder::new(whole);
    let mut kept = GzEncoder::new(to, Compression::default());
    // The headers that say more of the entry after them, held until its name
    // is known.
    let mut before = Vec::new();
    let mut long = None;
    let text = |bytes: &[u8]| {
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    };
    loop {
        let mut header = [0u8; 512];
        tar.read_exact(&mut header).context("reading an entry")?;
        if header == [0u8; 512] {
            // The end of the archive.
            kept.write_all(&before)?;
            kept.write_all(&header)?;
            std::io::copy(&mut tar, &mut kept)?;
            kept.finish()?;
            return Ok(());
        }
        let size = text(&header[124..136]);
        let size = u64::from_str_radix(size.trim(), 8)
            .with_context(|| format!("{size:?} is no size of an entry"))?;
        let size = size.next_multiple_of(512);
        let kind = header[156];
        if matches!(kind, b'L' | b'K' | b'x' | b'g') {
            if size > HEADER_MOST {
                bail!("a header of {size} bytes");
            }
            let mut more = Vec::new();
            tar.by_ref().take(size).read_to_end(&mut more)?;
            if kind == b'L' {
                long = Some(text(&more));
            }
            before.extend(header);
            before.extend(more);
            continue;
        }
        let name = long.take().unwrap_or_else(|| text(&header[..100]));
        let mut entry = tar.by_ref().take(size);
        let read = if is_log(&name) {
            std::io::copy(&mut entry, &mut std::io::sink())?
        } else {
            kept.write_all(&before)?;
            kept.write_all(&header)?;
            std::io::copy(&mut entry, &mut kept)?
        };
        before.clear();
        if read != size {
            bail!("{name} is cut short");
        }
    }
}

/// The SHA-256 of moon's archive at `path` as [`without_log`] writes it.
pub fn digest_without_log(path: &Path) -> Result<String> {
    use sha2::{Digest as _, Sha256};
    let file = std::fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut hash = Sha256::new();
    without_log(file, &mut hash)
        .with_context(|| format!("leaving the log out of {}", path.display()))?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Write the file at `path`, a copy of moon's archive that no check can
/// write, again as [`without_log`] gives it.
pub fn leave_out_log(path: &Path) -> Result<()> {
    let new = path.with_extension("new");
    let write = || -> Result<()> {
        let mut to = std::io::BufWriter::new(std::fs::File::create(&new)?);
        without_log(std::fs::File::open(path)?, &mut to)?;
        to.flush()?;
        Ok(std::fs::rename(&new, path)?)
    };
    write().with_context(|| format!("leaving the log out of {}", path.display()))
}

/// moon's variable of its shared worktree setting, which decides alone where
/// it is set.
const SHARED_WORKTREE_CACHE: &str = "MOON_CACHE_SHARED_WORKTREE_CACHE";

/// The script that runs moon, its arguments, with everything that moon keeps
/// of the run in the checkout's own `.moon/cache`: its shared worktree setting
/// off, and a folder of the checkout's own in place of each link there to one
/// that is shared. It runs once the toolchain's script is sourced, since that
/// script may turn the setting on or make a link, as devenv's shell hook does
/// each time it is entered; what a link led to is left as it is.
const OWN_STORE: &str = "set -e; \
     for d in .moon/cache .moon/cache/outputs .moon/cache/manifests .moon/cache/blobs; do \
     if [ -L \"$d\" ]; then rm \"$d\"; fi; mkdir -p \"$d\"; done; \
     export MOON_CACHE_SHARED_WORKTREE_CACHE=false; exec \"$@\"";

/// Where moon keeps the blobs and manifests of a run in `checkout` that
/// [`OWN_STORE`] starts, and beside them its [`archives`].
pub fn own_store(checkout: &Path) -> PathBuf {
    checkout.join(".moon/cache")
}

/// Where a run's moon kept the files of its checks.
pub(crate) struct Kept {
    checkout: PathBuf,
    /// The store that the run's record names, which worktrees can share.
    store: PathBuf,
}

/// How moon keeps the files of a check.
#[derive(Debug, PartialEq)]
pub(crate) enum Held {
    /// In the archive at this path.
    Archive(PathBuf),
    /// By digest in [`Kept::own`], a manifest and its blobs.
    ByDigest,
}

impl Kept {
    pub fn new(checkout: &Path, store: &Path) -> Kept {
        Kept {
            checkout: checkout.to_path_buf(),
            store: store.to_path_buf(),
        }
    }

    /// The checkout's own store, the one that files are taken from.
    pub fn own(&self) -> PathBuf {
        own_store(&self.checkout)
    }

    /// How moon keeps the files of the check whose key is `key`; none where it
    /// keeps nothing of it. Files that lie outside the checkout are refused,
    /// naming the settings that share them
    /// (`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).
    pub fn held(&self, key: &str) -> Result<Option<Held>> {
        let folder = archives(&self.checkout);
        if let Some(archive) = archive_in(&folder, key) {
            self.inside(&folder)?;
            return Ok(Some(Held::Archive(archive)));
        }
        for store in [&self.own(), &self.store] {
            if by_digest::holds(store, key) {
                self.inside(store)?;
                return Ok(Some(Held::ByDigest));
            }
        }
        Ok(None)
    }

    fn inside(&self, folder: &Path) -> Result<()> {
        use super::checks::resolved;
        if resolved(folder).starts_with(resolved(&self.checkout)) {
            return Ok(());
        }
        bail!(
            "moon keeps them in {}, which lies outside this checkout, so sluice signs none of \
             them: turn off cache.unstable_sharedWorktreeCache in .moon/workspace.yml and \
             {SHARED_WORKTREE_CACHE}, and link no folder of .moon/cache to a shared one",
            folder.display()
        )
    }
}

/// The name of the archive of the task whose key is `key`.
pub(crate) fn archive_name(key: &str) -> String {
    format!("{key}.tar.gz")
}

/// Moon's archive in `folder` of the task whose key is `key`, where it is a
/// regular file; none for a key that is no plain name, and for a link that a
/// check left.
pub(crate) fn archive_in(folder: &Path, key: &str) -> Option<PathBuf> {
    let plain = !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric());
    let at = folder.join(archive_name(key));
    (plain && std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_file())).then_some(at)
}

/// moon's shared worktree setting for a run given `env` (moon 2.6.1,
/// `crates/config/src/workspace/cache_config.rs`). moon applies the
/// environment over its files, so `MOON_CACHE_SHARED_WORKTREE_CACHE`, when
/// set, decides alone: on for `1`, `true`, `yes`, `on`, `enabled` or
/// `enable` in any case, off for anything else, empty included. Unset, the
/// workspace's `cache.unstable_sharedWorktreeCache` decides, off when it
/// says nothing.
fn shares_worktree_cache(checkout: &Path, env: &BTreeMap<String, String>) -> bool {
    if let Some(v) = env.get(SHARED_WORKTREE_CACHE) {
        return matches!(
            v.to_lowercase().as_str(),
            "1" | "true" | "yes" | "on" | "enabled" | "enable"
        );
    }
    // moon reads both files, the later over the earlier.
    ["workspace.yml", "workspace.yaml"]
        .iter()
        .rev()
        .filter_map(|f| std::fs::read_to_string(checkout.join(".moon").join(f)).ok())
        .find_map(|yaml| workspace_setting(&yaml))
        .unwrap_or(false)
}

/// `cache.unstable_sharedWorktreeCache` of a workspace's YAML, as a
/// mapping under `cache` in block or flow style, the boolean read as
/// moon's YAML reads one; `None` when the workspace does not say.
fn workspace_setting(yaml: &str) -> Option<bool> {
    let key = regex::Regex::new(r"unstable_sharedWorktreeCache\s*:\s*([A-Za-z]+)").unwrap();
    let boolean = |text: &str| {
        key.captures(text).and_then(|c| match &c[1] {
            "true" | "True" | "TRUE" => Some(true),
            "false" | "False" | "FALSE" => Some(false),
            _ => None,
        })
    };
    let mut lines = yaml.lines();
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("cache:") else {
            continue;
        };
        if rest.trim_start().starts_with('{') {
            return boolean(rest);
        }
        // The block ends at the next line that is neither indented, blank
        // nor a comment.
        return lines
            .take_while(|l| l.starts_with([' ', '\t']) || l.trim().is_empty() || l.starts_with('#'))
            .filter(|l| !l.trim_start().starts_with('#'))
            .find_map(boolean);
    }
    None
}

/// moon's home, as moon 2.6.1 reads it from a run's `env`
/// (`crates/env/src/lib.rs`): `MOON_HOME`, else `$XDG_DATA_HOME/moon`,
/// else `.moon` under `HOME` or the user's home directory; a relative
/// path is taken from the run's working directory, `cwd`, and an empty
/// variable is unset.
fn moon_home(cwd: &Path, env: &BTreeMap<String, String>) -> PathBuf {
    let set = |k: &str| env.get(k).filter(|v| !v.is_empty());
    let path = |k: &str| set(k).map(|v| cwd.join(v));
    path("MOON_HOME")
        .or_else(|| path("XDG_DATA_HOME").map(|x| x.join("moon")))
        .unwrap_or_else(|| {
            set("HOME")
                .map(PathBuf::from)
                .or_else(std::env::home_dir)
                .unwrap_or_default()
                .join(".moon")
        })
}

/// `path` with `.` and `..` taken out by its components alone, as moon's
/// `clean_components` does: a linked worktree's common directory is given
/// as `<git dir>/../..`.
fn lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

pub(crate) mod by_digest;
pub(crate) mod junit;

#[cfg(test)]
mod telemetry_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A change to a file the toolchain is set up from, or to moon's
    /// workspace, is the repository's own and affects every required check;
    /// a project's own `moon.yml`, and any other file, is not.
    #[test]
    fn the_toolchains_files_affect_every_check() {
        for path in [
            "devenv.nix",
            "devenv.lock",
            ".prototools",
            "flake.lock",
            ".moon/workspace.yml",
        ] {
            assert!(own_setting(path), "{path}");
        }
        for path in ["a/moon.yml", "a/lib", "docs/devenv.nix.md"] {
            assert!(!own_setting(path), "{path}");
        }
    }

    /// A task kept out of CI is named with the entry that names
    /// it, its own name before a tag; one in CI, or not required, is not.
    #[test]
    fn a_required_task_kept_out_of_ci_is_named_with_its_entry() {
        let task = |tags: &[&str], in_ci| Task {
            tags: tags.iter().map(|t| t.to_string()).collect(),
            in_ci,
            cached: true,
            deps: Vec::new(),
            reports: Vec::new(),
            makes_files: false,
        };
        let tasks = BTreeMap::from([
            ("app:serve".to_string(), task(&["check-fast"], false)),
            ("app:test".to_string(), task(&["check-fast"], true)),
            ("root:integration".to_string(), task(&["check-fast"], false)),
            ("root:screenshots".to_string(), task(&[], false)),
        ]);
        let required = ["#check-fast".to_string(), "root:integration".to_string()];
        let kept: Vec<(String, String)> = kept_out(&tasks, &required)
            .into_iter()
            .map(|k| (k.task, k.entry))
            .collect();
        assert_eq!(
            kept,
            [
                ("app:serve".to_string(), "#check-fast".to_string()),
                (
                    "root:integration".to_string(),
                    "root:integration".to_string()
                ),
            ]
        );
    }

    /// Of what a run runs alone, a name no task has holds none, and one
    /// whose every task moon keeps out of its CI mode holds none and names
    /// them; a tag of both kinds holds those a run runs. Any other ask
    /// reads a plain name as its own one task and a tag as every task
    /// tagged with it, as `sluice costs` does.
    #[test]
    fn a_name_no_run_runs_has_no_tasks() {
        struct Tasks;
        impl Asks for Tasks {
            fn moon(&self, args: &[&str], _: &[(&str, &str)], _: Option<&[u8]>) -> Result<Vec<u8>> {
                assert_eq!(args, ["query", "tasks"]);
                Ok(br##"{"tasks":{"app":{
                  "test":{"target":"app:test","tags":["fast"],"options":{"runInCI":true},"deps":[]},
                  "serve":{"target":"app:serve","tags":["fast","serve"],"options":{"runInCI":false},"deps":[]}
                }}}"##
                .to_vec())
            }

            fn changed(&self, _: &str, _: &str) -> Result<Vec<String>> {
                unreachable!("no change is asked of")
            }
        }
        let names = [
            "app:test",
            "app:gone",
            "app:serve",
            "#fast",
            "#serve",
            "#gone",
        ]
        .map(String::from);
        let held = |run_alone| {
            let of = Moon.tasks_of_by(&Tasks, &names, run_alone).unwrap();
            names
                .iter()
                .map(|n| (of[n].tasks.join(" "), of[n].kept_out.join(" ")))
                .collect::<Vec<_>>()
        };
        let of =
            |pairs: [(&str, &str); 6]| pairs.map(|(a, b)| (a.to_string(), b.to_string())).to_vec();
        assert_eq!(
            held(true),
            of([
                ("app:test", ""),
                ("", ""),
                ("", "app:serve"),
                ("app:test", "app:serve"),
                ("", "app:serve"),
                ("", ""),
            ])
        );
        assert_eq!(
            held(false),
            of([
                ("app:test", ""),
                ("app:gone", ""),
                ("app:serve", ""),
                ("app:serve app:test", ""),
                ("app:serve", ""),
                ("", ""),
            ])
        );
    }

    /// A run is cold when it holds a test `[tests] cold` names, by
    /// its name or a tag it carries; tests it does not hold make it warm.
    #[test]
    fn a_run_holding_a_cold_test_is_cold() {
        let task = |tags: &[&str]| Task {
            tags: tags.iter().map(|t| t.to_string()).collect(),
            in_ci: true,
            cached: true,
            deps: Vec::new(),
            reports: Vec::new(),
            makes_files: false,
        };
        let tasks = BTreeMap::from([
            ("app:bench".to_string(), task(&["check-fast", "bench"])),
            ("app:test".to_string(), task(&["check-fast"])),
            ("root:timing".to_string(), task(&[])),
        ]);
        let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let bench = s(&["#bench"]);
        assert!(holds_cold(&tasks, &s(&["app:bench", "app:test"]), &bench));
        assert!(!holds_cold(&tasks, &s(&["app:test"]), &bench));
        assert!(holds_cold(
            &tasks,
            &s(&["root:timing"]),
            &s(&["root:timing"])
        ));
        assert!(!holds_cold(&tasks, &s(&["app:test"]), &s(&["root:timing"])));
        assert!(!holds_cold(&tasks, &s(&["app:bench"]), &[]));
        // A tag names no task by its own name.
        assert!(!holds_cold(&tasks, &s(&["app:test"]), &s(&["#app:test"])));
    }

    /// `[tests] cold` is a list of tests; anything else is refused.
    #[test]
    fn a_cold_that_is_no_list_is_refused() {
        use sluice_seams::{Setting, Settings};
        assert_eq!(cold_tests(&Settings::new()).unwrap(), Vec::<String>::new());
        let list = Settings::from([(
            "cold".to_string(),
            Setting::List(vec!["#bench".to_string()]),
        )]);
        assert_eq!(cold_tests(&list).unwrap(), ["#bench"]);
        let text = Settings::from([("cold".to_string(), Setting::Text("#bench".into()))]);
        assert_eq!(
            cold_tests(&text).unwrap_err().to_string(),
            "[tests] cold must be a list of tests, named as require names them"
        );
    }

    mod keys {
        use super::super::*;
        use std::collections::BTreeMap;

        /// A blob store and a tree, built as moon builds them.
        struct Store(BTreeMap<String, Vec<u8>>);

        impl Store {
            fn manifest(
                &mut self,
                task: &str,
                inputs: &[(&str, &str)],
                deps: &[(&str, &str)],
            ) -> String {
                let inputs: BTreeMap<&str, String> = inputs
                    .iter()
                    .map(|(p, c)| (*p, sha256_hex(c.as_bytes())))
                    .collect();
                let deps: BTreeMap<&str, &str> = deps.iter().copied().collect();
                let bytes = serde_json::to_vec(&serde_json::json!([{
                    "command": "true", "args": [], "deps": deps, "env": {},
                    "inputs": inputs, "inputEnv": {}, "outputs": [], "projectDeps": [],
                    "target": task, "toolchains": ["system"], "version": "3"
                }]))
                .unwrap();
                let key = sha256_hex(&bytes);
                self.0.insert(key.clone(), bytes);
                key
            }
        }

        fn tree(files: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<Vec<u8>> {
            let files: BTreeMap<&str, &str> = files.iter().copied().collect();
            move |p: &str| files.get(p).map(|c| c.as_bytes().to_vec())
        }

        #[test]
        fn a_key_the_tree_bears_out_passes() {
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let b = s.manifest(
                "b:test",
                &[("b/y", "2")],
                &[("a:test", &a), ("c:lint", "ignored")],
            );
            let blob = |k: &str| s.0.get(k).cloned();
            let t = tree(&[("a/x", "1"), ("b/y", "2")]);
            check_key(&b, "b:test", &blob, &t).unwrap();
        }

        /// A run's keys walked over one store and one tree read each
        /// manifest they share and each input once, and a key the walk
        /// bore out for one task is still refused for another.
        #[test]
        fn a_walk_reads_what_its_keys_share_once() {
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let b = s.manifest("b:test", &[("a/x", "1"), ("b/y", "2")], &[("a:test", &a)]);
            let c = s.manifest("c:test", &[("b/y", "2")], &[("a:test", &a)]);
            let blobs = std::cell::RefCell::new(BTreeMap::<String, usize>::new());
            let files = std::cell::RefCell::new(BTreeMap::<String, usize>::new());
            let blob = |k: &str| {
                *blobs.borrow_mut().entry(k.to_string()).or_default() += 1;
                s.0.get(k).cloned()
            };
            let t = tree(&[("a/x", "1"), ("b/y", "2")]);
            let read = |p: &str| {
                *files.borrow_mut().entry(p.to_string()).or_default() += 1;
                t(p)
            };
            let walk = Walk::new(&blob, &read);
            for (key, task) in [(&b, "b:test"), (&c, "c:test"), (&a, "a:test")] {
                walk.check(key, task).unwrap();
            }
            assert!(blobs.borrow().values().all(|n| *n == 1), "{blobs:?}");
            assert!(files.borrow().values().all(|n| *n == 1), "{files:?}");
            let e = walk.check(&a, "b:test").unwrap_err();
            assert!(e.to_string().contains("a:test"), "{e}");
        }

        #[test]
        fn a_key_of_another_combination_is_refused() {
            let mut s = Store(BTreeMap::new());
            let other = s.manifest("a:test", &[("a/x", "other")], &[]);
            let blob = |k: &str| s.0.get(k).cloned();
            let e = check_key(&other, "a:test", &blob, &tree(&[("a/x", "1")])).unwrap_err();
            assert!(
                e.to_string().contains("a/x is not what the tree holds"),
                "{e}"
            );
        }

        #[test]
        fn an_altered_manifest_is_refused() {
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let mut forged = s.0[&a].clone();
            forged.extend(b" ");
            s.0.insert(a.clone(), forged);
            let blob = |k: &str| s.0.get(k).cloned();
            let e = check_key(&a, "a:test", &blob, &tree(&[("a/x", "1")])).unwrap_err();
            assert!(e.to_string().contains("does not hash"), "{e}");
        }

        #[test]
        fn a_key_named_for_another_task_is_refused() {
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let blob = |k: &str| s.0.get(k).cloned();
            let e = check_key(&a, "b:test", &blob, &tree(&[("a/x", "1")])).unwrap_err();
            assert!(e.to_string().contains("a:test"), "{e}");
            let none = check_key(&"0".repeat(64), "a:test", &blob, &tree(&[])).unwrap_err();
            assert!(none.to_string().contains("no manifest"), "{none}");
        }

        #[test]
        fn a_dependency_the_tree_does_not_bear_out_is_refused() {
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "stale")], &[]);
            let b = s.manifest("b:test", &[("b/y", "2")], &[("a:test", &a)]);
            let blob = |k: &str| s.0.get(k).cloned();
            let e =
                check_key(&b, "b:test", &blob, &tree(&[("a/x", "1"), ("b/y", "2")])).unwrap_err();
            assert!(e.to_string().starts_with("a:test:"), "{e}");
        }

        /// A dependency moon 2.6.1 names by one of its four marks gives no
        /// key and is walked no further, so the key is borne out walking
        /// its keyed dependency alone; any other value that is no key is
        /// refused as one.
        #[test]
        fn moons_dependency_marks_are_no_key() {
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let b = s.manifest(
                "b:test",
                &[("b/y", "2")],
                &[
                    ("a:test", &a),
                    ("c:lint", "ignored"),
                    ("d:gen", "passthrough"),
                    ("e:build", "outputs"),
                    ("f:setup", "outputs-passthrough"),
                ],
            );
            let t = tree(&[("a/x", "1"), ("b/y", "2")]);
            let walked = std::cell::RefCell::new(Vec::new());
            let blob = |k: &str| {
                walked.borrow_mut().push(k.to_string());
                s.0.get(k).cloned()
            };
            check_key(&b, "b:test", &blob, &t).unwrap();
            assert_eq!(*walked.borrow(), [b.clone(), a.clone()]);

            let stale = s.manifest("b:test", &[("b/y", "2")], &[("c:lint", "stale")]);
            let blob = |k: &str| s.0.get(k).cloned();
            let e = check_key(&stale, "b:test", &blob, &t).unwrap_err();
            assert_eq!(e.downcast_ref::<NoManifest>(), None, "{e}");
            assert_eq!(e.to_string(), "c:lint: \"stale\" is no key");
        }

        /// A missing manifest, the key's own or a dependency's,
        /// is a proof the run did not keep, told apart by its type and
        /// naming the task whose manifest is missing; a manifest that does
        /// not hash to its key, or an input the tree does not hold, is a
        /// key the tree does not bear out.
        #[test]
        fn a_missing_manifest_is_told_from_one_the_tree_does_not_bear_out() {
            let missing = |e: &anyhow::Error| e.downcast_ref::<NoManifest>().cloned();
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let b = s.manifest("b:test", &[("b/y", "2")], &[("a:test", &a)]);
            let c = s.manifest("c:test", &[("c/z", "3")], &[("b:test", &b)]);
            let t = tree(&[("a/x", "1"), ("b/y", "2"), ("c/z", "3")]);

            // The key's own manifest gone.
            let gone = "0".repeat(64);
            let blob = |k: &str| s.0.get(k).cloned();
            let e = check_key(&gone, "a:test", &blob, &t).unwrap_err();
            assert_eq!(
                missing(&e),
                Some(NoManifest {
                    task: "a:test".into(),
                    key: gone.clone()
                })
            );
            assert_eq!(e.to_string(), format!("a:test: no manifest for {gone}"));

            // A dependency's, two deep.
            let mut held = s.0.clone();
            held.remove(&a);
            let blob = |k: &str| held.get(k).cloned();
            let e = check_key(&c, "c:test", &blob, &t).unwrap_err();
            assert_eq!(
                missing(&e),
                Some(NoManifest {
                    task: "a:test".into(),
                    key: a.clone()
                }),
                "{e}"
            );

            // An altered manifest.
            let mut forged = s.0.clone();
            forged.get_mut(&a).unwrap().extend(b" ");
            let blob = |k: &str| forged.get(k).cloned();
            let e = check_key(&b, "b:test", &blob, &t).unwrap_err();
            assert_eq!(missing(&e), None, "{e}");

            // An input the tree does not hold.
            let blob = |k: &str| s.0.get(k).cloned();
            let e = check_key(&b, "b:test", &blob, &tree(&[("b/y", "2")])).unwrap_err();
            assert!(e.to_string().contains("a/x is not in the tree"), "{e}");
            assert_eq!(missing(&e), None, "{e}");
        }

        /// A key whose manifest, its own or a dependency's, names an input
        /// the tree lacks or holds with other content is told apart by its
        /// type, naming the task and the file; a manifest that does not hash
        /// to its key names no file
        /// (`a-key-the-tree-does-not-bear-out-holds-the-branch`).
        #[test]
        fn a_file_the_tree_does_not_hold_is_named() {
            let not_held = |e: &anyhow::Error| e.downcast_ref::<NotHeld>().cloned();
            let mut s = Store(BTreeMap::new());
            let a = s.manifest("a:test", &[("a/x", "1")], &[]);
            let b = s.manifest("b:test", &[("b/y", "2")], &[("a:test", &a)]);
            let blob = |k: &str| s.0.get(k).cloned();

            // A dependency's input the tree lacks.
            let e = check_key(&b, "b:test", &blob, &tree(&[("b/y", "2")])).unwrap_err();
            assert_eq!(
                not_held(&e),
                Some(NotHeld {
                    task: "a:test".into(),
                    path: "a/x".into(),
                    differs: false,
                })
            );
            assert_eq!(e.to_string(), "a:test: a/x is not in the tree");

            // The key's own input the tree holds with other content.
            let t = tree(&[("a/x", "1"), ("b/y", "other")]);
            let e = check_key(&b, "b:test", &blob, &t).unwrap_err();
            assert_eq!(
                not_held(&e),
                Some(NotHeld {
                    task: "b:test".into(),
                    path: "b/y".into(),
                    differs: true,
                })
            );
            assert_eq!(e.to_string(), "b:test: b/y is not what the tree holds");

            // A manifest that does not hash to its key.
            let mut forged = s.0.clone();
            forged.get_mut(&a).unwrap().extend(b" ");
            let blob = |k: &str| forged.get(k).cloned();
            let t = tree(&[("a/x", "1"), ("b/y", "2")]);
            let e = check_key(&b, "b:test", &blob, &t).unwrap_err();
            assert_eq!(not_held(&e), None, "{e}");
        }
    }

    /// How [`file_at`] reads a revision's tree, over a repository built
    /// with gix in the test's own process, so no git runs.
    mod tree {
        use super::super::*;
        use crate::scratch_repo::ScratchRepo;
        use gix::objs::tree::EntryKind;
        use std::collections::BTreeMap;

        /// A repository whose one commit holds a file, a link to it from
        /// another folder, and links out of the tree, to nothing, to a
        /// folder and in a loop, each written as git writes a tracked
        /// link: a blob of its target under mode `120000`. The commit's id.
        fn links(state: &Path, name: &str) -> (ScratchRepo, String) {
            let r = ScratchRepo::new(state, name);
            let mut tree = r
                .repo
                .edit_tree(gix::ObjectId::empty_tree(gix::hash::Kind::Sha1))
                .unwrap();
            let entries = [
                ("docs/arch/core.md", EntryKind::Blob, "the rules\n"),
                (
                    ".claude/rules/core.md",
                    EntryKind::Link,
                    "../../docs/arch/core.md",
                ),
                ("out", EntryKind::Link, "/etc/hosts"),
                (
                    ".claude/rules/leaves.md",
                    EntryKind::Link,
                    "../../../../outside",
                ),
                ("dangling", EntryKind::Link, "nothing"),
                ("folder", EntryKind::Link, "docs"),
                ("loop-a", EntryKind::Link, "loop-b"),
                ("loop-b", EntryKind::Link, "loop-a"),
            ];
            for (path, kind, content) in entries {
                let blob = r.repo.write_blob(content.as_bytes()).unwrap().detach();
                tree.upsert(path, kind, blob).unwrap();
            }
            let tree = tree.write().unwrap().detach();
            let who = gix::actor::Signature {
                name: "sluice".into(),
                email: "sluice@localhost".into(),
                time: gix::date::Time {
                    seconds: 0,
                    offset: 0,
                },
            };
            let commit = gix::objs::Commit {
                tree,
                parents: Default::default(),
                author: who.clone(),
                committer: who,
                encoding: None,
                message: "links".into(),
                extra_headers: vec![],
            };
            let id = r.repo.write_object(&commit).unwrap().detach().to_string();
            (r, id)
        }

        /// moon hashes a task's input through a tracked link, so the tree is
        /// read through it, from the link's own folder, as git's
        /// `--follow-symlinks` reads it: flume's
        /// `.claude/rules/core-details.md`, a link to
        /// `docs/architecture/core-details.md`, read as the link's own text
        /// refused root:format's key on 2026-11-19. A link that leaves the
        /// tree, names a path the tree does not hold, loops, or names a
        /// folder is no file of the tree, nor is a folder or a path the tree
        /// lacks, and a key naming it is still refused. Every file is read
        /// by gix, with no process started
        /// (`a-keys-input-that-the-tree-holds-as-a-link-is-read-as-the-file-it-names`).
        #[test]
        fn a_tracked_link_is_read_as_the_file_it_names() {
            crate::in_kit(|kit, _| {
                let (r, at) = links(kit.state(), "moon-links");
                let read = |p: &str| file_at(r.path(), &at, p);
                assert_eq!(
                    read("docs/arch/core.md").as_deref(),
                    Some(&b"the rules\n"[..])
                );
                assert_eq!(
                    read(".claude/rules/core.md").as_deref(),
                    Some(&b"the rules\n"[..])
                );
                assert_eq!(
                    read("folder/arch/core.md").as_deref(),
                    Some(&b"the rules\n"[..])
                );
                for p in [
                    "out",
                    ".claude/rules/leaves.md",
                    "dangling",
                    "folder",
                    "loop-a",
                    "missing",
                    "docs",
                    "docs/arch/core.md/more",
                ] {
                    assert_eq!(read(p), None, "{p}");
                }

                let key_of = |input: &str, content: &[u8]| {
                    let inputs: BTreeMap<&str, String> = [(input, sha256_hex(content))].into();
                    let bytes = serde_json::to_vec(&serde_json::json!([{
                        "deps": {}, "inputs": inputs, "target": "root:format"
                    }]))
                    .unwrap();
                    (sha256_hex(&bytes), bytes)
                };
                let (key, bytes) = key_of(".claude/rules/core.md", b"the rules\n");
                check_key(&key, "root:format", &|_| Some(bytes.clone()), &read).unwrap();
                for (link, on_disk) in [
                    ("out", std::fs::read("/etc/hosts").unwrap_or_default()),
                    (".claude/rules/leaves.md", b"outside\n".to_vec()),
                    ("dangling", b"nothing\n".to_vec()),
                ] {
                    let (key, bytes) = key_of(link, &on_disk);
                    let e = check_key(&key, "root:format", &|_| Some(bytes.clone()), &read)
                        .unwrap_err();
                    assert_eq!(
                        e.to_string(),
                        format!("root:format: {link} is not in the tree")
                    );
                }
            })
        }
    }

    /// Where moon 2.6.1 keeps a run's manifests, over repositories laid out
    /// as git lays them out.
    mod stores {
        use super::super::*;
        use crate::instance::HostCache;

        /// A directory under the kit's state folder, resolved as moon's
        /// working directory is.
        struct Scratch(PathBuf);

        impl Scratch {
            fn new(state: &Path, name: &str) -> Scratch {
                let dir = state.join(name);
                std::fs::create_dir_all(&dir).unwrap();
                Scratch(dir.canonicalize().unwrap())
            }
        }

        /// A linked worktree at `at` of the repository whose common
        /// directory is `common`, as `git worktree add` writes one.
        fn worktree(common: &Path, at: &Path) {
            let admin = common.join("worktrees").join(at.file_name().unwrap());
            std::fs::create_dir_all(&admin).unwrap();
            std::fs::create_dir_all(at).unwrap();
            std::fs::write(admin.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            std::fs::write(admin.join("commondir"), "../..\n").unwrap();
            std::fs::write(
                admin.join("gitdir"),
                format!("{}\n", at.join(".git").display()),
            )
            .unwrap();
            std::fs::write(at.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
        }

        fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        }

        const ON: (&str, &str) = ("MOON_CACHE_SHARED_WORKTREE_CACHE", "true");

        /// A store a manifest is missing from says, in turn, that it does
        /// not exist, that its user cannot write it or the key's directory
        /// of it, and whether moon kept the run's other manifests there,
        /// each case in a directory of its own. `access(2)` refuses root
        /// nothing, so as root the two unwritable cases are skipped.
        #[test]
        fn the_store_says_why_a_manifest_is_missing() {
            crate::in_kit(|kit, _| {
                use std::os::unix::fs::PermissionsExt;
                let s = Scratch::new(kit.state(), "facts");
                let key = format!("ab{}", "0".repeat(62));
                let mode = |p: &Path, m: u32| {
                    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap()
                };
                let me = user();

                let absent = s.0.join("absent");
                assert_eq!(store_fact(&absent, &key, 3), StoreFact::Absent);
                assert_eq!(
                    store_fact(&absent, &key, 3).to_string(),
                    "which does not exist"
                );
                let file = s.0.join("a-file");
                std::fs::write(&file, "").unwrap();
                assert_eq!(store_fact(&file, &key, 3), StoreFact::Absent);

                let none = s.0.join("none");
                std::fs::create_dir_all(none.join("blobs")).unwrap();
                assert_eq!(store_fact(&none, &key, 0), StoreFact::NoneKept);
                assert_eq!(
                    store_fact(&none, &key, 0).to_string(),
                    "where moon kept none of the run's manifests"
                );

                let others = s.0.join("others");
                std::fs::create_dir_all(others.join("blobs/cd")).unwrap();
                assert_eq!(store_fact(&others, &key, 2), StoreFact::OthersKept);
                assert_eq!(
                    store_fact(&others, &key, 2).to_string(),
                    "where moon kept others of the run's manifests"
                );

                if nix::unistd::getuid().is_root() {
                    eprintln!(
                        "skipped: as root, access(2) refuses no write, so a store \
                         its user cannot write is not made here"
                    );
                    return;
                }

                // `blobs` its user cannot write.
                let locked = s.0.join("locked");
                std::fs::create_dir_all(locked.join("blobs")).unwrap();
                mode(&locked.join("blobs"), 0o555);
                let fact = store_fact(&locked, &key, 2);
                mode(&locked.join("blobs"), 0o755);
                assert_eq!(fact, StoreFact::Unwritable { user: me.clone() });
                assert_eq!(fact.to_string(), format!("which {me} cannot write"));

                // No `blobs`, and the store its user cannot write.
                let bare = s.0.join("bare");
                std::fs::create_dir_all(&bare).unwrap();
                mode(&bare, 0o555);
                let fact = store_fact(&bare, &key, 0);
                mode(&bare, 0o755);
                assert_eq!(fact, StoreFact::Unwritable { user: me.clone() });

                // The key's directory its user cannot write.
                let shard = s.0.join("shard");
                std::fs::create_dir_all(shard.join("blobs/ab")).unwrap();
                mode(&shard.join("blobs/ab"), 0o555);
                let fact = store_fact(&shard, &key, 2);
                let other = store_fact(&shard, &format!("cd{}", "0".repeat(62)), 2);
                mode(&shard.join("blobs/ab"), 0o755);
                assert_eq!(fact, StoreFact::ShardUnwritable { user: me.clone() });
                assert_eq!(
                    fact.to_string(),
                    format!("a directory of which {me} cannot write")
                );
                assert_eq!(other, StoreFact::OthersKept);
            })
        }

        #[test]
        fn a_key_is_read_where_moon_keeps_it() {
            crate::in_kit(|kit, _| {
                let s = Scratch::new(kit.state(), "keeps");
                let home = s.0.join("home");

                // A repository whose base checkout holds `.moon`, a worktree
                // beside it.
                let base = s.0.join("base");
                gix::init(&base).unwrap();
                std::fs::create_dir_all(base.join(".moon")).unwrap();
                let linked = s.0.join("linked");
                worktree(&base.join(".git"), &linked);
                std::fs::create_dir_all(linked.join(".moon")).unwrap();
                let shared = base.join(".moon/cache");

                // The setting off: the checkout's own.
                let none = env(&[("HOME", home.to_str().unwrap())]);
                assert_eq!(store(&linked, &none), linked.join(".moon/cache"));
                // On, in a linked worktree: the base's, where moon wrote the
                // manifest.
                let on = env(&[ON, ("HOME", home.to_str().unwrap())]);
                assert_eq!(store(&linked, &on), shared);
                let key = "ab".to_string() + &"c".repeat(62);
                let blobs = shared.join("blobs/ab");
                std::fs::create_dir_all(&blobs).unwrap();
                std::fs::write(blobs.join("c".repeat(62)), b"manifest").unwrap();
                assert_eq!(
                    blob_in(&store(&linked, &on), &key).as_deref(),
                    Some(&b"manifest"[..])
                );
                assert_eq!(blob_in(&store(&linked, &none), &key), None);
                // On, in the base checkout itself: its own.
                assert_eq!(store(&base, &on), shared);
                assert_eq!(store(&base, &none), shared);

                // A worktree of a bare repository: moon's home, from the
                // run's environment.
                let bare = s.0.join("repo.git");
                gix::init_bare(&bare).unwrap();
                let main = s.0.join("main");
                worktree(&bare, &main);
                let moon_home = s.0.join("moon-home");
                let with_home = env(&[
                    ON,
                    ("HOME", home.to_str().unwrap()),
                    ("MOON_HOME", moon_home.to_str().unwrap()),
                ]);
                assert_eq!(store(&main, &with_home), moon_home.join("cache/shared"));
                assert_eq!(store(&main, &on), home.join(".moon/cache/shared"));
                let xdg = env(&[
                    ON,
                    ("HOME", home.to_str().unwrap()),
                    ("XDG_DATA_HOME", s.0.join("data").to_str().unwrap()),
                ]);
                assert_eq!(store(&main, &xdg), s.0.join("data/moon/cache/shared"));
                assert_eq!(store(&main, &none), main.join(".moon/cache"));

                // A host cache whose `dir` is elsewhere moves nothing.
                let elsewhere = HostCache {
                    dir: s.0.join("caches/moon"),
                    socket: None,
                    env: env(&[ON]),
                };
                let mut declared = env(&[("HOME", home.to_str().unwrap())]);
                declared.extend(elsewhere.env.clone());
                assert_eq!(store(&linked, &declared), shared);
                assert_eq!(store(&main, &declared), home.join(".moon/cache/shared"));
            })
        }

        /// The variable, when set, decides over the workspace's file, as
        /// moon applies the environment last; unset, the file decides.
        #[test]
        fn the_variable_decides_over_the_workspace() {
            crate::in_kit(|kit, _| {
                let s = Scratch::new(kit.state(), "decides");
                let base = s.0.join("base");
                gix::init(&base).unwrap();
                std::fs::create_dir_all(base.join(".moon")).unwrap();
                let linked = s.0.join("linked");
                worktree(&base.join(".git"), &linked);
                std::fs::create_dir_all(linked.join(".moon")).unwrap();
                let own = linked.join(".moon/cache");
                let shared = base.join(".moon/cache");
                let var = |v: &str| env(&[("MOON_CACHE_SHARED_WORKTREE_CACHE", v)]);

                for on in ["1", "true", "TRUE", "yes", "On", "enabled", "enable"] {
                    assert_eq!(store(&linked, &var(on)), shared, "{on}");
                }
                for off in ["0", "false", "", "no", "y"] {
                    assert_eq!(store(&linked, &var(off)), own, "{off:?}");
                }

                let workspace = linked.join(".moon/workspace.yml");
                std::fs::write(
                    &workspace,
                    "projects: {}\ncache:\n  # shared among worktrees\n  cas:\n    verifyIntegrity: true\n  unstable_sharedWorktreeCache: true\nvcs:\n  client: git\n",
                )
                .unwrap();
                assert_eq!(store(&linked, &BTreeMap::new()), shared);
                assert_eq!(store(&linked, &var("false")), own);
                std::fs::write(
                    &workspace,
                    "cache: { unstable_sharedWorktreeCache: True }\n",
                )
                .unwrap();
                assert_eq!(store(&linked, &BTreeMap::new()), shared);
                std::fs::write(
                    &workspace,
                    "cache:\n  unstable_sharedWorktreeCache: false\nunstable_sharedWorktreeCache: true\n",
                )
                .unwrap();
                assert_eq!(store(&linked, &BTreeMap::new()), own);
                assert_eq!(store(&linked, &var("yes")), shared);
            })
        }
    }

    /// Shapes captured from moon's run reports.
    #[test]
    fn reads_runs_replays_failures_and_helpers() {
        let report: Value = serde_json::from_str(
            r#"{"actions":[
              {"label":"SyncWorkspace","status":"passed"},
              {"label":"RunTask(a:test)","status":"passed","node":{"params":{"target":"a:test"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h1"}},
                             {"status":"skipped","meta":{"type":"output-hydration"}},
                             {"status":"passed","meta":{"type":"task-execution","exitCode":0}}]},
              {"label":"RunTask(b:test)","status":"cached","node":{"params":{"target":"b:test"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h2"}},
                             {"status":"cached","meta":{"type":"output-hydration","exitCode":0}}]},
              {"label":"RunTask(c:test)","status":"failed","allowFailure":true,"node":{"params":{"target":"c:test"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h3"}},
                             {"status":"failed","meta":{"type":"task-execution","exitCode":1}}]},
              {"label":"RunTask(d:test)","status":"skipped","node":{"params":{"target":"d:test"}},"operations":[]},
              {"label":"RunPersistentTask(e:serve)","status":"passed","node":{"params":{"target":"e:serve"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h5"}}]},
              {"label":"RunTask(z:other)","status":"passed","node":{"params":{"target":"z:other"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h6"}}]}
            ]}"#,
        )
        .unwrap();
        let targets: Vec<String> = ["a:test", "b:test", "c:test", "d:test", "e:serve"]
            .map(String::from)
            .to_vec();
        let Read {
            tasks: got,
            not_run: unjudged,
            ..
        } = read_report(&report, &targets, &BTreeMap::new(), &[], "h");
        assert!(unjudged.is_empty());
        let short: Vec<(&str, &str, Outcome, bool)> = got
            .iter()
            .map(|t| {
                (
                    t.task.as_str(),
                    t.hash.as_str(),
                    t.outcome,
                    matches!(t.source, Source::Replayed { .. }),
                )
            })
            .collect();
        assert_eq!(
            short,
            vec![
                ("a:test", "h1", Outcome::Pass, false),
                ("b:test", "h2", Outcome::Pass, true),
                ("c:test", "h3", Outcome::Fail, false),
            ]
        );
        // An exit `not_run` names is no fail.
        let Read {
            tasks: got,
            not_run: unjudged,
            ..
        } = read_report(&report, &targets, &BTreeMap::new(), &[1], "h");
        assert!(!got.iter().any(|t| t.task == "c:test"));
        assert_eq!(unjudged.len(), 1);
        assert_eq!(unjudged[0].task, "c:test");
        assert!(
            unjudged[0].reason.contains("exited 1"),
            "{}",
            unjudged[0].reason
        );
    }

    /// A run report as moon 2.6.1 wrote it for `moon exec app:test app:retry
    /// app:serve --ci`, trimmed: `app:retry` failed its first try and passed
    /// its second, and `app:serve`, marked `runInCI: false`, is absent.
    #[test]
    fn reads_times_attempts_and_the_runs_estimate() {
        let report: Value = serde_json::from_str(
            r#"{"actions":[
              {"label":"RunTask(app:test)","status":"passed","duration":{"secs":0,"nanos":175123708},
               "node":{"params":{"target":"app:test"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"88c9720a"}},
                             {"status":"skipped","meta":{"type":"output-hydration"}},
                             {"status":"passed","meta":{"type":"task-execution","exitCode":0}},
                             {"status":"passed","meta":{"type":"archive-creation"}}]},
              {"label":"RunTask(app:retry)","status":"passed","duration":{"secs":0,"nanos":333944708},
               "node":{"params":{"target":"app:retry"}},
               "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"5cfc0d6e"}},
                             {"status":"failed","meta":{"type":"task-execution","exitCode":1}},
                             {"status":"passed","meta":{"type":"task-execution","exitCode":0}}]}],
             "context":{"changedFiles":["app/f"]},
             "duration":{"secs":0,"nanos":341842792},
             "comparisonEstimate":{"duration":{"secs":0,"nanos":431000000}},
             "status":"completed"}"#,
        )
        .unwrap();
        let targets: Vec<String> = ["app:retry", "app:serve", "app:test"]
            .map(String::from)
            .to_vec();
        // An exit `not_run` names on a first try that a retry passed is no
        // could-not-run.
        let Read {
            tasks: got,
            not_run: unjudged,
            ..
        } = read_report(&report, &targets, &BTreeMap::new(), &[1], "h");
        assert!(unjudged.is_empty());
        let short: Vec<(&str, Outcome, Option<u64>, Option<u32>)> = got
            .iter()
            .map(|t| (t.task.as_str(), t.outcome, t.took_ms, t.attempts))
            .collect();
        assert_eq!(
            short,
            vec![
                ("app:retry", Outcome::Pass, Some(333), Some(2)),
                ("app:test", Outcome::Pass, Some(175), Some(1)),
            ]
        );
        let d = run_detail(&report).unwrap();
        assert_eq!(d.took_ms, Some(341));
        assert_eq!(d.estimate_ms, Some(431));
        assert_eq!(d.saved_ms(), Some(90));
        assert_eq!(d.changed, vec!["app/f".to_string()]);
        assert_eq!(run_detail(&serde_json::json!({"actions": []})), None);
    }

    /// A `moon query tasks` document as moon 2.6.1 prints it, trimmed to
    /// what the runner reads: each dependency an object with `target`,
    /// `args`, `env` and `cacheStrategy`, and `type` for a `wait` or a
    /// `cleanup` one; a task with none has no `deps`. `root:all` also names
    /// `ui:test` as a bare target, and an item of no shape moon prints.
    const QUERY: &str = r#"{"tasks":{
      "alpha":{
        "serve":{"target":"alpha:serve","tags":[],"options":{"runInCI":true,"persistent":true}},
        "stop":{"target":"alpha:stop","tags":[],"options":{"runInCI":true}}},
      "api":{
        "build":{"target":"api:build","tags":[],"options":{"runInCI":true},
          "deps":[{"args":[],"env":{},"target":"api:test","cacheStrategy":"ignored"}]},
        "test":{"target":"api:test","tags":["check-fast"],"options":{"runInCI":true}}},
      "cyc":{
        "a":{"target":"cyc:a","tags":[],"options":{"runInCI":true},
          "deps":[{"args":[],"env":{},"target":"cyc:b","cacheStrategy":"ignored"}]},
        "b":{"target":"cyc:b","tags":[],"options":{"runInCI":true},
          "deps":[{"args":[],"env":{},"target":"cyc:a","cacheStrategy":"ignored"}]}},
      "root":{
        "all":{"target":"root:all","tags":["check-fast"],"options":{"runInCI":true},
          "deps":[{"args":[],"env":{},"target":"api:build","cacheStrategy":"ignored"},
                  {"args":[],"env":{},"target":"alpha:serve","cacheStrategy":"ignored","type":"wait"},
                  {"args":[],"env":{},"target":"alpha:stop","cacheStrategy":"ignored","type":"cleanup"},
                  "ui:test",
                  7]}},
      "ui":{
        "test":{"target":"ui:test","tags":[],"options":{"runInCI":true}}}},
     "options":{"affected":null,"json":true}}"#;

    fn query() -> BTreeMap<String, Task> {
        query_tasks(&serde_json::from_str(QUERY).unwrap())
    }

    /// A task's dependencies are each item of its `deps`, a bare target or
    /// an object's `target`, with or without a `type`, a `wait` one kept; a
    /// `cleanup` one, which moon runs after the task, and an item of any
    /// other shape are left out.
    #[test]
    fn a_tasks_dependencies_are_read_from_moon_query_tasks() {
        let tasks = query();
        assert_eq!(
            tasks["root:all"].deps,
            ["api:build", "alpha:serve", "ui:test"]
        );
        assert_eq!(tasks["api:build"].deps, ["api:test"]);
        assert!(tasks["ui:test"].deps.is_empty());
        assert!(tasks["alpha:stop"].deps.is_empty());
        assert_eq!(tasks["root:all"].tags, ["check-fast"]);
    }

    /// A place holding each of `files`, `(path, content, written at)` in
    /// seconds since the epoch, for [`Moon::tests`].
    fn report_place(
        kit: &weir_resident::kit::Kit,
        name: &str,
        files: &[(&str, &str, u64)],
    ) -> PathBuf {
        let place = kit.state().join(name);
        for (path, content, at) in files {
            let file = place.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, content).unwrap();
            std::fs::File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(*at))
                .unwrap();
        }
        place
    }

    /// The run's start in [`Moon::tests`]' tests, and a time before it and
    /// one after it, in seconds since the epoch.
    const STARTED_S: u64 = 1_780_000_000;
    const BEFORE_S: u64 = STARTED_S - 3_600;
    const AFTER_S: u64 = STARTED_S + 60;

    const APP_REPORT: &str = r#"<testsuites><testsuite name="app">
        <testcase classname="app::cli" name="a_refund_is_refused"><flakyFailure/></testcase>
        <testcase classname="app::cli" name="totals_add_up"><failure/></testcase>
        <testcase classname="app::cli" name="it_starts"/>
      </testsuite></testsuites>"#;

    fn result_of(task: &str, source: Source) -> TaskResult {
        TaskResult {
            task: task.into(),
            hash: "h1".into(),
            outcome: Outcome::Fail,
            source,
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
        }
    }

    fn app_reports() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([(
            "app:test".to_string(),
            vec!["app/target/junit/app.xml".to_string()],
        )])
    }

    /// A ran task takes the CPU time and peak memory its processes
    /// measured; on a host that hid a process's environment each ran task
    /// takes the reason it has none and the run's own figures, never a
    /// figure of its own; a replay ran nothing, so takes neither.
    #[test]
    fn a_tasks_figures_join_its_result() {
        use crate::runs::{Figures, Measured, HIDDEN};
        let ran = || Source::Ran { host: "h".into() };
        let replayed = Source::Replayed { from_run_at: None };
        let measured = Measured {
            figures: Some(Figures {
                cpu_ms: 250_000,
                peak_memory: 3 << 30,
            }),
            checks: BTreeMap::from([(
                "cli:build".to_string(),
                Figures {
                    cpu_ms: 240_000,
                    peak_memory: 3 << 30,
                },
            )]),
            unmeasured: None,
        };
        let mut results = [
            result_of("cli:build", ran()),
            result_of("root:licenses", replayed.clone()),
        ];
        Moon.figures(&measured, &mut results);
        assert_eq!(
            results[0].figures,
            CheckFigures {
                cpu_ms: Some(240_000),
                peak_memory: Some(3 << 30),
                ..CheckFigures::default()
            }
        );
        assert_eq!(results[1].figures, CheckFigures::default());
        let hidden = Measured {
            checks: BTreeMap::new(),
            unmeasured: Some(HIDDEN.into()),
            ..measured
        };
        let mut results = [
            result_of("cli:build", ran()),
            result_of("root:licenses", ran()),
            result_of("app:test", replayed),
        ];
        Moon.figures(&hidden, &mut results);
        let unmeasured = CheckFigures {
            unmeasured: Some("this host hides other processes' environments".into()),
            run_cpu_ms: Some(250_000),
            run_peak_memory: Some(3 << 30),
            ..CheckFigures::default()
        };
        assert_eq!(results[0].figures, unmeasured);
        assert_eq!(results[1].figures, unmeasured);
        assert_eq!(results[2].figures, CheckFigures::default());
        // On a result line, the figures sit beside its time.
        let line = serde_json::to_value(&results[0]).unwrap();
        assert_eq!(
            line["unmeasured"],
            "this host hides other processes' environments"
        );
        assert!(line.get("cpu_ms").is_none());
        assert_eq!(line["run_cpu_ms"], 250_000);
        assert_eq!(line["run_peak_memory"], 3u64 << 30);
    }

    /// A ran task's report, written in the run, is read into its result.
    #[test]
    fn a_declared_report_is_read() {
        crate::in_kit(|kit, _| {
            let place = report_place(
                &kit,
                "moon-report",
                &[("app/target/junit/app.xml", APP_REPORT, AFTER_S)],
            );
            let mut results = [result_of("app:test", Source::Ran { host: "h".into() })];
            Moon.tests(
                &place,
                &app_reports(),
                (STARTED_S * 1000) as i64,
                &mut results,
            );
            assert_eq!(
                results[0].tests,
                Some(sluice_seams::TaskTests::Read {
                    failed: vec!["app::cli::totals_add_up".into()],
                    flaky: vec!["app::cli::a_refund_is_refused".into()],
                    passed: vec!["app::cli::it_starts".into()],
                })
            );
            std::fs::remove_dir_all(&place).unwrap();
        })
    }

    /// A report last written before the run started is an earlier run's,
    /// and no report of this one; beside one written in the run, it is one
    /// that the run did not write.
    #[test]
    fn a_report_left_by_an_earlier_run_is_not_read() {
        crate::in_kit(|kit, _| {
            let place = report_place(
                &kit,
                "moon-report-old",
                &[
                    ("app/target/junit/app.xml", APP_REPORT, BEFORE_S),
                    (
                        "app/target/junit/more.xml",
                        r#"<testsuite name="more"><testcase name="later"/></testsuite>"#,
                        AFTER_S,
                    ),
                ],
            );
            let started = (STARTED_S * 1000) as i64;
            let mut results = [result_of("app:test", Source::Ran { host: "h".into() })];
            Moon.tests(&place, &app_reports(), started, &mut results);
            assert_eq!(results[0].tests, None);
            let both = BTreeMap::from([(
                "app:test".to_string(),
                vec![
                    "app/target/junit/app.xml".to_string(),
                    "app/target/junit/more.xml".to_string(),
                ],
            )]);
            Moon.tests(&place, &both, started, &mut results);
            let why = "the run did not write app/target/junit/app.xml".to_string();
            assert_eq!(
                results[0].tests,
                Some(sluice_seams::TaskTests::Unread { why })
            );
            std::fs::remove_dir_all(&place).unwrap();
        })
    }

    /// A task that declares no report, and one whose declared report the run
    /// did not write, has no tests.
    #[test]
    fn a_task_with_no_declared_report_has_no_tests() {
        crate::in_kit(|kit, _| {
            let place = report_place(
                &kit,
                "moon-report-none",
                &[("app/target/junit/app.xml", APP_REPORT, AFTER_S)],
            );
            let started = (STARTED_S * 1000) as i64;
            let mut results = [
                result_of("site:lint", Source::Ran { host: "h".into() }),
                result_of("api:test", Source::Ran { host: "h".into() }),
            ];
            let mut reports = app_reports();
            reports.insert("api:test".into(), vec!["api/target/junit/api.xml".into()]);
            Moon.tests(&place, &reports, started, &mut results);
            assert_eq!(results[0].tests, None);
            assert_eq!(results[1].tests, None);
            std::fs::remove_dir_all(&place).unwrap();
        })
    }

    /// A task that declares two reports and wrote one ended before its second
    /// half, whether the other is not there or an earlier run left it: its
    /// tests are unread, with that one's name, so its failure counts.
    #[test]
    fn a_task_that_wrote_some_of_its_reports_has_unread_tests() {
        crate::in_kit(|kit, _| {
            for left in [&[][..], &[("b/b.xml", APP_REPORT, BEFORE_S)][..]] {
                let mut files = vec![("a/a.xml", APP_REPORT, AFTER_S)];
                files.extend(left);
                let place = report_place(&kit, "moon-report-half", &files);
                let both = vec!["a/a.xml".to_string(), "b/b.xml".to_string()];
                let reports = BTreeMap::from([("app:test".to_string(), both)]);
                let mut results = [result_of("app:test", Source::Ran { host: "h".into() })];
                let started = (STARTED_S * 1000) as i64;
                Moon.tests(&place, &reports, started, &mut results);
                let why = "the run did not write b/b.xml".to_string();
                assert_eq!(
                    results[0].tests,
                    Some(sluice_seams::TaskTests::Unread { why })
                );
                std::fs::remove_dir_all(&place).unwrap();
            }
        })
    }

    /// A replay reads no report, whatever the place holds.
    #[test]
    fn a_replay_reads_no_report() {
        crate::in_kit(|kit, _| {
            let place = report_place(
                &kit,
                "moon-report-replay",
                &[("app/target/junit/app.xml", APP_REPORT, AFTER_S)],
            );
            let mut results = [result_of(
                "app:test",
                Source::Replayed { from_run_at: None },
            )];
            Moon.tests(
                &place,
                &app_reports(),
                (STARTED_S * 1000) as i64,
                &mut results,
            );
            assert_eq!(results[0].tests, None);
            std::fs::remove_dir_all(&place).unwrap();
        })
    }

    /// A check makes files where a task it holds declares outputs, a file or
    /// a glob, which moon's listing says. A task that declares none is not
    /// named, though moon archives its log, and neither is one that no run
    /// runs. Under the runner of one command no check makes files.
    #[test]
    fn a_check_makes_files_where_its_task_declares_outputs() {
        struct Tasks;
        impl Asks for Tasks {
            fn moon(&self, _: &[&str], _: &[(&str, &str)], _: Option<&[u8]>) -> Result<Vec<u8>> {
                Ok(br##"{"tasks":{"cli":{
                  "build":{"target":"cli:build","tags":["gate"],"options":{"runInCI":true},
                    "outputFiles":{"cli/dist/cli.tar.gz":{"optional":false}}},
                  "docs":{"target":"cli:docs","tags":["gate"],"options":{"runInCI":true},
                    "outputFiles":{},"outputGlobs":{"cli/docs/**/*.html":{}}},
                  "lint":{"target":"cli:lint","tags":["gate"],"options":{"runInCI":true},
                    "outputFiles":{},"outputGlobs":{}},
                  "test":{"target":"cli:test","tags":["gate"],"options":{"runInCI":true}},
                  "pack":{"target":"cli:pack","tags":["gate"],"options":{"runInCI":false},
                    "outputFiles":{"cli/dist/pack.zip":{"optional":false}}}
                }}}"##
                    .to_vec())
            }

            fn changed(&self, _: &str, _: &str) -> Result<Vec<String>> {
                unreachable!("no change is asked of")
            }
        }
        let names = ["#gate", "cli:build", "cli:lint", "cli:gone"].map(String::from);
        let of = Moon.tasks_of_by(&Tasks, &names, true).unwrap();
        assert_eq!(of["#gate"].makes_files, ["cli:build", "cli:docs"]);
        assert_eq!(of["cli:build"].makes_files, ["cli:build"]);
        assert!(of["cli:lint"].makes_files.is_empty());
        assert!(of["cli:gone"].makes_files.is_empty());

        crate::in_kit(|kit, programs| {
            let checks = crate::profiles::checks::Checks::new(
                &kit.state().join("repo.git"),
                PathBuf::from("sluice"),
                crate::instance::Instance::from_file(None, 4).unwrap(),
                programs,
            );
            let one = sluice_seams::Tests::tasks_of(
                &checks,
                &sluice_seams::TasksOf {
                    required: vec!["make dist".into()],
                    tests: [(
                        "runner".to_string(),
                        sluice_seams::Setting::Text("command".into()),
                    )]
                    .into(),
                    at: Rev::new("head"),
                    run_alone: false,
                },
            )
            .unwrap();
            assert!(one["make dist"].makes_files.is_empty());
        })
    }

    /// A task's reports are the keys of its `outputFiles` that end in
    /// `.xml`, and none of its `outputGlobs`; a task with no outputs has
    /// none.
    #[test]
    fn a_tasks_reports_are_its_declared_xml_outputs() {
        let tasks = query_tasks(
            &serde_json::from_str(
                r#"{"tasks":{"app":{
                  "test":{"target":"app:test","tags":[],"options":{"runInCI":true},
                    "outputFiles":{"app/target/junit/app.xml":{"optional":false},
                                   "app/target/out.txt":{"optional":false}},
                    "outputGlobs":{"app/out/**/*.xml":{}}},
                  "lint":{"target":"app:lint","tags":[],"options":{"runInCI":true}}}}}"#,
            )
            .unwrap(),
        );
        assert_eq!(tasks["app:test"].reports, ["app/target/junit/app.xml"]);
        assert!(tasks["app:lint"].reports.is_empty());
        assert!(query()["root:all"].reports.is_empty());
    }

    /// A plan names the targets, and the tasks they depend on at any depth,
    /// that moon never caches, each once: not a task that only depends on
    /// one, nor one no target depends on. A report that names none is
    /// written without the key, and one written without it names none.
    #[test]
    fn a_task_with_cache_off_is_named_never_cached() {
        /// moon's answer to `query tasks`, whatever is asked.
        struct Tasks(&'static str);
        impl Asks for Tasks {
            fn moon(&self, _: &[&str], _: &[(&str, &str)], _: Option<&[u8]>) -> Result<Vec<u8>> {
                Ok(self.0.as_bytes().to_vec())
            }

            fn changed(&self, _: &str, _: &str) -> Result<Vec<String>> {
                bail!("a run of every check asks for no change")
            }
        }
        let asks = Tasks(
            r#"{"tasks":{
              "alpha":{
                "live":{"target":"alpha:live","tags":[],"options":{"cache":false}},
                "build":{"target":"alpha:build","tags":[],"options":{"cache":true},
                  "deps":[{"target":"alpha:live"}]},
                "test":{"target":"alpha:test","tags":["check"],"options":{"cache":"local"},
                  "deps":[{"target":"alpha:build"}]},
                "idle":{"target":"alpha:idle","tags":[],"options":{"cache":false}}},
              "root":{
                "commits":{"target":"root:commits","tags":["check"],"options":{"cache":false},
                  "deps":[{"target":"alpha:live"}]},
                "lint":{"target":"root:lint","tags":["lint"],"options":{}}}}}"#,
        );
        let planned = move |state: &Path, programs: &crate::programs::Programs, required: &str| {
            let request = sluice_seams::RunRequest {
                place: sluice_seams::Place {
                    name: "p1".into(),
                    path: state.to_path_buf(),
                    tmp: state.join("tmp"),
                    env: Default::default(),
                },
                revision: Rev::new("head"),
                required: vec![required.to_string()],
                since: None,
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: Default::default(),
                tests: sluice_seams::Settings::new(),
                command: None,
                replay: true,
                listing: None,
                system: None,
                signed: false,
            };
            let cx = Context {
                request: &request,
                env: &BTreeMap::new(),
                toolchain: None,
                jobs: 4,
                programs,
                caches: &[],
            };
            Moon.plan_by(&cx, &asks).unwrap().never_cached
        };
        crate::in_kit(move |kit, programs| {
            assert_eq!(
                planned(kit.state(), &programs, "#check"),
                ["alpha:live", "root:commits"]
            );
            assert_eq!(
                planned(kit.state(), &programs, "alpha:test"),
                ["alpha:live"]
            );
            assert!(planned(kit.state(), &programs, "#lint").is_empty());
        });

        let mut report: sluice_seams::RunReport = serde_json::from_value(serde_json::json!({
            "tasks": [],
            "executor": {"kind": "open", "confined": false},
            "missing": [],
            "not_run": [],
            "dependencies": [],
            "failed_by": [],
            "timed_out": false,
            "detail": null,
            "kept_out": [],
            "refusals_unread": null,
        }))
        .unwrap();
        assert!(report.never_cached.is_empty());
        let written = serde_json::to_value(&report).unwrap();
        assert!(written.get("never_cached").is_none(), "{written}");
        report.never_cached = vec!["alpha:live".into()];
        let written = serde_json::to_value(&report).unwrap();
        assert_eq!(written["never_cached"], serde_json::json!(["alpha:live"]));
        assert_eq!(
            serde_json::from_value::<sluice_seams::RunReport>(written).unwrap(),
            report
        );
    }

    /// Each target's dependencies at any depth, each once and sorted; a
    /// cycle ends where it comes back, and a target with none is left out of
    /// the map.
    #[test]
    fn a_targets_dependencies_at_any_depth() {
        let tasks = query();
        let targets = ["api:build", "cyc:a", "root:all", "ui:test"].map(String::from);
        let deps = dependencies(&tasks, &targets);
        let s = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            deps,
            BTreeMap::from([
                ("api:build".to_string(), s(&["api:test"])),
                ("cyc:a".to_string(), s(&["cyc:b"])),
                (
                    "root:all".to_string(),
                    s(&["alpha:serve", "api:build", "api:test", "ui:test"])
                ),
            ])
        );
        assert!(dependencies(&tasks, &[]).is_empty());
    }

    /// An action as moon 2.6.1 writes it in its run report: a task that
    /// ran, with its hash and each try's exit; with no hash and no exit,
    /// one moon skipped, whose operations it writes as `[]` (#1305's
    /// `root:integration`).
    fn action(label: &str, status: &str, hash: Option<&str>, exits: &[i64]) -> Value {
        let target = label
            .split_once('(')
            .and_then(|(_, t)| t.strip_suffix(')'))
            .unwrap();
        let mut ops = Vec::new();
        if let Some(hash) = hash {
            ops.push(serde_json::json!({"status":"passed","meta":{"type":"hash-generation","hash":hash}}));
        }
        for exit in exits {
            let status = if *exit == 0 { "passed" } else { "failed" };
            ops.push(serde_json::json!({"status":status,
                "meta":{"type":"task-execution","command":"sh test.sh","exitCode":exit}}));
        }
        serde_json::json!({"allowFailure":false,"expectFailure":false,"flaky":false,
            "duration":{"secs":0,"nanos":34913000},"label":label,"status":status,
            "node":{"action":"run-task","params":{"args":[],"env":{},
                "persistent":label.starts_with("RunPersistentTask("),"target":target}},
            "operations":ops})
    }

    fn failed(target: &str, hash: &str) -> Value {
        action(&format!("RunTask({target})"), "failed", Some(hash), &[1])
    }

    fn passed(target: &str, hash: &str) -> Value {
        action(&format!("RunTask({target})"), "passed", Some(hash), &[0])
    }

    fn skipped(target: &str) -> Value {
        action(&format!("RunTask({target})"), "skipped", None, &[])
    }

    fn run_report(actions: Vec<Value>) -> Value {
        let mut all =
            vec![serde_json::json!({"label":"SyncWorkspace","status":"passed","operations":[]})];
        all.extend(actions);
        serde_json::json!({"actions":all,"status":"completed"})
    }

    fn graph(edges: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
        edges
            .iter()
            .map(|(t, ds)| (t.to_string(), ds.iter().map(|d| d.to_string()).collect()))
            .collect()
    }

    fn read(report: &Value, targets: &[&str], deps: &[(&str, &[&str])], not_run: &[i32]) -> Read {
        let targets: Vec<String> = targets.iter().map(|t| t.to_string()).collect();
        read_report(report, &targets, &graph(deps), not_run, "h")
    }

    /// Each check failed by a task, with the tasks it was failed by.
    fn by(r: &Read) -> Vec<(&str, Vec<&str>)> {
        r.failed_by
            .iter()
            .map(|f| (f.task.as_str(), f.by.iter().map(String::as_str).collect()))
            .collect()
    }

    fn named(results: &[TaskResult]) -> Vec<(&str, &str, Outcome)> {
        results
            .iter()
            .map(|t| (t.task.as_str(), t.hash.as_str(), t.outcome))
            .collect()
    }

    /// Nothing read of a target: no result, not run or failed by a
    /// dependency, so the check names it as left without a result.
    fn nothing(r: &Read) -> bool {
        r.tasks.is_empty()
            && r.not_run.is_empty()
            && r.signalled.is_empty()
            && r.failed_by.is_empty()
            && r.dependencies.is_empty()
    }

    /// #1305's shape: a `noop` target moon skipped, `operations: []`,
    /// for the one task it depends on that ran and failed is failed by
    /// it, and that task's result, which is no target, is the run's, ran
    /// on this host with its hash, time and tries; a dependency that
    /// passed fails nothing.
    #[test]
    fn a_noop_target_skipped_for_its_failed_dependency_is_failed_by_it() {
        let report = run_report(vec![
            passed("tests/integration:ui", "u1"),
            failed("tests/integration:api", "8c41"),
            skipped("root:integration"),
        ]);
        let r = read(
            &report,
            &["root:integration"],
            &[(
                "root:integration",
                &["tests/integration:api", "tests/integration:ui"],
            )],
            &[],
        );
        assert!(r.tasks.is_empty() && r.not_run.is_empty());
        assert_eq!(
            by(&r),
            [("root:integration", vec!["tests/integration:api"])]
        );
        assert_eq!(
            r.dependencies,
            [TaskResult {
                task: "tests/integration:api".into(),
                hash: "8c41".into(),
                outcome: Outcome::Fail,
                source: Source::Ran { host: "h".into() },
                took_ms: Some(34),
                attempts: Some(1),
                tests: None,
                figures: Default::default(),
            }]
        );
    }

    /// A target is failed by the task that ran two steps down, and
    /// the task between, which moon skipped and the run does not require,
    /// is named nowhere; where it is a target too, it is failed by the
    /// same task, which is listed once.
    #[test]
    fn a_dependency_two_steps_down_fails_the_target() {
        let report = run_report(vec![
            failed("api:test", "t1"),
            action("RunTask(api:build)", "skipped", None, &[]),
            skipped("root:all"),
        ]);
        let r = read(
            &report,
            &["root:all"],
            &[("root:all", &["api:build", "api:test"])],
            &[],
        );
        assert_eq!(by(&r), [("root:all", vec!["api:test"])]);
        assert_eq!(named(&r.dependencies), [("api:test", "t1", Outcome::Fail)]);

        let r = read(
            &report,
            &["api:build", "root:all"],
            &[
                ("api:build", &["api:test"]),
                ("root:all", &["api:build", "api:test"]),
            ],
            &[],
        );
        assert_eq!(
            by(&r),
            [
                ("api:build", vec!["api:test"]),
                ("root:all", vec!["api:test"])
            ]
        );
        assert_eq!(named(&r.dependencies), [("api:test", "t1", Outcome::Fail)]);
    }

    /// A target two of whose dependencies failed is failed by both,
    /// and each is listed once with its key.
    #[test]
    fn two_failed_dependencies_both_fail_the_target() {
        let report = run_report(vec![
            failed("ui:integration", "u1"),
            failed("api:integration", "a1"),
            skipped("root:integration"),
        ]);
        let r = read(
            &report,
            &["root:integration"],
            &[("root:integration", &["api:integration", "ui:integration"])],
            &[],
        );
        assert_eq!(
            by(&r),
            [(
                "root:integration",
                vec!["api:integration", "ui:integration"]
            )]
        );
        assert_eq!(
            named(&r.dependencies),
            [
                ("api:integration", "a1", Outcome::Fail),
                ("ui:integration", "u1", Outcome::Fail)
            ]
        );
    }

    /// A dependency that is itself a target is in `tasks` with its
    /// fail, and not in `dependencies`.
    #[test]
    fn a_dependency_that_is_a_target_is_listed_as_a_target() {
        let report = run_report(vec![failed("alpha:test", "a1"), skipped("beta:test")]);
        let r = read(
            &report,
            &["alpha:test", "beta:test"],
            &[("beta:test", &["alpha:test"])],
            &[],
        );
        assert_eq!(named(&r.tasks), [("alpha:test", "a1", Outcome::Fail)]);
        assert!(r.dependencies.is_empty());
        assert_eq!(by(&r), [("beta:test", vec!["alpha:test"])]);
    }

    /// A target skipped for a dependency whose exit `not_run` names is not
    /// run, saying which task could not run and why, and gives that task's
    /// result nowhere.
    #[test]
    fn a_dependency_that_could_not_run_leaves_the_target_not_run() {
        let report = run_report(vec![
            action("RunTask(api:integration)", "failed", Some("a1"), &[77]),
            skipped("root:integration"),
        ]);
        let r = read(
            &report,
            &["root:integration"],
            &[("root:integration", &["api:integration"])],
            &[77],
        );
        assert!(r.tasks.is_empty() && r.dependencies.is_empty() && r.failed_by.is_empty());
        assert_eq!(
            r.not_run,
            [NotRun {
                task: "root:integration".into(),
                reason: "its dependency api:integration could not run: exited 77, \
                         which [tests] not_run names: it could not run here"
                    .into(),
                key: None,
                file: None,
            }]
        );
    }

    /// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a check
    /// that a signal ended has no outcome, in each form moon 2.6.1 and 2.6.6
    /// report it, and one that its own time limit ended, that found no
    /// program or that gave any other exit is a fail.
    #[test]
    fn a_check_a_signal_ended_is_not_judged() {
        // The last try's status and exit, as moon writes them.
        let one = |status: &str, exit: Option<i64>| {
            let mut a = action("RunTask(a:test)", "failed", Some("a1"), &[1]);
            let last = &mut a["operations"][1];
            last["status"] = status.into();
            match exit {
                Some(code) => last["meta"]["exitCode"] = code.into(),
                None => {
                    last["meta"].as_object_mut().unwrap().remove("exitCode");
                }
            }
            a
        };
        let deps: &[(&str, &[&str])] = &[("b:test", &["a:test"])];
        for (exit, seen) in [
            (None, "a fail with no exit"),
            (Some(130), "exited 130"),
            (Some(137), "exited 137"),
            (Some(143), "exited 143"),
        ] {
            let report = run_report(vec![one("failed", exit), skipped("b:test")]);
            let r = read(&report, &["a:test", "b:test"], deps, &[]);
            assert!(r.tasks.is_empty() && r.not_run.is_empty(), "{r:?}");
            assert!(r.failed_by.is_empty() && r.dependencies.is_empty(), "{r:?}");
            let [a, b] = r.signalled.as_slice() else {
                panic!("{r:?}");
            };
            assert_eq!((a.task.as_str(), b.task.as_str()), ("a:test", "b:test"));
            assert!(a.reason.contains(seen), "{}", a.reason);
            assert!(a.reason.ends_with("it was not judged"), "{}", a.reason);
            assert_eq!(
                b.reason,
                format!("its dependency a:test has no outcome: {}", a.reason)
            );
        }
        for (status, exit) in [
            ("timed-out", None),
            ("failed", Some(127)),
            ("failed", Some(1)),
            ("failed", Some(101)),
            ("failed", Some(139)),
        ] {
            let report = run_report(vec![one(status, exit), skipped("b:test")]);
            let r = read(&report, &["a:test", "b:test"], deps, &[]);
            assert_eq!(named(&r.tasks), [("a:test", "a1", Outcome::Fail)]);
            assert!(r.signalled.is_empty() && r.not_run.is_empty(), "{r:?}");
            assert_eq!(by(&r), [("b:test", vec!["a:test"])]);
        }
    }

    /// One dependency that failed outweighs another that could not
    /// run: the target is failed by the first alone.
    #[test]
    fn a_failed_dependency_outweighs_one_that_could_not_run() {
        let report = run_report(vec![
            failed("api:integration", "a1"),
            action("RunTask(ui:integration)", "failed", Some("u1"), &[77]),
            skipped("root:integration"),
        ]);
        let r = read(
            &report,
            &["root:integration"],
            &[("root:integration", &["api:integration", "ui:integration"])],
            &[77],
        );
        assert!(r.not_run.is_empty());
        assert_eq!(by(&r), [("root:integration", vec!["api:integration"])]);
        assert_eq!(
            named(&r.dependencies),
            [("api:integration", "a1", Outcome::Fail)]
        );
    }

    /// A dependency whose failure moon allows fails no target,
    /// so one skipped for another reason is left without a result.
    #[test]
    fn a_failure_moon_allows_fails_no_target() {
        let mut lint = failed("api:lint", "l1");
        lint["allowFailure"] = Value::Bool(true);
        let report = run_report(vec![lint, skipped("root:integration")]);
        let r = read(
            &report,
            &["root:integration"],
            &[("root:integration", &["api:lint"])],
            &[],
        );
        assert!(nothing(&r), "{r:?}");
    }

    /// A target moon skipped while no task it depends on failed
    /// or could not run is left without a result.
    #[test]
    fn a_target_skipped_for_no_dependency_is_left_without_a_result() {
        let report = run_report(vec![
            passed("api:integration", "a1"),
            skipped("root:integration"),
        ]);
        let r = read(
            &report,
            &["root:integration"],
            &[("root:integration", &["api:integration"])],
            &[],
        );
        assert!(nothing(&r), "{r:?}");
    }

    /// A helper the target waits on is a task it depends on, so its
    /// failure fails the target, and its result is the run's.
    #[test]
    fn a_persistent_dependency_that_failed_fails_the_target() {
        let report = run_report(vec![
            action("RunPersistentTask(api:serve)", "failed", Some("s1"), &[1]),
            skipped("root:integration"),
        ]);
        let r = read(
            &report,
            &["root:integration"],
            &[("root:integration", &["api:serve"])],
            &[],
        );
        assert_eq!(by(&r), [("root:integration", vec!["api:serve"])]);
        assert_eq!(named(&r.dependencies), [("api:serve", "s1", Outcome::Fail)]);
    }

    /// A dependency moon tried twice is judged by its last try: a not-run
    /// exit first and a fail last fails the target, with both tries counted;
    /// a fail first and a not-run exit last leaves the target not run.
    #[test]
    fn a_retried_dependency_is_judged_by_its_last_try() {
        let report = run_report(vec![
            action("RunTask(api:integration)", "failed", Some("a1"), &[77, 1]),
            skipped("root:integration"),
        ]);
        let deps: &[(&str, &[&str])] = &[("root:integration", &["api:integration"])];
        let r = read(&report, &["root:integration"], deps, &[77]);
        assert_eq!(by(&r), [("root:integration", vec!["api:integration"])]);
        assert_eq!(r.dependencies[0].attempts, Some(2));

        let report = run_report(vec![
            action("RunTask(api:integration)", "failed", Some("a1"), &[1, 77]),
            skipped("root:integration"),
        ]);
        let r = read(&report, &["root:integration"], deps, &[77]);
        assert!(r.failed_by.is_empty() && r.dependencies.is_empty());
        assert_eq!(r.not_run.len(), 1);
        assert!(
            r.not_run[0]
                .reason
                .starts_with("its dependency api:integration could not run: exited 77"),
            "{}",
            r.not_run[0].reason
        );
    }

    /// A target the report does not name, as one moon keeps out of its CI
    /// mode is not, was skipped for nothing it depends on, though a task it
    /// depends on failed another target, and is left without a result.
    #[test]
    fn a_target_moon_never_skipped_is_read_through_nothing() {
        let report = run_report(vec![failed("alpha:test", "a1"), skipped("beta:test")]);
        let r = read(
            &report,
            &["app:serve", "beta:test"],
            &[
                ("app:serve", &["alpha:test"]),
                ("beta:test", &["alpha:test"]),
            ],
            &[],
        );
        assert_eq!(by(&r), [("beta:test", vec!["alpha:test"])]);
        assert_eq!(
            named(&r.dependencies),
            [("alpha:test", "a1", Outcome::Fail)]
        );
    }

    /// With no map, as a run its time limit ended is read, a skipped target
    /// is read through nothing and left without a result.
    #[test]
    fn a_run_read_with_no_map_reads_a_skipped_target_through_nothing() {
        let report = run_report(vec![
            failed("api:integration", "a1"),
            skipped("root:integration"),
        ]);
        let r = read(&report, &["root:integration"], &[], &[]);
        assert!(nothing(&r), "{r:?}");
    }

    /// Checkpoints and run records as moon 2.6.1 writes them while a run goes.
    #[test]
    fn a_runs_tasks_from_its_checkpoints_and_run_records() {
        crate::in_kit(|kit, _| {
            let place = kit.state().join("moon-progress");
            let record = |target: &str, exit: i32, at: i64| {
                let dir = state_dir(&place, target).unwrap();
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(
                    dir.join("lastRun.json"),
                    format!(r#"{{"exitCode":{exit},"hash":"","lastRunTime":{at},"outputGlobsHash":"","target":"{target}"}}"#),
                )
                .unwrap();
            };
            let start = 1_792_341_193_000;
            record("a:test", 0, start + 1_601);
            record("b:test", 0, start + 5_000);
            record("c:test", 3, start + 2_651);
            // From a run before this one: no end of this run's.
            record("d:test", 1, start - 60_000);
            record("e:test", 0, start + 900);
            let output = "\u{25AE}\u{25AE}\u{25AE}\u{25AE} a:test (f8bf095b)\n\
                \u{25AE}\u{25AE}\u{25AE}\u{25AE} c:test (3cf5763d)\n\
                \u{1b}[2m\u{25AE}\u{25AE}\u{25AE}\u{25AE}\u{1b}[0m \u{1b}[1mf:test\u{1b}[0m (0a1b2c3d)\n\
                a:test | \u{25AE}\u{25AE}\u{25AE}\u{25AE} g:test (1s, 99999999)\n\
                \u{25AE}\u{25AE}\u{25AE}\u{25AE} a:test (1s 65ms, f8bf095b)\n\
                \u{25AE}\u{25AE}\u{25AE}\u{25AE} e:test (cached, b7d5ce19)\n\
                \u{25AE}\u{25AE}\u{25AE}\u{25AE} c:test (2s 108ms, 3cf5763d)\n";
            let targets: Vec<String> = ["a:test", "c:test", "d:test", "e:test", "f:test", "g:test"]
                .map(String::from)
                .to_vec();
            let got = Moon.progress(&place, output.as_bytes(), &[], &targets, start);
            let short: Vec<(&str, TaskState, Option<&str>, Option<&str>, Option<i32>)> = got
                .iter()
                .map(|t| {
                    (
                        t.target.as_str(),
                        t.state,
                        t.started.as_deref(),
                        t.ended.as_deref(),
                        t.exit,
                    )
                })
                .collect();
            assert_eq!(
                short,
                vec![
                    (
                        "a:test",
                        TaskState::Passed,
                        Some("2026-10-18T16:33:13Z"),
                        Some("2026-10-18T16:33:14Z"),
                        Some(0)
                    ),
                    (
                        "c:test",
                        TaskState::Failed,
                        Some("2026-10-18T16:33:13Z"),
                        Some("2026-10-18T16:33:15Z"),
                        Some(3)
                    ),
                    ("d:test", TaskState::Waiting, None, None, None),
                    (
                        "e:test",
                        TaskState::Replayed,
                        None,
                        Some("2026-10-18T16:33:13Z"),
                        None
                    ),
                    ("f:test", TaskState::Running, None, None, None),
                    ("g:test", TaskState::Waiting, None, None, None),
                ]
            );
            assert_eq!(duration_ms("2m 3s"), Some(123_000));
            assert_eq!(duration_ms("1s 65ms"), Some(1_065));
            assert_eq!(duration_ms("f8bf095b"), None);
            assert_eq!(duration_ms("cached"), None);
            std::fs::remove_dir_all(&place).unwrap();
        })
    }

    /// A running task started when its start line was printed,
    /// the first note of the output's length to reach that line's end; a
    /// run with no notes gives it no start.
    #[test]
    fn a_running_task_started_when_its_start_line_was_printed() {
        crate::in_kit(|kit, _| {
            let place = kit.state().join("moon-started");
            let a = "\u{25AE}\u{25AE}\u{25AE}\u{25AE} a:test (f8bf095b)\n";
            let b = "\u{25AE}\u{25AE}\u{25AE}\u{25AE} b:test (3cf5763d)\n";
            let output = format!("{a}{b}");
            let times = [
                // Part of a's line, before the rest of it arrived.
                (a.len() as u64 - 3, "2026-10-21T12:00:00.250Z".to_string()),
                (a.len() as u64, "2026-10-21T12:00:01.500Z".to_string()),
                (output.len() as u64, "2026-10-21T12:04:00.000Z".to_string()),
            ];
            let targets = ["a:test", "b:test", "c:test"].map(String::from).to_vec();
            let started = |times: &[(u64, String)]| -> Vec<(TaskState, Option<String>)> {
                Moon.progress(&place, output.as_bytes(), times, &targets, 0)
                    .into_iter()
                    .map(|t| (t.state, t.started))
                    .collect()
            };
            assert_eq!(
                started(&times),
                [
                    (TaskState::Running, Some("2026-10-21T12:00:01Z".to_string())),
                    (TaskState::Running, Some("2026-10-21T12:04:00Z".to_string())),
                    (TaskState::Waiting, None),
                ]
            );
            assert_eq!(
                started(&[]),
                [
                    (TaskState::Running, None),
                    (TaskState::Running, None),
                    (TaskState::Waiting, None),
                ]
            );
        })
    }

    /// A task the limit cut off is named however moon read it: failed with
    /// the exit it took on the signal, as on a loaded host, skipped, or
    /// started with no run record at all. What ended before the limit stands,
    /// a fail too, and a replay or a task never started is not named.
    #[test]
    fn a_task_the_limit_cut_off_is_named_however_moon_read_it() {
        crate::in_kit(|kit, _| {
            let place = kit.state().join("moon-cut-off");
            let record = |target: &str, exit: i32, at: i64| {
                let dir = state_dir(&place, target).unwrap();
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(
                    dir.join("lastRun.json"),
                    format!(r#"{{"exitCode":{exit},"hash":"","lastRunTime":{at},"outputGlobsHash":"","target":"{target}"}}"#),
                )
                .unwrap();
            };
            let start = 1_792_341_193_000;
            let limit = start + 3_600_000;
            record("a:test", 0, start + 1_000);
            record("b:test", 3, start + 2_000);
            record("c:test", 143, limit + 40);
            record("d:test", -1, limit + 60);
            let report: Value = serde_json::from_str(
                r#"{"status":"interrupted","actions":[
                  {"label":"RunTask(a:test)","status":"passed","node":{"params":{"target":"a:test"}},
                   "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h1"}},
                                 {"status":"passed","meta":{"type":"task-execution","exitCode":0}}]},
                  {"label":"RunTask(b:test)","status":"failed","node":{"params":{"target":"b:test"}},
                   "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h2"}},
                                 {"status":"failed","meta":{"type":"task-execution","exitCode":3}}]},
                  {"label":"RunTask(c:test)","status":"failed","node":{"params":{"target":"c:test"}},
                   "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h3"}},
                                 {"status":"failed","meta":{"type":"task-execution","exitCode":143}}]},
                  {"label":"RunTask(d:test)","status":"skipped","node":{"params":{"target":"d:test"}},
                   "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h4"}},
                                 {"status":"failed","meta":{"type":"task-execution"}}]},
                  {"label":"RunTask(e:test)","status":"cached","node":{"params":{"target":"e:test"}},
                   "operations":[{"status":"passed","meta":{"type":"hash-generation","hash":"h5"}},
                                 {"status":"cached","meta":{"type":"output-hydration"}}]},
                  {"label":"RunTask(g:test)","status":"skipped","node":{"params":{"target":"g:test"}},"operations":[]}
                ]}"#,
            )
            .unwrap();
            let targets: Vec<String> = [
                "a:test", "b:test", "c:test", "d:test", "e:test", "f:test", "g:test",
            ]
            .map(String::from)
            .to_vec();
            let results = read_report(&report, &targets, &BTreeMap::new(), &[], "h").tasks;
            let output = "\u{25AE}\u{25AE}\u{25AE}\u{25AE} g:test (0a1b2c3d)\n";
            let cut = Moon.cut_off(&place, output.as_bytes(), &targets, &results, start, limit);
            assert_eq!(cut, ["c:test", "d:test", "g:test"]);
            std::fs::remove_dir_all(&place).unwrap();
        })
    }

    /// moon 2.6.1's own names, as `encode_component` makes them.
    #[test]
    fn state_dirs_as_moon_names_them() {
        let dir = |target: &str| {
            state_dir(Path::new("/p"), target)
                .map(|d| d.strip_prefix("/p/.moon/cache/states").unwrap().to_owned())
        };
        assert_eq!(dir("a:test"), Some("a/test".into()));
        assert_eq!(
            dir("cdk/archetypes:test"),
            Some("cdk-archetypes/test".into())
        );
        assert_eq!(dir("@scope/pkg:build"), Some("scope-pkg/build".into()));
        assert_eq!(dir("a:lint/fix"), Some("a/lint-fix".into()));
        assert_eq!(dir(".x.:test"), Some("x/test".into()));
        assert_eq!(dir("notarget"), None);
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("moon 2.6.1\n"), Some((2, 6)));
        assert_eq!(parse_version("moon 1.41.7"), Some((1, 41)));
        assert!(parse_version("moon").is_none());
        assert!((2, 5) < FLOOR && (2, 6) >= FLOOR && (3, 0) > FLOOR && (2, 10) > FLOOR);
    }

    /// A working copy of a test's own, and a request whose place it is.
    struct Copy {
        dir: PathBuf,
        request: sluice_seams::RunRequest,
        env: BTreeMap<String, String>,
    }

    impl Copy {
        fn new(state: &Path, name: &str) -> Copy {
            let dir = state.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let request = sluice_seams::RunRequest {
                place: sluice_seams::Place {
                    name: "equip".into(),
                    path: dir.clone(),
                    tmp: dir.join("tmp"),
                    env: BTreeMap::new(),
                },
                revision: Rev::new(""),
                required: Vec::new(),
                since: None,
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: sluice_seams::Limits::default(),
                tests: sluice_seams::Settings::new(),
                command: None,
                replay: false,
                listing: None,
                system: None,
                signed: false,
            };
            let env = BTreeMap::from([("PATH".to_string(), "/usr/bin:/bin".to_string())]);
            Copy { dir, request, env }
        }

        /// Its context, each command run through `programs`.
        fn cx<'a>(&'a self, programs: &'a crate::programs::Programs) -> Context<'a> {
            Context {
                request: &self.request,
                env: &self.env,
                toolchain: None,
                jobs: 1,
                programs,
                caches: &[],
            }
        }
    }

    impl Drop for Copy {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// What a step's command left: its wait status, as the kernel gives
    /// it, and what it printed.
    fn left(status: i32, stdout: &str, stderr: &str) -> Output {
        use std::os::unix::process::ExitStatusExt as _;
        Output {
            status: std::process::ExitStatus::from_raw(status),
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }

    /// A step's words are what it printed, its output then its error stream,
    /// each trimmed; one that did not pass is given its exit, or the signal
    /// that ended it, before them, or alone where it printed nothing.
    #[test]
    fn a_step_is_given_its_exit_then_what_it_printed() {
        let step = |status, out, err| judged("moon setup", &left(status, out, err));
        assert_eq!(
            step(3 << 8, " out \n", "error: no such toolchain\n"),
            EquipStep {
                step: "moon setup".into(),
                passed: false,
                words: "exited 3: out\nerror: no such toolchain".into(),
            }
        );
        assert_eq!(
            step(0, "set up\n", "warned\n"),
            EquipStep {
                step: "moon setup".into(),
                passed: true,
                words: "set up\nwarned".into(),
            }
        );
        assert_eq!(step(1 << 8, "", "").words, "exited 1");
        let killed = step(9, "", "");
        assert!(!killed.passed);
        assert_eq!(killed.words, "ended by signal 9");
    }

    /// A step whose program could not be started says why.
    #[test]
    fn a_step_whose_program_could_not_be_run_says_why() {
        crate::in_kit(|kit, programs| {
            let copy = Copy::new(kit.state(), "unrun");
            let missing = copy.dir.join("no-such-proto");
            let (step, out) = Moon.step(
                &copy.cx(&programs),
                "proto install",
                &[missing.to_str().unwrap()],
            );
            assert!(out.is_none());
            assert!(!step.passed);
            assert!(
                step.words.starts_with("could not be run: "),
                "{}",
                step.words
            );
        })
    }

    /// The version check refuses a moon below 2.6 in words that name it and
    /// the oldest the runner reads, and a version moon cannot say quoting
    /// what it said; it reads 2.6 and later. moon runs its targets in its
    /// CI mode with the run's share of the cores as `--concurrency`;
    /// `--otel` where sluice sends telemetry, and `--force` where the gate
    /// may not replay.
    #[test]
    fn moon_runs_its_targets_on_the_runs_share_of_the_cores() {
        let targets = ["alpha:test".to_string(), "beta:test".to_string()];
        assert_eq!(
            super::exec_argv(&targets, 4, true, false),
            [
                "moon",
                "exec",
                "alpha:test",
                "beta:test",
                "--ci",
                "--on-failure",
                "continue",
                "--concurrency",
                "4"
            ]
        );
        let argv = super::exec_argv(&targets, 2, false, true);
        assert_eq!(argv[..2], ["moon", "--otel"]);
        assert_eq!(argv[argv.len() - 3..], ["--concurrency", "2", "--force"]);
    }

    /// A plugin that only a registry has fails in words that name it, say
    /// that it comes from a registry and what to write instead, for a tool
    /// that wraps its own words in a frame; another failure gets none.
    #[test]
    fn a_plugin_at_a_registry_is_refused_in_words_that_say_what_to_write() {
        let said = "Error: plugin::loader::registry::load_failure\n\n  \
                    × Failed to load plugin from ghcr.io/acme/tools/made_tool:0.4.3\n  \
                    │ registry.\n  \
                    ├─▶ error sending request for url (https://ghcr.io/v2/acme/tools/\n  \
                    │   made_tool/manifests/0.4.3)\n  \
                    ├─▶ client error (Connect)\n  \
                    ╰─▶ bad certificate format\n";
        let reason = registry_refused(said.as_bytes()).unwrap();
        for part in [
            "the plugin ghcr.io/acme/tools/made_tool:0.4.3 comes from a registry",
            "`.prototools`",
            "`.moon/toolchains.yml`",
            "the https:// address of its .wasm file",
        ] {
            assert!(reason.contains(part), "{part}: {reason}");
        }
        let missing = said.replace("bad certificate format", "manifest unknown");
        assert_eq!(registry_refused(missing.as_bytes()), None);
        assert_eq!(registry_refused(b"bad certificate format"), None);
    }

    #[test]
    fn a_moon_below_the_floor_or_unread_is_refused_quoting_it() {
        assert_eq!(
            refused_version(b"moon 2.5.3\n").as_deref(),
            Some("moon 2.5.3 is below moon 2.6, the oldest the moon runner reads")
        );
        assert_eq!(
            refused_version(b"not a version\n").as_deref(),
            Some(r#"moon --version said "not a version""#)
        );
        assert_eq!(refused_version(b"moon 2.6.1\n"), None);
    }

    /// The runner's plans and readings over moon's and git's answers in a
    /// workspace of `alpha`, `beta` and `gamma`, as moon 2.6.1 printed
    /// them there: [`Answers`], a fake of [`Asks`].
    mod plans {
        use super::super::*;
        use crate::profiles::checks::Context;
        use sluice_seams::{Place, RunRequest, Setting, Settings};
        use std::cell::RefCell;

        /// `moon query tasks` of the workspace, the fields the runner
        /// reads as moon prints them: `beta:test` depends on `alpha:test`,
        /// both tagged `check-fast`; `gamma:test` is tagged `check-tools`;
        /// `docs:build` carries no tag.
        const TASKS: &str = r#"{"tasks":{
          "alpha":{"test":{"target":"alpha:test","tags":["check-fast"],
            "options":{"runInCI":true},"deps":[]}},
          "beta":{"test":{"target":"beta:test","tags":["check-fast"],
            "options":{"runInCI":true},
            "deps":[{"args":[],"env":{},"target":"alpha:test","cacheStrategy":"ignored"}]}},
          "docs":{"build":{"target":"docs:build","tags":[],
            "options":{"runInCI":true},"deps":[]}},
          "gamma":{"test":{"target":"gamma:test","tags":["check-tools"],
            "options":{"runInCI":true},"deps":[]}}},
         "options":{"affected":null}}"#;

        /// `moon query projects`: each project's id and its folder.
        const PROJECTS: &str = r#"{"projects":[
          {"id":"alpha","source":"alpha"},{"id":"beta","source":"beta"},
          {"id":"docs","source":"docs"},{"id":"gamma","source":"gamma"}]}"#;

        /// `moon query tasks --affected` of files that affect no task, as
        /// moon answers for a project's `moon.yml` that no task names.
        const NONE: &str = r#"{"tasks":{},"options":{"affected":{}}}"#;

        /// `moon query tasks --affected --downstream deep` of
        /// `alpha/notes.md`: `alpha:test`, and `beta:test` downstream.
        const ALPHA: &str = r#"{"tasks":{
          "alpha":{"test":{"target":"alpha:test","tags":["check-fast"],"options":{"runInCI":true},"deps":[]}},
          "beta":{"test":{"target":"beta:test","tags":["check-fast"],"options":{"runInCI":true},
            "deps":[{"args":[],"env":{},"target":"alpha:test","cacheStrategy":"ignored"}]}}},
         "options":{"affected":{"tasks":{"alpha:test":{"files":["alpha/notes.md"]},
           "beta:test":{"upstream":["alpha:test"]}}}}}"#;

        /// The same of `beta/value.txt`: `beta:test` alone.
        const BETA: &str = r#"{"tasks":{
          "beta":{"test":{"target":"beta:test","tags":["check-fast"],"options":{"runInCI":true},
            "deps":[{"args":[],"env":{},"target":"alpha:test","cacheStrategy":"ignored"}]}}},
         "options":{"affected":{"tasks":{"beta:test":{"files":["beta/value.txt"]}}}}}"#;

        /// What git and moon answer: a line of revisions, each with the
        /// files it changed from the one before, and moon's affected tasks
        /// by the files an ask comes to, joined by spaces. Each ask of
        /// moon is kept, and one it holds no answer for fails, naming it.
        #[derive(Default)]
        struct Answers {
            history: Vec<(&'static str, Vec<&'static str>)>,
            affected: BTreeMap<&'static str, &'static str>,
            asked: RefCell<Vec<String>>,
        }

        impl Answers {
            fn new(history: &[(&'static str, &[&'static str])]) -> Answers {
                Answers {
                    history: history.iter().map(|(r, f)| (*r, f.to_vec())).collect(),
                    ..Answers::default()
                }
            }

            fn affects(mut self, files: &'static str, answer: &'static str) -> Answers {
                self.affected.insert(files, answer);
                self
            }

            /// The asks of moon made since the last look.
            fn asked(&self) -> Vec<String> {
                std::mem::take(&mut *self.asked.borrow_mut())
            }
        }

        /// moon's answer to its list of tasks, or how it failed.
        struct Lists(std::cell::Cell<usize>, Box<dyn Fn() -> Result<Vec<u8>>>);

        impl Asks for Lists {
            fn moon(
                &self,
                args: &[&str],
                env: &[(&str, &str)],
                input: Option<&[u8]>,
            ) -> Result<Vec<u8>> {
                assert_eq!(args, ["query", "tasks"], "moon's own list, unfiltered");
                assert!(env.is_empty() && input.is_none());
                self.0.set(self.0.get() + 1);
                (self.1)()
            }

            fn changed(&self, _: &str, _: &str) -> Result<Vec<String>> {
                panic!("a list reads no change")
            }
        }

        /// The entries no task gives, by moon's own list: a tag no task
        /// carries and a task not in it, never one moon keeps out of CI.
        /// moon exiting with a failure of its own refused the list, in its
        /// words; one that never ran, or that a signal ended, did not.
        #[test]
        fn the_list_names_each_entry_no_task_gives() {
            use std::os::unix::process::ExitStatusExt as _;
            const LISTED: &str = r#"{"tasks":{"app":{
                "test":{"target":"app:test","tags":["check-fast"]},
                "held":{"target":"app:held","tags":["check-held"],
                        "options":{"runInCI":false}}}}}"#;
            let ask = |entries: &[&str], answer: Box<dyn Fn() -> Result<Vec<u8>>>| {
                let entries: Vec<String> = entries.iter().map(|e| e.to_string()).collect();
                Moon.listed_by(&Lists(Default::default(), answer), &entries)
            };
            let listed =
                |entries: &[&str]| match ask(entries, Box::new(|| Ok(LISTED.as_bytes().to_vec())))
                    .unwrap()
                {
                    Listed::Given { missing } => missing,
                    other => panic!("{other:?}"),
                };
            assert_eq!(listed(&["#check-fast", "app:test"]), [""; 0]);
            assert_eq!(listed(&["#check-held", "app:held"]), [""; 0]);
            assert_eq!(
                listed(&["#nope", "app:test", "app:gone", "#app:test"]),
                ["#nope", "app:gone", "#app:test"]
            );

            let ended = |raw: i32, words: &'static str| -> Box<dyn Fn() -> Result<Vec<u8>>> {
                Box::new(move || {
                    Err(anyhow::Error::from(Exited {
                        command: "moon query tasks".into(),
                        status: std::process::ExitStatus::from_raw(raw),
                        stderr: words.into(),
                    })
                    .context("running moon"))
                })
            };
            assert_eq!(
                ask(&["#a"], ended(1 << 8, "app/moon.yml: unknown field `task`")).unwrap(),
                Listed::Refused("app/moon.yml: unknown field `task`".into())
            );
            assert!(matches!(
                ask(&["#a"], ended(2 << 8, "")).unwrap(),
                Listed::Refused(words) if words.contains("exited 2")
            ));
            // Killed, not found by its shell, and never started.
            assert!(ask(&["#a"], ended(9, "")).is_err());
            assert!(ask(&["#a"], ended(127 << 8, "moon: not found")).is_err());
            assert!(ask(&["#a"], Box::new(|| bail!("could not be run"))).is_err());

            // The plan after it reads the same answer.
            let lists = Lists(
                Default::default(),
                Box::new(|| Ok(LISTED.as_bytes().to_vec())),
            );
            let once = ListedOnce::new(&lists);
            Moon.listed_by(&once, &["app:test".into()]).unwrap();
            Moon.tasks_of_by(&once, &["app:test".into()], false)
                .unwrap();
            assert_eq!(lists.0.get(), 1);
        }

        impl Asks for Answers {
            fn moon(
                &self,
                args: &[&str],
                env: &[(&str, &str)],
                input: Option<&[u8]>,
            ) -> Result<Vec<u8>> {
                let mut ask = args.join(" ");
                for (k, v) in env {
                    ask.push_str(&format!(" {k}={v}"));
                }
                if let Some(input) = input {
                    ask.push_str(&format!(" < {}", String::from_utf8_lossy(input)));
                }
                self.asked.borrow_mut().push(ask.clone());
                let answer = match (args, env, input) {
                    (["query", "tasks"], [], None) => TASKS,
                    (["query", "projects"], [], None) => PROJECTS,
                    (["query", "tasks", "--affected", "--downstream", "deep"], _, _) => {
                        let files: Vec<String> = match (env, input) {
                            ([], Some(input)) => serde_json::from_slice::<Value>(input)?["files"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|f| f.as_str().map(String::from))
                                .collect(),
                            _ => bail!("no answer for moon {ask}"),
                        };
                        let files = files.join(" ");
                        self.affected
                            .get(files.as_str())
                            .copied()
                            .ok_or_else(|| anyhow!("no answer for moon {ask}"))?
                    }
                    _ => bail!("no answer for moon {ask}"),
                };
                Ok(answer.as_bytes().to_vec())
            }

            fn changed(&self, base: &str, head: &str) -> Result<Vec<String>> {
                let at = |rev: &str| {
                    self.history
                        .iter()
                        .position(|(r, _)| *r == rev)
                        .ok_or_else(|| anyhow!("no revision {rev}"))
                };
                let (a, b) = (at(base)?, at(head)?);
                let mut files: Vec<String> = self.history[a.min(b) + 1..=a.max(b)]
                    .iter()
                    .flat_map(|(_, f)| f.iter().map(|f| f.to_string()))
                    .collect();
                files.sort();
                files.dedup();
                Ok(files)
            }
        }

        /// A place in a folder of the test's own under the kit's state
        /// folder.
        struct Scratch(PathBuf);

        impl Scratch {
            fn new(state: &Path, name: &str) -> Scratch {
                let dir = state.join(name);
                std::fs::create_dir_all(&dir).unwrap();
                Scratch(dir)
            }
        }

        /// A run of moon's `required` in `place` at the revision `at`, of
        /// what changed since `since` where it is given.
        fn request(place: &Path, required: &[&str], at: &str, since: Option<&str>) -> RunRequest {
            RunRequest {
                place: Place {
                    name: "p1".into(),
                    path: place.to_path_buf(),
                    tmp: place.join("tmp"),
                    env: Default::default(),
                },
                revision: Rev::new(at),
                required: required.iter().map(|r| r.to_string()).collect(),
                since: since.map(Rev::new),
                always: Vec::new(),
                beyond: Vec::new(),
                limit: None,
                limits: Default::default(),
                tests: Settings::from([("runner".into(), Setting::Text("moon".into()))]),
                command: None,
                replay: true,
                listing: None,
                system: None,
                signed: false,
            }
        }

        fn plan(
            programs: &crate::programs::Programs,
            asks: &Answers,
            request: &RunRequest,
        ) -> Plan {
            let env = BTreeMap::new();
            let cx = Context {
                request,
                env: &env,
                toolchain: None,
                jobs: 4,
                programs,
                caches: &[],
            };
            Moon.plan_by(&cx, asks).unwrap()
        }

        fn reads(
            programs: &crate::programs::Programs,
            asks: &Answers,
            request: &RunRequest,
            pairs: &[(&str, &str)],
        ) -> Vec<Reads> {
            let env = BTreeMap::new();
            let cx = Context {
                request,
                env: &env,
                toolchain: None,
                jobs: 4,
                programs,
                caches: &[],
            };
            let pairs: Vec<(Rev, Rev)> = pairs
                .iter()
                .map(|(a, b)| (Rev::new(*a), Rev::new(*b)))
                .collect();
            Moon.reads_by(&cx, asks, &pairs).unwrap()
        }

        const EVERY: [&str; 2] = ["#check-fast", "#check-tools"];

        /// A project's own `moon.yml`, which moon reads as affecting no
        /// task, runs every task of its project and what depends on them,
        /// and no other task: the project read from `moon query projects` by
        /// the folder the file is in
        /// (`a-projects-own-moon-yml-affects-that-projects-checks`).
        #[test]
        fn a_projects_moon_yml_runs_its_project_and_its_dependents() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "own-moon-yml");
                let asks = Answers::new(&[
                    ("base", &[]),
                    ("alpha", &["alpha/moon.yml"]),
                    ("gamma", &["gamma/moon.yml"]),
                ])
                .affects("alpha/moon.yml", NONE)
                .affects("gamma/moon.yml", NONE);
                let p = plan(
                    &programs,
                    &asks,
                    &request(&place.0, &EVERY, "alpha", Some("base")),
                );
                assert_eq!(p.targets, ["alpha:test", "beta:test"]);
                assert!(asks.asked().contains(&"query projects".to_string()));
                let p = plan(
                    &programs,
                    &asks,
                    &request(&place.0, &EVERY, "gamma", Some("alpha")),
                );
                assert_eq!(p.targets, ["gamma:test"]);
            })
        }

        /// A change to a setting every check reads runs every required
        /// check, and moon is asked nothing of what it affects.
        #[test]
        fn the_workspaces_settings_and_the_policy_run_every_check() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "own-settings");
                let asks = Answers::new(&[
                    ("base", &[]),
                    ("workspace", &[".moon/workspace.yml"]),
                    ("policy", &[sluice_core::policy::POLICY_PATH]),
                ]);
                for (at, since) in [("workspace", "base"), ("policy", "workspace")] {
                    let p = plan(
                        &programs,
                        &asks,
                        &request(&place.0, &EVERY, at, Some(since)),
                    );
                    assert_eq!(p.targets, ["alpha:test", "beta:test", "gamma:test"], "{at}");
                    assert_eq!(asks.asked(), ["query tasks"], "{at}");
                }
            })
        }

        /// The paths a worktree holds beyond its revision count among what
        /// it changed, handed to moon on its stdin, so an edit not yet
        /// committed affects what reads it.
        #[test]
        fn a_plan_reads_the_paths_a_worktree_holds_beyond_its_revision() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "beyond");
                let asks = Answers::new(&[("head", &[])]).affects("beta/value.txt", BETA);
                let mut req = request(&place.0, &["#check-fast"], "head", Some("head"));
                req.beyond = vec!["beta/value.txt".into()];
                let p = plan(&programs, &asks, &req);
                assert_eq!(p.targets, ["beta:test"]);
                assert_eq!(p.deps["beta:test"], ["alpha:test"]);
                assert!(asks.asked().contains(
                    &r#"query tasks --affected --downstream deep < {"files":["beta/value.txt"]}"#
                        .to_string()
                ),);
            })
        }

        /// A check that always runs is planned though the change does not
        /// affect it, beside those that it affects, and no other check with it;
        /// one that is not required is planned by nothing.
        #[test]
        fn a_check_that_always_runs_is_added_to_the_affected_ones() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "always");
                let asks = Answers::new(&[("base", &[]), ("page", &["README"]), ("beta", &["b"])])
                    .affects("README", NONE)
                    .affects("b", BETA);
                let of = |at: &str, always: &[&str]| {
                    let since = match at {
                        "page" => "base",
                        _ => "page",
                    };
                    let mut req = request(&place.0, &["#check-fast"], at, Some(since));
                    req.always = always.iter().map(|t| t.to_string()).collect();
                    plan(&programs, &asks, &req).targets
                };
                assert_eq!(of("page", &[]), Vec::<String>::new());
                assert_eq!(of("page", &["alpha:test"]), ["alpha:test"]);
                assert_eq!(of("beta", &["alpha:test"]), ["alpha:test", "beta:test"]);
                assert_eq!(of("page", &["other:test"]), Vec::<String>::new());
            })
        }

        /// A candidate that affects no required task plans no command and no
        /// target, so it passes with nothing run; a report an earlier run
        /// left in the place is removed, and the place, holding none, reads
        /// no result.
        #[test]
        fn an_unaffected_candidate_runs_nothing() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "unaffected");
                let report = place.0.join(REPORT);
                std::fs::create_dir_all(report.parent().unwrap()).unwrap();
                std::fs::write(&report, "{\"actions\":[]}").unwrap();
                let asks =
                    Answers::new(&[("base", &[]), ("readme", &["README"])]).affects("README", NONE);
                let p = plan(
                    &programs,
                    &asks,
                    &request(&place.0, &["#check-fast"], "readme", Some("base")),
                );
                assert_eq!(p.argv, None);
                assert!(p.targets.is_empty() && p.kept_out.is_empty() && !p.cold);
                assert!(!report.exists(), "an earlier run's report stays");
                let read = Moon.read(&place.0, &p.targets, &p.deps, &[], "h").unwrap();
                assert!(
                    read.tasks.is_empty() && read.not_run.is_empty() && read.failed_by.is_empty()
                );
            })
        }

        /// With no revision to read changes since, every required task runs,
        /// and moon is asked only its tasks: two tags run the union of their
        /// tasks, a tag no task carries adds none, and a task named alone
        /// runs alone, in moon's CI mode on the run's share of the cores.
        #[test]
        fn every_required_task_of_every_tag() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "every-tag");
                let asks = Answers::new(&[("head", &[])]);
                let required = ["#check-fast", "#check-tools", "#check-none"];
                let p = plan(
                    &programs,
                    &asks,
                    &request(&place.0, &required, "head", None),
                );
                assert_eq!(p.targets, ["alpha:test", "beta:test", "gamma:test"]);
                assert_eq!(asks.asked(), ["query tasks"]);
                let p = plan(
                    &programs,
                    &asks,
                    &request(&place.0, &["gamma:test"], "head", None),
                );
                assert_eq!(p.targets, ["gamma:test"]);
                let argv = p.argv.expect("a run");
                assert_eq!(
                    argv[argv.len() - 6..],
                    [
                        "gamma:test",
                        "--ci",
                        "--on-failure",
                        "continue",
                        "--concurrency",
                        "4"
                    ]
                );
            })
        }

        /// The affected reading, asked outside any run, by the files
        /// of each change: a file no task reads reads no check, an input
        /// reads its task and its dependents, and moon's own configuration
        /// every check. A change whose first revision differs from the
        /// place's in a setting of moon's reads every check, since the
        /// graph the place holds is not that change's.
        #[test]
        fn the_reading_names_the_checks_a_change_reads() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "reading");
                let asks = Answers::new(&[
                    ("base", &[]),
                    ("docs", &["README.md"]),
                    ("input", &["alpha/notes.md"]),
                    ("config", &[".moon/workspace.yml"]),
                ])
                .affects("README.md", NONE)
                .affects("alpha/notes.md", ALPHA);
                let at_docs = request(&place.0, &["#check-fast"], "docs", None);
                assert_eq!(
                    reads(
                        &programs,
                        &asks,
                        &at_docs,
                        &[("base", "docs"), ("docs", "input"), ("input", "config")]
                    ),
                    [
                        Reads::Checks(Vec::new()),
                        Reads::Checks(vec!["alpha:test".into(), "beta:test".into()]),
                        Reads::Every,
                    ]
                );
                assert!(asks.asked().contains(
                    &r#"query tasks --affected --downstream deep < {"files":["alpha/notes.md"]}"#
                        .to_string()
                ));
                let at_config = request(&place.0, &["#check-fast"], "config", None);
                assert_eq!(
                    reads(&programs, &asks, &at_config, &[("base", "docs")]),
                    [Reads::Every]
                );
            })
        }

        /// A project's `moon.yml` reads only that project's checks and what
        /// depends on them, so the `moon.yml` of a project no required check
        /// names or depends on reads none
        /// (`a-projects-own-moon-yml-affects-that-projects-checks`).
        #[test]
        fn a_moon_yml_no_check_reads_lands_beside() {
            crate::in_kit(|kit, programs| {
                let place = Scratch::new(kit.state(), "beside");
                let asks = Answers::new(&[
                    ("base", &[]),
                    ("docs", &["docs/moon.yml"]),
                    ("alpha", &["alpha/moon.yml"]),
                ])
                .affects("docs/moon.yml", NONE)
                .affects("alpha/moon.yml", NONE);
                let req = request(&place.0, &["#check-fast"], "docs", None);
                assert_eq!(
                    reads(
                        &programs,
                        &asks,
                        &req,
                        &[("base", "docs"), ("docs", "alpha")]
                    ),
                    [
                        Reads::Checks(Vec::new()),
                        Reads::Checks(vec!["alpha:test".into(), "beta:test".into()]),
                    ]
                );
            })
        }
    }

    /// How the check profile proves a moon run's keys:
    /// [`crate::profiles::checks::Checks`]'s `proven`, `keep_proof` and
    /// `proven_from`, over a run's folder as a run leaves it, the run's
    /// revision in a repository built with gix, and moon's store holding
    /// manifests written as moon writes them. Nothing runs.
    mod proofs {
        use super::super::*;
        use crate::instance::Instance;
        use crate::profiles::checks::Checks;
        use crate::scratch_repo::ScratchRepo;
        use sluice_seams::{
            Enforced, Proof, Refused, RunHandle, RunReport, Setting, Settings, TaskResult,
            Tests as _,
        };

        /// What the run's revision holds of `alpha` and `beta`.
        const FILES: [(&str, &str); 4] = [
            ("alpha/value.txt", "ok\n"),
            ("alpha/notes.md", "notes\n"),
            ("beta/value.txt", "ok\n"),
            ("beta/notes.md", "notes\n"),
        ];

        /// A run of `alpha:test` and `beta:test`, which depends on it, in a
        /// repository's worktree: the check profile, the place, its
        /// revision, and each task's key.
        struct Run {
            repo: ScratchRepo,
            checks: Checks,
            revision: Rev,
            alpha: String,
            beta: String,
        }

        impl Run {
            /// The run, recorded with the place's `.moon/cache` as its
            /// store, where moon's manifests of both tasks are.
            fn new(kit: &weir_resident::kit::Kit, name: &str) -> Run {
                Run::through(kit, name, crate::kit_programs(kit))
            }

            /// [`Run::new`], what it runs run through `programs`.
            fn through(
                kit: &weir_resident::kit::Kit,
                name: &str,
                programs: crate::programs::Programs,
            ) -> Run {
                let repo = ScratchRepo::new(kit.state(), name);
                let revision = repo.commit(&[], &FILES);
                let checks = Checks::new(
                    &repo.git_dir(),
                    PathBuf::from("sluice"),
                    Instance::from_file(None, 4).unwrap(),
                    programs,
                );
                let kept = repo.path().join(".moon/cache");
                let alpha = manifest(
                    &kept,
                    "alpha:test",
                    &[("alpha/value.txt", "ok\n"), ("alpha/notes.md", "notes\n")],
                    &[],
                );
                let beta = manifest(
                    &kept,
                    "beta:test",
                    &[("beta/value.txt", "ok\n"), ("beta/notes.md", "notes\n")],
                    &[("alpha:test", "ignored")],
                );
                let run = Run {
                    repo,
                    checks,
                    revision,
                    alpha,
                    beta,
                };
                run.record(&run.own());
                run
            }

            fn place(&self) -> &Path {
                self.repo.path()
            }

            /// moon's own store in the place.
            fn own(&self) -> PathBuf {
                self.place().join(".moon/cache")
            }

            /// The run's request, as the profile writes it when the run
            /// starts, naming `store` as where moon keeps its manifests.
            fn record(&self, store: &Path) {
                self.record_at(self.place(), store);
            }

            /// [`Run::record`], the place named as `place`.
            fn record_at(&self, place: &Path, store: &Path) {
                let dir = self.checks.runs().dir("p1");
                std::fs::create_dir_all(&dir).unwrap();
                let meta = serde_json::json!({
                    "runner": "moon",
                    "revision": self.revision.as_str(),
                    "place": place,
                    "targets": ["alpha:test", "beta:test"],
                    "executor": {"kind": "open", "confined": false},
                    "host": "h",
                    "started_ms": 1_780_000_000_000_i64,
                    "store": store,
                });
                let request = crate::runs::Request {
                    argv: vec!["moon".into()],
                    cwd: place.to_path_buf(),
                    env: BTreeMap::new(),
                    limit: None,
                    grace: 1,
                    meta,
                    release: None,
                    watch: None,
                    check_variable: None,
                    cgroup: None,
                    door: None,
                };
                std::fs::write(
                    dir.join("request.json"),
                    serde_json::to_vec(&request).unwrap(),
                )
                .unwrap();
            }

            fn handle(&self) -> RunHandle {
                RunHandle("p1".into())
            }

            /// `alpha:build`, which declares an output, as a third check of
            /// the run: its key.
            fn makes(&self) -> String {
                manifest_of(
                    &self.own(),
                    "alpha:build",
                    &[("alpha/value.txt", "ok\n")],
                    &[],
                    serde_json::json!([{"file": "dist/alpha.tar.gz"}]),
                )
            }

            /// Where moon keeps the archive of `key` in the place, its
            /// folder made.
            fn archive(&self, key: &str) -> PathBuf {
                let folder = archives(self.place());
                std::fs::create_dir_all(&folder).unwrap();
                folder.join(format!("{key}.tar.gz"))
            }

            /// The run's end, as its supervisor writes it once each process
            /// of the run has ended.
            fn end(&self) {
                std::fs::write(
                    self.checks.runs().dir("p1").join("result.json"),
                    serde_json::json!({
                        "exit": 0, "signal": null, "timed_out": false,
                        "started": "2026-12-25T12:00:00Z", "ended": "2026-12-25T12:01:00Z",
                    })
                    .to_string(),
                )
                .unwrap();
            }

            /// The run's report: both tasks ran and passed, under their
            /// keys.
            fn report(&self) -> RunReport {
                report(vec![
                    ran("alpha:test", &self.alpha, Outcome::Pass),
                    ran("beta:test", &self.beta, Outcome::Pass),
                ])
            }
        }

        /// moon's hash manifest of `task`: each of `inputs` with the sha256
        /// of its content, and `deps`, each a key or a mark; written to
        /// moon's blob store at `store` under its key, the sha256 of the
        /// manifest. The key.
        fn manifest(
            store: &Path,
            task: &str,
            inputs: &[(&str, &str)],
            deps: &[(&str, &str)],
        ) -> String {
            manifest_of(store, task, inputs, deps, serde_json::json!([]))
        }

        /// [`manifest`] of a task that declares `outputs`.
        fn manifest_of(
            store: &Path,
            task: &str,
            inputs: &[(&str, &str)],
            deps: &[(&str, &str)],
            outputs: Value,
        ) -> String {
            let inputs: BTreeMap<&str, String> = inputs
                .iter()
                .map(|(p, c)| (*p, sha256_hex(c.as_bytes())))
                .collect();
            let deps: BTreeMap<&str, &str> = deps.iter().copied().collect();
            let bytes = serde_json::to_vec(&serde_json::json!([{
                "command": "sh", "args": ["test.sh"], "deps": deps, "env": {},
                "inputs": inputs, "inputEnv": {}, "outputs": outputs, "projectDeps": [],
                "target": task, "toolchains": ["system"], "version": "3"
            }]))
            .unwrap();
            let key = sha256_hex(&bytes);
            let at = blob(store, &key);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, bytes).unwrap();
            key
        }

        /// Where moon's store at `store` keeps the blob of `key`.
        fn blob(store: &Path, key: &str) -> PathBuf {
            store.join("blobs").join(&key[..2]).join(&key[2..])
        }

        /// The manifest of `key` in `store` changed after the run, as a
        /// check that lies about its key would leave it.
        fn forge(store: &Path, key: &str) {
            let at = blob(store, key);
            let forged = std::fs::read_to_string(&at)
                .unwrap()
                .replace("alpha/value.txt", "alpha/other.txt");
            std::fs::write(at, forged).unwrap();
        }

        fn ran(task: &str, key: &str, outcome: Outcome) -> TaskResult {
            TaskResult {
                task: task.into(),
                hash: key.into(),
                outcome,
                source: Source::Ran { host: "h".into() },
                took_ms: None,
                attempts: None,
                tests: None,
                figures: Default::default(),
            }
        }

        fn report(tasks: Vec<TaskResult>) -> RunReport {
            RunReport {
                tasks,
                executor: Enforced {
                    kind: "open".into(),
                    confined: false,
                    processors: None,
                    memory: None,
                    network: None,
                    docker: false,
                    grant: None,
                },
                missing: Vec::new(),
                not_run: Vec::new(),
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

        fn sorted(mut tasks: Vec<String>) -> Vec<String> {
            tasks.sort();
            tasks
        }

        /// The profile's `proven` keeps every task whose key the candidate's
        /// tree bears out, and drops one whose manifest was changed after
        /// the run. The dropped task is answered among the refused with its
        /// key and the words `check_key` gave, blaming it, since a manifest
        /// that does not hash to its key names no file the tree lacks.
        #[test]
        fn proven_drops_a_key_the_tree_does_not_bear_out() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-proven");
                let report = r.report();
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(sorted(proof.proven), ["alpha:test", "beta:test"]);

                forge(&r.own(), &r.alpha);
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(proof.proven, ["beta:test"]);
                assert_eq!(proof.unkept, []);
                let words = check_key(&r.alpha, "alpha:test", &|k| blob_in(&r.own(), k), &|p| {
                    file_at(r.place(), r.revision.as_str(), p)
                })
                .unwrap_err();
                assert_eq!(
                    proof.refused,
                    [Refused {
                        task: "alpha:test".into(),
                        key: r.alpha.clone(),
                        why: format!("{words:#}"),
                        file: None,
                    }]
                );
                assert!(
                    proof.refused[0].why.starts_with("alpha:test: "),
                    "{proof:?}"
                );
            })
        }

        /// What a pool's run job keeps of its run proves its keys to the
        /// sign job, which runs nothing: `keep_proof` keeps each manifest
        /// the keys' walk reads, and `proven_from` holds each key to the
        /// combination's tree by those alone, refusing one whose kept
        /// manifest was changed, and leaving unkept a pass whose manifest
        /// the job did not keep.
        #[test]
        fn a_run_jobs_kept_proof_proves_its_keys_and_no_forged_one() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-kept-proof");
                let report = r.report();
                let kept = r.place().join(".git/sluice/.tmp/kept");
                r.checks.keep_proof(&r.handle(), &report, &kept).unwrap();
                let moon = Settings::from([("runner".into(), Setting::Text("moon".into()))]);
                let proof = r
                    .checks
                    .proven_from(&kept, &kept.join("files"), &r.revision, &moon, &report)
                    .unwrap();
                assert_eq!(sorted(proof.proven), ["alpha:test", "beta:test"]);

                forge(&kept, &r.alpha);
                let proof = r
                    .checks
                    .proven_from(&kept, &kept.join("files"), &r.revision, &moon, &report)
                    .unwrap();
                assert_eq!(proof.proven, ["beta:test"]);
                assert_eq!(proof.refused.len(), 1, "{proof:?}");
                assert_eq!(proof.refused[0].task, "alpha:test");
                assert!(
                    proof.refused[0].why.starts_with("alpha:test: "),
                    "{proof:?}"
                );

                std::fs::remove_file(blob(&kept, &r.alpha)).unwrap();
                let proof = r
                    .checks
                    .proven_from(&kept, &kept.join("files"), &r.revision, &moon, &report)
                    .unwrap();
                assert!(!proof.proven.iter().any(|t| t == "alpha:test"), "{proof:?}");
                assert!(
                    proof.unkept.iter().any(|u| u.task == "alpha:test"),
                    "{proof:?}"
                );
            })
        }

        /// A check whose manifest declares outputs makes files, on a host
        /// and in a sign job alike. A pass of it that ran and left no
        /// archive, or a link where it belongs, has no outcome, with why;
        /// a replay of it left none, and is proven. The archive that moon
        /// keeps of another check's log makes no file.
        #[test]
        fn a_pass_that_left_no_file_has_no_outcome() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-left-no-file");
                let build = r.makes();
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                std::fs::write(r.archive(&r.alpha), "alpha:test's log").unwrap();
                let kept = r.place().join(".git/sluice/.tmp/kept");
                r.checks.keep_proof(&r.handle(), &report, &kept).unwrap();
                let moon = Settings::from([("runner".into(), Setting::Text("moon".into()))]);
                let read = |report: &RunReport| {
                    let host = r.checks.proven(&r.handle(), report).unwrap();
                    let files = archives(r.place());
                    let signer = r
                        .checks
                        .proven_from(&kept, &files, &r.revision, &moon, report)
                        .unwrap();
                    assert_eq!(host, signer);
                    host
                };
                let unkept = |proof: Proof| {
                    assert_eq!(sorted(proof.proven), ["alpha:test", "beta:test"]);
                    assert_eq!(proof.makes_files, [""; 0]);
                    let [n] = &proof.unkept[..] else {
                        panic!("{:?}", proof.unkept);
                    };
                    assert_eq!(n.task, "alpha:build");
                    assert!(n.reason.contains("left no file"), "{}", n.reason);
                };
                unkept(read(&report));
                std::os::unix::fs::symlink("/etc/hosts", r.archive(&build)).unwrap();
                unkept(read(&report));

                std::fs::remove_file(r.archive(&build)).unwrap();
                std::fs::write(r.archive(&build), "alpha").unwrap();
                let proof = read(&report);
                assert_eq!(proof.unkept, []);
                assert_eq!(proof.makes_files, ["alpha:build"]);
                assert!(proof.proven.contains(&"alpha:build".to_string()));

                std::fs::remove_file(r.archive(&build)).unwrap();
                report.tasks[2].source = Source::Replayed { from_run_at: None };
                let proof = read(&report);
                assert_eq!(proof.unkept, []);
                assert_eq!(proof.makes_files, ["alpha:build"]);
            })
        }

        /// A run's files are copied once the run and each process of it has
        /// ended, never before: the archive of each check that makes files
        /// and passed, a regular file, into the folder given, and nothing of
        /// a check that declares no outputs or that left a link. Under the
        /// sandbox the copy may write that folder alone, and reach no
        /// network.
        #[test]
        fn a_runs_files_are_copied_into_a_folder_no_check_writes() {
            crate::in_kit(|kit, _| {
                let programs = crate::programs::Programs::of_command().unwrap();
                let r = Run::through(&kit, "moon-files", programs);
                let build = r.makes();
                let link = manifest_of(
                    &r.own(),
                    "beta:build",
                    &[("beta/value.txt", "ok\n")],
                    &[],
                    serde_json::json!([{"file": "dist/beta.tar.gz"}]),
                );
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                report.tasks.push(ran("beta:build", &link, Outcome::Pass));
                std::fs::write(r.archive(&r.alpha), "alpha:test's log").unwrap();
                std::fs::write(r.archive(&build), "alpha").unwrap();
                std::os::unix::fs::symlink("/etc/hosts", r.archive(&link)).unwrap();

                let dir = kit.state().join("moon-files-taken");
                let e = r
                    .checks
                    .keep_files(&r.handle(), &report, &dir)
                    .map(|_| dir.exists());
                assert!(e.is_err(), "a run that has not ended: {e:?}");

                let r = {
                    r.record(&r.own());
                    r.end();
                    r
                };
                r.checks.keep_files(&r.handle(), &report, &dir).unwrap();
                let taken: Vec<_> = std::fs::read_dir(&dir)
                    .unwrap()
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect();
                let name = format!("{build}.tar.gz");
                assert_eq!(taken, std::slice::from_ref(&name));
                assert_eq!(std::fs::read_to_string(dir.join(&name)).unwrap(), "alpha");

                let files = [r.archive(&build)];
                let copy = |kind| {
                    let none = crate::credentials::Kept::default();
                    crate::profiles::checks::copy_request(kind, &files, &dir, &none)
                };
                let (argv, open) = copy("open");
                assert_eq!(open, None);
                let (held, profile) = copy("sandbox");
                assert_eq!(held, argv, "one command under either executor");
                let profile = profile.expect("a sandboxed copy's profile");
                let writable: Vec<&str> = profile
                    .split("(subpath \"")
                    .skip(1)
                    .filter_map(|s| s.split("\")").next())
                    .collect();
                let real = std::fs::canonicalize(&dir).unwrap();
                assert_eq!(writable, [real.to_str().unwrap()], "{profile}");
                assert!(profile.contains("(deny network*)"), "{profile}");
            })
        }

        /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
        /// where moon writes no archive of a check and keeps its files by
        /// digest in the checkout, its pass names the archive that sluice
        /// packs, and a push and a sign job get that same archive. A check
        /// whose bytes are gone has no outcome, by the file and the key, and
        /// nothing of it is handed over, beside another check's archive that
        /// is.
        #[test]
        fn a_pass_names_the_files_that_moon_keeps_by_digest() {
            crate::in_kit(|kit, _| {
                let programs = crate::programs::Programs::of_command().unwrap();
                let r = Run::through(&kit, "moon-by-digest", programs);
                let build = r.makes();
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                r.end();
                let name = format!("{build}.tar.gz");
                let log = (".moon/cache/states/alpha/build/stdout.log", "a secret");
                let moon = Settings::from([("runner".into(), Setting::Text("moon".into()))]);
                by_digest::tests::keep(&r.own(), &build, &[("dist/alpha.js", "alpha"), log]);
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(proof.unkept, []);
                assert_eq!(proof.makes_files, ["alpha:build"]);

                let named = r.checks.files(&r.handle(), &report).unwrap();
                let dir = kit.state().join("by-digest-taken");
                let untaken = r.checks.keep_files(&r.handle(), &report, &dir).unwrap();
                assert_eq!(untaken, []);
                let taken = std::fs::read(dir.join(&name)).unwrap();
                assert_eq!(named[&build][&name], sha256_hex(&taken));
                let mut tar = Vec::new();
                GzDecoder::new(&taken[..]).read_to_end(&mut tar).unwrap();
                let tar = String::from_utf8_lossy(&tar).into_owned();
                assert!(tar.contains("dist/alpha.js") && !tar.contains("a secret"));

                let kept = kit.state().join("by-digest-kept");
                r.checks.keep_proof(&r.handle(), &report, &kept).unwrap();
                let signer = r
                    .checks
                    .proven_from(&kept, &dir, &r.revision, &moon, &report)
                    .unwrap();
                assert_eq!(signer.makes_files, ["alpha:build"]);

                by_digest::tests::lose(&r.own(), "alpha");
                let other = manifest_of(
                    &r.own(),
                    "beta:build",
                    &[("beta/value.txt", "ok\n")],
                    &[],
                    serde_json::json!([{"file": "dist/beta.js"}]),
                );
                report.tasks.push(ran("beta:build", &other, Outcome::Pass));
                std::fs::write(r.archive(&other), "beta").unwrap();
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                let dir = kit.state().join("by-digest-lost");
                let untaken = r.checks.keep_files(&r.handle(), &report, &dir).unwrap();
                assert_eq!(proof.unkept, untaken);
                assert_eq!(proof.makes_files, ["beta:build"]);
                let [n] = &untaken[..] else {
                    panic!("{untaken:?}");
                };
                assert_eq!(n.task, "alpha:build");
                for word in ["dist/alpha.js", &build, "is missing"] {
                    assert!(n.reason.contains(word), "{}", n.reason);
                }
                let taken: Vec<_> = std::fs::read_dir(&dir)
                    .unwrap()
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect();
                assert_eq!(taken, [format!("{other}.tar.gz")]);
            })
        }

        /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
        /// a pass names the files that the checkout holds, whatever the shared
        /// store holds under the same key, and each only with the digest that
        /// its manifest gives it.
        #[test]
        fn a_pass_names_the_files_that_the_checkout_holds() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-replaced");
                let shared = kit.state().join("replaced-shared");
                let build = r.makes();
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                r.record(&shared);
                r.end();
                by_digest::tests::keep(&r.own(), &build, &[("dist/alpha.js", "alpha")]);
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(proof.makes_files, ["alpha:build"]);
                let named = r.checks.files(&r.handle(), &report).unwrap();

                by_digest::tests::keep(&shared, &build, &[("dist/alpha.js", "other")]);
                assert_eq!(r.checks.files(&r.handle(), &report).unwrap(), named);
                by_digest::tests::replace(&shared, "other", "third");
                assert_eq!(r.checks.files(&r.handle(), &report).unwrap(), named);

                by_digest::tests::replace(&r.own(), "alpha", "other");
                let e = r.checks.files(&r.handle(), &report).unwrap_err();
                assert!(format!("{e:#}").contains("differs"), "{e:#}");
            })
        }

        /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
        /// the files of a checkout that is reached through a link are its own,
        /// whichever of the two paths the run's record gives the checkout and
        /// its store, kept by digest or as moon's archive.
        #[test]
        fn a_checkout_behind_a_link_hands_over_its_files() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-behind-a-link");
                let build = r.makes();
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                r.end();
                let real = r.place().canonicalize().unwrap();
                let link = kit.state().join("link-to-the-checkout");
                std::os::unix::fs::symlink(&real, &link).unwrap();
                let taken = || {
                    for place in [&real, &link] {
                        for store in [&real, &link] {
                            r.record_at(place, &own_store(store));
                            let proof = r.checks.proven(&r.handle(), &report).unwrap();
                            assert_eq!(proof.unkept, [], "{place:?}, {store:?}");
                            assert_eq!(proof.makes_files, ["alpha:build"]);
                            let files = r.checks.files(&r.handle(), &report).unwrap();
                            assert_eq!(files[&build].len(), 1, "{place:?}, {store:?}");
                        }
                    }
                };
                by_digest::tests::keep(&r.own(), &build, &[("dist/alpha.js", "alpha")]);
                taken();
                let archive = archive_of(&[("dist/alpha.js", "alpha")]);
                std::fs::write(r.archive(&build), archive).unwrap();
                taken();
            })
        }

        /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
        /// files that lie in a shared store alone, or in a folder of the
        /// checkout that is a link to one, are signed for no check: it has no
        /// outcome, with the store and the setting to change said, and
        /// nothing of it is handed over.
        #[test]
        fn files_in_a_shared_store_are_refused_naming_the_setting() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-shared-files");
                let shared = kit.state().join("files-shared");
                let build = r.makes();
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                r.record(&shared);
                r.end();
                by_digest::tests::keep(&shared, &build, &[("dist/alpha.js", "alpha")]);
                let refused = |from: &Path, dir: &str| {
                    let proof = r.checks.proven(&r.handle(), &report).unwrap();
                    assert_eq!(proof.makes_files, [""; 0]);
                    let dir = kit.state().join(dir);
                    let untaken = r.checks.keep_files(&r.handle(), &report, &dir).unwrap();
                    assert_eq!(proof.unkept, untaken);
                    let [n] = &untaken[..] else {
                        panic!("{untaken:?}");
                    };
                    let from = from.display().to_string();
                    for word in [
                        &from,
                        "lies outside this checkout",
                        "cache.unstable_sharedWorktreeCache",
                        SHARED_WORKTREE_CACHE,
                    ] {
                        assert!(n.reason.contains(word), "{}", n.reason);
                    }
                    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
                    assert!(r.checks.files(&r.handle(), &report).is_err());
                };
                refused(&shared, "shared-taken");

                let outputs = kit.state().join("files-outputs");
                std::fs::create_dir_all(&outputs).unwrap();
                std::fs::write(outputs.join(format!("{build}.tar.gz")), "alpha").unwrap();
                std::os::unix::fs::symlink(&outputs, archives(r.place())).unwrap();
                refused(&archives(r.place()), "linked-taken");
            })
        }

        /// moon's archive of `entries`, each a file's name and its text, as
        /// moon writes one: a name past 100 bytes in a header of its own.
        fn archive_of(entries: &[(&str, &str)]) -> Vec<u8> {
            let mut tar = Vec::new();
            let mut entry = |kind: u8, name: &str, text: &[u8]| {
                let mut header = [0u8; 512];
                let short = &name.as_bytes()[..name.len().min(100)];
                header[..short.len()].copy_from_slice(short);
                header[124..135].copy_from_slice(format!("{:011o}", text.len()).as_bytes());
                header[156] = kind;
                tar.extend(header);
                tar.extend(text);
                tar.resize(tar.len().next_multiple_of(512), 0);
            };
            for (name, text) in entries {
                if name.len() > 100 {
                    entry(b'L', "././@LongLink", format!("{name}\0").as_bytes());
                }
                entry(b'0', name, text.as_bytes());
            }
            tar.resize(tar.len() + 1024, 0);
            let mut out = GzEncoder::new(Vec::new(), Compression::fast());
            out.write_all(&tar).unwrap();
            out.finish().unwrap()
        }

        /// satisfies: `a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`,
        /// point 2: the file of a check is moon's archive without what the
        /// check printed, whatever the length of a name. An output that is
        /// named as a log is kept. The copy that a push gets has the digest
        /// that a pass names where nothing is pushed.
        #[test]
        fn a_checks_file_holds_nothing_of_what_it_printed() {
            crate::in_kit(|kit, _| {
                let unpacked = |archive: &[u8]| {
                    let mut tar = Vec::new();
                    GzDecoder::new(archive).read_to_end(&mut tar).unwrap();
                    tar
                };
                let long = format!("dist/{}/stdout.log", "d".repeat(120));
                let deep = format!(".moon/cache/states/{}/build/stderr.log", "p".repeat(120));
                let outputs = [("dist/alpha.js", "alpha"), (long.as_str(), "an output")];
                let mut all = outputs.to_vec();
                all.insert(0, (".moon/cache/states/alpha/build/stdout.log", "a secret"));
                all.push((deep.as_str(), "another"));
                let archive = archive_of(&all);

                let at = kit.state().join("aa11.tar.gz");
                std::fs::write(&at, &archive).unwrap();
                let digest = digest_without_log(&at).unwrap();
                leave_out_log(&at).unwrap();
                let left = std::fs::read(&at).unwrap();
                assert_eq!(unpacked(&left), unpacked(&archive_of(&outputs)));
                assert_eq!(digest, crate::signing::sha256_hex(&left));
                assert_eq!(digest, digest_without_log(&at).unwrap(), "the same again");
                assert_eq!(
                    std::fs::read_dir(kit.state())
                        .unwrap()
                        .flatten()
                        .filter(|e| e.path().extension().is_some_and(|x| x == "new"))
                        .count(),
                    0
                );

                // The copy that is pushed or handed over is written so.
                let programs = crate::programs::Programs::of_command().unwrap();
                let r = Run::through(&kit, "moon-no-log", programs);
                let build = r.makes();
                let mut report = r.report();
                report.tasks.push(ran("alpha:build", &build, Outcome::Pass));
                std::fs::write(r.archive(&build), &archive).unwrap();
                r.record(&r.own());
                r.end();
                let dir = kit.state().join("moon-no-log-taken");
                r.checks.keep_files(&r.handle(), &report, &dir).unwrap();
                let name = format!("{build}.tar.gz");
                assert_eq!(std::fs::read(dir.join(&name)).unwrap(), left);
                let named = r.checks.files(&r.handle(), &report).unwrap();
                assert_eq!(named[&build][&name], digest);
                assert_eq!(
                    std::fs::read(r.archive(&build)).unwrap(),
                    archive,
                    "moon's own keeps it"
                );

                // One that is cut short is told, and never pushed as it is.
                let mut cut = GzEncoder::new(Vec::new(), Compression::fast());
                cut.write_all(&unpacked(&archive)[..700]).unwrap();
                std::fs::write(&at, cut.finish().unwrap()).unwrap();
                assert!(leave_out_log(&at).is_err());
            })
        }

        /// A pass whose manifest is gone from the store the profile reads is
        /// neither proven nor dropped as a key the tree does not bear out.
        /// It is unkept, saying why and naming the store, read from the
        /// file's absence alone. It names the missing manifest's key, and
        /// what the store says of itself, which kept `beta:test`'s.
        #[test]
        fn a_pass_whose_manifest_is_gone_is_unkept_naming_the_store() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-unkept");
                let report = r.report();
                std::fs::remove_file(blob(&r.own(), &r.alpha)).unwrap();
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(proof.proven, ["beta:test"]);
                assert_eq!(
                    proof.unkept,
                    [NotRun {
                        task: "alpha:test".into(),
                        reason: format!(
                            "it passed, but nothing the run kept proves it ran: \
                             moon's manifest of it is not in {}, \
                             where moon kept others of the run's manifests",
                            r.own().display()
                        ),
                        key: Some(r.alpha.clone()),
                        file: None,
                    }]
                );
            })
        }

        /// A replay whose manifest is gone from the store is no pass the run
        /// kept no proof of: it is said apart, with why, the missing
        /// manifest's key and what the store says of itself.
        #[test]
        fn a_replay_whose_manifest_is_gone_is_said_apart_naming_the_store() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-unkept-replay");
                let mut report = r.report();
                for t in &mut report.tasks {
                    t.source = Source::Replayed { from_run_at: None };
                }
                std::fs::remove_file(blob(&r.own(), &r.alpha)).unwrap();
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(proof.proven, ["beta:test"]);
                assert_eq!((proof.unkept, proof.refused), (vec![], vec![]));
                assert_eq!(
                    proof.unkept_replays,
                    [NotRun {
                        task: "alpha:test".into(),
                        reason: format!(
                            "it was replayed, but nothing the run kept proves its key: \
                             moon's manifest of it is not in {}, \
                             where moon kept others of the run's manifests",
                            r.own().display()
                        ),
                        key: Some(r.alpha.clone()),
                        file: None,
                    }]
                );
            })
        }

        /// Only a pass is unkept. A check that failed and whose
        /// manifest is gone from the store is named neither proven nor
        /// unkept, read as before.
        #[test]
        fn a_failed_task_whose_manifest_is_gone_is_not_unkept() {
            crate::in_kit(|kit, _| {
                let r = Run::new(&kit, "moon-failed-unkept");
                let gone = format!("{:064x}", 7);
                let mut report = r.report();
                report.tasks.push(ran("gamma:test", &gone, Outcome::Fail));
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert!(!proof.proven.iter().any(|t| t == "gamma:test"), "{proof:?}");
                assert!(
                    !proof.unkept.iter().any(|n| n.task == "gamma:test"),
                    "{proof:?}"
                );
                assert_eq!(sorted(proof.proven), ["alpha:test", "beta:test"]);
            })
        }

        /// A manifest moon kept in the checkout's own `.moon/cache` and
        /// not in the shared store the run's record names proves its key;
        /// one in neither is a pass the run kept no proof of, naming the
        /// shared store.
        #[test]
        fn a_manifest_moon_kept_in_the_checkout_proves_its_key() {
            crate::in_kit(|kit, _| {
                let shared = kit.state().join("unit-moon-shared");
                std::fs::create_dir_all(shared.join("blobs")).unwrap();
                let r = Run::new(&kit, "moon-checkout-store");
                r.record(&shared);
                let report = r.report();
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(sorted(proof.proven), ["alpha:test", "beta:test"]);
                assert_eq!(proof.unkept, []);

                std::fs::remove_file(blob(&r.own(), &r.alpha)).unwrap();
                let proof = r.checks.proven(&r.handle(), &report).unwrap();
                assert_eq!(proof.proven, ["beta:test"]);
                assert_eq!(proof.unkept.len(), 1, "{proof:?}");
                assert_eq!(proof.unkept[0].task, "alpha:test");
                assert!(
                    proof.unkept[0].reason.contains(&format!(
                        "moon's manifest of it is not in {}",
                        shared.display()
                    )),
                    "{proof:?}"
                );
            })
        }
    }
}
