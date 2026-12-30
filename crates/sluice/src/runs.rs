//! A check run under a supervisor: one process group in a place, held to
//! a time limit, ended with everything it started, and its result written
//! where a later step reads it.
//!
//! A step holds nothing between steps outside the records, and exits
//! while a run takes minutes, so the step does not wait for the run.
//! [`Runs::start`] has `sluice supervise <run dir>` started, which
//! outlives the step, runs the command as the leader of a new process
//! group through its `Direct`, ends the group with its grace when its time
//! runs out, kills what is left of it once the command exits, and writes
//! `result.json` last. [`Runs::state`] reads what it wrote.
//!
//! In `sluice host`, the supervisor is a child of the host process, which
//! its edge starts through its `Children`
//! (`workers-end-with-their-owner@292e869158d6`): in a process group of its
//! own, and the command's group is recorded as the host's child too. When the host process stops, the
//! supervisor ends the command's group and writes no result, so the run
//! has no outcome and is tested again
//! (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
//!
//! ```text
//! <common>/sluice/.runs/<place, flat>/
//!   request.json   what to run; written before the supervisor starts
//!   lock           held by the supervisor for its whole life; its pid
//!   started        when the supervisor started: the run's own start,
//!                  written before it holds `lock`
//!   pgid           the command's process group, once it is spawned, and
//!                  what tells its processes from later ones ([`groups`])
//!   left/<group>   on macOS, and for a preview, each group of its own that
//!                  a process of the command made and that still runs, as
//!                  `pgid` names the command's ([`left`])
//!   out.log        the command's stdout and stderr
//!   out.times      when out.log grew: `<length> <time>` a line
//!   result.json    how it ended, and what its checks measured; written
//!                  last, by rename
//!   release.log    the release command's stdout and stderr
//!   released       the release command finished; written last
//!   watch.out      the watch's stdout, where the request names a watch
//!   watch.err      the watch's stderr
//!   watch.pgid     the watch's process group, as `pgid` names the
//!                  command's; removed once the watch has ended
//!   watch-error    what the watch said, and how it ended, where it was
//!                  not ready when the command started
//! ```
//!
//! A request may name a watch: a command run beside the run's, in a
//! process group of its own, which keeps what only a process running
//! through the run can see, such as what a sandbox refused the run. The
//! command starts once the watch has written its first line to
//! `watch.out`; a watch that exits first, or writes none within ten
//! seconds, is ended and said in `watch-error`, and the command starts
//! all the same, so a watch never holds a run back. It is given a second
//! after the run's group has ended for what is still on its way, then
//! ended, and [`Runs::end`] ends a watch left alive whether or not its
//! run has ended.
//!
//! [`Runs::end`] ends a group by its file only where a process that the
//! file names still runs in it. A number alone may be another's by then,
//! so nothing is ended by it, and the place and the number are said.
//!
//! A session's place keeps a directory per run, `.runs/<place, flat>/<n>/`,
//! a fresh `n` for each, named `<place>#<n>` by [`Runs::next_run`]: a run
//! is never cleared into another, so nothing is released between runs,
//! and [`Runs::remove_all`] ends them all and runs the release command
//! once.
//!
//! A request may carry a release command: what removes the things the run
//! handed to another process to keep, which ending its group does not
//! reach. It runs once the run's group has ended, as the run did, in a
//! group of its own held to the run's time limit, before the run's
//! directory is removed; a release that fails is an error, and is run
//! again by the next removal. A release command whose working copy is gone
//! is never started there: [`Runs::release_gone`] runs the one a place's
//! last run stored, once, in the directory it is given, and
//! [`Runs::discard`] and [`Runs::discard_all`] end and remove a place's
//! runs, running no release.
//!
//! What a run's command left running in a session or a group of its own is
//! ended once the run has, before the release command: a release command
//! signals nothing outside itself, so it could end none of it. It is told by
//! a mark that [`Runs::start`] gives each run on macOS, where a process can
//! leave the run that started it ([`left`]).
//!
//! While the command runs, the supervisor reads its processes about once a
//! second, and writes what each check measured, its CPU time and its peak
//! memory, into `result.json` beside how it ended ([`figures`]).
//!
//! A request may name a cgroup: on Linux, under a unit that delegates one
//! to the host process, the supervisor makes the run a cgroup of its own,
//! holding the memory the policy states, which the command joins before
//! its exec. Once the command's group has ended, `result.json` says how
//! the kernel's memory killer ended any of it, and the cgroup is removed
//! with whatever is left in it ([`crate::cgroups`]); a release command is
//! given one of its own the same way.
//!
//! This module names no tool: the runners and executors in `profiles`
//! say what to run, and the place seam's profiles end a place's run
//! through [`Runs::end`] before they remove the place.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use weir_bounded::end_group;
use weir_resident::children::{Call, Direct, DirectChild, Halt};

pub(crate) mod figures;
pub use figures::{Figures, Measured, HIDDEN};
use figures::{Measures, Seen};
pub mod groups;
use groups::{Group, Written};
pub mod left;

use crate::host_process::doors::{Door, Doors};
use crate::host_process::room::Holding;
use crate::programs::LONGEST;

/// What a supervisor runs: `request.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub argv: Vec<String>,
    /// The place.
    pub cwd: PathBuf,
    /// The command's whole environment; nothing of the supervisor's own
    /// reaches it.
    pub env: BTreeMap<String, String>,
    /// The run's time limit, in seconds.
    pub limit: Option<u64>,
    /// How long a group asked to end has before it is killed, in seconds.
    #[serde(default = "default_grace")]
    pub grace: u64,
    /// What the profile that started the run needs to read its result;
    /// the supervisor does not read it.
    #[serde(default)]
    pub meta: serde_json::Value,
    /// The release command, run with the same `cwd` and `env` once the
    /// run has ended, when its place is released.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<Vec<String>>,
    /// A command run beside the run's, with the same `cwd` and `env`, from
    /// before the command starts until a second after its group has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<Vec<String>>,
    /// The variable in which the run's runner names, in the environment of
    /// each process it runs for a check, that check (moon's
    /// `MOON_TARGET`); none for a run of one check, every process of which
    /// counts toward it with no environment read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_variable: Option<String>,
    /// The cgroup of its own that the command runs in, and its release
    /// command in another, on Linux under a unit that delegates one to the
    /// host process ([`crate::cgroups`]); none elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cgroup: Option<crate::cgroups::Held>,
    /// The socket on which the git hook of a sandboxed run's own writes asks
    /// the host process, open while the run or its release command runs
    /// ([`crate::host_process::doors`]); none for any other run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<PathBuf>,
}

/// What the run in `dir` was started with; `None` where its folder holds no
/// request.
pub fn request_of(dir: &Path) -> Result<Option<Request>> {
    let path = dir.join("request.json");
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .with_context(|| format!("reading {}", path.display()))
}

/// The limit of the child call of a run's supervisor, its checks and its
/// watch: a day past the run's own `limit`, in seconds. The run's own limit,
/// which its supervisor keeps on its clock and says in its result, always
/// comes first.
fn within(limit: Option<u64>) -> Duration {
    LONGEST.saturating_add(Duration::from_secs(limit.unwrap_or(0)))
}

/// How long a watch has to write its first line before the run's command
/// starts without it.
const WATCH_READY: Duration = Duration::from_secs(10);

/// How long a watch is given after the run's group has ended, for what is
/// still on its way to it.
const WATCH_AFTER: Duration = Duration::from_secs(1);

fn default_grace() -> u64 {
    10
}

/// How a run ended: `result.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    /// The command's exit code, when it exited.
    pub exit: Option<i32>,
    /// The signal that ended the command, when one did.
    pub signal: Option<i32>,
    /// The run hit its time limit and was ended.
    pub timed_out: bool,
    /// The command could not be started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub started: String,
    pub ended: String,
    /// What its processes measured.
    #[serde(flatten)]
    pub measured: Measured,
    /// How the kernel's memory killer ended processes of the run, read from
    /// its cgroup once its group ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_kill: Option<crate::cgroups::MemoryKill>,
}

impl Ended {
    pub fn passed(&self) -> bool {
        self.exit == Some(0)
            && !self.timed_out
            && self.error.is_none()
            && self.memory_kill.is_none()
    }
}

/// A run, as a step finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunState {
    /// Its supervisor was started and its start is not yet heard: it
    /// reads as going, and its files are read only once it is, so the core
    /// never waits on a start
    /// (`a-residents-core-stays-synchronous-behind-a-tokio-edge`).
    Starting,
    Running,
    Finished(Ended),
    /// The supervisor stopped without a result, its group ended, or the
    /// run's directory is gone.
    Lost,
}

/// The runs of one repository: `<common>/sluice/.runs/`.
#[derive(Clone, Debug)]
pub struct Runs {
    root: PathBuf,
    /// The `sluice` executable that supervises.
    program: PathBuf,
    /// How long a supervisor has to take its run's lock once it is
    /// started.
    start_within: Duration,
    /// What its supervisors, release commands, groups and waits are: the
    /// system's.
    processes: Arc<dyn Processes>,
    /// The child call that each program its runs' places run goes through,
    /// as what builds the profiles gives it.
    programs: crate::programs::Programs,
    /// Whether each run is given a mark of its own, by which what it left
    /// running is found: on macOS. On Linux a run holds what it starts.
    marks: bool,
    /// What the runs of a place left, by the place's name, while rounds end
    /// it in parts ([`Runs::ended_within`]). It is this process's alone: one
    /// that starts anew asks again, with a grace of its own.
    ending: Arc<Mutex<BTreeMap<String, left::Ending>>>,
}

/// The releases of sessions' places that are under way in this process, each
/// by its runs' directory, with what ends its release command.
#[derive(Debug, Default)]
pub(crate) struct Releases(Mutex<BTreeMap<PathBuf, Halt>>);

impl Releases {
    /// The release of the place whose runs are in `dir` begins. A place has one
    /// at a time.
    fn begin(self: &Arc<Self>, dir: &Path) -> Releasing {
        let halt = Halt::default();
        self.held().insert(dir.into(), halt.clone());
        Releasing {
            of: self.clone(),
            dir: dir.into(),
            halt,
        }
    }

    /// End the release command of the place whose runs are in `dir`: whether a
    /// release of it is under way here.
    fn halt(&self, dir: &Path) -> bool {
        let held = self.held();
        let under_way = held.get(dir);
        if let Some(halt) = under_way {
            halt.halt();
        }
        under_way.is_some()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<PathBuf, Halt>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A release under way, which [`Releases`] names until it is dropped.
struct Releasing {
    of: Arc<Releases>,
    dir: PathBuf,
    halt: Halt,
}

impl Drop for Releasing {
    fn drop(&mut self) {
        self.of.held().remove(&self.dir);
    }
}

/// What sluice does to processes and to time: [`Runs`] starts a run's
/// supervisor, runs a release command, ends a process group, and waits
/// between two looks at a run's lock. The system's own is [`System`]. A
/// unit test gives a fake, so the decisions that run a process are proven
/// with no process started. A command run to its end goes through the
/// skeleton's child call, [`crate::programs::Programs`].
pub trait Processes: Send + Sync {
    /// End the process group `pgid`, no child of this process: it is asked
    /// to end, given `grace`, then killed.
    fn end_group(&self, pgid: i32, grace: Duration);
    /// Whether any process has the group `pgid`.
    fn is_there(&self, pgid: i32) -> bool;
    /// When the process `pid` started, in seconds since the epoch, where it
    /// runs.
    fn started(&self, pid: i32) -> Option<u64>;
    /// The group of the process `pid`, where it runs.
    fn group_of(&self, pid: i32) -> Option<i32>;
    /// This boot of the machine; `None` where it cannot be read.
    fn boot(&self) -> Option<String>;
    /// Whether the process `pid` is a host process of sluice's
    /// ([`groups::is_host`]).
    fn is_host(&self, pid: i32) -> bool;
    /// The parent of the process `pid`, where it runs.
    fn parent(&self, pid: i32) -> Option<i32>;
    /// Each process, this one aside, whose environment holds one of `words`,
    /// each a variable and its value. Only what `known` tells nothing of is
    /// read.
    fn marked(&self, words: &BTreeSet<String>, known: &mut left::Known) -> Vec<left::Running>;
    /// Each process that runs in the group `pgid`, this one aside.
    fn in_group(&self, pgid: i32) -> Vec<left::Running>;
    /// Each process that descends from one of `pids`, this one aside, but for
    /// a host process of sluice's and what descends from it.
    fn descended(&self, pids: &BTreeSet<i32>) -> Vec<left::Running>;
    /// Each process whose working folder is `folder` or lies in it
    /// ([`left::standing_in`]).
    fn standing_in(&self, folder: &Path) -> Vec<left::Running>;
    /// Send `signal` to `process`, where the one that was found still has
    /// its pid; the system's refusal, where it refuses it.
    fn signal(&self, process: &left::Running, signal: nix::sys::signal::Signal) -> nix::Result<()>;
    /// Now, on the clock the waits of this module are timed by.
    fn now(&self) -> Instant;
    /// Wait `pause` before the next look.
    fn pause(&self, pause: Duration);
}

impl std::fmt::Debug for dyn Processes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Processes")
    }
}

/// How long a run's supervisor has between `SIGTERM` and `SIGKILL`, to
/// end its checks with their own grace and let its run go.
pub const STOP_GRACE: Duration = Duration::from_secs(15);

/// What starts a run's supervisor: the core never blocks on a start in
/// `sluice host` (`a-residents-core-stays-synchronous-behind-a-tokio-edge`),
/// whose edge starts it and tells the run's scheduler how it went; a pool's
/// job starts it through its `Direct` and waits until it holds the run. A
/// unit test gives a fake.
pub trait Supervisors: Send + Sync {
    /// Start `call`, the supervisor of the run `name` in `dir`, which has
    /// `within` to hold the run, on the clock of `processes`. Fails where
    /// the start fails, or, where it waits, where the supervisor ends first
    /// or never holds the run, in the words a run's start gives. `holding`
    /// is the run's room, which it owns from here: let go once the
    /// supervisor holds the run, and given back where the start ended
    /// without one, however it ended
    /// (`the-hosts-bound-is-one-count-that-sluice-host-keeps@4502b07d8c28`).
    fn start(
        &self,
        name: &str,
        dir: &Path,
        call: Call,
        within: Duration,
        processes: &dyn Processes,
        holding: Holding,
    ) -> Result<()>;
    /// Whether the supervisor of the run in `dir` is still starting: its
    /// start not yet heard.
    fn starting(&self, dir: &Path) -> bool;
    /// End the supervisor of the run in `dir` where this still holds it,
    /// its whole group with it.
    fn end(&self, dir: &Path);
    /// The run in `dir` ended by itself: its supervisor, where this still
    /// holds it, is let go once it exits, and its record with it.
    fn ended(&self, dir: &Path);
    /// Where the door of a sandboxed run in `dir` lies
    /// ([`crate::host_process::doors`]); `None` where no host process starts
    /// the run, so none opens one.
    fn door(&self, _: &Path) -> Option<PathBuf> {
        None
    }
    /// The door that the run in `dir` was started with, opened for as long
    /// as what is given back is held: its release command's.
    fn opened(&self, _: &Path) -> Option<Door> {
        None
    }
}

/// The words of a supervisor that ended before it held its run.
fn ended_first(name: &str, status: ExitStatus) -> String {
    format!("the supervisor of {name} exited at once: {status}")
}

/// The words of a supervisor that never held its run.
fn never_held(name: &str) -> String {
    format!("the supervisor of {name} did not start")
}

/// The run in `dir` ended, where nothing wrote its end, with `words`: the
/// start of its supervisor failed.
fn unstarted(dir: &Path, words: &str) -> Result<()> {
    if read_ended(dir)?.is_some() {
        return Ok(());
    }
    let at = now();
    let ended = Ended {
        exit: None,
        signal: None,
        timed_out: false,
        error: Some(words.to_string()),
        started: at.clone(),
        ended: at,
        measured: Measured::default(),
        memory_kill: None,
    };
    write_atomic(&dir.join("result.json"), &serde_json::to_vec(&ended)?)
}

/// The supervisors of a process with no runtime, a pool's job among them:
/// each started through a `Direct` on its state folder, waited on until it
/// holds its run, and held until the run ends (no start that outlives its
/// call otherwise; the pool's job hands no supervisor to the system's first
/// process).
pub struct DirectSupervisors {
    /// The state folder of the `Direct` that starts each supervisor, made
    /// at the start where it is not, so a process that starts none makes
    /// nothing there.
    state: PathBuf,
    held: std::sync::Mutex<BTreeMap<PathBuf, DirectChild>>,
}

impl DirectSupervisors {
    /// The supervisors started through a `Direct` on `state`.
    pub fn new(state: impl Into<PathBuf>) -> DirectSupervisors {
        DirectSupervisors {
            state: state.into(),
            held: std::sync::Mutex::default(),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<PathBuf, DirectChild>> {
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Supervisors for DirectSupervisors {
    /// Starts the supervisor and looks until it holds the run, or has
    /// ended it: the run is under way once its supervisor holds the lock,
    /// so no later read takes a supervisor still starting for a lost one.
    /// One that ends first fails the start, as one that never holds the
    /// run does once `within` passes on the clock of `processes`, ended.
    /// The run's room is let go once the wait has succeeded, and given back
    /// where it fails.
    fn start(
        &self,
        name: &str,
        dir: &Path,
        call: Call,
        within: Duration,
        processes: &dyn Processes,
        holding: Holding,
    ) -> Result<()> {
        let mut child = direct_on(&self.state)?.start(call.with_grace(STOP_GRACE))?;
        let until = processes.now() + within;
        loop {
            if supervised(dir)? || read_ended(dir)?.is_some() {
                self.held().insert(dir.to_path_buf(), child);
                holding.started();
                return Ok(());
            }
            if let Some(status) = child.try_wait()? {
                // A run whose command could not start ends between the
                // read above and this one: its supervisor wrote the end
                // and exited, which is the run's end, not a lost start.
                if read_ended(dir)?.is_some() {
                    holding.started();
                    return Ok(());
                }
                bail!(ended_first(name, status.status));
            }
            if processes.now() >= until {
                let _ = child.end();
                bail!(never_held(name));
            }
            processes.pause(Duration::from_millis(10));
        }
    }

    fn starting(&self, _: &Path) -> bool {
        false
    }

    fn end(&self, dir: &Path) {
        let child = self.held().remove(dir);
        if let Some(mut child) = child {
            let _ = child.end();
        }
    }

    /// A pool's job reads its run's end, then exits with no drop: the
    /// supervisor that wrote it is waited for here, so its record goes.
    fn ended(&self, dir: &Path) {
        let child = self.held().remove(dir);
        if let Some(mut child) = child {
            let _ = child.wait(&weir_bounded::Halt::default());
        }
    }
}

/// The word a run's supervisor says on its standard output once it holds
/// its run, which the edge of `sluice host` reads.
pub const HELD: &str = "held";

/// A supervisor that the edge started, as the edge hears of it: its word
/// that it holds its run, its end, and its end asked. Its form for `sluice
/// host` is a child of the host's children. A unit test gives a fake, so
/// what the edge decides is proven with no process started.
pub trait Started: Send + 'static {
    /// Whether it said that it holds its run: false where its output ended
    /// first.
    fn held(&mut self) -> impl std::future::Future<Output = bool> + Send;
    /// Its end.
    fn ended(
        &mut self,
    ) -> impl std::future::Future<Output = std::io::Result<weir_resident::children::Exit>> + Send;
    /// Ends it with its grace, and gives its end.
    fn end(
        &mut self,
    ) -> impl std::future::Future<Output = std::io::Result<weir_resident::children::Exit>> + Send;
}

/// What the edge starts each supervisor through, and whether the host
/// stops.
pub trait Starts: Send + Sync + 'static {
    /// A supervisor it started.
    type Child: Started;
    /// Starts `call`.
    fn start(
        &self,
        call: Call,
    ) -> impl std::future::Future<Output = std::io::Result<Self::Child>> + Send;
    /// Whether the host stops: a start that fails then, or a supervisor
    /// that the stop ended, is no failed start.
    fn stopping(&self) -> bool;
}

/// The supervisors of `sluice host`: each a child of the host's children,
/// as the host's own, with its owner's variable, its output read for its
/// word. The host's stop is `stopping`'s cancel.
pub struct HostChildren {
    children: weir_resident::children::Children,
    stopping: tokio_util::sync::CancellationToken,
}

impl HostChildren {
    /// The supervisors started through `children`, whose owner's stop is
    /// `stopping`.
    pub fn new(
        children: weir_resident::children::Children,
        stopping: tokio_util::sync::CancellationToken,
    ) -> HostChildren {
        HostChildren { children, stopping }
    }
}

/// A supervisor that the host's children hold, its output read once for
/// its word.
pub struct HostChild {
    child: weir_resident::children::Child,
    out: Option<tokio::io::BufReader<tokio::process::ChildStdout>>,
}

impl Starts for HostChildren {
    type Child = HostChild;

    async fn start(&self, mut call: Call) -> std::io::Result<HostChild> {
        let (var, owner) = self.children.owner();
        call.command_mut().env(var, owner).stdout(Stdio::piped());
        let mut child = self.children.start(call).await?;
        let out = child.stdout().map(tokio::io::BufReader::new);
        Ok(HostChild { child, out })
    }

    fn stopping(&self) -> bool {
        self.stopping.is_cancelled()
    }
}

impl Started for HostChild {
    /// Its first line, then its output let go: it says nothing more there.
    async fn held(&mut self) -> bool {
        use tokio::io::AsyncBufReadExt as _;
        let Some(out) = self.out.as_mut() else {
            return false;
        };
        let mut line = String::new();
        let said = matches!(out.read_line(&mut line).await, Ok(n) if n > 0);
        self.out = None;
        said && line.trim_end() == HELD
    }

    async fn ended(&mut self) -> std::io::Result<weir_resident::children::Exit> {
        self.child.wait().await
    }

    async fn end(&mut self) -> std::io::Result<weir_resident::children::Exit> {
        self.child.end().await
    }
}

/// How the start of a supervisor went, as the edge heard it.
enum Heard<C> {
    /// It holds its run: the edge holds it for its whole run.
    Held(C),
    /// Its run ended before its word was read: it wrote the run's end.
    Ran,
    /// It failed to start, ended first, or never held its run, with the
    /// words of the run's end.
    Failed(String),
    /// The host's stop ended it, or refused its start: the run has no
    /// result, as one that the stop ended has none
    /// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
    Stopped,
    /// Its end was asked while it started: ended with its grace, and the
    /// run's end is its asker's. So too one that a hand-over ended, or did
    /// not start: its run has no result, and starts again under the next
    /// host process.
    Ended,
}

/// Whether the run in `dir` was taken by its supervisor: held by it, or
/// ended already, its end written.
fn taken(dir: &Path) -> bool {
    supervised(dir).unwrap_or(false) || read_ended(dir).ok().flatten().is_some()
}

/// The start of the supervisor `call` of the run `name` in `dir`, which
/// has `within` to hold its run, through `starts`, its end asked by `end`,
/// which `leaving`, the host's hand-over past its time, cancels too: that
/// starts none, and lets be one that holds its run though its word is not
/// yet read.
async fn hear<S: Starts>(
    starts: &S,
    call: Call,
    name: &str,
    dir: &Path,
    within: Duration,
    end: &tokio_util::sync::CancellationToken,
    leaving: &tokio_util::sync::CancellationToken,
) -> Heard<S::Child> {
    let started = tokio::select! {
        biased;
        () = leaving.cancelled() => return Heard::Ended,
        started = starts.start(call) => started,
    };
    let mut child = match started {
        Ok(child) => child,
        Err(_) if starts.stopping() => return Heard::Stopped,
        Err(e) => return Heard::Failed(format!("starting {name}'s supervisor: {e}")),
    };
    let said = tokio::select! {
        biased;
        () = end.cancelled() => None,
        said = child.held() => Some(said),
        () = tokio::time::sleep(within) => {
            // A supervisor whose word did not come, though it holds its
            // run, is let be.
            if taken(dir) {
                return Heard::Held(child);
            }
            let _ = child.end().await;
            return Heard::Failed(never_held(name));
        }
    };
    match said {
        None => {
            if leaving.is_cancelled() && taken(dir) {
                return Heard::Held(child);
            }
            let _ = child.end().await;
            Heard::Ended
        }
        Some(true) => Heard::Held(child),
        Some(false) => {
            // Its output ended before its word: it has ended, or ends now.
            let exit = tokio::select! {
                biased;
                () = end.cancelled() => {
                    let _ = child.end().await;
                    return Heard::Ended;
                }
                exit = child.ended() => exit,
            };
            if read_ended(dir).ok().flatten().is_some() {
                return Heard::Ran;
            }
            match exit {
                Ok(exit) if exit.stopped.is_some() || starts.stopping() => Heard::Stopped,
                Ok(exit) => Heard::Failed(ended_first(name, exit.status)),
                Err(_) if starts.stopping() => Heard::Stopped,
                Err(e) => Heard::Failed(format!("the supervisor of {name}: {e}")),
            }
        }
    }
}

/// A supervisor that the edge holds while it starts: its end asked, and
/// its task.
struct Starting {
    end: tokio_util::sync::CancellationToken,
    task: tokio::task::JoinHandle<()>,
}

/// The supervisors of `sluice host`: the core gives each call to the edge
/// and returns at once. A task of the host's `runs` scope starts it through
/// `starts`, with the grace [`STOP_GRACE`], and hears its start once it
/// says that it holds its run. The task owns the run's room meanwhile: it
/// lets it go once the supervisor holds the run, and gives it back where
/// the start ended without one. Then it tells the run's scheduler how the
/// start went, and holds the supervisor for its whole run. A run whose
/// supervisor failed to start ends with the words of its start; one whose
/// supervisor the host's stop ended has no result. A sandboxed run's door is
/// open from before its supervisor starts until the task ends.
pub struct EdgeSupervisors<S: Starts = HostChildren> {
    starts: Arc<S>,
    runs: weir_resident::tasks::Tasks,
    told: Arc<dyn Fn(&Path, std::result::Result<(), String>) + Send + Sync>,
    starting: Arc<std::sync::Mutex<BTreeMap<PathBuf, Starting>>>,
    /// Each start not yet heard to its end, its room let go or given back
    /// and its outcome told; closed from the first, so a wait on it ends
    /// once there is none.
    hearing: tokio_util::task::TaskTracker,
    /// Cancelled where the host process leaves its image: each start's own
    /// end is a child of it.
    leaving: std::sync::Mutex<tokio_util::sync::CancellationToken>,
    runtime: tokio::runtime::Handle,
    /// The host process's doors, one for each sandboxed run.
    doors: Option<Arc<Doors>>,
}

impl<S: Starts> EdgeSupervisors<S> {
    /// The supervisors started through `starts` as tasks of `runs`, on the
    /// runtime this is made on, each start's outcome told through `told`,
    /// by the run's folder.
    pub fn new(
        starts: S,
        runs: weir_resident::tasks::Tasks,
        told: Arc<dyn Fn(&Path, std::result::Result<(), String>) + Send + Sync>,
    ) -> EdgeSupervisors<S> {
        let hearing = tokio_util::task::TaskTracker::new();
        hearing.close();
        EdgeSupervisors {
            starts: Arc::new(starts),
            runs,
            told,
            starting: Arc::default(),
            hearing,
            leaving: std::sync::Mutex::default(),
            runtime: tokio::runtime::Handle::current(),
            doors: None,
        }
    }

    /// The same supervisors, each sandboxed run given a door of `doors`.
    pub fn with_doors(mut self, doors: Arc<Doors>) -> EdgeSupervisors<S> {
        self.doors = Some(doors);
        self
    }

    fn leaving(&self) -> std::sync::MutexGuard<'_, tokio_util::sync::CancellationToken> {
        self.leaving
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Before the host process replaces its image: once `finishing`, the
    /// end of what may start a run, is done, waits until no supervisor is
    /// still starting, both within `within`. At that time each still
    /// starting is ended with its grace, its run left with no result and
    /// its room given back, and none is started from here, so none lives on
    /// that the next image would not count: the hold of a starting run's
    /// room does not outlive the image.
    pub async fn leave(&self, finishing: impl std::future::Future<Output = ()>, within: Duration) {
        let _ = tokio::time::timeout(within, async {
            finishing.await;
            self.hearing.wait().await;
        })
        .await;
        self.leaving().cancel();
        self.hearing.wait().await;
    }

    /// The host process goes on in its image: supervisors start again.
    pub fn stay(&self) {
        *self.leaving() = tokio_util::sync::CancellationToken::new();
    }
}

/// The table of what is held, though a thread panicked holding it.
fn locked_table<T>(
    m: &std::sync::Mutex<BTreeMap<PathBuf, T>>,
) -> std::sync::MutexGuard<'_, BTreeMap<PathBuf, T>> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<S: Starts> Supervisors for EdgeSupervisors<S> {
    /// Returns at once: the edge's task times the start on tokio's clock.
    fn start(
        &self,
        name: &str,
        dir: &Path,
        call: Call,
        within: Duration,
        _: &dyn Processes,
        holding: Holding,
    ) -> Result<()> {
        let call = call.with_grace(STOP_GRACE);
        let (starts, told, starting) = (
            self.starts.clone(),
            self.told.clone(),
            self.starting.clone(),
        );
        let (name, folder) = (name.to_string(), dir.to_path_buf());
        let door = self.opened(dir);
        // Heard under the lock a hand-over cancels under, so it waits for
        // this start, or this start finds it cancelled.
        let (leaving, hearing) = {
            let leaving = self.leaving();
            (leaving.clone(), self.hearing.token())
        };
        let end = leaving.child_token();
        let ending = end.clone();
        // The table holds the run as starting from before its task runs.
        let mut table = locked_table(&self.starting);
        let task = self.runs.spawn(move |_| async move {
            let _door = door;
            let heard = hear(&*starts, call, &name, &folder, within, &ending, &leaving).await;
            // Its end is written while it still reads as starting, so no one
            // finds it with neither.
            if let Heard::Failed(words) = &heard {
                let _ = unstarted(&folder, words);
            }
            locked_table(&starting).remove(&folder);
            // The run's room, let go or given back before its scheduler is
            // told, so the pass it makes finds it.
            match &heard {
                Heard::Held(_) => holding.heard(&folder),
                Heard::Ran | Heard::Failed(_) | Heard::Stopped | Heard::Ended => drop(holding),
            }
            match heard {
                Heard::Held(mut child) => {
                    told(&folder, Ok(()));
                    drop(hearing);
                    // Held for its whole run: its end ends the supervisor.
                    let _ = child.ended().await;
                }
                Heard::Ran => told(&folder, Ok(())),
                Heard::Failed(words) => told(&folder, Err(words)),
                Heard::Stopped | Heard::Ended => {}
            }
        });
        table.insert(dir.to_path_buf(), Starting { end, task });
        Ok(())
    }

    fn starting(&self, dir: &Path) -> bool {
        locked_table(&self.starting).contains_key(dir)
    }

    /// A supervisor that does not yet hold its run is ended with its
    /// grace, and this returns once it has ended. One that holds its run
    /// is its run's: [`Runs::end`] ends the run's checks, and the
    /// supervisor writes the run's end.
    fn end(&self, dir: &Path) {
        let Some(Starting { end, task }) = locked_table(&self.starting).remove(dir) else {
            return;
        };
        end.cancel();
        let _ = self.runtime.block_on(task);
    }

    /// The edge's task holds a supervisor until it ends, and the host's
    /// children let its record go.
    fn ended(&self, _: &Path) {}

    fn door(&self, dir: &Path) -> Option<PathBuf> {
        self.doors.as_ref().map(|doors| doors.at(dir))
    }

    fn opened(&self, dir: &Path) -> Option<Door> {
        self.doors.as_ref()?.opened(dir)
    }
}

/// The system's processes and clock.
pub(crate) struct System;

impl Processes for System {
    fn end_group(&self, pgid: i32, grace: Duration) {
        end_group(pgid, grace, &mut || false);
    }

    fn is_there(&self, pgid: i32) -> bool {
        groups::is_there(pgid)
    }

    fn started(&self, pid: i32) -> Option<u64> {
        crate::protect::started(pid)
    }

    fn group_of(&self, pid: i32) -> Option<i32> {
        groups::group_of(pid)
    }

    fn boot(&self) -> Option<String> {
        crate::host_process::drain::boot()
    }

    fn is_host(&self, pid: i32) -> bool {
        groups::is_host(pid)
    }

    fn parent(&self, pid: i32) -> Option<i32> {
        crate::protect::parent(pid)
    }

    fn marked(&self, words: &BTreeSet<String>, known: &mut left::Known) -> Vec<left::Running> {
        left::marked(words, known)
    }

    fn in_group(&self, pgid: i32) -> Vec<left::Running> {
        left::in_group(pgid)
    }

    fn descended(&self, pids: &BTreeSet<i32>) -> Vec<left::Running> {
        left::descended(pids)
    }

    fn standing_in(&self, folder: &Path) -> Vec<left::Running> {
        // The system gives each working folder resolved.
        let folder = std::fs::canonicalize(folder);
        folder.map_or_else(|_| Vec::new(), |folder| left::standing_in(&folder, None))
    }

    fn signal(&self, process: &left::Running, signal: nix::sys::signal::Signal) -> nix::Result<()> {
        left::signal(process, signal)
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn pause(&self, pause: Duration) {
        std::thread::sleep(pause);
    }
}

impl Runs {
    /// The runs of the repository whose common directory is `common`,
    /// supervised by `program`, each program of their places run through
    /// `programs`.
    pub fn new(common: &Path, program: PathBuf, programs: crate::programs::Programs) -> Self {
        Runs {
            root: common.join("sluice").join(".runs"),
            program,
            // Long, because a loaded host may hold a program for many
            // seconds before it runs a line of it.
            start_within: Duration::from_secs(60),
            processes: Arc::new(System),
            programs,
            marks: cfg!(target_os = "macos"),
            ending: Arc::default(),
        }
    }

    /// The child call that each program of its runs' places goes through:
    /// the check seam's commands, and a release's toolchain.
    pub(crate) fn programs(&self) -> &crate::programs::Programs {
        &self.programs
    }

    /// The same runs, their supervisors, release commands, groups and
    /// waits those of `processes`: a unit test's fake. They are given no
    /// mark on any system, but by [`Runs::marking`].
    #[cfg(test)]
    pub(crate) fn with_processes(mut self, processes: Arc<dyn Processes>) -> Self {
        self.processes = processes;
        self.marks = false;
        self
    }

    /// The same runs, each given a mark of its own, as on macOS.
    #[cfg(test)]
    pub(crate) fn marking(mut self) -> Self {
        self.marks = true;
        self
    }

    /// The run directory of the place `name`, or of the session run
    /// `name` names.
    pub fn dir(&self, name: &str) -> PathBuf {
        match session_run(name) {
            Some((place, n)) => self.root.join(flat_name(place)).join(n.to_string()),
            None => self.root.join(flat_name(name)),
        }
    }

    /// A new run of the session's place `place`: its name, `<place>#<n>`,
    /// with a fresh `n` whose directory this call made.
    pub fn next_run(&self, place: &str) -> Result<String> {
        assert!(is_session(place), "{place} is no session's place");
        let parent = self.root.join(flat_name(place));
        std::fs::create_dir_all(&parent)
            .with_context(|| format!("creating {}", parent.display()))?;
        let mut n = numbered(&parent)?.last().map_or(1, |(n, _)| n + 1);
        loop {
            match std::fs::create_dir(parent.join(n.to_string())) {
                Ok(()) => return Ok(format!("{place}#{n}")),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
                Err(e) => {
                    return Err(e)
                        .with_context(|| format!("creating a run in {}", parent.display()))
                }
            }
        }
    }

    /// End every run of the session's place `place`, run the release
    /// command once, from its last run's request, and remove them all.
    /// Nothing when it has none.
    pub fn remove_all(&self, place: &str) -> Result<()> {
        self.remove_all_with(place, ReleaseWith::LastRun)
    }

    /// Where a session's place's release command, built fresh, keeps what
    /// its toolchain and executor write, and its output.
    pub fn release_dir(&self, place: &str) -> PathBuf {
        self.root.join(flat_name(place)).join("release")
    }

    /// End every run of the session's place `place` and what their commands
    /// left running, run the release command once as `with` says, and remove
    /// them all. One that cannot be ended is an error, and runs no command. Its
    /// failure can be accepted meanwhile ([`Runs::accept_release`]).
    pub fn remove_all_with(&self, place: &str, with: ReleaseWith) -> Result<()> {
        assert!(is_session(place), "{place} is no session's place");
        let parent = self.root.join(flat_name(place));
        let under_way = self.programs.releases().begin(&parent);
        let runs = self.end_all(place)?;
        // What an agent's commands left running, before its release command.
        let marked = self.end_left(place, runs.iter().map(|(_, dir)| dir.as_path()))?;
        match with {
            ReleaseWith::LastRun => {
                if let Some((_, last)) = runs
                    .iter()
                    .rev()
                    .find(|(_, d)| d.join("request.json").exists())
                {
                    self.release_in(last, None, &under_way.halt)?;
                }
            }
            ReleaseWith::Fresh(None) => {}
            ReleaseWith::Fresh(Some(mut request)) => {
                // Its refusal says what had ended before it ran.
                if let Some(mark) = marked {
                    mark.give(&mut request.env);
                }
                let dir = self.release_dir(place);
                std::fs::create_dir_all(&dir)
                    .with_context(|| format!("creating {}", dir.display()))?;
                write_atomic(&dir.join("request.json"), &serde_json::to_vec(&request)?)?;
                self.release_in(&dir, None, &under_way.halt)?;
            }
        }
        remove_dir(&parent)
    }

    /// Accept the failure of the release of the session's place `place` that
    /// [`Runs::remove_all_with`] has under way in this process: its release
    /// command is asked to end and killed after its grace, or, where it has not
    /// begun, does not run, and that release fails with a
    /// [`sluice_seams::ReleaseAccepted`]. Whether one is under way here. It
    /// waits for nothing.
    pub fn accept_release(&self, place: &str) -> bool {
        let dir = self.root.join(flat_name(place));
        self.programs.releases().halt(&dir)
    }

    /// End every run of the session's place `place` and remove them all,
    /// running no release command.
    pub fn discard_all(&self, place: &str) -> Result<()> {
        assert!(is_session(place), "{place} is no session's place");
        self.end_all_freeing(place)?;
        remove_dir(&self.root.join(flat_name(place)))
    }

    /// End every run of the session's place `place` and wait for their
    /// supervisors to let go; the runs, numbered.
    fn end_all(&self, place: &str) -> Result<Vec<(u64, PathBuf)>> {
        let runs = numbered(&self.root.join(flat_name(place)))?;
        for (n, _) in &runs {
            self.end(&format!("{place}#{n}"))?;
        }
        let until = self.processes.now() + Duration::from_secs(30);
        for (_, dir) in &runs {
            self.let_go(dir, until)?;
        }
        Ok(runs)
    }

    /// [`Runs::end_all`] of a place that is freed whatever still runs: what
    /// the commands of its runs left ends too, and what of it sluice cannot
    /// end is said, as [`Runs::end_freeing`] says it.
    fn end_all_freeing(&self, place: &str) -> Result<Vec<(u64, PathBuf)>> {
        let runs = self.end_all(place)?;
        self.end_left_freeing(place, runs.iter().map(|(_, dir)| dir.as_path()));
        Ok(runs)
    }

    /// Wait until no supervisor holds the run in `dir`, refusing once
    /// `until` has passed.
    fn let_go(&self, dir: &Path, until: Instant) -> Result<()> {
        while self.supervised(dir)? {
            if self.processes.now() >= until {
                bail!(
                    "the supervisor of {} still holds it 30 s after its run ended",
                    dir.display()
                );
            }
            self.processes.pause(Duration::from_millis(20));
        }
        Ok(())
    }

    /// Start `request` in a new run directory for the place `name`, under
    /// a supervisor: the request written, the supervisor's call given to
    /// the supervisors that the runs' programs carry, and returned. In
    /// `sluice host`, the edge starts it, a child of the host process in a
    /// process group of its own, which ends with its owner
    /// (`workers-end-with-their-owner@292e869158d6`), and the run reads as
    /// starting until its start is heard. A pool's job starts it through
    /// its `Direct`, and never in a session of its own
    /// (`nothing-detached@f807c7f5fcea`). `holding` is the run's room, which
    /// goes with the start: let go once its supervisor holds the run, and
    /// given back where the start fails here or ends without one.
    pub fn start(&self, name: &str, request: &Request, holding: Holding) -> Result<()> {
        let dir = self.dir(name);
        if session_run(name).is_none() && dir.join("request.json").exists() {
            self.clear(name)?;
        }
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let mut request = request.clone();
        // A mark of its own, by which its place's release finds what it left
        // running. A preview's has the preview's.
        if self.marks && left::Mark::of(&request.env).is_none() {
            left::Mark::new().give(&mut request.env);
        }
        write_atomic(&dir.join("request.json"), &serde_json::to_vec(&request)?)?;
        let mut cmd = self.programs.command(&self.program);
        cmd.arg("supervise")
            .arg(&dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        self.programs
            .supervisors()
            .start(
                name,
                &dir,
                Call::new("supervisor", cmd, within(request.limit)),
                self.start_within,
                &*self.processes,
                holding,
            )
            .with_context(|| format!("starting {} supervise", self.program.display()))
    }

    /// A new run directory for the place `name`, for what its profile
    /// writes before the run starts (its toolchain, an executor's
    /// profile); any earlier run of that place is ended and removed.
    pub fn prepare(&self, name: &str) -> Result<PathBuf> {
        // A session run's directory is its own: there is none before it.
        if session_run(name).is_none() {
            self.clear(name)?;
        }
        let dir = self.dir(name);
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        Ok(dir)
    }

    /// End and remove an earlier run of the place `name`, refusing one a
    /// supervisor still holds.
    fn clear(&self, name: &str) -> Result<()> {
        let dir = self.dir(name);
        if !dir.exists() {
            return Ok(());
        }
        if self.supervised(&dir)? {
            bail!("place {name} already has a run in progress");
        }
        self.end_whole(name)?;
        self.release(&dir)?;
        std::fs::remove_dir_all(&dir)
            .with_context(|| format!("removing the old run {}", dir.display()))
    }

    /// The run of the place `name`. One whose directory holds no request,
    /// its place released or the directory gone, stopped before it
    /// reported: it is lost, as one whose supervisor stopped is, and no one
    /// reading it fails for it. [`Runs::start`] writes the request first,
    /// so a run started reads as going until it ends.
    /// A run is finished only once its supervisor has let go of it, its
    /// group ended and `result.json` written last: while a supervisor holds
    /// it, it goes, whatever its directory holds, so no report of it is
    /// read before its end.
    pub fn state(&self, name: &str) -> Result<RunState> {
        let dir = self.dir(name);
        if !dir.join("request.json").exists() {
            return Ok(RunState::Lost);
        }
        // A start not yet heard: the run's files are read once it is.
        if under_way(&**self.programs.supervisors(), &dir)? {
            return Ok(match self.supervised(&dir)? {
                true => RunState::Running,
                false => RunState::Starting,
            });
        }
        if let Some(ended) = read_ended(&dir)? {
            self.programs.supervisors().ended(&dir);
            return Ok(RunState::Finished(ended));
        }
        self.end(name)?;
        Ok(RunState::Lost)
    }

    /// Whether a run was started for the place `name`, and its own start,
    /// read from the supervisor's own files and running nothing: `None`
    /// where none was, its directory holding no request. The start is the
    /// one the supervisor noted as it started the command, or its result's,
    /// or when its output first grew; for a run whose supervisor never
    /// noted one, when its request was written.
    pub fn found(&self, name: &str) -> Result<Option<String>> {
        let dir = self.dir(name);
        let request = dir.join("request.json");
        let written = match std::fs::metadata(&request) {
            Ok(m) => m.modified().ok(),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("reading {}", request.display())),
        };
        match std::fs::read_to_string(dir.join("started")) {
            Ok(at) if !at.trim().is_empty() => return Ok(Some(at.trim().to_string())),
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
        }
        if let Some(ended) = read_ended(&dir)? {
            return Ok(Some(ended.started));
        }
        if let Some((_, at)) = self.times(name)?.into_iter().next() {
            return Ok(Some(at));
        }
        Ok(Some(
            written
                .map(chrono::DateTime::<chrono::Utc>::from)
                .unwrap_or_else(chrono::Utc::now)
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        ))
    }

    /// When the output of the run of the place `name` grew, as its length
    /// then and the time, oldest first; none for a run whose supervisor
    /// noted none.
    pub fn times(&self, name: &str) -> Result<Vec<(u64, String)>> {
        let path = self.dir(name).join(TIMES);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        Ok(text
            .lines()
            .filter_map(|l| {
                let (len, at) = l.split_once(' ')?;
                Some((len.parse().ok()?, at.to_string()))
            })
            .collect())
    }

    /// What the run of the place `name` was asked to do.
    pub fn request(&self, name: &str) -> Result<Request> {
        let path = self.dir(name).join("request.json");
        let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// End the run of the place `name`, if one is left: its group, when
    /// no result says it was ended already, and its watch, whose group is
    /// ended wherever it is alive, whether or not the run has ended, so
    /// nothing of a lost supervisor outlives its place. A group is ended
    /// only where it is still the one its file names
    /// ([`Group::still_stands`]). Nothing when there is no run.
    pub fn end(&self, name: &str) -> Result<()> {
        let dir = self.dir(name);
        // A supervisor still held, as one still starting, ends with its
        // whole group.
        self.programs.supervisors().end(&dir);
        let grace = || self.request(name).map(|r| r.grace).unwrap_or(10);
        if read_ended(&dir)?.is_none() {
            self.end_named(name, &dir.join("pgid"), grace)?;
        }
        self.end_named(name, &dir.join("watch.pgid"), grace)
    }

    /// End the group that the file at `path`, of the run of the place
    /// `name`, names, where it is still that group. Where a group has the
    /// number and nothing tells that it is, it is left, and said.
    fn end_named(&self, name: &str, path: &Path, grace: impl Fn() -> u64) -> Result<()> {
        let Some(group) = Group::read(path)? else {
            return Ok(());
        };
        if !self.processes.is_there(group.id) {
            return Ok(());
        }
        if group.still_stands(&*self.processes) {
            self.processes
                .end_group(group.id, Duration::from_secs(grace()));
        } else {
            crate::telemetry::say(&format!(
                "sluice: the place {name}: process group {} runs, and nothing tells that it is \
                 the one that {} names, so it is not ended",
                group.id,
                path.display()
            ));
        }
        Ok(())
    }

    /// End the run of the place `name` and remove its directory, once its
    /// supervisor has let go of it: ending the group is what makes the
    /// supervisor write the result there, and a removal racing that write
    /// fails.
    pub fn remove(&self, name: &str) -> Result<()> {
        self.remove_ran(name).map(|_| ())
    }

    /// [`Runs::remove`], and whether a release command ran. That of a whole
    /// session's place reads as run.
    pub fn remove_ran(&self, name: &str) -> Result<bool> {
        if is_session(name) && session_run(name).is_none() {
            return self.remove_all(name).map(|()| true);
        }
        let dir = self.end_whole(name)?;
        let ran = self.release_in(&dir, None, &Halt::default())?;
        self.say_standing(name, &dir);
        remove_dir(&dir)?;
        Ok(ran)
    }

    /// Say each process that still has the checkout of the place `name`, whose
    /// run is in `dir`, as its working folder, once the release ended what
    /// the run started: the checkout goes from under it, and nothing tells
    /// that the run started it. On macOS alone; on Linux what a run started
    /// ended with it.
    fn say_standing(&self, name: &str, dir: &Path) {
        if !self.marks {
            return;
        }
        let Ok(Some(request)) = request_of(dir) else {
            return;
        };
        let found = self.processes.standing_in(&request.cwd);
        if !found.is_empty() {
            crate::telemetry::say(&format!(
                "sluice: the place {name}: its checkout is removed, and these still have it as \
                 their folder, started by no run that sluice knows: {}; {}",
                left::said(&found),
                left::ONLY_YOURS
            ));
        }
    }

    /// End the run of the place `name`, which is no session's, and run its
    /// release command, as [`Runs::remove`] does, keeping its directory:
    /// what ends after the release command finds the run as it stood, and
    /// a [`Runs::remove`] after it runs the release command no second time.
    pub fn release_keeping(&self, name: &str) -> Result<()> {
        let dir = self.end_whole(name)?;
        self.release(&dir)
    }

    /// End the run of the place `name`, which is no session's, as
    /// [`Runs::discard`] does, running no release command and keeping its
    /// directory for the [`Runs::discard`] after it.
    pub fn end_keeping(&self, name: &str) -> Result<()> {
        self.end_freeing(name).map(|_| ())
    }

    /// End the run of the place `name`, which is no whole session's, and
    /// wait for its supervisor to let go of it; then end what its command
    /// left running, before anything else of its release ([`left::Ending`]).
    /// Its directory.
    fn end_whole(&self, name: &str) -> Result<PathBuf> {
        let dir = self.end_run(name)?;
        self.end_left(name, [dir.as_path()])?;
        Ok(dir)
    }

    /// [`Runs::end_whole`] of a place that is freed whatever still runs: what
    /// its command left and sluice cannot end is said, by number and
    /// program.
    fn end_freeing(&self, name: &str) -> Result<PathBuf> {
        let dir = self.end_run(name)?;
        self.end_left_freeing(name, [dir.as_path()]);
        Ok(dir)
    }

    /// End the run of the place `name`, which is no whole session's, and
    /// wait for its supervisor to let go of it. Its directory.
    fn end_run(&self, name: &str) -> Result<PathBuf> {
        self.end(name)?;
        let dir = self.dir(name);
        self.let_go(&dir, self.processes.now() + Duration::from_secs(30))?;
        Ok(dir)
    }

    /// End the run of the place `name`, which is no session's, and what its
    /// command left running, waiting for that `within` at most: whether
    /// nothing of it runs, so that its release waits for none of it. Asked
    /// again it goes on where it was, each process with the grace it had. An
    /// error names what stays though it was killed.
    pub fn ended_within(&self, name: &str, within: Duration) -> Result<bool> {
        let kept = self.endings().remove(name);
        let mut ending = match kept {
            Some(ending) => ending,
            None => {
                let dir = self.end_run(name)?;
                let (left, grace) = self.left_of(name, [dir.as_path()]);
                if left.is_empty() {
                    return Ok(true);
                }
                left::Ending::new(name, &left, grace, &*self.processes)?
            }
        };
        let ended = ending.go_on(Some(within), &*self.processes);
        if !matches!(ended, Ok(true)) {
            self.endings().insert(name.into(), ending);
        }
        ended
    }

    /// The places whose end [`Runs::ended_within`] began and has not
    /// finished; one that it gave up on is none of them. Nor is one whose run
    /// is gone, which is let go: another binding of this process, as a
    /// release by name has, freed it.
    pub fn ending(&self) -> Vec<String> {
        let mut endings = self.endings();
        endings.retain(|name, _| self.dir(name).exists());
        let going = endings.iter().filter(|(_, ending)| !ending.failed);
        going.map(|(name, _)| name.clone()).collect()
    }

    fn endings(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, left::Ending>> {
        self.ending.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// End what the commands of the runs in `dirs`, of the place `name`,
    /// left running, all of them at once ([`left::Ending`]), going on where
    /// [`Runs::ended_within`] was: nothing for a run with no mark. The mark of
    /// the last run that has one.
    fn end_left<'a>(
        &self,
        name: &str,
        dirs: impl IntoIterator<Item = &'a Path>,
    ) -> Result<Option<left::Mark>> {
        let kept = self.endings().remove(name);
        let (mut left, grace) = self.left_of(name, dirs);
        if !left.is_empty() {
            let mut ending = match kept {
                Some(ending) => ending,
                None => left::Ending::new(name, &left, grace, &*self.processes)?,
            };
            ending.go_on(None, &*self.processes)?;
        }
        Ok(left.pop().map(|(_, mark)| mark))
    }

    /// The runs in `dirs`, of the place `name`, that have a mark, each with
    /// it, and the longest grace of them. A request that does not read is said
    /// and passed over.
    fn left_of<'a>(
        &self,
        name: &str,
        dirs: impl IntoIterator<Item = &'a Path>,
    ) -> (Vec<(PathBuf, left::Mark)>, Duration) {
        let (mut left, mut grace) = (Vec::new(), Duration::ZERO);
        for dir in dirs {
            let request = match request_of(dir) {
                Ok(Some(request)) => request,
                Ok(None) => continue,
                Err(e) => {
                    crate::telemetry::say(&format!(
                        "sluice: the place {name}: {e:#}, so what its run left is not looked for"
                    ));
                    continue;
                }
            };
            if let Some(mark) = left::Mark::of(&request.env) {
                grace = grace.max(Duration::from_secs(request.grace));
                left.push((dir.to_path_buf(), mark));
            }
        }
        (left, grace)
    }

    /// [`Runs::end_left`] of a place that is freed all the same: what still
    /// runs is said, by number and program.
    fn end_left_freeing<'a>(&self, name: &str, dirs: impl IntoIterator<Item = &'a Path>) {
        if let Err(e) = self.end_left(name, dirs) {
            crate::telemetry::say(&format!(
                "sluice: the place {name} is freed all the same: {e:#}; {}",
                left::ONLY_YOURS
            ));
        }
    }

    /// End the run of the place `name` and remove its directory, as
    /// [`Runs::remove`] does, running no release command: how a place
    /// whose working copy is gone, or whose release's failure was
    /// accepted, is freed. What it left and cannot be ended is said, and
    /// holds nothing up.
    pub fn discard(&self, name: &str) -> Result<()> {
        if is_session(name) && session_run(name).is_none() {
            return self.discard_all(name);
        }
        let dir = self.end_freeing(name)?;
        remove_dir(&dir)
    }

    /// End the runs of the place `name`, then run once, in `cwd`, the
    /// release command its last run that stored one stored, with the
    /// environment stored with it, as a release is run: how a place whose
    /// working copy is gone is released
    /// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
    /// Its toolchain is not entered again: the command reads what the run
    /// captured of it. `false` when no run stored one, or its release
    /// finished already; an error says how it failed. The runs stay, for
    /// [`Runs::discard`].
    pub fn release_gone(&self, name: &str, cwd: &Path) -> Result<bool> {
        let dirs = if is_session(name) && session_run(name).is_none() {
            let runs = self.end_all_freeing(name)?;
            runs.into_iter().rev().map(|(_, d)| d).collect()
        } else {
            vec![self.end_freeing(name)?]
        };
        for dir in dirs {
            if stored_release(&dir)?.is_some() {
                return self.release_in(&dir, Some(cwd), &Halt::default());
            }
        }
        Ok(false)
    }

    /// Run the release command of the run in `dir`, if it has one and it
    /// has not finished yet, as one group held to the run's time limit.
    fn release(&self, dir: &Path) -> Result<()> {
        self.release_in(dir, None, &Halt::default()).map(|_| ())
    }

    /// Run the release command of the run in `dir` as [`Runs::release`]
    /// does, in `cwd` or, given none, in the run's own working copy, which
    /// must exist; whether it ran. Where `halt` is set it is ended, or not
    /// started, which is a [`sluice_seams::ReleaseAccepted`].
    fn release_in(&self, dir: &Path, cwd: Option<&Path>, halt: &Halt) -> Result<bool> {
        let done = dir.join("released");
        if done.exists() {
            return Ok(false);
        }
        let Some(request) = stored_release(dir)? else {
            return Ok(false);
        };
        if halt.halted() {
            return Err(sluice_seams::ReleaseAccepted.into());
        }
        let (program, args) = request
            .release
            .as_deref()
            .and_then(|a| a.split_first())
            .expect("a stored release names its command");
        let cwd = match cwd {
            Some(c) => c,
            // A place whose working copy is gone is released only
            // through `release_gone`, never in a fallback
            // (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
            None if !request.cwd.is_dir() => bail!(
                "the release command of {} was not run: its working copy no longer exists",
                request.cwd.display()
            ),
            None => &request.cwd,
        };
        let log = dir.join("release.log");
        let mut command = self.programs.command(program);
        command
            .args(args)
            .current_dir(cwd)
            .env_clear()
            .envs(&request.env);
        // A cgroup of its own, holding the run's memory, where this process
        // gives cgroups; a stated memory it cannot hold runs nothing
        // (`a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`).
        let memory = request.cgroup.as_ref().and_then(|h| h.memory);
        let cgroup = crate::cgroups::for_release(memory)?;
        match &cgroup {
            Some(c) => c.join(&mut command)?,
            None if memory.is_some() => bail!(
                "the release command of {} was not run: its run's [executor] memory is held only \
                 by a host process that gives each run a cgroup",
                request.cwd.display()
            ),
            None => {}
        }
        // Through the child call that the runs are given, in a group of its
        // own, to its limit and its grace: what is left of its group once
        // it ends is killed at once, as weir's child call does.
        let limit = Duration::from_secs(request.limit.unwrap_or(600));
        // The run's door closed with it, and its release command's git
        // writes ask there too.
        let _door = self.programs.supervisors().opened(dir);
        let call = weir_resident::children::Call::new("release", command, limit)
            .with_grace(Duration::from_secs(request.grace));
        let ran = self
            .programs
            .ended_unless(call, halt)
            .with_context(|| format!("starting the release command {program}"))?;
        let said = [&ran.stdout[..], &ran.stderr[..]].concat();
        std::fs::write(&log, &said).with_context(|| format!("writing {}", log.display()))?;
        let status = match (ran.status, ran.stopped) {
            (Some(status), None) => status,
            _ if halt.halted() => return Err(sluice_seams::ReleaseAccepted.into()),
            _ => bail!(
                "the release command of {} did not end within {} s{}",
                request.cwd.display(),
                limit.as_secs(),
                self.still_running(&request)
            ),
        };
        if let Some(kill) = cgroup.as_ref().and_then(|c| c.killed().ok().flatten()) {
            bail!(
                "the release command of {} ended {status}: {}",
                request.cwd.display(),
                kill.words()
            );
        }
        if !status.success() {
            let file = crate::scrub::RELEASE_ENTERED;
            let gave = crate::scrub::toolchain_gave(dir, file, &request.env);
            let tail = log_end(&log, &request.env, gave);
            // What a run with a mark left has ended by now, so the command is
            // told of no process that it may not signal.
            let held = request.release.as_deref();
            let how = held
                .filter(|_| left::Mark::of(&request.env).is_none())
                .and_then(crate::credentials::of_a_release)
                .map_or_else(String::new, |how| format!("; {how}"));
            bail!(
                "the release command of {} ended {status}: {tail}{how}{}",
                request.cwd.display(),
                self.still_running(&request)
            );
        }
        write_atomic(&done, b"")?;
        Ok(true)
    }

    /// What the refusal of the release command of `request` adds of the
    /// processes its run left ([`left::still_running`]); nothing where it
    /// has nothing to say.
    fn still_running(&self, request: &Request) -> String {
        left::still_running(&request.env, &*self.processes)
            .map_or_else(String::new, |words| format!("; {words}"))
    }

    /// Whether a supervisor holds the run's lock.
    fn supervised(&self, dir: &Path) -> Result<bool> {
        supervised(dir)
    }
}

/// The request of the run in `dir` when it stored a release command.
fn stored_release(dir: &Path) -> Result<Option<Request>> {
    let path = dir.join("request.json");
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let request: Request =
        serde_json::from_slice(&bytes).with_context(|| format!("reading {}", path.display()))?;
    Ok(request
        .release
        .as_ref()
        .is_some_and(|a| !a.is_empty())
        .then_some(request))
}

/// Whether a supervisor holds the lock of the run directory `dir`: while
/// it does, the run is running.
pub fn supervised(dir: &Path) -> Result<bool> {
    let file = match File::open(dir.join("lock")) {
        Ok(f) => f,
        // The supervisor makes the lock first; none yet means it has not
        // started, or never will: read as not held.
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    match file.try_lock() {
        Ok(()) => Ok(false),
        Err(std::fs::TryLockError::WouldBlock) => Ok(true),
        Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

/// Whether the run in `dir` goes: its supervisor, one of `supervisors`, is
/// still starting, or holds it. The start is asked first: once it is no
/// longer starting, a supervisor that took the run holds its lock, so a run
/// between the two is never missed.
pub fn under_way(supervisors: &dyn Supervisors, dir: &Path) -> Result<bool> {
    Ok(supervisors.starting(dir) || supervised(dir)?)
}

/// Set when a supervisor that is a worker of `sluice host` is asked to
/// stop: its owner stops.
static STOPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn stop_asked(_: libc::c_int) {
    STOPPED.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn stop_was_asked() -> bool {
    STOPPED.load(std::sync::atomic::Ordering::SeqCst)
}

/// A supervisor that is a worker of `sluice host` takes `SIGTERM` and
/// `SIGINT` as its owner's stop: it ends the run's checks and writes no
/// result, so the run has no outcome
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
fn catch_stop() {
    use nix::sys::signal::{sigaction, SaFlags, SigAction, SigHandler, SigSet, Signal};
    let action = SigAction::new(
        SigHandler::Handler(stop_asked),
        SaFlags::empty(),
        SigSet::empty(),
    );
    // SAFETY: the handler only stores to an atomic, which is
    // async-signal-safe.
    unsafe {
        let _ = sigaction(Signal::SIGTERM, &action);
        let _ = sigaction(Signal::SIGINT, &action);
    }
}

/// What a supervisor does to processes and to time: it starts the run's
/// command and its watch, reads the clock, waits between two looks, and
/// asks whether its owner stopped. The system's own is the supervisor's
/// one [`Direct`], the skeleton's child call of a process with no runtime.
/// A unit test gives a fake, so what a supervisor decides and records is
/// proven with no process started.
pub(crate) trait Supervising {
    /// Start `call`, the run's checks or its watch, each in a process group
    /// of its own, with the run's grace.
    fn start(&mut self, call: Call) -> std::io::Result<Box<dyn Spawned>>;
    /// Now, on the clock the run's limit and its watch are timed by.
    fn now(&self) -> Instant;
    /// The time as a run's files note it.
    fn noted(&self) -> String;
    /// Wait `pause` before the next look.
    fn pause(&mut self, pause: Duration);
    /// Whether its owner, `sluice host`, asked it to stop.
    fn stopped(&self) -> bool;
    /// Whether its owner, `sluice host`, has ended without asking, as a
    /// host killed does.
    fn owner_ended(&self) -> bool;
    /// The process group `id`, whose first process this started and has
    /// not seen end, or which a process that it found is in, as it stands
    /// now.
    fn standing(&mut self, id: i32) -> Group;
    /// Say to whoever started it that it holds its run, once it does.
    fn held(&mut self);
    /// The processes descended from `leader`, the run's, the leader among
    /// them, as they stand now, each with the check its environment names
    /// in `variable`, where the run names one.
    fn sample(&mut self, leader: u32, variable: Option<&str>) -> Vec<Seen>;
    /// Whether any process has the group `id`.
    fn is_there(&mut self, id: i32) -> bool;
    /// The groups of the processes descended from `leader`, its own among
    /// them, but for sluice's host process and what it started, as `hosts`
    /// remembers it from the looks before.
    fn groups_under(&mut self, leader: i32, hosts: &mut groups::Hosts) -> Vec<i32>;
    /// The groups of the processes whose environment holds `word`, a
    /// variable and its value.
    fn groups_marked(&mut self, word: &str) -> Vec<i32>;
}

/// A process a supervisor started: the run's checks or its watch.
pub(crate) trait Spawned {
    /// Its pid, which is also its process group.
    fn id(&self) -> u32;
    /// How it ended, where it has, looked at with no wait. Once its leader
    /// has ended, what is left of its group is killed at once.
    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>>;
    /// End it with its grace, its whole group with it, and give its exit.
    fn end(&mut self) -> std::io::Result<ExitStatus>;
}

impl Spawned for DirectChild {
    fn id(&self) -> u32 {
        self.pid()
    }

    fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        Ok(DirectChild::try_wait(self)?.map(|exit| exit.status))
    }

    fn end(&mut self) -> std::io::Result<ExitStatus> {
        Ok(DirectChild::end(self)?.status)
    }
}

impl Supervising for Direct {
    fn start(&mut self, call: Call) -> std::io::Result<Box<dyn Spawned>> {
        Ok(Box::new(Direct::start(self, call)?))
    }

    fn now(&self) -> Instant {
        Instant::now()
    }

    fn noted(&self) -> String {
        now()
    }

    fn pause(&mut self, pause: Duration) {
        std::thread::sleep(pause);
    }

    fn stopped(&self) -> bool {
        stop_was_asked()
    }

    /// Its Direct's owner, where that is not itself, no longer runs with
    /// the start time its records name.
    fn owner_ended(&self) -> bool {
        let owner = self.owner();
        owner.pid != std::process::id()
            && i32::try_from(owner.pid)
                .ok()
                .and_then(crate::protect::started)
                != Some(owner.start)
    }

    fn sample(&mut self, leader: u32, variable: Option<&str>) -> Vec<Seen> {
        figures::sample(leader, variable)
    }

    fn is_there(&mut self, id: i32) -> bool {
        groups::is_there(id)
    }

    fn groups_under(&mut self, leader: i32, hosts: &mut groups::Hosts) -> Vec<i32> {
        groups::under(leader, hosts).into_iter().collect()
    }

    fn groups_marked(&mut self, word: &str) -> Vec<i32> {
        left::marked(
            &BTreeSet::from([word.to_string()]),
            &mut left::Known::default(),
        )
        .into_iter()
        .filter_map(|p| groups::group_of(p.pid))
        .collect()
    }

    fn standing(&mut self, id: i32) -> Group {
        Group::standing(id)
    }

    /// [`HELD`] on its standard output, where the edge of `sluice host`
    /// reads it, then its standard output let go, so nothing it writes
    /// later reaches a reader that has stopped reading. A pool's job
    /// gives it no reader, and the word goes nowhere.
    fn held(&mut self) {
        use std::io::Write as _;
        use std::os::fd::AsRawFd as _;
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{HELD}");
        let _ = out.flush();
        if let Ok(null) = OpenOptions::new().write(true).open("/dev/null") {
            // SAFETY: dup2 onto the process's own standard output, which
            // the lock above holds against any other writer of this
            // process.
            unsafe {
                libc::dup2(null.as_raw_fd(), libc::STDOUT_FILENO);
            }
        }
    }
}

/// sluice's host state folder, `host/` in `$XDG_STATE_HOME/sluice`, as
/// this process's environment names it, made nothing: where a run's
/// supervisor and a pool's job record the children that they start. It is
/// never the user's short directory.
pub fn host_state() -> Result<PathBuf> {
    Ok(crate::host_process::Paths::state_from_env(|k| std::env::var_os(k))?.join("host"))
}

/// One `Direct` on `state`, which is made where it is not.
fn direct_on(state: &Path) -> Result<Direct> {
    std::fs::create_dir_all(state).with_context(|| format!("creating {}", state.display()))?;
    Direct::new(state).with_context(|| format!("the child call of {}", state.display()))
}

/// `sluice supervise <dir>`: run the request in `dir` to its end, each
/// process through its one `Direct` on sluice's host state folder.
pub fn supervise(dir: &Path) -> Result<()> {
    let mut direct = direct_on(&host_state()?)?;
    // A supervisor that runs for `sluice host`, its Direct's owner not
    // itself, records its checks and its watch under the host, and stops
    // with its owner.
    if direct.owner().pid != std::process::id() {
        catch_stop();
    }
    let ran = hold(dir, &mut direct);
    let_go_is_seen();
    ran
}

/// Hold the run in `dir` by its lock, for the whole of its run, through
/// `system`.
pub(crate) fn hold(dir: &Path, system: &mut dyn Supervising) -> Result<()> {
    // The run's own start, written before the supervisor holds the run, so
    // whoever finds the run held, its start returned among them, finds when
    // it began.
    let started = match std::fs::read_to_string(dir.join("started")) {
        Ok(at) if !at.trim().is_empty() => at.trim().to_string(),
        _ => {
            let at = system.noted();
            write_atomic(&dir.join("started"), at.as_bytes())?;
            at
        }
    };
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))?;
    lock.lock()?;
    std::fs::write(dir.join("lock"), format!("{}\n", std::process::id()))?;
    system.held();
    let ran = run_held(dir, started, system);
    drop(lock);
    ran
}

/// The run counts toward the host's bound while its supervisor holds
/// `lock`, and letting it go is no event of the file system, which
/// `result.json`, written while it is held, cannot tell: `.let-go` in the
/// host's registry of running checks, written over once it is let go, is
/// the event that tells the host process's watch the run no longer
/// counts. The registry passes over a file whose name starts with `.`.
/// Nothing is written in the run folder, which its remover may be removing
/// by then.
fn let_go_is_seen() {
    let Ok(registry) = crate::host_count::HostCount::host() else {
        return;
    };
    if registry.dir().is_dir() {
        let _ = std::fs::write(
            registry.dir().join(".let-go"),
            format!("{}\n", std::process::id()),
        );
    }
}

/// The run in `dir`, its supervisor holding its lock, to its end.
fn run_held(dir: &Path, started: String, system: &mut dyn Supervising) -> Result<()> {
    if read_ended(dir)?.is_some() {
        return Ok(());
    }
    let request: Request = serde_json::from_slice(&std::fs::read(dir.join("request.json"))?)?;
    let finish =
        |ended: Ended| write_atomic(&dir.join("result.json"), &serde_json::to_vec(&ended)?);

    let Some((program, args)) = request.argv.split_first() else {
        return finish(Ended {
            exit: None,
            signal: None,
            timed_out: false,
            error: Some("the run names no command".into()),
            started,
            ended: system.noted(),
            measured: Measured::default(),
            memory_kill: None,
        });
    };
    // The run's own cgroup, where the request names one: a memory kill in
    // it ends this run alone. A run that cannot have it does not run, so
    // no stated memory goes unheld.
    let cgroup = match &request.cgroup {
        Some(held) => {
            let name = format!("run-{}", std::process::id());
            match crate::cgroups::Cgroup::make(held, &name) {
                Ok(c) => Some(c),
                Err(e) => {
                    return finish(Ended {
                        exit: None,
                        signal: None,
                        timed_out: false,
                        error: Some(format!("making the run's cgroup: {e:#}")),
                        started,
                        ended: system.noted(),
                        measured: Measured::default(),
                        memory_kill: None,
                    })
                }
            }
        }
        None => None,
    };
    // The watch is ready, or said, before the command starts.
    let mut watch = match request.watch.as_deref() {
        Some(argv) if !argv.is_empty() => start_watch(dir, &request, argv, system)?,
        _ => None,
    };
    let grace = Duration::from_secs(request.grace);
    let out = File::create(dir.join("out.log"))?;
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(&request.cwd)
        .env_clear()
        .envs(&request.env)
        .stdin(Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out);
    if let Some(c) = &cgroup {
        c.join(&mut command)?;
    }
    let mut child =
        match system.start(Call::new("checks", command, within(request.limit)).with_grace(grace)) {
            Ok(c) => c,
            Err(e) => {
                end_watch(watch);
                return finish(Ended {
                    exit: None,
                    signal: None,
                    timed_out: false,
                    error: Some(format!("starting {program}: {e}")),
                    started,
                    ended: system.noted(),
                    measured: Measured::default(),
                    memory_kill: None,
                });
            }
        };
    let standing = system.standing(child.id() as i32);
    let mut group = Written::new(dir.join("pgid"), standing)?;
    let mut left = left::Kept::new(dir, &request.env, child.id() as i32);
    let mut times = Times::new(dir);

    let deadline = request.limit.map(|s| system.now() + Duration::from_secs(s));
    let mut status = None;
    let mut timed_out = false;
    // Its processes are read once a second while it runs.
    let variable = request.check_variable.as_deref();
    let mut measures = Measures::new(variable.is_some());
    let mut reading = system.now() + figures::READING;
    loop {
        if let Some(s) = child.try_wait()? {
            status = Some(s);
            break;
        }
        left.look(system);
        if system.now() >= reading {
            left.note(system);
            measures.read(&system.sample(child.id(), variable));
            group.note(system.standing(group.id()));
            // A watch seen to have ended has let its number go.
            if let Some((w, group)) = watch.as_mut() {
                if matches!(w.try_wait(), Ok(None)) {
                    group.note(system.standing(group.id()));
                }
            }
            reading = system.now() + figures::READING;
        }
        if deadline.is_some_and(|d| system.now() >= d) {
            timed_out = true;
            break;
        }
        if system.stopped() {
            break;
        }
        times.note(false, system);
        // A watch ended from outside is looked at at once, so what is left
        // of its group is gone for whoever ended it.
        if let Some((w, _)) = watch.as_mut() {
            let _ = w.try_wait();
        }
        system.pause(Duration::from_millis(100));
    }
    // Every run ends its group, so nothing it started outlives it
    // (`nothing-started-in-a-candidates-place-outlives-it`):
    // checks that ended by themselves had what was left of their group
    // killed as their end was looked at, and the rest are ended with
    // their grace.
    let status = match status {
        Some(s) => Some(s),
        None => Some(child.end()?),
    };
    // What the command left in a group of its own is written down for its
    // place's release, whichever way the command ended.
    left.ended(system);
    // What the kernel's memory killer ended of the run, read once its
    // group has ended; the cgroup, and whatever is left in it, goes as the
    // supervisor returns. One whose events cannot be read says no kill.
    let memory_kill = cgroup.as_ref().and_then(|c| c.killed().ok().flatten());
    // A run that ended with its owner has no outcome: its supervisor
    // writes no result (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
    // So too where its owner was killed and the next host's sweep ended
    // its checks, whichever of the two it ended first.
    if system.stopped() || system.owner_ended() {
        end_watch(watch);
        return Ok(());
    }
    // A second for reports still on their way, then the watch is ended.
    if let Some((w, _)) = watch.as_mut() {
        let until = system.now() + WATCH_AFTER;
        while system.now() < until && w.try_wait().ok().flatten().is_none() {
            system.pause(Duration::from_millis(50));
        }
    }
    end_watch(watch);
    times.note(true, system);
    use std::os::unix::process::ExitStatusExt;
    finish(Ended {
        exit: status.and_then(|s| s.code()),
        signal: status.and_then(|s| s.signal()),
        timed_out,
        error: None,
        started,
        ended: system.noted(),
        measured: measures.measured(),
        memory_kill,
    })
}

/// End the run's watch, where it has one, and remove the file that names
/// its group: it goes with the watch, and stays where the watch's end
/// cannot be told.
fn end_watch(watch: Option<(Box<dyn Spawned>, Written)>) {
    if let Some((mut child, group)) = watch {
        if child.end().is_ok() {
            group.over();
        }
    }
}

/// Start the watch `argv` of the run in `dir`, and wait until it has
/// written its first line to `watch.out`. A watch that cannot start,
/// exits first, or writes none within [`WATCH_READY`] is ended and said in
/// `watch-error` with what it wrote to `watch.err` and how it ended, and
/// the run goes on without it.
fn start_watch(
    dir: &Path,
    request: &Request,
    argv: &[String],
    system: &mut dyn Supervising,
) -> Result<Option<(Box<dyn Spawned>, Written)>> {
    let (program, args) = argv.split_first().expect("a watch names its command");
    let name = Path::new(program)
        .file_name()
        .map_or_else(|| program.clone(), |n| n.to_string_lossy().into_owned());
    let out_path = dir.join("watch.out");
    let err_path = dir.join("watch.err");
    let out = File::create(&out_path)?;
    let err = File::create(&err_path)?;
    let said = |how: String| -> Result<()> {
        let words = std::fs::read_to_string(&err_path).unwrap_or_default();
        let words = words.trim();
        let line = match words.is_empty() {
            true => format!("{name}: {how}"),
            false => format!("{name}: {how}: {words}"),
        };
        write_atomic(&dir.join("watch-error"), line.as_bytes())
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(&request.cwd)
        .env_clear()
        .envs(&request.env)
        // It is none of what the run's command starts: it ends with the run.
        .env_remove(left::MARK)
        .env_remove(left::RUN)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err);
    let grace = Duration::from_secs(request.grace);
    let mut watch =
        match system.start(Call::new("watch", command, within(request.limit)).with_grace(grace)) {
            Ok(c) => c,
            Err(e) => {
                said(format!("could not start: {e}"))?;
                return Ok(None);
            }
        };
    let standing = system.standing(watch.id() as i32);
    let group = Written::new(dir.join("watch.pgid"), standing)?;
    let until = system.now() + WATCH_READY;
    loop {
        let ready = std::fs::read(&out_path)
            .map(|b| b.contains(&b'\n'))
            .unwrap_or(false);
        if ready {
            return Ok(Some((watch, group)));
        }
        if let Some(status) = watch.try_wait()? {
            use std::os::unix::process::ExitStatusExt;
            let how = match (status.code(), status.signal()) {
                (Some(code), _) => format!("exited {code} before it was ready"),
                (_, Some(signal)) => format!("ended by signal {signal} before it was ready"),
                _ => "ended before it was ready".to_string(),
            };
            // Whatever of its group was left went as its end was looked at.
            group.over();
            said(how)?;
            return Ok(None);
        }
        if system.now() >= until {
            end_watch(Some((watch, group)));
            said(format!("wrote no line in {} s", WATCH_READY.as_secs()))?;
            return Ok(None);
        }
        system.pause(Duration::from_millis(20));
    }
}

/// The last lines of a log, for an error: cleaned, before they are cut, of
/// the secrets of `env`, which its command was given, of what its toolchain
/// `gave` it beside that and of this process's environment; where what the
/// toolchain gave is not known, where the log is kept (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
fn log_end(
    path: &Path,
    env: &BTreeMap<String, String>,
    gave: Option<crate::scrub::Variables>,
) -> String {
    let Some(gave) = gave else {
        let unknown = crate::scrub::TOOLCHAIN_UNKNOWN;
        return format!("{unknown} It is kept at {}", path.display());
    };
    let text = std::fs::read(path).unwrap_or_default();
    let given = env.iter().map(|(k, v)| (k.clone(), v.clone()));
    let scrub = crate::scrub::Scrub::giving(given).and_toolchain(gave);
    let text = scrub.scrub(&String::from_utf8_lossy(&text));
    crate::scrub::end(text.trim(), 2000).to_string()
}

/// Which release command a session's place is released with.
#[derive(Clone, Debug)]
pub enum ReleaseWith {
    /// The one its last run carried.
    LastRun,
    /// One built now from the policy; `None` when the policy names none.
    Fresh(Option<Request>),
}

/// The names of a session's place begin so; a candidate's never do.
pub const SESSION: &str = "session/";

/// Whether `place` names a session's place.
pub fn is_session(place: &str) -> bool {
    place.starts_with(SESSION) && place.len() > SESSION.len()
}

/// The session's place and the run's number, when `name` names a run of
/// a session's place.
fn session_run(name: &str) -> Option<(&str, u64)> {
    let (place, n) = name.rsplit_once('#')?;
    if !is_session(place) || n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((place, n.parse().ok()?))
}

/// The numbered run directories under `parent`, in order.
fn numbered(parent: &Path) -> Result<Vec<(u64, PathBuf)>> {
    let entries = match std::fs::read_dir(parent) {
        Ok(e) => e,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("listing {}", parent.display())),
    };
    let mut out = Vec::new();
    for e in entries {
        let e = e?;
        if let Some(n) = e.file_name().to_str().and_then(|n| n.parse::<u64>().ok()) {
            out.push((n, e.path()));
        }
    }
    out.sort();
    Ok(out)
}

/// Whether the clone whose common directory is `common` has the run or the
/// checkout of the place `name` among its files. One that can not be looked at
/// has it.
pub fn held_in(common: &Path, name: &str) -> bool {
    let (sluice, flat) = (common.join("sluice"), flat_name(name));
    let run = sluice.join(".runs").join(&flat).join("request.json");
    let made = sluice.join(".places").join(format!("{flat}.json"));
    [run, made]
        .iter()
        .any(|file| file.try_exists().unwrap_or(true))
}

/// A place's name as one directory name: `/` and `%` written `%2F` and
/// `%25`, so `sluice/try/bolt/x/1` is one directory and no two names
/// share one. One too long for a file name is shortened (`shortened`).
pub fn flat_name(name: &str) -> String {
    assert!(!name.is_empty(), "a place has a name");
    let flat = name.replace('%', "%25").replace('/', "%2F");
    let flat = match flat.strip_prefix('.') {
        Some(rest) => format!("%2E{rest}"),
        None => flat,
    };
    shortened(name, flat, "%~", KEPT)
}

/// A place's name as the one directory its checks work in, its checkout
/// or its scratch directory: `+`, `%` and `/` written `+2B`, `+25` and
/// `+2F`, so no two names share one and the path holds no `%`. LLVM and
/// other tools make a temporary file's name from a pattern in which every
/// `%` is a random character, the directories' included, so a `%` in the
/// place's path sends clang's temporary files into a directory that does
/// not exist.
pub fn dir_name(name: &str) -> String {
    assert!(!name.is_empty(), "a place has a name");
    let flat = name
        .replace('+', "+2B")
        .replace('%', "+25")
        .replace('/', "+2F");
    let flat = match flat.strip_prefix('.') {
        Some(rest) => format!("+2E{rest}"),
        None => flat,
    };
    shortened(name, flat, "+~", KEPT)
}

/// The longest file name kept as it is: 255 bytes, the most macOS and
/// Linux allow, less the 9 of `.json.tmp`, the longest suffix sluice
/// adds. Every name that worked before names were shortened fits, so
/// its records are found where they are.
const KEPT: usize = 246;

/// How much of a shortened name's start is kept, for a person to read.
const START: usize = 160;

/// `flat`, the file name `name` is written as, if it is no longer than
/// `kept`; else its first `START` bytes, `mark`, and 16 hex digits of
/// the SHA-1 of `name`. `mark` is in no kept name (in a kept `flat_name`
/// a `%` is always followed by `2`, in a `dir_name` a `+`), so no kept
/// name is ever a shortened one, and the hash keeps two long names apart
/// however little they differ. Nothing reads a name back from its file:
/// each record carries its whole path.
pub fn shortened(name: &str, flat: String, mark: &str, kept: usize) -> String {
    if flat.len() <= kept {
        return flat;
    }
    let mut end = START;
    while !flat.is_char_boundary(end) {
        end -= 1;
    }
    let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
    hasher.update(name.as_bytes());
    let id = hasher
        .try_finalize()
        .expect("a place's name is no SHA-1 collision");
    format!("{}{mark}{}", &flat[..end], id.to_hex_with_len(16))
}

/// How the run in `dir` ended, once its supervisor wrote it.
pub fn ended(dir: &Path) -> Result<Option<Ended>> {
    read_ended(dir)
}

fn read_ended(dir: &Path) -> Result<Option<Ended>> {
    match std::fs::read(dir.join("result.json")) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// When the run's output grew, kept beside it.
const TIMES: &str = "out.times";

/// `out.times`: a line `<length> <time>` each time `out.log` has grown,
/// at most once a second while the command runs and once as it ends. It
/// notes when bytes arrived, never what they say, so a runner can tell
/// when a line it reads was printed. A note that cannot be written is
/// left out: it decides nothing, and never fails the run.
struct Times {
    log: PathBuf,
    path: PathBuf,
    len: u64,
    at: Option<Instant>,
}

impl Times {
    fn new(dir: &Path) -> Self {
        Times {
            log: dir.join("out.log"),
            path: dir.join(TIMES),
            len: 0,
            at: None,
        }
    }

    /// Note the output's length if it grew, unless a note was made less
    /// than a second ago and the command has not `ended`, at the time and
    /// on the clock of `system`.
    fn note(&mut self, ended: bool, system: &dyn Supervising) {
        let Ok(len) = std::fs::metadata(&self.log).map(|m| m.len()) else {
            return;
        };
        if len <= self.len {
            return;
        }
        let at = system.now();
        if !ended
            && self
                .at
                .is_some_and(|last| at.saturating_duration_since(last) < Duration::from_secs(1))
        {
            return;
        }
        use std::io::Write;
        let noted = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| writeln!(f, "{len} {}", system.noted()));
        if noted.is_ok() {
            self.len = len;
            self.at = Some(at);
        }
    }
}

/// Remove the run directory `dir`, if it is there.
fn remove_dir(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", dir.display()))
        }
        _ => Ok(()),
    }
}

/// Write `path` whole or not at all: a temporary file, then a rename.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Fakes of this module's two seams, for the units here and in the check
/// profile, neither of which starts a process: a supervisor's processes
/// and clock ([`fake::Supervisor`]), and what [`Runs`] starts, releases
/// and ends ([`fake::Host`]). Each clock moves only as its owner waits.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::os::unix::process::ExitStatusExt;
    use std::process::Output;
    use std::rc::Rc;
    use std::sync::Mutex;

    use nix::sys::signal::Signal;

    use super::groups::Process;
    use super::left::{Known, Running};

    /// What a process does, once started: something to do, as it is
    /// done to the world.
    type Deed = Box<dyn FnOnce() + Send>;

    /// When each process of a fake started, and the boot they run in.
    pub(crate) const START: u64 = 1_800_000_000;
    pub(crate) const BOOT: &str = "this-boot";

    /// What one process a [`Supervisor`] starts does.
    pub(crate) struct Script {
        /// When it exits of itself, after its start, and its exit code;
        /// none where it runs until its group is ended.
        exits: Option<(Duration, i32)>,
        /// Its program cannot be started.
        refused: bool,
        /// What it does, each at a time after its start.
        does: Vec<(Duration, Deed)>,
    }

    impl Script {
        /// One that exits with `code` `after` its start.
        pub(crate) fn exits(after: Duration, code: i32) -> Script {
            Script {
                exits: Some((after, code)),
                refused: false,
                does: Vec::new(),
            }
        }

        /// One that runs until its group is ended.
        pub(crate) fn runs() -> Script {
            Script {
                exits: None,
                refused: false,
                does: Vec::new(),
            }
        }

        /// One whose program cannot be started.
        pub(crate) fn refused() -> Script {
            Script {
                exits: None,
                refused: true,
                does: Vec::new(),
            }
        }

        /// The same, doing `deed` `after` its start.
        pub(crate) fn doing(
            mut self,
            after: Duration,
            deed: impl FnOnce() + Send + 'static,
        ) -> Script {
            self.does.push((after, Box::new(deed)));
            self
        }
    }

    /// `text` added to the file at `path`, as a process writes it.
    pub(crate) fn append(path: &Path, text: &str) -> impl FnOnce() + Send + 'static {
        let (path, text) = (path.to_path_buf(), text.to_string());
        move || {
            use std::io::Write as _;
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .expect("a fake process's file");
            file.write_all(text.as_bytes())
                .expect("a fake process's write");
        }
    }

    /// A process a [`Supervisor`] started.
    struct Proc {
        pid: u32,
        /// When it exits of itself, on the supervisor's clock.
        exits: Option<(Duration, i32)>,
        ended: Option<ExitStatus>,
    }

    impl Proc {
        /// Its end, once it exited of itself by `now`.
        fn settle(&mut self, now: Duration) -> Option<ExitStatus> {
            if self.ended.is_none() {
                if let Some((_, code)) = self.exits.filter(|(at, _)| *at <= now) {
                    self.ended = Some(ExitStatus::from_raw(code << 8));
                }
            }
            self.ended
        }
    }

    /// The handle a supervisor holds of a [`Proc`], and the supervisor's
    /// log, which its end is said in.
    struct Child {
        proc: Rc<RefCell<Proc>>,
        at: Rc<Cell<Duration>>,
        log: Rc<RefCell<Vec<String>>>,
    }

    impl Spawned for Child {
        fn id(&self) -> u32 {
            self.proc.borrow().pid
        }

        fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
            Ok(self.proc.borrow_mut().settle(self.at.get()))
        }

        /// Its group ended with `SIGTERM`, where it had not exited of
        /// itself, said in the supervisor's log with its time.
        fn end(&mut self) -> std::io::Result<ExitStatus> {
            let now = self.at.get();
            let mut proc = self.proc.borrow_mut();
            self.log
                .borrow_mut()
                .push(format!("{now:?} end {}", proc.pid));
            if proc.settle(now).is_none() {
                proc.ended = Some(ExitStatus::from_raw(libc::SIGTERM));
            }
            Ok(proc.ended.expect("an ended process"))
        }
    }

    /// A supervisor's processes, each a [`Script`], started in order, and
    /// its clock, which moves only as the supervisor waits. A group it
    /// ends ends with `SIGTERM`. It says what it did in its log, each
    /// line with its time.
    pub(crate) struct Supervisor {
        base: Instant,
        at: Rc<Cell<Duration>>,
        /// What a reading of the run's processes finds, at each time.
        readings: Box<dyn FnMut(Duration) -> Vec<Seen>>,
        /// The other processes of a group, at each time.
        others: Box<dyn FnMut(Duration, i32) -> Vec<Process>>,
        /// The groups under the command at each time, and those that carry
        /// a mark.
        under: Box<dyn FnMut(Duration) -> Vec<i32>>,
        marked: Vec<(String, i32)>,
        /// When each group ended, of those that did.
        ended: BTreeMap<i32, Duration>,
        scripts: VecDeque<Script>,
        procs: Vec<Rc<RefCell<Proc>>>,
        /// What its processes still have to do, each at its time.
        pending: Vec<(Duration, Deed)>,
        log: Rc<RefCell<Vec<String>>>,
        next: u32,
    }

    impl Supervisor {
        pub(crate) fn new(scripts: impl IntoIterator<Item = Script>) -> Supervisor {
            Supervisor {
                base: crate::kit_instant(),
                at: Rc::new(Cell::new(Duration::ZERO)),
                readings: Box::new(|_| Vec::new()),
                others: Box::new(|_, _| Vec::new()),
                under: Box::new(|_| Vec::new()),
                marked: Vec::new(),
                ended: BTreeMap::new(),
                scripts: scripts.into_iter().collect(),
                procs: Vec::new(),
                pending: Vec::new(),
                log: Rc::default(),
                next: 100,
            }
        }

        /// The same, its readings of the run's processes finding what
        /// `readings` gives at each time.
        pub(crate) fn reading(
            mut self,
            readings: impl FnMut(Duration) -> Vec<Seen> + 'static,
        ) -> Supervisor {
            self.readings = Box::new(readings);
            self
        }

        /// The same, the processes of a group beside its first being what
        /// `others` gives at each time.
        pub(crate) fn grouping(
            mut self,
            others: impl FnMut(Duration, i32) -> Vec<Process> + 'static,
        ) -> Supervisor {
            self.others = Box::new(others);
            self
        }

        /// The same, the groups under its command being what `under` gives
        /// at each time, and the group of each of `marked` that of a process
        /// which carries its mark.
        pub(crate) fn leaving(
            mut self,
            under: impl FnMut(Duration) -> Vec<i32> + 'static,
            marked: &[(&str, i32)],
        ) -> Supervisor {
            self.under = Box::new(under);
            self.marked = marked.iter().map(|(m, id)| (m.to_string(), *id)).collect();
            self
        }

        /// The same, the group `id` ended at `at`.
        pub(crate) fn ending(mut self, id: i32, at: Duration) -> Supervisor {
            self.ended.insert(id, at);
            self
        }

        /// What it did, in order, each with its time.
        pub(crate) fn log(&self) -> Vec<String> {
            self.log.borrow().clone()
        }

        fn say(&mut self, what: String) {
            let line = format!("{:?} {what}", self.at.get());
            self.log.borrow_mut().push(line);
        }

        /// Do what is due by now, in order.
        fn due(&mut self) {
            let now = self.at.get();
            self.pending.sort_by_key(|(at, _)| *at);
            while self.pending.first().is_some_and(|(at, _)| *at <= now) {
                let (_, deed) = self.pending.remove(0);
                deed();
            }
        }
    }

    impl Supervising for Supervisor {
        fn start(&mut self, call: Call) -> std::io::Result<Box<dyn Spawned>> {
            let script = self
                .scripts
                .pop_front()
                .expect("the supervisor started a process no script names");
            let program = call.command().get_program().to_string_lossy().into_owned();
            self.say(format!("spawn {program}"));
            if script.refused {
                return Err(std::io::Error::from(ErrorKind::NotFound));
            }
            let (pid, now) = (self.next, self.at.get());
            self.next += 1;
            self.pending.extend(
                script
                    .does
                    .into_iter()
                    .map(|(after, deed)| (now + after, deed)),
            );
            self.due();
            let proc = Rc::new(RefCell::new(Proc {
                pid,
                exits: script.exits.map(|(after, code)| (now + after, code)),
                ended: None,
            }));
            self.procs.push(proc.clone());
            Ok(Box::new(Child {
                proc,
                at: self.at.clone(),
                log: self.log.clone(),
            }))
        }

        fn now(&self) -> Instant {
            self.base + self.at.get()
        }

        fn noted(&self) -> String {
            let base = chrono::DateTime::parse_from_rfc3339("2026-12-02T10:00:00.000Z")
                .expect("a time")
                .with_timezone(&chrono::Utc);
            let at = chrono::Duration::from_std(self.at.get()).expect("a span");
            (base + at).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
        }

        fn pause(&mut self, pause: Duration) {
            self.at.set(self.at.get() + pause);
            self.due();
        }

        fn stopped(&self) -> bool {
            false
        }

        fn owner_ended(&self) -> bool {
            false
        }

        fn held(&mut self) {}

        fn sample(&mut self, _leader: u32, _variable: Option<&str>) -> Vec<Seen> {
            (self.readings)(self.at.get())
        }

        fn is_there(&mut self, id: i32) -> bool {
            self.ended.get(&id).is_none_or(|at| self.at.get() < *at)
        }

        fn groups_under(&mut self, _: i32, _: &mut groups::Hosts) -> Vec<i32> {
            (self.under)(self.at.get())
        }

        fn groups_marked(&mut self, word: &str) -> Vec<i32> {
            let of = self.marked.iter().filter(|(mark, _)| mark == word);
            of.map(|(_, id)| *id).collect()
        }

        /// Each first process started at [`START`].
        fn standing(&mut self, id: i32) -> Group {
            Group {
                id,
                start: Some(START),
                boot: Some(BOOT.into()),
                others: (self.others)(self.at.get(), id),
            }
        }
    }

    /// The room of a run that a unit starts of no room: it holds none.
    pub(crate) fn unroomed() -> Holding {
        use crate::host_process::room::{Room, Shared};
        Shared::new(Room::new(sluice_seams::Cost::default(), 1, 0)).holding(0)
    }

    /// The supervisors of a unit that starts no run: a start fails the
    /// test, naming the run, as a unit starts no supervisor it did not
    /// script.
    pub(crate) struct Unscripted;

    impl Unscripted {
        pub(crate) fn given() -> Arc<dyn super::Supervisors> {
            Arc::new(Unscripted)
        }
    }

    impl super::Supervisors for Unscripted {
        fn start(
            &self,
            name: &str,
            _: &Path,
            _: Call,
            _: Duration,
            _: &dyn Processes,
            _: Holding,
        ) -> Result<()> {
            panic!("a unit started the supervisor of {name} with none scripted");
        }

        fn starting(&self, _: &Path) -> bool {
            false
        }

        fn end(&self, _: &Path) {}

        fn ended(&self, _: &Path) {}
    }

    /// What a supervisor that [`Host`] starts does.
    pub(crate) enum Supervises {
        /// It holds the run, its command going, until the run's group is
        /// ended, then writes that the command was ended and lets go.
        Holds,
        /// It runs the run in place to its end, its processes as the
        /// scripts say, through [`hold`].
        Runs(Vec<Script>),
    }

    /// A release command [`Host`] was given to run.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Released {
        pub argv: Vec<String>,
        pub cwd: Option<PathBuf>,
        pub env: BTreeMap<String, String>,
    }

    /// What [`Runs`] starts, releases and ends, none of it a process:
    /// each supervisor does as the next [`Supervises`] says, one whose
    /// command exits 0 at once where none is left; each release answers
    /// the next answer given, a pass where none is left; each command run
    /// to its end is answered by what [`Host::running`] gave. Its clock
    /// moves only as [`Runs`] waits. It says what it did in its log.
    pub(crate) struct Host {
        state: Mutex<State>,
        log: Arc<Mutex<Vec<String>>>,
        runs: Mutex<Option<Run>>,
    }

    /// What answers a command run to its end, given its standard input
    /// where it has one.
    type Run = Box<dyn FnMut(&Command, Option<&[u8]>) -> std::io::Result<Output> + Send>;

    struct State {
        base: Instant,
        at: Duration,
        supervises: VecDeque<Supervises>,
        answers: VecDeque<Output>,
        /// The runs a supervisor holds, by their group: its directory and
        /// its lock.
        held: BTreeMap<i32, (PathBuf, File)>,
        /// The processes that run, by pid: when each started, and its
        /// group.
        running: BTreeMap<i32, (u64, i32)>,
        /// What a process's environment holds, by its pid.
        marks: BTreeMap<i32, String>,
        /// The strongest signal that a process outlives, by its pid.
        outlives: BTreeMap<i32, Signal>,
        /// The processes that this one may not signal.
        refuses: BTreeSet<i32>,
        /// Those that are sluice's host process.
        hosts: BTreeSet<i32>,
        /// The parent of a process, by its pid.
        parents: BTreeMap<i32, i32>,
        /// The working folder of a process, by its pid.
        folders: BTreeMap<i32, PathBuf>,
        /// The processes that start later: when, the pid, and what the
        /// environment holds.
        later: Vec<(Duration, i32, String)>,
        /// The processes whose environments each look read, in order.
        reads: Vec<Vec<i32>>,
        released: Vec<Released>,
        next: i32,
    }

    impl Host {
        pub(crate) fn new() -> Arc<Host> {
            Arc::new(Host {
                state: Mutex::new(State {
                    base: crate::kit_instant(),
                    at: Duration::ZERO,
                    supervises: VecDeque::new(),
                    answers: VecDeque::new(),
                    held: BTreeMap::new(),
                    running: BTreeMap::new(),
                    marks: BTreeMap::new(),
                    outlives: BTreeMap::new(),
                    refuses: BTreeSet::new(),
                    hosts: BTreeSet::new(),
                    parents: BTreeMap::new(),
                    folders: BTreeMap::new(),
                    later: Vec::new(),
                    reads: Vec::new(),
                    released: Vec::new(),
                    next: 4000,
                }),
                log: Arc::new(Mutex::new(Vec::new())),
                runs: Mutex::new(None),
            })
        }

        /// Each command run to its end from now is answered by `answer`,
        /// and none is started.
        pub(crate) fn running(
            &self,
            answer: impl FnMut(&Command, Option<&[u8]>) -> std::io::Result<Output> + Send + 'static,
        ) {
            *self.runs.lock().expect("the fake's answer") = Some(Box::new(answer));
        }

        /// The process `pid`, started at `start`, runs in `group`.
        pub(crate) fn has(&self, pid: i32, start: u64, group: i32) {
            self.state().running.insert(pid, (start, group));
        }

        /// The environment of the process `pid` holds `word`.
        pub(crate) fn marks(&self, pid: i32, word: &str) {
            self.state().marks.insert(pid, word.into());
        }

        /// The process `pid` outlives `SIGTERM`, or, given `SIGKILL`, every
        /// signal.
        pub(crate) fn outlives(&self, pid: i32, signal: Signal) {
            self.state().outlives.insert(pid, signal);
        }

        /// The process `pid` may not be signalled.
        pub(crate) fn refuses(&self, pid: i32) {
            self.state().refuses.insert(pid);
        }

        /// The process `pid` is sluice's host process.
        pub(crate) fn hosts(&self, pid: i32) {
            self.state().hosts.insert(pid);
        }

        /// The process `pid` is a child of `parent`.
        pub(crate) fn under(&self, pid: i32, parent: i32) {
            self.state().parents.insert(pid, parent);
        }

        /// The working folder of the process `pid` is `folder`.
        pub(crate) fn stands(&self, pid: i32, folder: &Path) {
            self.state().folders.insert(pid, folder.into());
        }

        /// The process `pid`, in a group of its own, starts once [`Runs`] has
        /// waited `at`, its environment holding `word`.
        pub(crate) fn later(&self, at: Duration, pid: i32, word: &str) {
            self.state().later.push((at, pid, word.into()));
        }

        /// The processes whose environments each look read, in order.
        pub(crate) fn reads(&self) -> Vec<Vec<i32>> {
            self.state().reads.clone()
        }

        /// The next supervisor started does as `does` says.
        pub(crate) fn supervising(&self, does: Supervises) {
            self.state().supervises.push_back(does);
        }

        /// The next release command run exits with `code`, having
        /// written `said` to its errors.
        pub(crate) fn answering(&self, code: i32, said: &str) {
            self.state().answers.push_back(Output {
                status: ExitStatus::from_raw(code << 8),
                stdout: Vec::new(),
                stderr: said.as_bytes().to_vec(),
            });
        }

        /// What it did, in order.
        pub(crate) fn log(&self) -> Vec<String> {
            self.log.lock().expect("the log").clone()
        }

        /// The release commands it was given to run, in order.
        pub(crate) fn released(&self) -> Vec<Released> {
            self.state().released.clone()
        }

        /// How long [`Runs`] has waited on it.
        pub(crate) fn waited(&self) -> Duration {
            self.state().at
        }

        fn state(&self) -> std::sync::MutexGuard<'_, State> {
            self.state.lock().expect("the fake host")
        }

        fn say(&self, what: String) {
            self.log.lock().expect("the log").push(what);
        }
    }

    /// The supervisors this host starts, as a pool's job starts them: each
    /// waited on until it holds its run, each doing as the next
    /// [`Supervises`] says.
    impl super::Supervisors for Host {
        fn start(
            &self,
            _: &str,
            dir: &Path,
            call: Call,
            _: Duration,
            _: &dyn Processes,
            holding: Holding,
        ) -> Result<()> {
            let command = call.command();
            assert_eq!(
                command.get_args().nth(1).map(Path::new),
                Some(dir),
                "`sluice supervise <dir>`"
            );
            let dir = dir.to_path_buf();
            self.say("supervise".into());
            let mut state = self.state();
            let does = state
                .supervises
                .pop_front()
                .unwrap_or_else(|| Supervises::Runs(vec![Script::exits(Duration::ZERO, 0)]));
            match does {
                Supervises::Holds => {
                    let lock = OpenOptions::new()
                        .create(true)
                        .truncate(false)
                        .write(true)
                        .open(dir.join("lock"))?;
                    lock.lock()?;
                    let pgid = state.next;
                    state.next += 1;
                    let named = format!("{pgid} {START} {BOOT}\n");
                    write_atomic(&dir.join("pgid"), named.as_bytes())?;
                    state.running.insert(pgid, (START, pgid));
                    state.held.insert(pgid, (dir, lock));
                    holding.started();
                    Ok(())
                }
                Supervises::Runs(scripts) => {
                    drop(state);
                    hold(&dir, &mut Supervisor::new(scripts))?;
                    holding.started();
                    Ok(())
                }
            }
        }

        fn starting(&self, _: &Path) -> bool {
            false
        }

        fn end(&self, _: &Path) {}

        fn ended(&self, _: &Path) {}
    }

    /// The process `pid` of a fake host, started at `start`.
    fn ran(pid: i32, start: u64) -> Running {
        Running {
            pid,
            start,
            program: "program".into(),
        }
    }

    impl Processes for Host {
        fn end_group(&self, pgid: i32, _grace: Duration) {
            self.say(format!("end {pgid}"));
            self.state().running.retain(|_, (_, group)| *group != pgid);
            if let Some((dir, lock)) = self.state().held.remove(&pgid) {
                let ended = Ended {
                    exit: None,
                    signal: Some(libc::SIGTERM),
                    timed_out: false,
                    error: None,
                    started: String::new(),
                    ended: String::new(),
                    measured: Measured::default(),
                    memory_kill: None,
                };
                write_atomic(
                    &dir.join("result.json"),
                    &serde_json::to_vec(&ended).expect("a result"),
                )
                .expect("the fake supervisor's result");
                drop(lock);
            }
        }

        fn is_there(&self, pgid: i32) -> bool {
            self.state().running.values().any(|(_, g)| *g == pgid)
        }

        fn started(&self, pid: i32) -> Option<u64> {
            self.state().running.get(&pid).map(|(start, _)| *start)
        }

        fn group_of(&self, pid: i32) -> Option<i32> {
            self.state().running.get(&pid).map(|(_, group)| *group)
        }

        fn boot(&self) -> Option<String> {
            Some(BOOT.into())
        }

        fn is_host(&self, pid: i32) -> bool {
            self.state().hosts.contains(&pid)
        }

        fn parent(&self, pid: i32) -> Option<i32> {
            self.state().parents.get(&pid).copied()
        }

        fn marked(&self, words: &BTreeSet<String>, known: &mut Known) -> Vec<Running> {
            let mut state = self.state();
            let State {
                running,
                marks,
                reads,
                ..
            } = &mut *state;
            known.look(
                running.keys().copied().collect(),
                |new| {
                    reads.push(new.to_vec());
                    new.iter()
                        .filter(|pid| marks.get(pid).is_some_and(|w| words.contains(w)))
                        .map(|pid| ran(*pid, running[pid].0))
                        .collect()
                },
                |p| {
                    running
                        .get(&p.pid)
                        .is_some_and(|(start, _)| *start == p.start)
                },
            )
        }

        fn in_group(&self, pgid: i32) -> Vec<Running> {
            let state = self.state();
            let all = state.running.iter().filter(|(_, (_, g))| *g == pgid);
            all.map(|(pid, (start, _))| ran(*pid, *start)).collect()
        }

        /// One whose parent has ended is nobody's child.
        fn descended(&self, pids: &BTreeSet<i32>) -> Vec<Running> {
            let state = self.state();
            let mut look: Vec<i32> = pids.iter().copied().collect();
            let mut found = BTreeMap::new();
            while let Some(pid) = look.pop() {
                if !state.running.contains_key(&pid) {
                    continue;
                }
                for (child, _) in state.parents.iter().filter(|(_, of)| **of == pid) {
                    let Some((start, _)) = state.running.get(child) else {
                        continue;
                    };
                    let old = pids.contains(child) || found.contains_key(child);
                    if !old && !state.hosts.contains(child) {
                        found.insert(*child, ran(*child, *start));
                        look.push(*child);
                    }
                }
            }
            found.into_values().collect()
        }

        fn standing_in(&self, folder: &Path) -> Vec<Running> {
            let state = self.state();
            let all = state.running.iter().filter(|(pid, _)| {
                let at = state.folders.get(pid);
                at.is_some_and(|at| at.starts_with(folder))
            });
            all.map(|(pid, (start, _))| ran(*pid, *start)).collect()
        }

        fn signal(&self, process: &Running, signal: Signal) -> nix::Result<()> {
            self.say(format!("{signal} {}", process.pid));
            let mut state = self.state();
            if state.refuses.contains(&process.pid) {
                return Err(nix::errno::Errno::EPERM);
            }
            let outlives = match state.outlives.get(&process.pid) {
                Some(Signal::SIGKILL) => true,
                Some(most) => *most == signal,
                None => false,
            };
            if !outlives {
                state.running.remove(&process.pid);
            }
            Ok(())
        }

        fn now(&self) -> Instant {
            let state = self.state();
            state.base + state.at
        }

        fn pause(&self, pause: Duration) {
            let mut state = self.state();
            state.at += pause;
            let at = state.at;
            let later = std::mem::take(&mut state.later);
            let (starts, waits): (Vec<_>, Vec<_>) =
                later.into_iter().partition(|(from, ..)| *from <= at);
            state.later = waits;
            for (_, pid, word) in starts {
                state.running.insert(pid, (START, pid));
                state.marks.insert(pid, word);
            }
        }
    }

    impl Host {
        /// The programs whose child call this host stands in for, each
        /// answered as [`Host::running`] says, and each release command as
        /// [`Host::answering`] says.
        pub(crate) fn programs(self: &Arc<Self>) -> crate::programs::Programs {
            crate::programs::Programs::new(self.clone(), None, self.clone())
        }

        /// A release command run: kept, and answered by the next answer
        /// given, a pass where none is left.
        fn release(&self, command: &Command) -> weir_bounded::Ended {
            let argv: Vec<String> = std::iter::once(command.get_program())
                .chain(command.get_args())
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            self.say(format!("release {}", argv.join(" ")));
            let mut state = self.state();
            state.released.push(Released {
                argv,
                cwd: command.get_current_dir().map(Path::to_path_buf),
                env: command
                    .get_envs()
                    .filter_map(|(k, v)| {
                        Some((
                            k.to_string_lossy().into_owned(),
                            v?.to_string_lossy().into_owned(),
                        ))
                    })
                    .collect(),
            });
            let out = state.answers.pop_front().unwrap_or(Output {
                status: ExitStatus::from_raw(0),
                stdout: Vec::new(),
                stderr: Vec::new(),
            });
            weir_bounded::Ended {
                status: Some(out.status),
                stopped: None,
                stdout: out.stdout,
                stderr: out.stderr,
                stdout_cut: false,
                stderr_cut: false,
            }
        }
    }

    /// The child call that this host stands in for: each call answered
    /// as [`Host::running`] says; a command a test gave no answer for fails
    /// the test, naming it, as a unit starts none.
    impl weir_resident::children::Run for Host {
        fn output(
            &self,
            call: weir_resident::children::Call,
            _: &weir_resident::children::Halt,
        ) -> std::io::Result<weir_bounded::Ended> {
            let command = call.command();
            if call.what() == "release" {
                return Ok(self.release(command));
            }
            let mut runs = self.runs.lock().expect("the fake's answer");
            let Some(answer) = runs.as_mut() else {
                let argv: Vec<String> = std::iter::once(command.get_program())
                    .chain(command.get_args())
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect();
                panic!("a unit ran `{}` with no answer given", argv.join(" "));
            };
            // A bash that enters a toolchain for a step writes the environment
            // that its command starts in beside the script: here the one it was
            // given, where `answer` writes none of its own.
            let args: Vec<_> = command.get_args().collect();
            if let [c, shell, script, _, ..] = args[..] {
                if c == "-c" && shell.to_string_lossy().contains("$0.env") {
                    let given = command.get_envs().filter_map(|(k, v)| Some((k, v?)));
                    let wrote: String = given
                        .map(|(k, v)| format!("{}={}\0", k.to_string_lossy(), v.to_string_lossy()))
                        .collect();
                    std::fs::write(format!("{}.env", script.to_string_lossy()), wrote)?;
                }
            }
            let out = answer(command, call.input())?;
            Ok(weir_bounded::Ended {
                status: Some(out.status),
                stopped: None,
                stdout: out.stdout,
                stderr: out.stderr,
                stdout_cut: false,
                stderr_cut: false,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{append, unroomed, Host, Script, Supervises, Supervisor, BOOT, START};
    use super::groups::Process;
    use super::{
        dir_name, flat_name, hold, log_end, read_ended, write_atomic, Ended, ReleaseWith, Request,
        RunState, Runs,
    };
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    /// What a release command that failed said holds no secret that it was
    /// given, one that the cut falls inside among them.
    #[test]
    fn a_failed_releases_words_hold_no_secret() {
        crate::in_kit(|kit, _| {
            let log = kit.state().join("release.log");
            let made = "made-up-by-this-test";
            let env = BTreeMap::from([("CACHE_PASSWORD".to_string(), made.to_string())]);
            std::fs::write(&log, format!("refused {made}\n")).unwrap();
            let none = || Some(Vec::new());
            assert_eq!(log_end(&log, &env, none()), "refused [redacted]");
            let gave = Some(vec![("SHELL_PASSWORD".to_string(), made.to_string())]);
            let (nothing, by_toolchain) = (BTreeMap::new(), log_end(&log, &BTreeMap::new(), gave));
            assert_eq!(by_toolchain, "refused [redacted]");
            let unknown = log_end(&log, &nothing, None);
            assert!(unknown.ends_with("release.log") && !unknown.contains(made));
            std::fs::write(&log, format!("{made}{}", "x".repeat(1995))).unwrap();
            let said = log_end(&log, &env, none());
            assert!(said.len() == 2000 && !said.contains("test"), "{said}");
        })
    }

    /// A request to run `script` in `place` under `sh`, with `limit`.
    fn request(place: &Path, script: &str, limit: Option<u64>) -> Request {
        Request {
            argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
            cwd: place.to_path_buf(),
            env: BTreeMap::from([("PATH".into(), "/usr/bin:/bin".into())]),
            limit,
            grace: 1,
            meta: serde_json::Value::Null,
            release: None,
            watch: None,
            check_variable: None,
            cgroup: None,
            door: None,
        }
    }

    /// `request` with the watch `script` run beside it.
    fn watched(place: &Path, script: &str, watch: &str) -> Request {
        Request {
            watch: Some(vec!["/bin/sh".into(), "-c".into(), watch.into()]),
            ..request(place, script, Some(60))
        }
    }

    /// `request` with the release command `script`.
    fn releasing(place: &Path, script: &str, release: &str) -> Request {
        Request {
            release: Some(vec!["/bin/sh".into(), "-c".into(), release.into()]),
            ..request(place, script, None)
        }
    }

    /// The run of the place `name` as [`Runs::start`] leaves it for its
    /// supervisor: its directory, holding `request`.
    fn laid(runs: &Runs, name: &str, request: &Request) -> PathBuf {
        let dir = runs.dir(name);
        std::fs::create_dir_all(&dir).unwrap();
        write_atomic(
            &dir.join("request.json"),
            &serde_json::to_vec(request).unwrap(),
        )
        .unwrap();
        dir
    }

    /// How the run in `dir` ended, as its supervisor wrote it.
    fn ended(dir: &Path) -> Ended {
        read_ended(dir)
            .unwrap()
            .expect("the supervisor wrote a result")
    }

    /// The milliseconds between two times a run's files note.
    fn apart(from: &str, to: &str) -> i64 {
        let at = |t: &str| chrono::DateTime::parse_from_rfc3339(t).unwrap();
        (at(to) - at(from)).num_milliseconds()
    }

    /// The runs of `root`, all their processes those of a fake host.
    fn faked(root: &Path) -> (Runs, Arc<Host>) {
        let host = Host::new();
        let runs = Runs::new(root, "sluice".into(), host.programs()).with_processes(host.clone());
        (runs, host)
    }

    /// The group the run of `name` holds, as its supervisor wrote it.
    fn pgid(runs: &Runs, name: &str) -> String {
        let text = std::fs::read_to_string(runs.dir(name).join("pgid")).unwrap();
        text.split_whitespace().next().unwrap().to_string()
    }

    const SECOND: Duration = Duration::from_secs(1);

    /// The run of the place `name` as its supervisor leaves its directory:
    /// its request, and each of `files`.
    fn left(runs: &Runs, name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = runs.dir(name);
        std::fs::create_dir_all(&dir).unwrap();
        let request = Request {
            argv: vec!["/usr/bin/true".into()],
            cwd: dir.clone(),
            env: Default::default(),
            limit: Some(10),
            grace: 1,
            meta: serde_json::Value::Null,
            release: None,
            watch: None,
            check_variable: None,
            cgroup: None,
            door: None,
        };
        write_atomic(
            &dir.join("request.json"),
            &serde_json::to_vec(&request).unwrap(),
        )
        .unwrap();
        for (file, text) in files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        dir
    }

    /// A run's state and its start are read from its supervisor's files,
    /// running nothing. A place with no run has none, and reads as lost, as
    /// a run whose folder is gone does. A run whose supervisor holds its
    /// lock goes, whatever its directory holds, and is found with the start
    /// the supervisor noted; once the supervisor lets go, its own result is
    /// read. A run whose supervisor let go with no result is lost.
    #[test]
    fn a_runs_state_and_start_are_read_from_its_supervisors_files() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "state");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            assert_eq!(runs.found("p1").unwrap(), None);
            assert_eq!(runs.state("p1").unwrap(), RunState::Lost);

            let ended = r#"{"exit":3,"signal":null,"timed_out":false,"started":"2026-11-13T09:00:00.000Z","ended":"2026-11-13T09:00:01.500Z"}"#;
            let dir = left(
                &runs,
                "p1",
                &[
                    ("started", "2026-11-13T09:00:00.000Z\n"),
                    ("result.json", ended),
                ],
            );
            let supervisor = std::fs::File::create(dir.join("lock")).unwrap();
            supervisor.lock().unwrap();
            assert_eq!(runs.state("p1").unwrap(), RunState::Running);
            assert_eq!(
                runs.found("p1").unwrap().as_deref(),
                Some("2026-11-13T09:00:00.000Z")
            );
            drop(supervisor);
            match runs.state("p1").unwrap() {
                RunState::Finished(e) => {
                    assert_eq!(e.exit, Some(3), "its own result: {e:?}");
                    assert!(!e.passed());
                }
                other => panic!("{other:?}"),
            }
            assert_eq!(
                runs.found("p1").unwrap().as_deref(),
                Some("2026-11-13T09:00:00.000Z")
            );

            let dir = left(&runs, "p2", &[]);
            std::fs::File::create(dir.join("lock")).unwrap();
            assert_eq!(runs.state("p2").unwrap(), RunState::Lost);

            std::fs::remove_dir_all(runs.dir("p1")).unwrap();
            assert_eq!(runs.state("p1").unwrap(), RunState::Lost);
            assert_eq!(runs.found("p1").unwrap(), None);
        })
    }

    /// A run of the place `name` that has ended, its request carrying a
    /// release command that writes `marker`, in the working copy `cwd`.
    fn ended_run(runs: &Runs, name: &str, cwd: &Path, marker: &Path) {
        let dir = runs.dir(name);
        std::fs::create_dir_all(&dir).unwrap();
        let request = Request {
            argv: vec!["/usr/bin/true".into()],
            cwd: cwd.to_path_buf(),
            env: Default::default(),
            limit: Some(10),
            grace: 1,
            meta: serde_json::Value::Null,
            release: Some(vec!["/usr/bin/touch".into(), marker.display().to_string()]),
            watch: None,
            check_variable: None,
            cgroup: None,
            door: None,
        };
        write_atomic(
            &dir.join("request.json"),
            &serde_json::to_vec(&request).unwrap(),
        )
        .unwrap();
        let ended = r#"{"exit":0,"signal":null,"timed_out":false,"started":"","ended":""}"#;
        write_atomic(&dir.join("result.json"), ended.as_bytes()).unwrap();
    }

    /// A pool's job reads its run's end and exits with no drop: the
    /// supervisor that it started, which wrote the end, is waited for once
    /// the run reads as finished, so its record leaves the folder of the
    /// job's children.
    #[test]
    fn a_pool_supervisor_is_let_go_once_its_run_has_ended() {
        crate::in_kit(|kit, programs| {
            use std::os::unix::fs::PermissionsExt as _;
            let program = kit.state().join("ends-its-run");
            std::fs::write(
                &program,
                "#!/bin/sh\nprintf '%s' '{\"exit\":0,\"signal\":null,\"timed_out\":false,\
                 \"started\":\"\",\"ended\":\"\"}' > \"$2/result.part\"\n\
                 mv \"$2/result.part\" \"$2/result.json\"\nexec sleep 1\n",
            )
            .unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            let runs = Runs::new(
                kit.state(),
                program,
                crate::programs::Programs::new(
                    programs.run().clone(),
                    None,
                    Arc::new(super::DirectSupervisors::new(kit.state())),
                ),
            );
            runs.start(
                "p1",
                &request(&kit.state().join("place"), "true", None),
                unroomed(),
            )
            .unwrap();
            let records = kit.state().join(weir_resident::children::record::FOLDER);
            let named = || std::fs::read_dir(&records).unwrap().count();
            assert_eq!(named(), 1, "the supervisor runs, recorded");
            assert!(matches!(runs.state("p1").unwrap(), RunState::Finished(_)));
            assert_eq!(named(), 0, "the supervisor's record is left");
        })
    }

    /// A run's release command goes to the child call that the runs are
    /// given as a call of its own: the word `release`, its program and its
    /// arguments, in its working copy, to the request's limit and with its
    /// grace, which the child call holds it to.
    #[test]
    fn a_release_gives_its_call_its_limit_and_its_grace() {
        use weir_resident::children::{Call, Ended, Halt, Run};
        use weir_resident::kit::{Answer, Called, Scripted};
        /// The kit's scripted child call, each call's folder, limit and
        /// grace kept.
        struct Reading {
            scripted: Scripted,
            seen: std::sync::Mutex<Vec<(Option<PathBuf>, Duration, Duration)>>,
        }
        impl Run for Reading {
            fn output(&self, call: Call, halt: &Halt) -> std::io::Result<Ended> {
                self.seen.lock().unwrap().push((
                    call.command().get_current_dir().map(Path::to_path_buf),
                    call.limit(),
                    call.grace(),
                ));
                self.scripted.output(call, halt)
            }
        }
        crate::in_kit(|kit, _| {
            let place = kit.state().join("place");
            std::fs::create_dir_all(&place).unwrap();
            let scripted = kit.scripted();
            scripted.script("/bin/sh", &["-c", "make clean"], Answer::code(0));
            let reading = Arc::new(Reading {
                scripted: scripted.clone(),
                seen: std::sync::Mutex::default(),
            });
            let runs = Runs::new(
                kit.state(),
                "sluice".into(),
                crate::programs::Programs::new(reading.clone(), None, Host::new()),
            );
            let request = Request {
                limit: Some(30),
                grace: 5,
                ..releasing(&place, "true", "make clean")
            };
            let dir = laid(&runs, "p1", &request);
            runs.release_keeping("p1").unwrap();
            assert_eq!(
                scripted.calls(),
                [Called {
                    what: "release".into(),
                    program: "/bin/sh".into(),
                    arguments: vec!["-c".into(), "make clean".into()],
                    input: None,
                }]
            );
            assert_eq!(
                *reading.seen.lock().unwrap(),
                [(Some(place), Duration::from_secs(30), Duration::from_secs(5))]
            );
            assert!(dir.join("released").exists(), "the release is noted");
        })
    }

    /// `nothing-detached@f807c7f5fcea`: a pool's job waits for its
    /// supervisor to hold its run on the clock of the runs' `Processes`
    /// seam, here the kit's, moved by each pause. A supervisor that never
    /// takes its run fails the start with the words of one that did not
    /// start once `start_within` has passed, ended: its record is gone.
    #[test]
    fn a_pool_supervisor_that_never_holds_its_run_is_ended() {
        crate::in_kit(|kit, programs| {
            use std::os::unix::fs::PermissionsExt as _;
            let program = kit.state().join("never-holds");
            std::fs::write(&program, "#!/bin/sh\nexec sleep 600\n").unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            let host = Host::new();
            let runs = Runs::new(
                kit.state(),
                program,
                crate::programs::Programs::new(
                    programs.run().clone(),
                    None,
                    Arc::new(super::DirectSupervisors::new(kit.state())),
                ),
            )
            .with_processes(host.clone());
            let e = runs
                .start(
                    "p1",
                    &request(&kit.state().join("place"), "true", None),
                    unroomed(),
                )
                .unwrap_err();
            assert!(format!("{e:#}").contains("did not start"), "{e:#}");
            assert!(host.waited() >= runs.start_within, "{:?}", host.waited());
            let records = kit.state().join(weir_resident::children::record::FOLDER);
            let left: Vec<_> = std::fs::read_dir(&records)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert!(left.is_empty(), "the supervisor's record is left: {left:?}");
        })
    }

    /// A run given a cgroup is held in one of its own, `run-<supervisor's
    /// pid>`, holding the stated memory; once its group has ended, its end
    /// says how the kernel's memory killer ended it, as the cgroup's
    /// `memory.events` counts it, and is no pass. A run given none says no
    /// kill.
    #[test]
    fn a_runs_end_says_its_memory_kill() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "memory-kill");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let place = root.join("place");
            let base = root.join("unit");
            std::fs::create_dir_all(&base).unwrap();
            let held = Request {
                cgroup: Some(crate::cgroups::Held {
                    base: base.clone(),
                    memory: Some(64 << 20),
                }),
                door: None,
                ..request(&place, "allocate", None)
            };
            let dir = laid(&runs, "p1", &held);
            let cgroup = base.join(format!("run-{}", std::process::id()));
            let events = cgroup.join("memory.events");
            let mut supervisor = Supervisor::new([Script::exits(SECOND, 137).doing(
                SECOND / 2,
                append(&events, "oom 1\noom_kill 2\noom_group_kill 1\n"),
            )]);
            hold(&dir, &mut supervisor).unwrap();
            assert_eq!(
                std::fs::read_to_string(cgroup.join("memory.max")).unwrap(),
                "67108864"
            );
            let e = ended(&dir);
            assert_eq!(
                e.memory_kill,
                Some(crate::cgroups::MemoryKill {
                    limit: Some(64 << 20)
                })
            );
            assert!(!e.passed());

            let dir = laid(&runs, "p2", &request(&place, "true", None));
            hold(&dir, &mut Supervisor::new([Script::exits(SECOND, 0)])).unwrap();
            let e = ended(&dir);
            assert_eq!(e.memory_kill, None);
            assert!(e.passed());
        })
    }

    /// The supervisor notes when the output grew, as its length and the
    /// time, at most once a second while the command runs and once more as
    /// it ends; a run whose supervisor noted none has none.
    #[test]
    fn a_run_notes_when_its_output_grew() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "times");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let place = root.join("place");
            let dir = laid(
                &runs,
                "p1",
                &request(&place, "echo first; sleep 1.5; echo second", None),
            );
            let out = dir.join("out.log");
            let mut supervisor = Supervisor::new([Script::exits(SECOND * 3 / 2, 0)
                .doing(Duration::ZERO, append(&out, "first\n"))
                .doing(SECOND * 3 / 2, append(&out, "second\n"))]);
            hold(&dir, &mut supervisor).unwrap();
            let times = runs.times("p1").unwrap();
            let lens: Vec<u64> = times.iter().map(|(len, _)| *len).collect();
            assert_eq!(lens, [6, 13], "{times:?}");
            assert_eq!(apart(&times[0].1, &times[1].1), 1500, "{times:?}");
            assert_eq!(runs.times("none").unwrap(), []);
        })
    }

    /// A run's processes are read from the host: a leader's busy child and
    /// a child that holds a hundred megabytes, each found among the
    /// leader's descendants with its CPU time and its resident memory, so
    /// the run counts both. The child holds its megabytes until the group
    /// is ended, and the run is read once a second until it counts both,
    /// which the host's load only delays: the test fails at its limit
    /// alone (`a-gate-test-asserts-no-real-time-bound`).
    #[test]
    fn a_runs_processes_are_read_from_the_host() {
        use super::figures::{sample, Measures};
        use std::os::unix::process::CommandExt as _;
        const READINGS: usize = 300;
        let mut leader = std::process::Command::new("/bin/sh")
            .args([
                "-c",
                "/bin/sh -c 'while :; do :; done' & \
                 /bin/sh -c 'x=$(head -c 100000000 /dev/zero | tr \"\\0\" a); sleep 600' & \
                 wait",
            ])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .process_group(0)
            .spawn()
            .unwrap();
        let counts_both = |m: &Measures| {
            m.clone()
                .measured()
                .figures
                .is_some_and(|f| f.cpu_ms >= 1_000 && f.peak_memory >= 90_000_000)
        };
        let mut measures = Measures::new(false);
        for _ in 0..READINGS {
            std::thread::sleep(SECOND);
            measures.read(&sample(leader.id(), None));
            if counts_both(&measures) {
                break;
            }
        }
        // SAFETY: killpg ends the test's own group of processes.
        unsafe {
            libc::killpg(leader.id() as i32, libc::SIGKILL);
        }
        let _ = leader.wait();
        let measured = measures.measured();
        let run = measured.figures.expect("a reading");
        assert!(run.cpu_ms >= 1_000, "{measured:?}");
        assert!(run.peak_memory >= 90_000_000, "{measured:?}");
    }

    /// What the `result.json` of a run of three and a half seconds keeps,
    /// `seen` giving its processes at each second's reading: a moon run's,
    /// its leader moon's own process and its checks named by `MOON_TARGET`.
    fn measured_by_check(
        name: &'static str,
        seen: impl FnMut(Duration) -> Vec<super::figures::Seen> + Send + 'static,
    ) -> super::Measured {
        measured_as(name, Some("MOON_TARGET"), seen)
    }

    /// [`measured_by_check`] of a run whose processes are told apart by
    /// `variable`, or none, a run of one check.
    fn measured_as(
        name: &'static str,
        variable: Option<&'static str>,
        seen: impl FnMut(Duration) -> Vec<super::figures::Seen> + Send + 'static,
    ) -> super::Measured {
        crate::in_kit(move |kit, programs| {
            let root = scratch(kit.state(), name);
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let place = root.join("place");
            let request = Request {
                check_variable: variable.map(str::to_string),
                ..request(&place, "moon run", None)
            };
            let dir = laid(&runs, "p1", &request);
            let mut supervisor = Supervisor::new([Script::exits(SECOND * 7 / 2, 0)]).reading(seen);
            hold(&dir, &mut supervisor).unwrap();
            ended(&dir).measured
        })
    }

    /// A process as a reading sees it.
    fn process(
        pid: u32,
        parent: Option<u32>,
        read: super::figures::Read,
        resident: u64,
        cpu_ms: u64,
    ) -> super::figures::Seen {
        super::figures::Seen {
            pid,
            parent,
            read,
            resident,
            cpu_ms,
        }
    }

    /// moon runs `a:build`, busy, and `b:test`, holding memory, at once:
    /// each reading of a second counts a process toward the check its
    /// nearest ancestor names by `MOON_TARGET`, itself included, and moon's
    /// own process toward none; the largest sum each check reached, and the
    /// run's, are written into `result.json`.
    #[test]
    fn a_runs_checks_are_measured_by_their_own_processes() {
        use super::figures::Read::{Check, NoCheck};
        use super::Figures;
        let measured = measured_by_check("by-check", |at| {
            let s = at.as_secs();
            vec![
                // moon itself.
                process(100, None, NoCheck, 50, 10),
                // `a:build`'s process and a child of it that names no
                // check of its own, each using two cores.
                process(101, Some(100), Check("a:build".into()), 1_000, 2_000 * s),
                process(102, Some(101), NoCheck, 3_000, 2_000 * s),
                // `b:test`, which holds less memory as it goes.
                process(103, Some(100), Check("b:test".into()), 9_000 / s, 100 * s),
            ]
        });
        assert_eq!(
            measured.checks,
            BTreeMap::from([
                (
                    "a:build".to_string(),
                    Figures {
                        cpu_ms: 12_000,
                        peak_memory: 4_000
                    }
                ),
                (
                    "b:test".to_string(),
                    Figures {
                        cpu_ms: 300,
                        peak_memory: 9_000
                    }
                ),
            ])
        );
        assert_eq!(
            measured.figures,
            Some(Figures {
                cpu_ms: 12_310,
                peak_memory: 13_050
            })
        );
        assert_eq!(measured.unmeasured, None);
    }

    /// Under moon, a host whose reads of its processes' environments come
    /// back empty, and one that refuses a single process's read in one
    /// reading of three, each keep the run's figures, every process
    /// counted, and no check's: each check's are absent, with the reason
    /// that the host hides them, never a zero or a share of the run's.
    #[test]
    fn a_host_that_hides_environments_keeps_the_runs_figures_alone() {
        use super::figures::Read::{Check, Hidden, NoCheck};
        use super::{Figures, HIDDEN};
        let hiding = measured_by_check("hiding", |at| {
            let s = at.as_secs();
            vec![
                process(100, None, Hidden, 50, 10),
                process(101, Some(100), Hidden, 1_000, 2_000 * s),
                process(102, Some(100), Hidden, 2_000, 100 * s),
            ]
        });
        assert_eq!(
            hiding,
            super::Measured {
                figures: Some(Figures {
                    cpu_ms: 6_310,
                    peak_memory: 3_050
                }),
                checks: BTreeMap::new(),
                unmeasured: Some(HIDDEN.into()),
            }
        );
        // `b:test`'s read is refused at the second reading alone: what the
        // first reading told of each check is not kept.
        let refused = measured_by_check("refused", |at| {
            let s = at.as_secs();
            let b = match s {
                2 => Hidden,
                _ => Check("b:test".into()),
            };
            vec![
                process(100, None, NoCheck, 50, 10),
                process(101, Some(100), Check("a:build".into()), 1_000, 2_000 * s),
                process(102, Some(100), b, 2_000, 100 * s),
            ]
        });
        assert_eq!(
            refused,
            super::Measured {
                figures: Some(Figures {
                    cpu_ms: 6_310,
                    peak_memory: 3_050
                }),
                checks: BTreeMap::new(),
                unmeasured: Some(HIDDEN.into()),
            }
        );
    }

    /// A process that ended before its read, or as it was read, decides
    /// nothing: its parent's check keeps its figures and the host is not
    /// taken to hide environments. A command run, a run of one check, reads
    /// no environment, so readings that would come back empty keep every
    /// process's figures for it.
    #[test]
    fn a_process_that_ends_as_it_is_read_decides_nothing() {
        use super::figures::Read::{Check, Ended, Hidden, NoCheck};
        use super::Figures;
        let ending = measured_by_check("ending", |at| {
            let s = at.as_secs();
            vec![
                process(100, None, NoCheck, 50, 10),
                process(101, Some(100), Check("a:build".into()), 1_000, 2_000 * s),
                // A child of `a:build` that ended as the second reading
                // read it, and is gone by the third.
                process(102, Some(101), NoCheck, 500, 100 * s),
            ]
            .into_iter()
            .filter(|p| !(p.pid == 102 && s == 3))
            .map(|mut p| {
                if p.pid == 102 && s == 2 {
                    p.read = Ended;
                }
                p
            })
            .collect()
        });
        assert_eq!(
            ending,
            super::Measured {
                figures: Some(Figures {
                    cpu_ms: 6_010,
                    peak_memory: 1_550
                }),
                checks: BTreeMap::from([(
                    "a:build".to_string(),
                    Figures {
                        cpu_ms: 6_000,
                        peak_memory: 1_500
                    }
                )]),
                unmeasured: None,
            }
        );
        let command = measured_as("command", None, |at| {
            let s = at.as_secs();
            vec![
                process(100, None, Hidden, 50, 10),
                process(101, Some(100), Hidden, 1_000, 2_000 * s),
            ]
        });
        assert_eq!(
            command,
            super::Measured {
                figures: Some(Figures {
                    cpu_ms: 6_010,
                    peak_memory: 1_050
                }),
                checks: BTreeMap::new(),
                unmeasured: None,
            }
        );
    }

    /// A run over its time limit has its group ended at the limit and is
    /// recorded as timed out, which is no pass
    /// (`a-run-past-its-time-limit-ends-and-reads-as-failed`).
    #[test]
    fn a_run_over_its_limit_is_ended_and_timed_out() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "limit");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let dir = laid(
                &runs,
                "p1",
                &request(&root.join("place"), "sleep 300", Some(1)),
            );
            let mut supervisor = Supervisor::new([Script::runs()]);
            hold(&dir, &mut supervisor).unwrap();
            let e = ended(&dir);
            assert!(e.timed_out, "{e:?}");
            assert!(!e.passed());
            assert_eq!((e.exit, e.signal), (None, Some(libc::SIGTERM)), "{e:?}");
            assert_eq!(supervisor.log(), ["0ns spawn /bin/sh", "1s end 100"]);
            assert_eq!(apart(&e.started, &e.ended), 1000, "{e:?}");
        })
    }

    /// A command that cannot start ends the run with the reason, read as
    /// no pass, and its watch is ended.
    #[test]
    fn a_command_that_cannot_start_fails_with_its_reason() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "missing");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let mut req = watched(&root.join("place"), "", "echo ready; exec sleep 300");
            req.argv = vec!["/nonexistent/check".into()];
            let dir = laid(&runs, "p1", &req);
            let ready = append(&dir.join("watch.out"), "ready\n");
            let mut supervisor = Supervisor::new([
                Script::runs().doing(Duration::ZERO, ready),
                Script::refused(),
            ]);
            hold(&dir, &mut supervisor).unwrap();
            let e = ended(&dir);
            assert!(!e.passed());
            assert!(e.error.unwrap().contains("/nonexistent/check"));
            assert_eq!(
                supervisor.log(),
                [
                    "0ns spawn /bin/sh",
                    "0ns spawn /nonexistent/check",
                    "0ns end 100"
                ]
            );
        })
    }

    /// A watch that takes a second to write its first line is ready before
    /// the command starts; the run passes, and the watch, in a group of its
    /// own, is ended a second after the run's group.
    #[test]
    fn a_watch_is_ready_before_the_command_starts_and_ends_after_it() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "watch-ready");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let dir = runs.dir("p1");
            let out = dir.join("watch.out");
            let dir = laid(
                &runs,
                "p1",
                &watched(
                    &root.join("place"),
                    &format!("grep -q . '{}'", out.display()),
                    "sleep 1; echo ready; exec sleep 300",
                ),
            );
            let seen = Arc::new(std::sync::Mutex::new(String::new()));
            let saw = {
                let (seen, out) = (seen.clone(), out.clone());
                move || *seen.lock().unwrap() = std::fs::read_to_string(&out).unwrap()
            };
            let (watch_group, named) = (
                dir.join("watch.pgid"),
                Arc::new(std::sync::Mutex::new(String::new())),
            );
            let names = {
                let (named, file) = (named.clone(), watch_group.clone());
                move || *named.lock().unwrap() = std::fs::read_to_string(&file).unwrap()
            };
            let mut supervisor = Supervisor::new([
                Script::runs().doing(SECOND, append(&out, "ready\n")),
                Script::exits(SECOND / 2, 0)
                    .doing(Duration::ZERO, saw)
                    .doing(Duration::ZERO, names),
            ]);
            hold(&dir, &mut supervisor).unwrap();
            assert_eq!(
                *seen.lock().unwrap(),
                "ready\n",
                "the command started first"
            );
            assert!(ended(&dir).passed());
            assert!(!dir.join("watch-error").exists());
            assert_eq!(
                supervisor.log(),
                // The checks ended by themselves: what was left of their
                // group went as their end was looked at, and only the
                // watch is ended.
                ["0ns spawn /bin/sh", "1s spawn /bin/sh", "2.5s end 100"]
            );
            let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
            assert_eq!(
                (named.lock().unwrap().clone(), read("pgid")),
                (
                    format!("100 {START} {BOOT}\n"),
                    format!("101 {START} {BOOT}\n")
                )
            );
            assert!(!watch_group.exists(), "the ended watch is still named");
        })
    }

    /// A watch that exits before writing a line, or writes none in ten
    /// seconds, is ended and said in `watch-error`, with what it wrote to
    /// its errors and how it ended, and the command runs all the same.
    #[test]
    fn a_watch_that_never_gets_ready_is_said_and_the_run_goes_on() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "watch-never");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let place = root.join("place");
            let watch = "echo 'no log here' >&2; exit 1";
            let dir = laid(&runs, "p1", &watched(&place, "echo ran > ran", watch));
            let words = append(&dir.join("watch.err"), "no log here\n");
            let mut supervisor = Supervisor::new([
                Script::exits(Duration::ZERO, 1).doing(Duration::ZERO, words),
                Script::exits(Duration::ZERO, 0),
            ]);
            hold(&dir, &mut supervisor).unwrap();
            assert!(ended(&dir).passed());
            let said = std::fs::read_to_string(dir.join("watch-error")).unwrap();
            assert_eq!(said, "sh: exited 1 before it was ready: no log here");
            assert!(!dir.join("watch.pgid").exists());
            assert_eq!(
                supervisor.log(),
                // The watch and the checks each ended by themselves, so
                // neither is ended: what was left of each group went as its
                // end was looked at.
                ["0ns spawn /bin/sh", "0ns spawn /bin/sh"]
            );

            let dir = laid(
                &runs,
                "p2",
                &watched(&place, "echo ran > ran", "exec sleep 300"),
            );
            let mut supervisor =
                Supervisor::new([Script::runs(), Script::exits(Duration::ZERO, 0)]);
            hold(&dir, &mut supervisor).unwrap();
            assert!(ended(&dir).passed());
            let said = std::fs::read_to_string(dir.join("watch-error")).unwrap();
            assert_eq!(said, "sh: wrote no line in 10 s");
            assert!(!dir.join("watch.pgid").exists());
            assert_eq!(
                supervisor.log(),
                ["0ns spawn /bin/sh", "10s end 100", "10s spawn /bin/sh"]
            );
        })
    }

    /// A run whose supervisor's start is not yet heard reads as starting,
    /// never as lost, and once its start is heard and its supervisor holds
    /// it, as going.
    #[test]
    fn a_run_reads_as_starting_until_its_outcome() {
        /// Supervisors whose start is heard once the test says so.
        #[derive(Default)]
        struct Answering(std::sync::atomic::AtomicBool);
        impl super::Supervisors for Answering {
            fn start(
                &self,
                _: &str,
                _: &Path,
                _: weir_resident::children::Call,
                _: Duration,
                _: &dyn super::Processes,
                _: super::Holding,
            ) -> anyhow::Result<()> {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            }
            fn starting(&self, _: &Path) -> bool {
                self.0.load(std::sync::atomic::Ordering::SeqCst)
            }
            fn end(&self, _: &Path) {}
            fn ended(&self, _: &Path) {}
        }
        crate::in_kit(|kit, programs| {
            let answering = Arc::new(Answering::default());
            let runs = Runs::new(
                kit.state(),
                "sluice".into(),
                crate::programs::Programs::new(programs.run().clone(), None, answering.clone()),
            );
            runs.start(
                "p1",
                &request(&kit.state().join("place"), "true", None),
                unroomed(),
            )
            .unwrap();
            assert_eq!(runs.state("p1").unwrap(), RunState::Starting);
            assert_eq!(runs.state("p1").unwrap(), RunState::Starting, "never lost");
            // The supervisor holds its run, and its start is heard.
            let lock = std::fs::File::create(runs.dir("p1").join("lock")).unwrap();
            lock.lock().unwrap();
            answering
                .0
                .store(false, std::sync::atomic::Ordering::SeqCst);
            assert_eq!(runs.state("p1").unwrap(), RunState::Running);
        })
    }

    /// A run whose supervisor stopped with no result is lost, and its
    /// group and its watch's are ended
    /// (`a-run-whose-executor-stopped-has-no-outcome`).
    #[test]
    fn a_run_whose_supervisor_died_is_lost_and_ended() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "lost");
            let (runs, host) = faked(&root);
            let dir = laid(
                &runs,
                "p1",
                &request(&root.join("place"), "sleep 300", None),
            );
            std::fs::write(dir.join("lock"), "4100\n").unwrap();
            for (file, group) in [("pgid", 4101), ("watch.pgid", 4102)] {
                std::fs::write(dir.join(file), format!("{group} {START} {BOOT}\n")).unwrap();
                host.has(group, START, group);
            }
            assert_eq!(runs.state("p1").unwrap(), RunState::Lost);
            assert_eq!(host.log(), ["end 4101", "end 4102"]);
        })
    }

    /// A group is ended by its file only where a process the file names
    /// still runs in it: its first process, or, that one ended, another. A
    /// number alone, as an earlier sluice wrote, a later process of the same
    /// number, another boot of the machine, and a named process that has
    /// moved to another group end nothing, and the place and the number are
    /// said. A number nothing has is passed over in silence.
    #[test]
    fn a_group_is_ended_only_where_it_is_still_the_one_written_down() {
        // What the file holds, the processes that run, and whether the
        // group 4101 is ended, where it is there.
        type Case<'a> = (&'a str, String, &'a [(i32, u64, i32)], Option<bool>);
        const LATER: u64 = START + 9;
        let named = format!("4101 {START} {BOOT}\n");
        let more = format!("{named}4103 {LATER}\n");
        let cases: [Case; 9] = [
            (
                "its first process runs",
                named.clone(),
                &[(4101, START, 4101)],
                Some(true),
            ),
            (
                "another it names runs",
                more.clone(),
                &[(4103, LATER, 4101)],
                Some(true),
            ),
            (
                "a number alone",
                "4101\n".into(),
                &[(4101, START, 4101)],
                Some(false),
            ),
            (
                "a later process",
                more.clone(),
                &[(4101, LATER, 4101)],
                Some(false),
            ),
            (
                "a later member",
                more.clone(),
                &[(4103, LATER + 1, 4101)],
                Some(false),
            ),
            (
                "one it does not name",
                named.clone(),
                &[(4103, LATER, 4101)],
                Some(false),
            ),
            (
                "one that moved away",
                more,
                &[(4103, LATER, 4103), (4104, LATER, 4101)],
                Some(false),
            ),
            (
                "another boot",
                format!("4101 {START} last-boot\n"),
                &[(4101, START, 4101)],
                Some(false),
            ),
            ("nothing has the number", named, &[], None),
        ];
        crate::in_kit(move |kit, _| {
            let root = scratch(kit.state(), "told-apart");
            for file in ["pgid", "watch.pgid"] {
                for (what, text, running, ends) in &cases {
                    let (runs, host) = faked(&root);
                    let dir = laid(&runs, "p1", &request(&root.join("place"), "true", None));
                    std::fs::write(dir.join(file), text).unwrap();
                    for (pid, start, group) in *running {
                        host.has(*pid, *start, *group);
                    }
                    let (removed, said) = crate::telemetry::capturing(|| runs.remove("p1"));
                    removed.unwrap();
                    let ended = host.log().contains(&"end 4101".to_string());
                    assert_eq!(ended, *ends == Some(true), "{file}: {what}");
                    let told = said
                        .iter()
                        .any(|l| l.contains("the place p1: process group 4101 "));
                    assert_eq!(told, *ends == Some(false), "{file}: {what}: {said:?}");
                }
            }
        })
    }

    /// While a run goes, its supervisor writes down the other processes of
    /// its group and of its watch's, so a group whose first process has
    /// ended is still told from another's.
    #[test]
    fn a_supervisor_writes_down_the_processes_of_its_groups() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "grouped");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let dir = laid(
                &runs,
                "p1",
                &watched(&root.join("place"), "sleep 3", "echo ready; sleep 300"),
            );
            let out = dir.join("watch.out");
            // Read while the run goes, since the watch's goes with it.
            let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
            let reads = {
                let (seen, dir) = (seen.clone(), dir.clone());
                move || {
                    for file in ["watch.pgid", "pgid"] {
                        let text = std::fs::read_to_string(dir.join(file)).unwrap();
                        seen.lock().unwrap().push(text);
                    }
                }
            };
            let mut supervisor = Supervisor::new([
                Script::runs().doing(Duration::ZERO, append(&out, "ready\n")),
                Script::exits(SECOND * 4, 0).doing(SECOND * 7 / 2, reads),
            ])
            // Each group starts another process within its first second,
            // and none reads at the run's third.
            .grouping(|at, group| match at.as_secs() {
                1 | 2 => vec![Process {
                    pid: group + 50,
                    start: START + 1,
                }],
                _ => Vec::new(),
            });
            hold(&dir, &mut supervisor).unwrap();
            let whole =
                |group: i32| format!("{group} {START} {BOOT}\n{} {}\n", group + 50, START + 1);
            assert_eq!(*seen.lock().unwrap(), [whole(100), whole(101)]);
            assert!(!dir.join("watch.pgid").exists());
        })
    }

    /// A preview's supervisor writes down each group that its command made,
    /// while a process of it is under the command, and once the command
    /// ended, by its mark: never the command's own. Any other run's writes
    /// down none.
    #[test]
    fn a_previews_supervisor_writes_down_the_groups_its_command_made() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "left");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            for (name, marked, kept) in [("p1", true, vec!["4201", "4301"]), ("p2", false, vec![])]
            {
                let mut req = request(&root.join("place"), "scripts/up", Some(60));
                if marked {
                    req.env.insert(super::left::MARK.into(), "one".into());
                }
                let dir = laid(&runs, name, &req);
                let mut supervisor = Supervisor::new([Script::exits(SECOND * 2, 0)]).leaving(
                    // Its parent ends within the first half second.
                    |at| match at.as_millis() {
                        0..500 => vec![100, 4201],
                        _ => vec![100],
                    },
                    &[
                        ("SLUICE_PREVIEW=one", 4301),
                        ("SLUICE_PREVIEW=another", 4401),
                    ],
                );
                hold(&dir, &mut supervisor).unwrap();
                let mut names: Vec<String> = std::fs::read_dir(dir.join("left"))
                    .into_iter()
                    .flatten()
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect();
                names.sort();
                assert_eq!(names, kept, "{name}");
                for id in kept {
                    let text = std::fs::read_to_string(dir.join("left").join(id)).unwrap();
                    assert_eq!(text, format!("{id} {START} {BOOT}\n"));
                }
            }
        })
    }

    /// A group that ended while the command ran is let go with its file, so a
    /// check of thousands of groups keeps none that nothing reads again.
    #[test]
    fn a_group_that_ended_under_its_command_is_let_go() {
        crate::in_kit(|kit, programs| {
            let root = scratch(kit.state(), "left-over");
            let runs = Runs::new(&root, "sluice".into(), programs.clone());
            let mut req = request(&root.join("place"), "checks", Some(60));
            req.env.insert(super::left::RUN.into(), "one".into());
            let dir = laid(&runs, "p1", &req);
            let mut supervisor = Supervisor::new([Script::exits(SECOND * 4, 0)])
                .leaving(
                    |at| match at.as_millis() {
                        0..500 => vec![100, 4201, 4301],
                        _ => vec![100],
                    },
                    &[],
                )
                .ending(4201, SECOND);
            hold(&dir, &mut supervisor).unwrap();
            assert!(!dir.join("left/4201").exists(), "it ended");
            assert!(dir.join("left/4301").exists(), "it runs");
        })
    }

    /// Each candidate's run is given a mark of its own. Its place's release
    /// ends what carries that mark before its release command, and nothing of
    /// another candidate's.
    #[test]
    fn a_candidates_release_ends_what_its_check_left_and_no_others() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-candidate");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let runs = runs.marking();
            let names = ["sluice/try/main/1", "sluice/try/main/2"];
            for (name, pid) in names.into_iter().zip([4201, 4301]) {
                let req = releasing(&place, "scripts/check", "scripts/down");
                runs.start(name, &req, unroomed()).unwrap();
                let env = runs.request(name).unwrap().env;
                host.has(pid, START, pid);
                host.marks(pid, &format!("SLUICE_RUN_ID={}", env["SLUICE_RUN_ID"]));
            }
            runs.remove(names[0]).unwrap();
            assert_eq!(
                host.log()[2..],
                ["SIGTERM 4201", "release /bin/sh -c scripts/down"]
            );
            host.outlives(4301, nix::sys::signal::Signal::SIGKILL);
            let said = format!("{:#}", runs.remove(names[1]).unwrap_err());
            assert!(said.contains("4301 program"), "{said}");
            assert_eq!(host.released().len(), 1, "its release command ran");
            assert!(runs.dir(names[1]).exists(), "its place is kept");
        })
    }

    /// A round ends what a candidate's check left in parts: it waits no longer
    /// than it is given, the place reads as ending meanwhile, and once nothing
    /// is left its release runs with no wait. One that stays is an error, and
    /// its place ends no more.
    #[test]
    fn what_a_check_left_ends_over_more_than_one_ask() {
        use nix::sys::signal::Signal;
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-parts");
            let place = root.join("place");
            let name = "sluice/try/main/1";
            let part = Duration::from_millis(500);
            for stays in [Signal::SIGTERM, Signal::SIGKILL] {
                let (runs, host) = faked(&root);
                let runs = runs.marking();
                let req = releasing(&place, "scripts/check", "scripts/down");
                runs.start(name, &req, unroomed()).unwrap();
                let env = runs.request(name).unwrap().env;
                host.has(4201, START, 4201);
                host.marks(4201, &format!("SLUICE_RUN_ID={}", env["SLUICE_RUN_ID"]));
                host.outlives(4201, stays);
                assert!(runs.ending().is_empty());
                assert!(!runs.ended_within(name, part).unwrap());
                assert_eq!(host.waited(), part);
                assert_eq!(runs.ending(), [name]);
                assert!(host.released().is_empty());
                let ended = loop {
                    match runs.clone().ended_within(name, part) {
                        Ok(false) => continue,
                        ended => break ended,
                    }
                };
                assert!(runs.ending().is_empty());
                let waited = host.waited();
                if stays == Signal::SIGTERM {
                    assert!(ended.unwrap());
                } else {
                    let said = format!("{:#}", ended.unwrap_err());
                    assert!(said.contains("4201 program"), "{said}");
                    // Given up on, it goes.
                    host.outlives(4201, Signal::SIGTERM);
                }
                runs.remove(name).unwrap();
                assert!(host.waited() - waited < part, "its release waited");
                assert_eq!(host.released().len(), 1);
            }
        })
    }

    /// A place that rounds began to end, and that a release by name freed
    /// through a binding of its own, ends no more: its branch is not held in
    /// play by it.
    #[test]
    fn a_place_that_another_binding_freed_ends_no_more() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-freed");
            let place = root.join("place");
            let name = "sluice/try/main/1";
            let (rounds, host) = faked(&root);
            let rounds = rounds.marking();
            let by_name = Runs::new(&root, "sluice".into(), host.programs())
                .with_processes(host.clone())
                .marking();
            let req = releasing(&place, "scripts/check", "scripts/down");
            rounds.start(name, &req, unroomed()).unwrap();
            let env = rounds.request(name).unwrap().env;
            host.has(4201, START, 4201);
            host.marks(4201, &format!("SLUICE_RUN_ID={}", env["SLUICE_RUN_ID"]));
            host.outlives(4201, nix::sys::signal::Signal::SIGTERM);
            assert!(!rounds.ended_within(name, SECOND).unwrap());
            assert_eq!(rounds.ending(), [name]);
            by_name.remove(name).unwrap();
            assert!(rounds.ending().is_empty(), "it reads as ending");
        })
    }

    /// A candidate's release names each process that no run of it started and
    /// that still has its checkout as its folder, ends none of them, and
    /// removes the run.
    #[test]
    fn a_candidates_release_names_what_still_has_its_checkout() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-standing");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let runs = runs.marking();
            let name = "sluice/try/main/1";
            let req = releasing(&place, "scripts/check", "scripts/down");
            runs.start(name, &req, unroomed()).unwrap();
            for (pid, folder) in [(4401, place.join("src")), (4501, root.join("other"))] {
                host.has(pid, START, pid);
                host.stands(pid, &folder);
            }
            let (removed, said) = crate::telemetry::capturing(|| runs.remove(name));
            removed.unwrap();
            assert!(!runs.dir(name).exists());
            assert_eq!(
                host.log().last().unwrap(),
                "release /bin/sh -c scripts/down"
            );
            let [line] = &said[..] else {
                panic!("{said:?}");
            };
            assert!(
                line.contains("knows: 4401 program; end only what you"),
                "{line}"
            );
        })
    }

    /// What each command of an agent left in its worktree ends with the
    /// worktree's release, before the release command and in one look at the
    /// host's processes; a process with no mark, as a person starts one,
    /// goes on. A release that fails is told that what was left has ended.
    #[test]
    fn a_worktrees_release_ends_what_each_of_its_runs_left() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-session");
            let place = root.join("place");
            let name = "session//work/agent-a";
            let started = || {
                let (runs, host) = faked(&root);
                let runs = runs.marking();
                for pid in [4201, 4301] {
                    let run = runs.next_run(name).unwrap();
                    let req = releasing(&place, "scripts/dev-up", "echo old");
                    runs.start(&run, &req, unroomed()).unwrap();
                    let env = runs.request(&run).unwrap().env;
                    host.has(pid, START, pid);
                    host.marks(pid, &format!("SLUICE_RUN_ID={}", env["SLUICE_RUN_ID"]));
                }
                host.has(4401, START, 4401);
                (runs, host)
            };
            let fresh = || ReleaseWith::Fresh(Some(releasing(&place, "true", "scripts/down")));
            let ended = ["SIGTERM 4201", "SIGTERM 4301"];

            let (runs, host) = started();
            runs.remove_all_with(name, fresh()).unwrap();
            let log = host.log();
            assert_eq!(log[2..4], ended);
            assert_eq!(log[4..], ["release /bin/sh -c scripts/down"]);
            // Each environment once, and again at the look that decides.
            assert_eq!(host.reads(), [vec![4201, 4301, 4401], vec![4401]]);

            let (runs, host) = started();
            host.answering(1, "no such process");
            let said = format!("{:#}", runs.remove_all_with(name, fresh()).unwrap_err());
            assert!(said.contains("has ended already"), "{said}");
            // Asked again, there is nothing left to end.
            runs.remove_all_with(name, fresh()).unwrap();
            assert_eq!(host.released().len(), 2);

            // One that stays keeps the place, and is named where it is freed.
            let (runs, host) = started();
            host.refuses(4301);
            let said = format!("{:#}", runs.remove_all_with(name, fresh()).unwrap_err());
            assert!(said.contains("4301 program"), "{said}");
            assert!(host.released().is_empty(), "the release command ran");
            let (freed, said) = crate::telemetry::capturing(|| runs.discard_all(name));
            freed.unwrap();
            let named = said.iter().any(|l| {
                l.contains("is freed all the same")
                    && l.ends_with("end only what you started yourself")
            });
            assert!(named, "{said:?}");
        })
    }

    /// A release command that goes on is ended once its place's failure is
    /// accepted, by any binding of this process, and the release says so. With
    /// none under way there is nothing to accept, and the next release runs
    /// its command.
    #[test]
    fn an_accepted_release_ends_its_command() {
        use std::sync::OnceLock;
        use weir_resident::children::{Call, Ended, Halt, Run, Stopped};
        /// Answers the first release command once its failure is accepted.
        struct Hangs {
            place: &'static str,
            accepts: OnceLock<Runs>,
            calls: std::sync::Mutex<usize>,
        }
        impl Run for Hangs {
            fn output(&self, _: Call, halt: &Halt) -> std::io::Result<Ended> {
                let mut calls = self.calls.lock().unwrap();
                *calls += 1;
                let hangs = *calls == 1;
                if hangs {
                    assert!(!halt.halted());
                    assert!(self.accepts.get().unwrap().accept_release(self.place));
                    assert!(halt.halted(), "the command goes on");
                }
                Ok(Ended {
                    status: Some(std::process::ExitStatus::from_raw(match hangs {
                        true => libc::SIGTERM,
                        false => 0,
                    })),
                    stopped: hangs.then_some(Stopped::Halted),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    stdout_cut: false,
                    stderr_cut: false,
                })
            }
        }
        use std::os::unix::process::ExitStatusExt as _;
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "release-accepted");
            let place = root.join("place");
            std::fs::create_dir_all(&place).unwrap();
            let name = "session//work/agent-a";
            let hangs = Arc::new(Hangs {
                place: name,
                accepts: OnceLock::new(),
                calls: Default::default(),
            });
            let programs = crate::programs::Programs::new(hangs.clone(), None, Host::new());
            let bound = || Runs::new(&root, "sluice".into(), programs.clone());
            assert!(hangs.accepts.set(bound()).is_ok());
            let runs = bound();
            let fresh = || ReleaseWith::Fresh(Some(releasing(&place, "true", "scripts/down")));
            assert!(!runs.accept_release(name), "none is under way");
            let e = runs.remove_all_with(name, fresh()).unwrap_err();
            assert!(sluice_seams::release_accepted(&e), "{e:#}");
            assert!(!runs.accept_release(name), "it is over");
            runs.remove_all_with(name, fresh()).unwrap();
            assert_eq!(*hangs.calls.lock().unwrap(), 2);
        })
    }

    /// What a preview's command left ends before the release command runs,
    /// whether or not the release command follows; one that cannot be ended
    /// keeps the run, its release command not run.
    #[test]
    fn what_a_preview_left_ends_before_its_release_command() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-first");
            let place = root.join("place");
            let started = |stays: bool| {
                let (runs, host) = faked(&root);
                let mut req = releasing(&place, "scripts/up", "scripts/down");
                req.env.insert(super::left::MARK.into(), "one".into());
                runs.start("p1", &req, unroomed()).unwrap();
                host.has(4201, START, 4201);
                host.marks(4201, "SLUICE_PREVIEW=one");
                if stays {
                    host.outlives(4201, nix::sys::signal::Signal::SIGKILL);
                }
                (runs, host)
            };
            let (runs, host) = started(false);
            runs.release_keeping("p1").unwrap();
            assert_eq!(
                host.log(),
                [
                    "supervise",
                    "SIGTERM 4201",
                    "release /bin/sh -c scripts/down"
                ]
            );
            runs.remove("p1").unwrap();

            let (runs, host) = started(false);
            runs.discard("p1").unwrap();
            assert_eq!(host.log(), ["supervise", "SIGTERM 4201"]);

            let (runs, host) = started(true);
            let said = format!("{:#}", runs.release_keeping("p1").unwrap_err());
            assert!(said.contains("4201 program"), "{said}");
            assert!(host.released().is_empty(), "the release command ran");
            assert!(runs.dir("p1").exists());
        })
    }

    /// A preview whose failed release is accepted, or whose checkout is
    /// gone, is freed though a process of it cannot be ended: the process is
    /// named, and what follows runs.
    #[test]
    fn a_preview_is_freed_though_a_process_of_it_stays() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-freed");
            let place = root.join("place");
            let started = || {
                let (runs, host) = faked(&root);
                let mut req = releasing(&place, "scripts/up", "scripts/down");
                req.env.insert(super::left::MARK.into(), "one".into());
                runs.start("p1", &req, unroomed()).unwrap();
                host.has(4201, START, 4201);
                host.marks(4201, "SLUICE_PREVIEW=one");
                host.refuses(4201);
                (runs, host)
            };
            let named = |said: &[String]| {
                said.iter()
                    .any(|l| l.contains("is freed all the same") && l.contains("4201 program"))
            };
            let (runs, host) = started();
            runs.release_keeping("p1").unwrap_err();
            let (freed, said) = crate::telemetry::capturing(|| {
                runs.end_keeping("p1")?;
                runs.discard("p1")
            });
            freed.unwrap();
            assert!(named(&said), "{said:?}");
            assert!(!runs.dir("p1").exists());
            assert!(host.released().is_empty(), "the release command ran");

            let (runs, host) = started();
            let (gone, said) = crate::telemetry::capturing(|| runs.release_gone("p1", &root));
            assert!(gone.unwrap(), "the release command ran");
            assert!(named(&said), "{said:?}");
            assert_eq!(host.released().len(), 1);
        })
    }

    /// A preview that an earlier sluice started has no mark: its release
    /// ends nothing of it, and a release command that fails is said with
    /// each process that carries its place's name, telling nobody to end what
    /// they did not start. One with a mark is told that what it does not find
    /// has ended.
    #[test]
    fn a_refused_release_names_what_an_unmarked_preview_left() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "left-named");
            let place = root.join("place");
            for marked in [false, true] {
                let (runs, host) = faked(&root);
                let mut req = releasing(&place, "scripts/up", "scripts/down");
                req.env.insert("SLUICE_PLACE".into(), "sluice-0a".into());
                if marked {
                    req.env.insert(super::left::MARK.into(), "one".into());
                }
                runs.start("p1", &req, unroomed()).unwrap();
                host.has(4201, START, 4201);
                host.marks(4201, "SLUICE_PLACE=sluice-0a");
                host.answering(1, "not permitted");
                let said = format!("{:#}", runs.release_keeping("p1").unwrap_err());
                assert!(!host.log().iter().any(|l| l.contains("4201")));
                assert_eq!(said.contains("4201 program"), !marked, "{said}");
                let only = said.contains("end only what you started yourself");
                assert_eq!(only, !marked, "{said}");
                assert_eq!(said.contains("has ended already"), marked, "{said}");
                runs.remove("p1").unwrap();
            }
        })
    }

    /// Removing a run runs its release command once, after its group has
    /// ended, with the run's place and environment; a release that fails is
    /// an error, and the next removal runs it again.
    #[test]
    fn removing_a_run_runs_its_release_once() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "release");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let req = releasing(&place, "true", "echo released >> log; test -f ok");
            runs.start("p1", &req, unroomed()).unwrap();
            assert!(matches!(runs.state("p1").unwrap(), RunState::Finished(_)));
            host.answering(1, "no ok here");
            let e = runs.remove("p1").unwrap_err();
            assert!(format!("{e:#}").contains("no ok here"), "{e:#}");
            assert!(runs.dir("p1").exists(), "a failed release removed its run");
            runs.remove("p1").unwrap();
            runs.remove("p1").unwrap();
            assert!(!runs.dir("p1").exists());
            let released = host.released();
            assert_eq!(released.len(), 2, "{released:?}");
            for r in released {
                assert_eq!(Some(&r.argv[..]), req.release.as_deref());
                assert_eq!(r.cwd.as_deref(), Some(place.as_path()));
                assert_eq!(r.env, req.env);
            }
        })
    }

    /// A release command that fails in a sandbox of macOS's is said with what
    /// it printed and with how to stop what a test left running; one that ran
    /// in none, with what it printed alone.
    #[test]
    fn a_failed_release_in_a_sandbox_says_how_to_stop_what_was_left() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "release-held");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let failed = |name: &str, held: bool| {
                let mut req = releasing(&place, "true", "scripts/down");
                if held {
                    let sandbox = ["/usr/bin/sandbox-exec", "-f", "x.sb"].map(String::from);
                    req.release.as_mut().unwrap().splice(0..0, sandbox);
                }
                runs.start(name, &req, unroomed()).unwrap();
                host.answering(1, "no such stack");
                format!("{:#}", runs.remove(name).unwrap_err())
            };
            assert!(failed("open", false).ends_with(": no such stack"));
            let said = failed("held", true);
            assert!(
                said.ends_with(
                    ": no such stack; a release command ends no process that a test left running \
                     by its process ID: have it ask the server, or what keeps it, to stop"
                ),
                "{said}"
            );
        })
    }

    /// A session's place keeps a directory per run; a second run releases
    /// nothing of the first, and removing them all ends any still running
    /// and runs the release command once.
    #[test]
    fn a_sessions_runs_are_released_once_and_only_together() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "session");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let name = "session//work/agent-a";
            let first = runs.next_run(name).unwrap();
            runs.start(
                &first,
                &releasing(&place, "echo one", "echo released"),
                unroomed(),
            )
            .unwrap();
            let second = runs.next_run(name).unwrap();
            assert_ne!(first, second);
            host.supervising(Supervises::Holds);
            runs.start(
                &second,
                &releasing(&place, "sleep 300", "echo released"),
                unroomed(),
            )
            .unwrap();
            assert!(host.released().is_empty(), "a new run released the last");
            assert!(matches!(runs.state(&first).unwrap(), RunState::Finished(_)));
            assert_eq!(runs.state(&second).unwrap(), RunState::Running);
            let going = pgid(&runs, &second);

            runs.remove_all(name).unwrap();
            assert!(
                host.log().contains(&format!("end {going}")),
                "{:?}",
                host.log()
            );
            assert_eq!(host.released().len(), 1);
            assert!(!runs.dir(&first).exists() && !runs.dir(&second).exists());
            // Again, nothing: no run is left to release.
            runs.remove_all(name).unwrap();
            runs.remove(name).unwrap();
            assert_eq!(host.released().len(), 1);
        })
    }

    /// A session's place released with a release command built now runs
    /// that command once, not the one its last run carried; given none, it
    /// runs no command, and its runs go all the same.
    #[test]
    fn a_sessions_runs_are_released_by_a_command_built_now() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "session-fresh");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let name = "session//work/agent-fresh";
            let req = releasing(&place, "true", "echo old");
            let first = runs.next_run(name).unwrap();
            runs.start(&first, &req, unroomed()).unwrap();
            let fresh = releasing(&place, "true", "echo new");
            runs.remove_all_with(name, ReleaseWith::Fresh(Some(fresh.clone())))
                .unwrap();
            let released = host.released();
            assert_eq!(released.len(), 1, "{released:?}");
            assert_eq!(Some(&released[0].argv[..]), fresh.release.as_deref());
            assert!(!runs.dir(&first).exists());

            let second = runs.next_run(name).unwrap();
            runs.start(&second, &req, unroomed()).unwrap();
            runs.remove_all_with(name, ReleaseWith::Fresh(None))
                .unwrap();
            assert_eq!(host.released().len(), 1, "a release ran");
            assert!(!runs.dir(&second).exists());
        })
    }

    /// A run ended keeping its directory has its release command run once,
    /// as a preview's release asks, or none, as a preview's free asks; a
    /// removal after the first runs that release no second time, and a
    /// discard after the second runs none.
    #[test]
    fn a_run_ended_keeping_its_directory_releases_once_or_not_at_all() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "keeping");
            let place = root.join("place");
            let (runs, host) = faked(&root);
            let req = releasing(&place, "sleep 300", "echo released");

            host.supervising(Supervises::Holds);
            runs.start("p1", &req, unroomed()).unwrap();
            let going = pgid(&runs, "p1");
            runs.release_keeping("p1").unwrap();
            assert!(
                host.log().contains(&format!("end {going}")),
                "{:?}",
                host.log()
            );
            assert_eq!(host.released().len(), 1);
            assert!(runs.dir("p1").exists(), "its directory went");
            runs.remove("p1").unwrap();
            assert_eq!(host.released().len(), 1, "its release ran again");
            assert!(!runs.dir("p1").exists());

            host.supervising(Supervises::Holds);
            runs.start("p2", &req, unroomed()).unwrap();
            let going = pgid(&runs, "p2");
            runs.end_keeping("p2").unwrap();
            assert!(
                host.log().contains(&format!("end {going}")),
                "{:?}",
                host.log()
            );
            assert!(runs.dir("p2").exists(), "its directory went");
            runs.discard("p2").unwrap();
            assert_eq!(host.released().len(), 1, "a release ran");
            assert!(!runs.dir("p2").exists());
        })
    }

    /// The folder `what` under the kit's state folder, with its place.
    fn scratch(state: &Path, what: &str) -> std::path::PathBuf {
        let root = state.join(what);
        std::fs::create_dir_all(root.join("place")).unwrap();
        root
    }

    /// A run discarded is removed with its release command never run, where
    /// its removal runs it.
    #[test]
    fn a_discarded_run_runs_no_release() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "discard");
            let (runs, host) = faked(&root);
            let (cwd, marker) = (root.join("place"), root.join("released"));
            ended_run(&runs, "sluice/try/main/1", &cwd, &marker);
            runs.discard("sluice/try/main/1").unwrap();
            assert!(!runs.dir("sluice/try/main/1").exists());

            ended_run(&runs, "sluice/try/main/2", &cwd, &marker);
            let release_log = runs.dir("sluice/try/main/2").join("release.log");
            runs.discard("sluice/try/main/2").unwrap();
            assert!(!release_log.exists());

            let session = format!("session/{}", cwd.display());
            ended_run(&runs, &format!("{session}#1"), &cwd, &marker);
            ended_run(&runs, &format!("{session}#2"), &cwd, &marker);
            runs.discard(&session).unwrap();
            assert!(!runs.dir(&format!("{session}#1")).exists());
            assert!(host.released().is_empty(), "a release command ran");

            // Removed, the same run's release command runs.
            ended_run(&runs, "sluice/try/main/3", &cwd, &marker);
            runs.remove("sluice/try/main/3").unwrap();
            assert_eq!(host.released().len(), 1);
        })
    }

    /// A release command whose working copy is gone is never started; the
    /// refusal names the directory, and the run stays to be freed.
    #[test]
    fn a_release_whose_working_copy_is_gone_is_refused() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "gone");
            let (runs, host) = faked(&root);
            let (cwd, marker) = (root.join("gone"), root.join("released"));
            ended_run(&runs, "sluice/try/main/1", &cwd, &marker);
            let e = runs.remove("sluice/try/main/1").unwrap_err();
            assert!(
                format!("{e:#}").contains(&format!("{} was not run", cwd.display())),
                "{e:#}"
            );
            assert!(host.released().is_empty());
            assert!(runs.dir("sluice/try/main/1").exists());
            runs.discard("sluice/try/main/1").unwrap();
            assert!(!runs.dir("sluice/try/main/1").exists());
        })
    }

    /// A gone place's stored release runs once in the directory given, its
    /// output kept in its run's `release.log`; a session's from its last
    /// run that stored one; and nothing runs where none was stored
    /// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
    #[test]
    fn a_gone_places_stored_release_runs_once_where_it_is_told() {
        crate::in_kit(|kit, _| {
            let root = scratch(kit.state(), "release-gone");
            let (runs, host) = faked(&root);
            let (cwd, marker) = (root.join("gone"), root.join("released"));
            let tmp = root.join("place");
            ended_run(&runs, "sluice/try/main/1", &cwd, &marker);
            assert!(runs.release_gone("sluice/try/main/1", &tmp).unwrap());
            let released = host.released();
            assert_eq!(released.len(), 1);
            assert_eq!(released[0].cwd.as_deref(), Some(tmp.as_path()));
            assert_eq!(
                released[0].argv,
                ["/usr/bin/touch".to_string(), marker.display().to_string()]
            );
            assert!(runs.dir("sluice/try/main/1").join("release.log").exists());
            assert!(!runs.release_gone("sluice/try/main/1", &tmp).unwrap());
            assert_eq!(host.released().len(), 1, "a finished release ran again");

            let session = format!("session/{}", cwd.display());
            ended_run(&runs, &format!("{session}#1"), &cwd, &marker);
            std::fs::create_dir_all(runs.dir(&format!("{session}#2"))).unwrap();
            assert!(runs.release_gone(&session, &tmp).unwrap());
            assert_eq!(host.released().len(), 2);

            assert!(!runs.release_gone("sluice/try/main/9", &tmp).unwrap());
        })
    }

    /// A name that fits is written as it was before names were shortened.
    #[test]
    fn a_name_that_fits_is_kept() {
        assert_eq!(flat_name("sluice/try/main/39"), "sluice%2Ftry%2Fmain%2F39");
        assert_eq!(
            flat_name("session//Users/me/wt/a"),
            "session%2F%2FUsers%2Fme%2Fwt%2Fa"
        );
        assert_eq!(
            dir_name("session//Users/me/wt/a"),
            "session+2F+2FUsers+2Fme+2Fwt+2Fa"
        );
        // 246 bytes once written, the longest kept.
        let edge = format!("session/{}", "a".repeat(236));
        assert_eq!(flat_name(&edge).len(), 246);
        assert_eq!(flat_name(&edge), edge.replace('/', "%2F"));
    }

    /// One byte past the longest kept name, a name is shortened.
    #[test]
    fn a_name_one_byte_too_long_is_shortened() {
        let edge = format!("session/{}", "a".repeat(237));
        assert_eq!(edge.replace('/', "%2F").len(), 247);
        let flat = flat_name(&edge);
        assert!(flat.len() <= 246 && flat.contains("%~"), "{flat}");
        assert!(flat.starts_with("session%2Faaa"), "{flat}");
        let dir = dir_name(&edge);
        assert!(dir.len() <= 246 && dir.contains("+~"), "{dir}");
    }

    /// A name too long for a file name is shortened under the limit, to
    /// its start and a hash: the same every time, different for two
    /// names that differ only at the end, and never a kept name.
    #[test]
    fn a_long_name_is_shortened_and_distinct() {
        let path = format!("session//Users/me/{}", "deep/".repeat(60));
        let (a, b) = (format!("{path}a"), format!("{path}b"));
        for f in [flat_name, dir_name] {
            let (fa, fb) = (f(&a), f(&b));
            assert!(fa.len() <= 246 && fb.len() <= 246, "{fa}");
            assert_ne!(fa, fb);
            assert_eq!(fa, f(&a));
            assert!(fa.starts_with(&f("session//Users/me/deep")), "{fa}");
            assert!(!fa.contains('/'));
        }
        assert!(flat_name(&a).contains("%~"));
        assert!(dir_name(&a).contains("+~") && !dir_name(&a).contains('%'));
        // A character of several bytes at the cut is kept whole.
        let wide = format!("session/x{}", "é".repeat(200));
        let start = format!("session%2Fx{}%~", "é".repeat(74));
        assert!(flat_name(&wide).starts_with(&start), "{}", flat_name(&wide));
    }

    /// A place's directory name holds no `%` and no `/`, and no two names
    /// share one.
    #[test]
    fn a_places_directory_holds_no_percent() {
        let names = [
            "sluice/try/main/39",
            "session//Users/me/wt",
            "a+2Fb",
            "a/b",
            "a%2Fb",
            ".hidden",
            "+2Ehidden",
        ];
        let dirs: Vec<String> = names.iter().map(|n| dir_name(n)).collect();
        for d in &dirs {
            assert!(
                !d.contains('%') && !d.contains('/') && !d.starts_with('.'),
                "{d}"
            );
        }
        let unique: std::collections::BTreeSet<&String> = dirs.iter().collect();
        assert_eq!(unique.len(), names.len(), "{dirs:?}");
        assert_eq!(dir_name("sluice/try/main/39"), "sluice+2Ftry+2Fmain+2F39");
    }
}

/// The edge's decisions on a supervisor's start, over a fake of what it
/// starts, in the kit, whose paused clock passes a start's time at once:
/// the core answers that a run's supervisor starts, and the edge starts
/// it.
#[cfg(test)]
pub(crate) mod edge {
    use super::fake::unroomed;
    use super::{read_ended, under_way, EdgeSupervisors, Started, Starts, Supervisors};
    use crate::host_count::HostCount;
    use crate::host_process::room::{Asked, Asker, Holding, Room, Shared};
    use crate::programs::LONGEST;
    use std::collections::VecDeque;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitStatus};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::sync::mpsc;
    use tokio_util::sync::CancellationToken;
    use weir_bounded::Stopped;
    use weir_resident::children::{Call, Exit};

    /// What a fake supervisor does once it is started.
    #[derive(Clone, Copy)]
    pub(crate) enum Does {
        /// It says that it holds its run, and runs until its stop.
        Holds,
        /// It takes its run's lock after this long, says so, and runs until
        /// its stop.
        Takes(Duration),
        /// It writes its run's end and exits before it says anything.
        Ran,
        /// It exits with `code` before it says anything.
        EndsFirst(i32),
        /// It says nothing, and runs until it is ended or its stop.
        Never,
        /// The host's stop ends it before it says anything.
        Stopped,
    }

    /// What the edge starts: each start does as the next [`Does`] says,
    /// and one with none left is refused. What it ends is logged.
    pub(crate) struct Fake {
        does: Mutex<VecDeque<Does>>,
        stopping: AtomicBool,
        stop: CancellationToken,
        log: Arc<Mutex<Vec<&'static str>>>,
    }

    pub(crate) struct Child {
        does: Does,
        /// The run's folder, where its call names one.
        dir: Option<PathBuf>,
        lock: Option<std::fs::File>,
        stop: CancellationToken,
        log: Arc<Mutex<Vec<&'static str>>>,
    }

    impl Fake {
        /// A fake that does `does`, whose supervisors run until `stop`.
        pub(crate) fn doing(does: &[Does], stop: CancellationToken) -> Fake {
            Fake {
                does: Mutex::new(does.to_vec().into()),
                stopping: AtomicBool::new(false),
                stop,
                log: Arc::default(),
            }
        }
    }

    fn exit(status: i32, stopped: Option<Stopped>) -> Exit {
        Exit {
            status: ExitStatus::from_raw(status),
            stopped,
        }
    }

    impl Started for Child {
        async fn held(&mut self) -> bool {
            match self.does {
                Does::Holds => true,
                Does::Takes(after) => {
                    tokio::time::sleep(after).await;
                    let dir = self.dir.as_ref().expect("a call that names its run");
                    let lock = std::fs::File::create(dir.join("lock")).unwrap();
                    lock.try_lock().unwrap();
                    self.lock = Some(lock);
                    true
                }
                Does::Ran => {
                    let dir = self.dir.as_ref().expect("a call that names its run");
                    super::unstarted(dir, "the run's own end").unwrap();
                    false
                }
                Does::EndsFirst(_) | Does::Stopped => false,
                // The host's stop ends it, which ends its output.
                Does::Never => {
                    self.stop.cancelled().await;
                    false
                }
            }
        }

        async fn ended(&mut self) -> std::io::Result<Exit> {
            match self.does {
                Does::Ran => Ok(exit(0, None)),
                Does::EndsFirst(code) => Ok(exit(code << 8, None)),
                Does::Stopped => Ok(exit(libc::SIGTERM, Some(Stopped::Halted))),
                Does::Holds | Does::Takes(_) | Does::Never => {
                    self.stop.cancelled().await;
                    Ok(exit(libc::SIGTERM, Some(Stopped::Halted)))
                }
            }
        }

        async fn end(&mut self) -> std::io::Result<Exit> {
            self.log.lock().unwrap().push("ended with its grace");
            Ok(exit(libc::SIGTERM, None))
        }
    }

    impl Starts for Fake {
        type Child = Child;

        async fn start(&self, call: Call) -> std::io::Result<Child> {
            let does = self.does.lock().unwrap().pop_front();
            match does {
                Some(does) => Ok(Child {
                    does,
                    dir: call.command().get_args().nth(1).map(PathBuf::from),
                    lock: None,
                    stop: self.stop.clone(),
                    log: self.log.clone(),
                }),
                None => Err(std::io::Error::other("its resident stops")),
            }
        }

        fn stopping(&self) -> bool {
            self.stopping.load(Ordering::SeqCst)
        }
    }

    /// The run's time to start.
    const WITHIN: Duration = Duration::from_secs(60);

    type Told = mpsc::UnboundedReceiver<(PathBuf, Result<(), String>)>;

    /// The edge over a fake that does `does`, the host stopping where
    /// `stopping` says, its tasks a scope of the kit's, for `test`, given
    /// the edge, a run's folder, what the edge tells, and what the fake
    /// ended. The scope stops once `test` returns, its fake supervisors
    /// with it.
    fn edge<F>(does: &[Does], stopping: bool, test: F)
    where
        F: AsyncFnOnce(
                Arc<EdgeSupervisors<Fake>>,
                PathBuf,
                &mut Told,
                Arc<Mutex<Vec<&'static str>>>,
                &weir_resident::kit::Kit,
            ) + 'static,
    {
        let does = does.to_vec();
        weir_resident::kit::run(crate::kit_setup(), move |kit| async move {
            let runs = kit.tasks().scope();
            let log = Arc::new(Mutex::new(Vec::new()));
            let fake = Fake {
                does: Mutex::new(does.into()),
                stopping: AtomicBool::new(stopping),
                stop: runs.token().clone(),
                log: log.clone(),
            };
            let (tell, mut told) = mpsc::unbounded_channel();
            let edge = Arc::new(EdgeSupervisors::new(
                fake,
                runs.clone(),
                Arc::new(move |dir: &Path, outcome| {
                    let _ = tell.send((dir.to_path_buf(), outcome));
                }),
            ));
            let dir = kit.state().join("run");
            std::fs::create_dir_all(&dir).unwrap();
            test(edge, dir, &mut told, log, &kit).await;
            runs.stop(Duration::from_secs(30)).await.unwrap();
        })
    }

    /// A call of `sluice supervise`, which the fake never runs.
    fn call() -> Call {
        Call::new("supervisor", Command::new("sluice"), LONGEST)
    }

    /// A supervisor that says it holds its run is heard as started, and
    /// the run has no result of the edge's.
    #[test]
    fn a_supervisor_that_holds_its_run_is_heard_started() {
        edge(&[Does::Holds], false, async |edge, dir, told, log, _| {
            edge.start("p1", &dir, call(), WITHIN, &super::System, unroomed())
                .unwrap();
            assert!(edge.starting(&dir), "starting until it is heard");
            assert_eq!(told.recv().await.unwrap(), (dir.clone(), Ok(())));
            assert!(!edge.starting(&dir));
            assert_eq!(read_ended(&dir).unwrap(), None);
            assert!(log.lock().unwrap().is_empty(), "nothing ended");
        });
    }

    /// A sandboxed run's door is open before its supervisor is heard, and
    /// closes as the run's task ends; a run started with none has none.
    #[test]
    fn a_sandboxed_runs_door_is_open_for_its_whole_run() {
        use crate::host_process::doors::Doors;
        weir_resident::kit::run(crate::kit_setup(), move |kit| async move {
            let runs = kit.tasks().scope();
            let hook = kit.state().join("u/0123456789.sock");
            let doors = Arc::new(Doors::new(&hook, kit.tasks().scope()));
            let (tell, mut told) = mpsc::unbounded_channel();
            let edge = EdgeSupervisors::new(
                Fake::doing(&[Does::Holds, Does::Holds], runs.token().clone()),
                runs.clone(),
                Arc::new(move |dir: &Path, outcome| {
                    let _ = tell.send((dir.to_path_buf(), outcome));
                }),
            )
            .with_doors(doors.clone());
            for sandboxed in [true, false] {
                let dir = kit.state().join(format!("r.git/sluice/.runs/{sandboxed}"));
                std::fs::create_dir_all(&dir).unwrap();
                let door = edge.door(&dir).expect("a host process has doors");
                assert_eq!(door, doors.at(&dir));
                let mut request =
                    serde_json::json!({"argv": [], "cwd": "/", "env": {}, "limit": null});
                if sandboxed {
                    request["door"] = door.to_string_lossy().into();
                }
                std::fs::write(dir.join("request.json"), request.to_string()).unwrap();
                edge.start("p", &dir, call(), WITHIN, &super::System, unroomed())
                    .unwrap();
                assert_eq!(door.exists(), sandboxed);
                assert_eq!(told.recv().await.unwrap(), (dir.clone(), Ok(())));
                assert_eq!(door.exists(), sandboxed);
            }
            runs.stop(Duration::from_secs(30)).await.unwrap();
            let left = std::fs::read_dir(hook.parent().unwrap()).unwrap().count();
            assert_eq!(left, 0, "each door closed with its run");
        })
    }

    /// A supervisor that exits before it says anything fails its start,
    /// and the run ends with the words of a supervisor that exited at once.
    #[test]
    fn a_supervisor_that_ends_first_fails_its_start() {
        edge(
            &[Does::EndsFirst(1)],
            false,
            async |edge, dir, told, _, _| {
                edge.start("p1", &dir, call(), WITHIN, &super::System, unroomed())
                    .unwrap();
                let (_, outcome) = told.recv().await.unwrap();
                let words = outcome.unwrap_err();
                assert!(words.contains("exited at once"), "{words}");
                let ended = read_ended(&dir).unwrap().expect("the run's end");
                assert_eq!(ended.error.as_deref(), Some(words.as_str()));
            },
        );
    }

    /// A supervisor that never holds its run is ended with its grace once
    /// the run's time to start passes on the kit's clock, and the run ends
    /// with the words of a supervisor that did not start.
    #[test]
    fn a_supervisor_that_never_holds_its_run_is_ended_at_its_time() {
        edge(&[Does::Never], false, async |edge, dir, told, log, _| {
            let began = tokio::time::Instant::now();
            edge.start("p1", &dir, call(), WITHIN, &super::System, unroomed())
                .unwrap();
            let (_, outcome) = told.recv().await.unwrap();
            assert!(began.elapsed() >= WITHIN, "{:?}", began.elapsed());
            let words = outcome.unwrap_err();
            assert!(words.contains("did not start"), "{words}");
            assert_eq!(*log.lock().unwrap(), ["ended with its grace"]);
            assert!(read_ended(&dir).unwrap().is_some());
        });
    }

    /// A supervisor that the host's stop ends before it holds its run
    /// leaves the run with no result, and no outcome is told
    /// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
    #[test]
    fn a_supervisor_that_the_stop_ends_leaves_its_run_with_no_result() {
        edge(&[Does::Stopped], true, async |edge, dir, told, _, _| {
            edge.start("p1", &dir, call(), WITHIN, &super::System, unroomed())
                .unwrap();
            // The host's stop returns once the edge's task of the start
            // has ended.
            edge.runs.stop(Duration::from_secs(30)).await.unwrap();
            assert!(!edge.starting(&dir));
            assert!(told.try_recv().is_err(), "an outcome was told");
            assert_eq!(read_ended(&dir).unwrap(), None);
        });
    }

    /// A start that the host's stop refuses leaves the run with no result,
    /// and no outcome is told.
    #[test]
    fn a_start_that_the_stop_refuses_leaves_its_run_with_no_result() {
        edge(&[], true, async |edge, dir, told, _, _| {
            edge.start("p1", &dir, call(), WITHIN, &super::System, unroomed())
                .unwrap();
            // The host's stop returns once the edge's task of the start
            // has ended.
            edge.runs.stop(Duration::from_secs(30)).await.unwrap();
            assert!(!edge.starting(&dir));
            assert!(told.try_recv().is_err(), "an outcome was told");
            assert_eq!(read_ended(&dir).unwrap(), None);
        });
    }

    /// A supervisor whose end is asked while it starts is ended with its
    /// grace, and the end returns once it has ended. The run's end is its
    /// asker's: the edge writes none, and tells no outcome.
    #[test]
    fn a_supervisor_ended_while_it_starts_is_ended_with_its_grace() {
        edge(&[Does::Never], false, async |edge, dir, told, log, kit| {
            edge.start("p1", &dir, call(), WITHIN, &super::System, unroomed())
                .unwrap();
            let (ending, at) = (edge.clone(), dir.clone());
            // The end returns once the edge's task of the start has ended.
            kit.tasks().core(move |_| ending.end(&at)).await;
            assert_eq!(*log.lock().unwrap(), ["ended with its grace"]);
            assert!(!edge.starting(&dir));
            assert!(told.try_recv().is_err(), "an outcome was told");
            assert_eq!(read_ended(&dir).unwrap(), None);
        });
    }

    /// A call of `sluice supervise <dir>`, which the fake never runs.
    fn supervising(dir: &Path) -> Call {
        let mut command = Command::new("sluice");
        command.arg("supervise").arg(dir);
        Call::new("supervisor", command, LONGEST)
    }

    /// A room of one run, which a run of one repository holds, and which a
    /// combination of another waits for.
    struct Contested {
        room: Shared,
        count: HostCount,
        other: PathBuf,
        /// Each repository told that it is owed the room.
        owed: Arc<Mutex<Vec<PathBuf>>>,
    }

    const ONE: sluice_seams::Cost = sluice_seams::Cost {
        cores: 4,
        memory: 0,
    };

    impl Contested {
        /// The room, and the part of it that the run in `dir` holds.
        fn by(dir: &Path, kit: &weir_resident::kit::Kit) -> (Contested, Holding) {
            let count = HostCount::new(kit.state().join("running"));
            let contested = Contested {
                room: Shared::new(Room::over(count.clone(), ONE, 1, 0)),
                count,
                other: kit.state().join("other.git"),
                owed: Arc::default(),
            };
            let Asked::Held(id) = contested.ask(&kit.state().join("repo.git")) else {
                panic!("an empty host has room");
            };
            let holding = contested.room.holding(id);
            holding.begin("p1", dir).unwrap();
            assert!(!contested.other_starts(), "the room is the run's");
            let owed = contested.owed.clone();
            contested
                .room
                .on_free(move |r| owed.lock().unwrap().push(r.to_path_buf()));
            (contested, holding)
        }

        fn ask(&self, repository: &Path) -> Asked {
            let asker = Asker::Queue(repository.to_path_buf());
            let even = sluice_seams::DeclaredCost::EVEN_SHARE;
            let now = tokio::time::Instant::now();
            let mut room = self.room.lock();
            room.ask(&asker, repository, None, &even, now).unwrap()
        }

        /// Whether the other repository's combination gets the room.
        fn other_starts(&self) -> bool {
            matches!(self.ask(&self.other), Asked::Held(_))
        }

        /// The run still holds the room, and nobody was told otherwise.
        fn is_held(&self) {
            assert_eq!(self.count.checks().unwrap().len(), 1);
            assert!(!self.other_starts(), "the room was given away");
            assert!(self.owed.lock().unwrap().is_empty());
        }

        /// The room was given back once: its entry counts no more, and the
        /// other repository was told once, and takes it.
        fn is_free(&self) {
            assert!(self.count.checks().unwrap().is_empty());
            assert_eq!(
                *self.owed.lock().unwrap(),
                std::slice::from_ref(&self.other)
            );
            assert!(self.other_starts(), "the room is not free");
        }
    }

    /// A supervisor that never takes its lock keeps its run's room for its
    /// time to start, and gives it back once, as its start fails: the
    /// combination that waits is told before the start's outcome is.
    #[test]
    fn a_start_that_fails_gives_its_room_back_once() {
        edge(&[Does::Never], false, async |edge, dir, told, _, kit| {
            let (room, holding) = Contested::by(&dir, kit);
            edge.start(
                "p1",
                &dir,
                supervising(&dir),
                WITHIN,
                &super::System,
                holding,
            )
            .unwrap();
            tokio::time::sleep(WITHIN - Duration::from_secs(1)).await;
            room.is_held();
            assert!(told.recv().await.unwrap().1.is_err());
            room.is_free();
        });
    }

    /// Where a run ended before its word was read, or as it was, or its
    /// supervisor exited at once, the combination that waits is told at
    /// once, once, with no look of the minute's.
    #[test]
    fn a_run_that_ended_as_it_started_frees_its_room_at_once() {
        // `Holds` takes no lock: the run ended between its word and the
        // edge's look.
        for does in [Does::Ran, Does::Holds, Does::EndsFirst(1)] {
            edge(&[does], false, async |edge, dir, told, _, kit| {
                let (room, holding) = Contested::by(&dir, kit);
                let began = tokio::time::Instant::now();
                edge.start(
                    "p1",
                    &dir,
                    supervising(&dir),
                    WITHIN,
                    &super::System,
                    holding,
                )
                .unwrap();
                let _ = told.recv().await.unwrap().1;
                assert!(began.elapsed() < Duration::from_secs(1));
                room.is_free();
            });
        }
    }

    /// A run that its supervisor holds keeps its room once it was heard, and
    /// its end, whenever it comes after, is found by the next look.
    #[test]
    fn a_run_that_ends_after_it_was_heard_is_found_by_the_next_look() {
        edge(&[Does::Holds], false, async |edge, dir, told, _, kit| {
            let (room, holding) = Contested::by(&dir, kit);
            let lock = std::fs::File::create(dir.join("lock")).unwrap();
            lock.lock().unwrap();
            edge.start(
                "p1",
                &dir,
                supervising(&dir),
                WITHIN,
                &super::System,
                holding,
            )
            .unwrap();
            assert_eq!(told.recv().await.unwrap().1, Ok(()));
            room.is_held();
            drop(lock);
            let now = tokio::time::Instant::now();
            assert_eq!(
                room.room.lock().freed(now).unwrap(),
                Some(room.other.clone())
            );
        });
    }

    /// A start whose end is asked gives its room back before the end
    /// returns.
    #[test]
    fn a_start_that_is_ended_gives_its_room_back() {
        edge(&[Does::Never], false, async |edge, dir, _, _, kit| {
            let (room, holding) = Contested::by(&dir, kit);
            edge.start(
                "p1",
                &dir,
                supervising(&dir),
                WITHIN,
                &super::System,
                holding,
            )
            .unwrap();
            let (ending, at) = (edge.clone(), dir.clone());
            kit.tasks().core(move |_| ending.end(&at)).await;
            room.is_free();
        });
    }

    /// A start that the host's stop ended, or refused, gives its room back.
    #[test]
    fn a_start_that_the_stop_ended_gives_its_room_back() {
        for does in [&[Does::Stopped][..], &[]] {
            edge(does, true, async |edge, dir, _, _, kit| {
                let (room, holding) = Contested::by(&dir, kit);
                edge.start(
                    "p1",
                    &dir,
                    supervising(&dir),
                    WITHIN,
                    &super::System,
                    holding,
                )
                .unwrap();
                edge.runs.stop(Duration::from_secs(30)).await.unwrap();
                room.is_free();
            });
        }
    }

    /// How long a hand-over in place has for all that it waits for.
    const FINISH: Duration = crate::host_process::tasks::FINISH_FOR;

    /// A hand-over in place waits for a supervisor that takes its lock in
    /// time, and no longer: the room of the next image, over the same
    /// registry, counts its run.
    #[test]
    fn a_hand_over_waits_for_a_supervisor_that_takes_its_run() {
        let takes = Does::Takes(Duration::from_secs(20));
        edge(&[takes], false, async |edge, dir, told, log, kit| {
            let (room, holding) = Contested::by(&dir, kit);
            edge.start(
                "p1",
                &dir,
                supervising(&dir),
                WITHIN,
                &super::System,
                holding,
            )
            .unwrap();
            let began = tokio::time::Instant::now();
            edge.leave(async {}, FINISH).await;
            assert_eq!(began.elapsed().as_secs(), 20);
            assert_eq!(told.recv().await.unwrap().1, Ok(()));
            assert!(log.lock().unwrap().is_empty(), "nothing ended");
            room.is_held();
            let next = Room::over(room.count.clone(), ONE, 1, 0);
            assert_eq!(next.running().unwrap().queue, 1);
        });
    }

    /// A hand-over in place ends a supervisor that has not taken its lock
    /// at the one deadline of all it waits for, though its run's own time to
    /// start is not over: its room is free, its run has no result and no
    /// outcome is told, so it starts again. Nothing starts from then, until
    /// the host process goes on in its image.
    #[test]
    fn a_hand_over_ends_a_supervisor_that_does_not_take_its_run() {
        let does = [Does::Never, Does::Takes(Duration::ZERO)];
        edge(&does, false, async |edge, dir, told, log, kit| {
            let (room, holding) = Contested::by(&dir, kit);
            let began = tokio::time::Instant::now();
            // The last round, half the time in, starts the run.
            let finishing = async {
                tokio::time::sleep(FINISH / 2).await;
                edge.start(
                    "p1",
                    &dir,
                    supervising(&dir),
                    WITHIN,
                    &super::System,
                    holding,
                )
                .unwrap();
            };
            edge.leave(finishing, FINISH).await;
            assert_eq!(began.elapsed().as_secs(), FINISH.as_secs());
            assert_eq!(*log.lock().unwrap(), ["ended with its grace"]);
            room.is_free();

            let start = || {
                edge.start(
                    "p1",
                    &dir,
                    supervising(&dir),
                    WITHIN,
                    &super::System,
                    unroomed(),
                )
                .unwrap()
            };
            start();
            edge.hearing.wait().await;
            assert!(!under_way(&*edge, &dir).unwrap(), "started past the end");
            assert_eq!(read_ended(&dir).unwrap(), None);
            assert!(told.try_recv().is_err(), "an outcome was told");

            edge.stay();
            start();
            assert_eq!(told.recv().await.unwrap().1, Ok(()));
            assert!(under_way(&*edge, &dir).unwrap(), "it starts again");
        });
    }

    /// A supervisor that holds its run at a hand-over's deadline, its word
    /// not yet read, is let be, and its run counts by its lock.
    #[test]
    fn a_hand_over_lets_a_supervisor_that_holds_its_run_be() {
        edge(&[Does::Never], false, async |edge, dir, told, log, kit| {
            let (room, holding) = Contested::by(&dir, kit);
            let lock = std::fs::File::create(dir.join("lock")).unwrap();
            lock.lock().unwrap();
            edge.start(
                "p1",
                &dir,
                supervising(&dir),
                WITHIN,
                &super::System,
                holding,
            )
            .unwrap();
            edge.leave(async {}, WITHIN / 2).await;
            assert_eq!(told.recv().await.unwrap().1, Ok(()));
            assert!(log.lock().unwrap().is_empty(), "nothing ended");
            room.is_held();
        });
    }
}
