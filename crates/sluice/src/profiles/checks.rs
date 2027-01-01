//! The check seam: a runner says what to run in a candidate's place and
//! reads what it reported; an executor runs it as one process group under
//! the supervisor (`crate::runs`), held to the policy's limits, and says
//! what it enforced (`a-run-is-recorded-with-what-its-executor-enforced`):
//!
//! - `"open"`: the process group alone, kept from the computer's
//!   credentials ([`crate::credentials`]) and confined in nothing else; on
//!   Linux, in a
//!   host process whose unit delegates it a cgroup, each run in a cgroup
//!   of its own, which holds the memory the policy states
//!   ([`crate::cgroups`]); elsewhere it holds nothing else;
//! - `"sandbox"`: on macOS, Seatbelt (`sandbox-exec`) with writes allowed
//!   only to the place, its scratch directory, the host's cache
//!   directories, the store where moon keeps what it shares for the run, as
//!   the run's record names it, wherever the repository moves moon's home,
//!   and what the runner names, and the network only as the policy says,
//!   the host's cache sockets whatever it says; with `[executor] docker =
//!   true`, the container engine's socket too. Not confined: a session on
//!   the host can still write the place.
//!
//! `[tests] release`, when set, is the release command: a list, the command
//! first, or a string run by `sh -c`. It runs when the place is released,
//! after the run, under the same executor, toolchain and environment, the
//! place's ports included
//! (`a-release-command-runs-under-its-checks-executor-and-may-run-again`),
//! and removes what the checks handed to another process, a container
//! engine's containers above all.
//!
//! `[tests] not_run`, a number or a list of them, names the exits by which
//! a check says it could not run here: a check that needs something of the
//! host brings it up and waits for it within its own limit, and exits so
//! when it could not (`sluice-runs-no-readiness-command`). sluice names no
//! tool it reads: they are the repository's.
//!
//! The policy's `[tests] runner` picks the runner, read from the branch's
//! revision with the rest of `[tests]`
//! (`a-branchs-gate-is-read-from-its-current-revision`):
//!
//! - `"moon"`: the affected tasks the gate requires ([`super::moon`]);
//! - `"command"`: `sh -c <command>`, one check named by the command
//!   ([`sluice_core::policy::command_check`]), never replayed.
//!
//! A run's own command, a session's or a preview's, runs as the command
//! runner runs its command, in a working copy equipped by the runner
//! `[tests]` names.
//!
//! Every working copy sluice runs anything in is equipped first by one
//! sequence, [`Equipping`]
//! (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`):
//! `[tests] toolchain`, then the runner's own steps, then, before a run the
//! policy holds from the network (`[executor] network = false` or
//! `"localhost"`) where the working copy's top holds `Cargo.lock` beside
//! `Cargo.toml`, `cargo fetch` of every package the lock names, each step
//! outside the executor with the run's environment, stopping at the first
//! that fails.
//! `[tests] toolchain`, when set, is the sequence's first step: a command
//! run in the place that prints shell code setting the repository's tools
//! up (`devenv print-dev-env`, `proto activate bash --export`). sluice keeps
//! what it prints and sources it before every command the runner runs,
//! opaque to it. Whatever needs the network or the user's home to set up
//! happens in the sequence, outside the executor.
//!
//! A run whose policy says `[executor] docker = true` asks the host for a
//! container engine that answers
//! (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`):
//! [`Tests::unmet`] looks for one at the sockets the sandbox opens for such
//! a run, by the Docker Engine API's `GET /_ping`, running nothing and
//! reading nothing of the repository's (`sluice-runs-no-readiness-command`).

use crate::Locked as _;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context as _, Result};
use serde::{Deserialize, Serialize};
use sluice_core::policy::{CODEBUILD, KMS};
use sluice_core::records::parse_lines;
use sluice_seams::{
    log_tail, AtBound, Ending, Enforced, Equip, EquipStep, Equipped, Found, HostRun, KeptOutTask,
    Limits, Listed, Listing, Network, NotRun, Outcome, Part, Place, Progress, Proof, Reading,
    Reads, Refusals, Rev, RunHandle, RunKind, RunLogs, RunReport, RunRequest, Running, Setting,
    Settings, Source, StartFailed, TaskLog, TaskProgress, TaskResult, TaskState, TasksHeld,
    TasksOf, Tests, Through,
};

use weir_resident::children::Halt;

use super::moon::{self, Moon};
use crate::credentials::Kept;
use crate::host_count::HostCount;
use crate::host_process::room::{self, Room, Shared};
use crate::instance::{HostCache, Instance, Machine, MOVES};
use crate::run_push::At;
use crate::runs::{Ended, Request, RunState, Runs};
use crate::scrub::{
    changed, entered, toolchain_gave, Scrub, Variables, LEFT_UNKNOWN, RELEASE_ENTERED, RUN_ENTERED,
    TOOLCHAIN_SCRIPT, TOOLCHAIN_UNKNOWN, UNCLEANED,
};
use crate::sessions::Sessions;

mod engine;
#[cfg(test)]
mod profile_tests;

pub use engine::{end_containers, PLACE_LABEL};

/// What a run's place, environment and toolchain are, for a runner.
pub struct Context<'a> {
    pub request: &'a RunRequest,
    /// The command's whole environment.
    pub env: &'a BTreeMap<String, String>,
    /// What `[tests] toolchain` printed, sourced before every command,
    /// and the bash that sources it.
    pub toolchain: Option<Sourced<'a>>,
    /// The cores the run is given.
    pub jobs: usize,
    /// The child call that runs each command to its end, as what builds
    /// the profile gives it.
    pub programs: &'a crate::programs::Programs,
    /// The host's caches, whose variables `env` holds.
    pub caches: &'a [HostCache],
}

/// `words`, which a step before the checks printed, cleaned as a failed
/// check's output is, by the secrets of sluice's environment and of the
/// host's `caches`, before they are in any error, record or log
/// (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`). One too
/// short to be taken out is named after them.
pub fn cleaned(words: &str, caches: &[HostCache]) -> String {
    cleaned_of(words, caches, Vec::new())
}

/// As [`cleaned`], and of the secrets that the toolchain `gave` the step.
fn cleaned_of(words: &str, caches: &[HostCache], gave: Variables) -> String {
    if words.is_empty() {
        return String::new();
    }
    let given = caches.iter().flat_map(|c| c.env.clone());
    let scrub = Scrub::giving(given).and_toolchain(gave);
    let said = scrub.scrub(words);
    match scrub.left() {
        Some(left) => format!("{said}\n{left}"),
        None => said,
    }
}

/// A toolchain's script, as the run's toolchain step printed it, and the
/// bash that sources it, which that step named on the run's PATH
/// ([`bash`]).
#[derive(Clone, Debug)]
pub struct Sourced<'a> {
    pub script: &'a Path,
    pub bash: PathBuf,
}

impl Sourced<'_> {
    /// Where the shell of the last command that [`Context::argv`] made left
    /// the environment that the command started in.
    fn entered(&self) -> PathBuf {
        let mut at = self.script.as_os_str().to_owned();
        at.push(".env");
        at.into()
    }
}

/// What the shell of a step runs: the toolchain's script sourced, and the
/// environment it leaves written beside the script, by which what the
/// command prints is cleaned, then the command. The file is emptied first, so
/// one that holds anything is this shell's.
const STEP: &str =
    r#"(umask 077; : >"$0.env"); source "$0" >&2; env -0 >|"$0.env" || :; exec "$@""#;

/// As [`STEP`], for a run's own command and its release's, which the executor
/// may let write nothing beside the script: the file is descriptor 19, which
/// [`WRITES_ENTERED`] opened outside the executor. Neither the script nor the
/// command is given it.
const RUN: &str = r#"source "$0" >&2 19>&-; env -0 >&19 || :; exec 19>&-; exec "$@""#;

/// What runs a command, its executor's words first, with the file `$0` open
/// as descriptor 19, for this user alone to read.
const WRITES_ENTERED: &str = r#"(umask 077; : >"$0") && exec 19>"$0"; exec "$@""#;

/// The words before the whole of a run's command, its executor's among them,
/// where it enters its toolchain with `bash`: they open `file`, in which its
/// shell writes the environment that the command starts in.
fn writes_entered(bash: &Path, file: &Path) -> [String; 4] {
    [
        bash.to_string_lossy().into_owned(),
        "-c".into(),
        WRITES_ENTERED.into(),
        file.to_string_lossy().into_owned(),
    ]
}

impl Context<'_> {
    /// `argv` with the repository's toolchain set up: its script sourced,
    /// with anything it prints sent to stderr, so a command's stdout is
    /// the command's alone. The script is sourced by the bash the
    /// toolchain step named, by its path, never a `bash` the command looks
    /// up on PATH: what toolchains print is written for a current bash
    /// (devenv's uses bash 4's `;&`), and macOS's `/bin/bash`, first on a
    /// PATH that puts the system's folders before Nix's, is 3.2.
    pub fn argv(&self, argv: &[&str]) -> Vec<String> {
        self.sourced(STEP, argv)
    }

    /// As [`Context::argv`], for a run's own command or its release's, which
    /// [`writes_entered`] stands before.
    pub fn run_argv(&self, argv: &[&str]) -> Vec<String> {
        self.sourced(RUN, argv)
    }

    fn sourced(&self, shell: &str, argv: &[&str]) -> Vec<String> {
        let argv = argv.iter().map(|s| s.to_string());
        match &self.toolchain {
            None => argv.collect(),
            Some(sourced) => [
                sourced.bash.to_string_lossy().into_owned(),
                "-c".into(),
                shell.into(),
                sourced.script.to_string_lossy().into_owned(),
            ]
            .into_iter()
            .chain(argv)
            .collect(),
        }
    }

    /// The environment a command run by [`Context::argv`] starts in: `env`
    /// as the toolchain's script leaves it once sourced, which may set
    /// variables of the runner's own (devenv's `MOON_HOME`).
    pub fn command_env(&self) -> Result<BTreeMap<String, String>> {
        if self.toolchain.is_none() {
            return Ok(self.env.clone());
        }
        let argv = self.argv(&["env", "-0"]);
        let mut command = self.programs.command(&argv[0]);
        command
            .args(&argv[1..])
            .current_dir(&self.request.place.path)
            .env_clear()
            .envs(self.env)
            .stdin(std::process::Stdio::null());
        let out = self
            .programs
            .output("equip", command)
            .with_context(|| format!("running {}", argv.join(" ")))?;
        if !out.status.success() {
            // What the script gives is not known, so neither is what of it
            // these words repeat.
            bail!(
                "{} exited {}: {TOOLCHAIN_UNKNOWN}",
                argv.join(" "),
                out.status
            );
        }
        Ok(out
            .stdout
            .split(|b| *b == 0)
            .filter_map(|entry| {
                let entry = String::from_utf8_lossy(entry);
                let (k, v) = entry.split_once('=')?;
                Some((k.to_string(), v.to_string()))
            })
            .collect())
    }
}

impl Context<'_> {
    /// `words`, which a command run by [`Context::argv`] printed, cleaned as
    /// [`cleaned`] cleans them and of the secrets that the toolchain gave the
    /// command, as its own shell wrote them; none of them where what it gave
    /// is not known.
    pub fn cleaned(&self, words: &str) -> String {
        if words.is_empty() {
            return String::new();
        }
        let Some(toolchain) = &self.toolchain else {
            return cleaned(words, self.caches);
        };
        match entered(&toolchain.entered()) {
            Some(entered) => cleaned_of(words, self.caches, changed(self.env, entered)),
            None => TOOLCHAIN_UNKNOWN.into(),
        }
    }
}

/// What a runner decided to run.
pub struct Plan {
    /// The command, or `None` when the candidate affects no required
    /// check: a pass with nothing run, and no tool called.
    pub argv: Option<Vec<String>>,
    /// The checks the run is to give a result for.
    pub targets: Vec<String>,
    /// Whether the runner holds the run to `jobs` cores itself.
    pub holds_processors: bool,
    /// Names of files the runner's tools stamp wherever they are installed
    /// (proto's `.last-used`), which a sandbox lets the run write.
    pub stamps: Vec<&'static str>,
    /// Whether the command keeps all that the runner keeps of the run in the
    /// checkout, since files that its checks make are signed.
    pub own_store: bool,
    /// Targets the runner keeps out of its CI mode, so never runs (moon's
    /// `runInCI: false`); each reads missing.
    pub kept_out: Vec<String>,
    /// The targets, and the tasks they depend on, that the runner never
    /// caches: moon's with `cache: false`, and the command runner's one.
    pub never_cached: Vec<String>,
    /// Whether the run holds a test `[tests] cold` names, so is given none
    /// of the host's caches.
    pub cold: bool,
    /// Each target's dependencies at any depth of the runner's graph, read
    /// as the run is planned, since the runner's report names no edge of
    /// it; empty for the command runner, which runs one command.
    pub deps: BTreeMap<String, Vec<String>>,
    /// The test reports each target, and each task a target depends on,
    /// declares among its outputs, by task, read once the run ends; a task
    /// that declares none is not in it, and the command runner declares
    /// none.
    pub reports: BTreeMap<String, Vec<String>>,
}

/// What a run's request carries for reading its result.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Meta {
    runner: String,
    revision: String,
    place: PathBuf,
    targets: Vec<String>,
    executor: Enforced,
    host: String,
    /// When the run started, in milliseconds since the epoch: a task's run
    /// record from before it is no end of this run's.
    started_ms: i64,
    /// `[tests] not_run`: exits by which a check says it could not run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    not_run: Vec<i32>,
    /// `Plan::kept_out`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept_out: Vec<String>,
    /// `Plan::never_cached`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    never_cached: Vec<String>,
    /// `Plan::deps`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    deps: BTreeMap<String, Vec<String>>,
    /// `Plan::reports`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    reports: BTreeMap<String, Vec<String>>,
    /// Where moon keeps the run's manifests, found as the run started; none
    /// for another runner's run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    store: Option<PathBuf>,
    /// The store path the active system's link named as the run began,
    /// before its checkout was equipped; none on a host Nix doesn't manage,
    /// read as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nix_system: Option<PathBuf>,
    /// The mark each refusal rule of a run's profile carries, a sandboxed
    /// run's or, on macOS, an open run's that is kept from the computer's
    /// credentials; none for a run whose refusals nothing reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mark: Option<String>,
    /// Those of [`MOVES`] that the command that asked for the run had, by
    /// which the run was kept from its credentials. The run's own environment
    /// holds none of them for it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    moves: BTreeMap<String, String>,
}

impl Meta {
    /// What the run was kept from its credentials by: `env`, its own
    /// environment, and [`Meta::moves`].
    fn kept_by(&self, env: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let mut by = env.clone();
        by.extend(self.moves.clone());
        by
    }
}

/// What a pool's sign job left, for the host that leads the branch to record
/// (`the-leading-host-records-a-pools-signed-result@493f8781b50e`).
#[derive(Clone, Debug, PartialEq)]
pub struct Handed {
    /// The run's signed result, or why it counts for nothing: its workflow run
    /// keeps none, or what it keeps is not one that the pool's signer signed
    /// of this run.
    pub signed: std::result::Result<Box<Signed>, String>,
    /// Where the pool keeps the log of the run.
    pub at: Option<String>,
    /// The commit that the pool names as the one its workflow ran from.
    pub commit: Option<Rev>,
}

/// The pool has what the sign job left no more, in its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone(pub String);

impl std::fmt::Display for Gone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Gone {}

/// A signed result whose signature is verified.
#[derive(Clone, Debug, PartialEq)]
pub struct Signed {
    pub run: crate::pool_hand_over::SignedRun,
    /// The bundle, as the sign job left it.
    pub bundle: Vec<u8>,
}

/// The run whose result the leading host asks a pool for.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub kind: &'a (String, Setting),
    /// The identity of the pool's signer, which alone may have signed it.
    pub signer: &'a (String, Setting),
    /// The runner of each system that the pool runs.
    pub runners: &'a BTreeMap<String, String>,
    pub remote: Option<&'a str>,
    /// The run, as the branch's records hold it.
    pub of: crate::pool_hand_over::Of<'a>,
}

/// The address of the repository at the remote of a name, as this host's own
/// results name it: refused where git reaches another repository.
pub type AddressOf =
    std::sync::Arc<dyn Fn(&str) -> Result<Option<crate::signing::address::Address>> + Send + Sync>;

/// A pool the binding hands this profile, to start runs on.
pub trait Launcher: Send + Sync {
    /// Why `pool` serves no branch of `remote`; none where it does.
    fn cannot_ask(&self, _pool: &str, _remote: Option<&str>) -> Option<String> {
        None
    }
    fn launch(&self, launch: &sluice_seams::Launch) -> Result<()>;
    fn job(
        &self,
        kind: &(String, Setting),
        runners: &BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> Result<sluice_seams::Job>;
    fn wake(&self, kind: &(String, Setting), branch: &str, remote: Option<&str>) -> Result<()>;
    /// Start what the run `asked` still waits for, now that its checks ran: its
    /// signature. A pool whose own jobs go on by themselves starts nothing.
    fn sign(&self, _asked: &Asked<'_>) -> Result<()> {
        Ok(())
    }
    /// What the sign job of the run `asked` left, once that job ended with
    /// success; `None` while the run goes, and where its sign job did not end
    /// so. A pool that could not be read is an error, and is asked again; one that
    /// has it no more is [`Gone`].
    fn handed(&self, _asked: &Asked<'_>) -> Result<Option<Handed>> {
        Ok(None)
    }
}

/// The check seam's profile, for the repository whose common dir is
/// `common`.
pub struct Checks {
    /// The repository's common git directory.
    common: PathBuf,
    runs: Runs,
    instance: Instance,
    /// The pools this host can start runs on, by their kind, as the binding
    /// gave them.
    pools: BTreeMap<String, Box<dyn Launcher>>,
    /// Where the host's session runs are kept, when not the host's own
    /// directory.
    sessions: Option<PathBuf>,
    /// The host's running checks, when not the host's own directory.
    running: Option<HostCount>,
    /// How its runs hold their parts of the host's bound, once reached.
    room: std::sync::OnceLock<RoomHandle>,
    /// Where the container engine is looked for, when not where the
    /// sandbox lets a run reach it.
    engines: Option<Vec<Endpoint>>,
    /// How the look's calls reach the container engine: its sockets, or a
    /// unit test's fake.
    engine: Box<dyn engine::Transport>,
    /// Signs the results of a run whose files it pushes.
    signer: Option<Signer>,
}

/// Signs the results of a branch, one JSON document per line, as this
/// computer's records do.
pub type Signer =
    std::sync::Arc<dyn Fn(&str, &[u8]) -> Result<Vec<sluice_seams::SignedRun>> + Send + Sync>;

impl Checks {
    /// What the sign job of the run `asked` left, as its pool's
    /// [`Launcher::handed`] gives it; an error from a pool that this host
    /// cannot ask.
    pub fn handed(&self, asked: &Asked<'_>) -> Result<Option<Handed>> {
        self.launcher_of(asked)?.handed(asked)
    }

    /// Start what the run `asked` still waits for ([`Launcher::sign`]); an
    /// error from a pool that this host cannot ask.
    pub fn sign(&self, asked: &Asked<'_>) -> Result<()> {
        self.launcher_of(asked)?.sign(asked)
    }

    fn launcher_of(&self, asked: &Asked<'_>) -> Result<&dyn Launcher> {
        let name = asked.of.claim.split('/').nth(1).unwrap_or_default();
        let pool = self.pools.get(&asked.kind.0);
        let pool = pool.ok_or_else(|| self.cannot_ask_of(&asked.kind.0, name))?;
        Ok(&**pool)
    }

    /// Why the pool `pool` of `kind` can be asked nothing here.
    fn cannot_ask_of(&self, kind: &str, pool: &str) -> anyhow::Error {
        match kind {
            "github" => anyhow!(
                "this host cannot ask a pool of kind github: name the app it reaches GitHub as \
                 under [forge]"
            ),
            CODEBUILD => {
                anyhow!("this host names no [aws], so it starts no build on [pools.{pool}]")
            }
            _ => anyhow!("this host cannot ask a pool of kind {kind}"),
        }
    }

    /// `program` is the `sluice` executable that supervises a run.
    /// The check seam of the repository whose common directory is
    /// `common`, its runs supervised by `program`, under the host's
    /// settings `instance`, each program it runs run through `programs`.
    pub fn new(
        common: &Path,
        program: PathBuf,
        instance: Instance,
        programs: crate::programs::Programs,
    ) -> Self {
        Checks {
            common: common.to_path_buf(),
            runs: Runs::new(common, program, programs),
            instance,
            sessions: None,
            running: None,
            room: std::sync::OnceLock::new(),
            pools: BTreeMap::new(),
            engines: None,
            engine: Box::new(engine::Sockets),
            signer: None,
        }
    }

    /// The same profile, `signer` signing the results of a run whose files
    /// it pushes.
    pub fn with_signer(mut self, signer: Signer) -> Self {
        self.signer = Some(signer);
        self
    }

    /// The same profile, starting runs of pools of `kind` on `pool`.
    pub fn with_pool(mut self, kind: &str, pool: Box<dyn Launcher>) -> Self {
        self.pools.insert(kind.into(), pool);
        self
    }

    /// The same profile, keeping the host's session runs under `dir`.
    #[cfg(test)]
    pub fn with_sessions(mut self, dir: PathBuf) -> Self {
        self.sessions = Some(dir);
        self
    }

    /// The same profile, counting the host's running checks under `dir`,
    /// and, where it was bound with no room, holding its runs' parts of a
    /// room over that count, as the host process holds its own: how a test
    /// that starts runs in its own process stands for the host process.
    pub fn with_running(mut self, dir: PathBuf) -> Self {
        let count = HostCount::new(dir);
        if self.room.get().is_none() {
            let room = Room::over(
                count.clone(),
                self.instance.allocation(),
                self.instance.bound,
                self.instance.reserved,
            );
            let _ = self.room.set(RoomHandle::Here(Shared::new(room)));
        }
        self.running = Some(count);
        self
    }

    /// The same profile, holding its runs' parts through `room`: the host
    /// process's own room, in the process that holds it.
    pub fn with_room(mut self, room: RoomHandle) -> Self {
        self.room = std::sync::OnceLock::from(room);
        self
    }

    /// How its runs hold their parts: the handle it was bound with. Only
    /// `sluice host`, and a test that stands for it, binds one, so no other
    /// process decides a part.
    fn room(&self) -> Result<&RoomHandle> {
        self.room.get().ok_or_else(|| {
            anyhow!("a run's part of the host's bound is held only in sluice's host process")
        })
    }

    /// The same profile, looking for the container engine at the unix
    /// sockets `sockets` in place of where the sandbox lets a run reach it.
    #[cfg(test)]
    pub fn with_engine_sockets(self, sockets: Vec<PathBuf>) -> Self {
        self.with_engine_endpoints(sockets.into_iter().map(Endpoint::Unix).collect())
    }

    /// The same profile, looking for the container engine at `endpoints`,
    /// and letting a sandboxed run reach it there, in place of the host's.
    #[cfg(test)]
    pub fn with_engine_endpoints(mut self, endpoints: Vec<Endpoint>) -> Self {
        self.engines = Some(endpoints);
        self
    }

    /// The same profile, its look's calls reaching the container engine
    /// by `transport`: a unit test's fake.
    #[cfg(test)]
    pub(crate) fn with_engine_transport(mut self, transport: Box<dyn engine::Transport>) -> Self {
        self.engine = transport;
        self
    }

    /// The same profile, its runs' supervisors, release commands, groups
    /// and waits those of `processes`: a unit test's fake.
    #[cfg(test)]
    pub(crate) fn with_processes(
        mut self,
        processes: std::sync::Arc<dyn crate::runs::Processes>,
    ) -> Self {
        self.runs = self.runs.with_processes(processes);
        self
    }

    /// The link the active system is read from: the one [`SYSTEM_LINK_VAR`]
    /// names, else the host's [`SYSTEM_LINK`].
    fn system_link(&self) -> PathBuf {
        std::env::var_os(SYSTEM_LINK_VAR)
            .filter(|v| !v.is_empty())
            .map_or_else(|| PathBuf::from(SYSTEM_LINK), PathBuf::from)
    }

    /// Where the container engine is looked for: the endpoints this profile
    /// was given, else those the sandbox lets a run that may reach the
    /// engine reach.
    fn engines(&self) -> Vec<Endpoint> {
        match &self.engines {
            Some(e) => e.clone(),
            None => engine_endpoints(),
        }
    }

    /// The host's session runs, with what each `sluice exec` keeps of
    /// its run.
    pub fn host_sessions(&self) -> Result<Sessions> {
        let supervisors = self.runs.programs().supervisors().clone();
        match &self.sessions {
            Some(dir) => Ok(Sessions::new(dir.clone(), supervisors)),
            None => Sessions::host(supervisors),
        }
    }

    /// The host's running checks, every repository's: the count every run
    /// is admitted against.
    pub fn host_count(&self) -> Result<HostCount> {
        match &self.running {
            Some(c) => Ok(c.clone()),
            None => HostCount::host(),
        }
    }

    pub fn runs(&self) -> &Runs {
        &self.runs
    }

    /// Why this computer starts no run: it cannot keep its credentials from
    /// one.
    fn unheld(&self) -> Option<String> {
        crate::credentials::unheld(self.instance.machine, self.runs.programs())
    }

    /// The computer's credentials, which it keeps from what it runs for the
    /// command on this thread, or for itself.
    fn kept(&self) -> Kept {
        self.kept_from(&run_vars())
    }

    /// Those that it keeps from a run for a command whose variables are
    /// `env`: for one that has started, [`Meta::kept_by`]'s.
    fn kept_from(&self, env: &BTreeMap<String, String>) -> Kept {
        Kept::here(&self.instance, &self.common, env)
    }

    /// What runs the commands that equip a working copy and ask its runner,
    /// each held from `kept`, with what the hold reads in `dir`; the runner's
    /// own, which fetch the tools and their plugins, by the tools' hold.
    fn held(&self, kept: &Kept, dir: &Path) -> Result<crate::programs::Programs> {
        let machine = self.instance.machine;
        let hold = kept.hold(machine, &dir.join("equip.sb"), None)?;
        let tools = kept.hold_for_tools(machine, &dir.join("tools.sb"))?;
        Ok(self.runs.programs().within(hold).with_tools_within(tools))
    }

    /// The host's settings the profile was bound with.
    pub fn instance(&self) -> &Instance {
        &self.instance
    }
}

/// How a profile reaches the host's room: the room itself, in the process
/// that holds it, `sluice host`, which runs every run of the host.
#[derive(Clone)]
pub enum RoomHandle {
    Here(Shared),
}

impl RoomHandle {
    /// A part of `kind` for a run of `repository` on `branch`, whose checks
    /// declare `declared`; `None` where the room refuses it.
    fn hold(
        &self,
        kind: RunKind,
        repository: &Path,
        branch: &str,
        declared: &sluice_seams::DeclaredCost,
    ) -> Result<Option<Part>> {
        match self {
            RoomHandle::Here(shared) => shared.hold(kind, repository, branch, declared),
        }
    }

    /// [`RoomHandle::hold`], for a combination's run that goes last.
    fn hold_take(
        &self,
        repository: &Path,
        branch: &str,
        goes_last: &sluice_seams::GoesLast,
        declared: &sluice_seams::DeclaredCost,
    ) -> Result<Option<Part>> {
        match self {
            RoomHandle::Here(shared) => shared.hold_take(repository, branch, goes_last, declared),
        }
    }
}

/// A part a start takes, as the room it was held of carries it.
struct Begun(room::Holding);

impl Begun {
    fn of(part: Part) -> Option<Begun> {
        part.take::<room::Holding>().ok().map(Begun)
    }

    /// The run begins in `run_dir`, in the place `place`.
    fn begin(&mut self, place: &str, run_dir: &Path) -> Result<()> {
        self.0.begin(place, run_dir)
    }
}

/// The executors this host has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Open,
    Sandbox,
}

/// The executor the policy names, as [`choose_with`] reads it in this
/// process: one that gives each run a cgroup of its own where it is a host
/// process that readied its unit's ([`crate::cgroups::base`]).
fn choose(limits: &Limits, machine: Machine) -> Result<Kind> {
    choose_with(limits, machine, crate::cgroups::base().is_some())
}

/// The executor the policy names (`open` when it names none), or a refusal
/// naming the limit it cannot hold, before anything runs. On the run's own
/// machine, which holds a policy's `sandbox` and its network limit by being
/// made for the one run, `sandbox` is the open executor, which then refuses
/// a memory limit alone
/// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`).
/// Where `cgroups`, the process gives each run a cgroup of its own, and the
/// open executor holds a stated memory as the cgroup's `memory.max`
/// (`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`).
fn choose_with(limits: &Limits, machine: Machine, cgroups: bool) -> Result<Kind> {
    let kind = match limits.executor.as_deref() {
        None | Some("open") => Kind::Open,
        Some("sandbox") if machine == Machine::RunsOwn => Kind::Open,
        Some("sandbox") => Kind::Sandbox,
        Some("container") => {
            bail!("[executor] kind = \"container\": the container executor is not built yet")
        }
        Some(k) => {
            bail!("[executor] kind = {k:?} names no executor; one of open, sandbox, container")
        }
    };
    match kind {
        Kind::Open => {
            // Where the policy names the sandbox, the memory's refusal says
            // why the open executor holds the run.
            let held = match limits.executor.as_deref() {
                Some("sandbox") => {
                    ", and on the run's own machine the sandbox is held by the machine, so the \
                     open executor runs the checks"
                }
                _ => "",
            };
            match limits.memory {
                Some(m) if !cgroups => bail!(
                    "[executor] memory = {m} bytes: the open executor cannot hold a memory \
                     limit{held}"
                ),
                _ => {}
            }
            // The run's own machine holds the network limit itself, so only
            // a machine that outlives its run refuses it.
            if machine == Machine::Shared {
                if let Some(n @ (Network::Denied | Network::Localhost)) = limits.network {
                    bail!(
                        "[executor] network = {n:?}: the open executor cannot hold a run's \
                         network"
                    );
                }
            }
        }
        Kind::Sandbox => {
            if !cfg!(target_os = "macos") {
                bail!("[executor] kind = \"sandbox\": on this host the sandbox executor is not built yet (bubblewrap and Landlock)");
            }
            if let Some(m) = limits.memory {
                bail!("[executor] memory = {m} bytes: the sandbox executor on macOS cannot hold a memory limit");
            }
        }
    }
    Ok(kind)
}

/// What a path is to a sandboxed run's profile. The grant digests the
/// profile with each path named by its role, and each host cache's by the
/// cache's name ([`cache_name`]), so places and hosts given one profile
/// give one grant, and a run given another cache or socket another.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    /// The place's checkout.
    Place,
    /// The place's scratch directory.
    Scratch,
    /// A folder the runner keeps outside the place, its store or its task
    /// archives: by its role alone, since the run reaches it wherever the
    /// runner's own settings put it.
    Runner,
    /// A host cache's directory, by the cache's name.
    Cache(String),
    /// A host cache's socket, by its name.
    CacheSocket(String),
    /// The container engine's unix socket.
    EngineSocket,
    /// The container engine's TCP address.
    EngineTcp,
    /// The user's own temporary directory.
    UserTmp,
    /// The socket of sluice's git hook.
    Hook,
}

/// The unix sockets of the system that a sandboxed run reaches where its
/// policy lets it reach the network: the name resolver's, the system log's
/// and the Nix daemon's, each as macOS resolves it.
const SYSTEM_SOCKETS: [&str; 3] = [
    "/private/var/run/mDNSResponder",
    "/private/var/run/syslog",
    "/nix/var/nix/daemon-socket/socket",
];

/// The names of the services that a sandboxed run finds, each a filter with
/// why it stays open; it finds no other. Any other name can be a job's of the
/// user's launchd, which starts the job on the first message.
const SERVICES: [&str; 5] = [
    // macOS's own: a compiler, its linker, a signature, a name lookup, a
    // simulator and every program's own start ask them.
    "(global-name-prefix \"com.apple.\")",
    "(local-name-prefix \"com.apple.\")",
    // The services inside an app's own bundle or a framework's, which are
    // no job of the user's.
    "(xpc-service-name-prefix \"\")",
    // The two by which Chromium's own processes find each other, each name
    // made by a browser that the run started and holding a process ID.
    r#"(global-name-regex #"\.MachPortRendezvousServer\.[0-9]+$")"#,
    r#"(global-name-regex #"^org\.chromium\.crashpad\.child_port_handshake\.[0-9]+\.")"#,
];

/// The two services of macOS's that pass on a notification, on which a job of
/// launchd's can wait. Programs ask them as they start and go on without them,
/// so they are refused with no report, which would stand beside every fail.
const NOTIFICATIONS: [&str; 2] = [
    "(global-name \"com.apple.system.notification_center\")",
    "(global-name-prefix \"com.apple.distributed_notifications\")",
];

/// The service of macOS's that registers an app's jobs.
const REGISTERS_JOBS: &str = "(global-name \"com.apple.xpc.smd\")";

/// The rules that keep a sandboxed run from every job of the user's launchd,
/// each refusal as `deny` writes it
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`). A job
/// runs outside the sandbox with rights of its own, and what launchd tells
/// of one holds its environment. `job-creation`, which the credentials'
/// rules refuse, keeps a run from loading, stopping or changing one.
///
/// macOS's operation for a message to launchd, `mach-bootstrap`, refuses
/// nothing by itself, and its filter by a message's number is for a program
/// with an entitlement of Apple's. So each way is shut where it is asked:
///
/// - launchd starts a job by `kickstart` only for a program that holds an
///   entitlement of Apple's. `launchctl` is the one that a run could start,
///   and macOS ends a copy of it, so its path is all of it.
/// - Before it tells of a job, or starts one the older way, launchd asks the
///   sandbox of whoever asked, a program of any name, for
///   `process-info-pidinfo` with no process named. The three rules after the
///   refusal give back the read of every process, which names one.
/// - A message to a job's service starts it, so a run finds [`SERVICES`]
///   alone, and of macOS's own neither [`NOTIFICATIONS`] nor
///   [`REGISTERS_JOBS`].
fn launchd(deny: impl Fn(&str) -> String) -> String {
    let mut p = deny(&format!(
        "process-exec* (literal \"{}\")",
        crate::credentials::LAUNCHCTL
    ));
    p.push_str(&deny("process-info-pidinfo"));
    for whose in ["self", "pgrp", "others"] {
        p.push_str(&format!("(allow process-info-pidinfo (target {whose}))\n"));
    }
    p.push_str(&deny("mach-lookup"));
    p.push_str(&format!("(allow mach-lookup {})\n", SERVICES.join(" ")));
    for service in NOTIFICATIONS {
        p.push_str(&format!("(deny mach-lookup {service} (with no-report))\n"));
    }
    p.push_str(&deny(&format!("mach-lookup {REGISTERS_JOBS}")));
    p
}

impl Role {
    fn token(&self) -> String {
        match self {
            Role::Place => "<place>".into(),
            Role::Scratch => "<scratch>".into(),
            Role::Runner => "<runner>".into(),
            Role::Cache(name) => format!("<cache {name}>"),
            Role::CacheSocket(name) => format!("<cache-socket {name}>"),
            Role::EngineSocket => "<engine-socket>".into(),
            Role::EngineTcp => "<engine-tcp>".into(),
            Role::UserTmp => "<user-tmp>".into(),
            Role::Hook => "<hook-socket>".into(),
        }
    }
}

/// What the grant names a host cache's directory or socket by: the path
/// as the run's tools find it, under `~/` where it lies in `home`, the home
/// the host's settings expand `~/` in, and whole otherwise. So the same
/// cache in two hosts' homes has one name, and the Nix daemon's socket,
/// at one path on every host, is named by that path.
pub(crate) fn cache_name(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.to_string_lossy()),
        None => path.to_string_lossy().into_owned(),
    }
}

/// What a sandboxed run may reach, each path with its role, as [`seatbelt`]
/// writes its profile from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Reach {
    /// What it may write: the place's checkout and scratch, then the
    /// runner's folders outside them, then each host cache's directory by
    /// the cache's name.
    writable: Vec<(Role, PathBuf)>,
    /// Names of files the runner's tools stamp wherever they are installed.
    stamps: Vec<String>,
    network: Option<Network>,
    /// The unix sockets it may reach whatever the network: the engine's,
    /// then each cache's by its name.
    sockets: Vec<(Role, PathBuf)>,
    /// The container engine's TCP addresses, by host and port.
    tcp: Vec<(String, u16)>,
    /// The user's own temporary directory, resolved.
    user_tmp: Option<PathBuf>,
    /// The run's own mark, which each refusal rule carries so the kernel's
    /// report of a refusal names the run; `None` for a profile no run's
    /// refusals are read from.
    mark: Option<String>,
    /// The computer's credentials, which it never reaches, whatever else the
    /// profile opens.
    credentials: Kept,
    /// The run's own door, where the git hook of its writes asks sluice's
    /// host process; the hook's common socket is refused as any other is.
    door: Option<PathBuf>,
}

/// A sandboxed run's profile, and the grant it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Profile {
    /// The Seatbelt profile the run is held to.
    text: String,
    /// `sb2:` and the first 16 bytes of the SHA-256 of the profile with
    /// every path named by its role, in hex. `sb2:` names each host cache
    /// and its socket, which `sb1:` did not, so no grant of a run recorded
    /// before is the grant of one after.
    grant: String,
}

impl Reach {
    /// The profile written for the run, and its grant.
    fn profile(&self) -> Profile {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(seatbelt(self, true).as_bytes());
        let hex: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
        Profile {
            text: seatbelt(self, false),
            grant: format!("sb2:{hex}"),
        }
    }
}

/// A Seatbelt profile: everything a user may do, but writes only to
/// `reach.writable`, files named in its stamps, and the terminal and null
/// devices, a new pseudo-terminal's included; the network as
/// `reach.network` says: `Denied`, none, local sockets included;
/// `Localhost`, listening and connecting on localhost only, by address or
/// by name, and no other connection (name lookups included); any other,
/// every address, and of the unix sockets [`SYSTEM_SOCKETS`] and the run's
/// own alone; and, whatever the network, the run's door, on which
/// sluice's git hook asks,
/// each of its sockets and the container engine's TCP addresses, by host and
/// port; and no job of the user's launchd ([`launchd`]).
///
/// Each refusal rule but those of the notifications carries the run's mark,
/// `(with message "<mark>")`, so the kernel's report of what it refused names
/// the run; after the allowed
/// writes, a write to `/dev/dtracehelper`, which every program's loader is
/// refused and goes on from and no check needs, is refused with no report.
///
/// With `roles`, each path is named by its role, a host cache's directory
/// and socket by the cache's name, and each line is kept once, in order, so
/// a path given and resolved, or the same caches in two hosts' homes,
/// render the same, and one more cache or socket renders another; this is
/// the text the grant digests. Stamps, literal device paths and the
/// resolver's socket are written as they are either way, so the profile
/// written and its grant cannot drift.
fn seatbelt(reach: &Reach, roles: bool) -> String {
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let path = |role: &Role, p: &Path| match roles {
        true => quote(&role.token()),
        false => quote(&p.to_string_lossy()),
    };
    // Where Chromium keeps the socket that makes it one instance per
    // profile: the user's own temporary directory, whatever `TMPDIR` says,
    // so a browser test can start one.
    let browser = reach.user_tmp.as_ref().map(|t| {
        let t = match roles {
            true => Role::UserTmp.token().to_string(),
            false => regex_quote(&t.to_string_lossy()),
        };
        format!(
            "(regex #\"^{t}/\\.?(com\\.google\\.[Cc]hrome|org\\.chromium\\.[Cc]hromium)[.a-zA-Z]*\\.[A-Za-z0-9]+(/|$)\")"
        )
    });
    // The run's mark on each refusal rule, `<mark>` by role.
    let deny = |what: &str| match (&reach.mark, roles) {
        (Some(_), true) => format!("(deny {what} (with message \"<mark>\"))\n"),
        (Some(m), false) => format!("(deny {what} (with message \"{}\"))\n", quote(m)),
        (None, _) => format!("(deny {what})\n"),
    };
    let mut p = String::from("(version 1)\n(allow default)\n");
    p.push_str(&deny("file-write*"));
    p.push_str("(allow file-write*\n");
    for (role, w) in &reach.writable {
        p.push_str(&format!("  (subpath \"{}\")\n", path(role, w)));
    }
    if let Some(b) = &browser {
        p.push_str(&format!("  {b}\n"));
    }
    for s in &reach.stamps {
        p.push_str(&format!("  (regex #\"/{}$\")\n", regex_escape(s)));
    }
    // The null and terminal devices, and `/dev/ptmx`, from which a command
    // opens a pseudo-terminal of its own, whose end is a `ttys`.
    p.push_str("  (literal \"/dev/null\") (literal \"/dev/tty\") (literal \"/dev/ptmx\") (regex #\"^/dev/fd/\") (regex #\"^/dev/ttys\"))\n");
    // Refused as before, and reported by no one.
    p.push_str("(deny file-write-data (literal \"/dev/dtracehelper\") (with no-report))\n");
    match reach.network {
        Some(Network::Denied) => p.push_str(&deny("network*")),
        Some(Network::Localhost) => {
            p.push_str(&deny("network*"));
            p.push_str(
                "(allow network-bind network-inbound (local ip \"localhost:*\"))\n\
                 (allow network-outbound (remote ip \"localhost:*\"))\n",
            );
        }
        // A server on a unix socket takes orders as the person, so a run that
        // may reach any address reaches none but these, and its own below.
        Some(Network::Allowed) | None => {
            p.push_str(&deny("network-outbound (remote unix-socket)"));
            for socket in SYSTEM_SOCKETS {
                p.push_str(&format!(
                    "(allow network-outbound (remote unix-socket (path-literal \"{socket}\")))\n"
                ));
            }
        }
    }
    // A local socket of the run's own, its browser's included, unless the
    // run may have no connection at all.
    if reach.network != Some(Network::Denied) {
        let mut own: Vec<String> = reach
            .writable
            .iter()
            .map(|(role, w)| format!("(subpath \"{}\")", path(role, w)))
            .collect();
        own.extend(browser);
        // One rule a path: a socket filter takes one path, not a list.
        for o in own {
            p.push_str(&format!(
                "(allow network-bind network-inbound network-outbound (local unix-socket {o}))\n\
                 (allow network-outbound (remote unix-socket {o}))\n"
            ));
        }
    }
    // The run's door, whatever the network: what is asked there is sluice's
    // own question about a git write, and it takes nothing else.
    for s in reach.door.iter().flat_map(|s| given_and_resolved(s)) {
        p.push_str(&format!(
            "(allow network-outbound (remote unix-socket (path-literal \"{}\")))\n",
            path(&Role::Hook, &s)
        ));
    }
    // The container engine's socket, whatever the network; and each cache's.
    for (role, s) in &reach.sockets {
        p.push_str(&format!(
            "(allow network-outbound (remote unix-socket (path-literal \"{}\")))\n",
            path(role, s)
        ));
    }
    // The engine's TCP address, whatever the network. Seatbelt names a
    // remote host only as `localhost` or `*`; a name is resolved through
    // mDNSResponder's socket.
    for (host, port) in &reach.tcp {
        let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1");
        let at = if local { "localhost" } else { "*" };
        let address = match roles {
            true => Role::EngineTcp.token().to_string(),
            false => format!("{at}:{port}"),
        };
        p.push_str(&format!(
            "(allow network-outbound (remote tcp \"{address}\"))\n"
        ));
        if host.parse::<std::net::IpAddr>().is_err() && !local {
            p.push_str(
                "(allow network-outbound (remote unix-socket (path-literal \"/private/var/run/mDNSResponder\")))\n",
            );
        }
    }
    p.push_str(&launchd(deny));
    // The last rule that matches decides, so these stand after every other.
    p.push_str(&reach.credentials.seatbelt(reach.mark.as_deref(), roles));
    if !roles {
        return p;
    }
    let mut seen = std::collections::HashSet::new();
    p.lines()
        .filter(|l| seen.insert(*l))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// A path as a Seatbelt regular expression matching it literally.
fn regex_quote(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if c.is_ascii_alphanumeric() || c == '/' || c == '-' || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

/// The user's own temporary directory on macOS, resolved, which some
/// tools use whatever `TMPDIR` says, as `getconf` run through `programs`
/// says it.
fn user_tmp(programs: &crate::programs::Programs) -> Option<PathBuf> {
    let mut command = programs.command("/usr/bin/getconf");
    command.arg("DARWIN_USER_TEMP_DIR");
    let out = programs.output("getconf", command).ok()?;
    let dir = String::from_utf8(out.stdout).ok()?;
    std::fs::canonicalize(dir.trim()).ok()
}

fn regex_escape(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                vec![c]
            } else {
                vec!['\\', c]
            }
        })
        .collect()
}

/// `[tests] cold`: the tests a run holding any of is given no cache, named
/// as the gate's `require` names them, a target or a `#tag`.
pub fn cold_tests(tests: &Settings) -> Result<Vec<String>> {
    match tests.get("cold") {
        None => Ok(Vec::new()),
        Some(Setting::List(xs)) => Ok(xs.clone()),
        Some(_) => bail!("[tests] cold must be a list of tests, named as require names them"),
    }
}

fn text<'a>(settings: &'a Settings, key: &str) -> Result<Option<&'a str>> {
    match settings.get(key) {
        None => Ok(None),
        Some(Setting::Text(s)) => Ok(Some(s)),
        Some(_) => bail!("[tests] {key} must be a string"),
    }
}

/// `[tests] toolchain`: the command, or `None`.
fn toolchain_argv(tests: &Settings) -> Result<Option<Vec<String>>> {
    match tests.get("toolchain") {
        None => Ok(None),
        Some(Setting::List(xs)) if !xs.is_empty() => Ok(Some(xs.clone())),
        Some(_) => bail!("[tests] toolchain must be a list of strings, the command first"),
    }
}

/// The toolchain step's name.
const TOOLCHAIN: &str = "toolchain";

/// The bash that sources a run's toolchain, and runs a pool's chain of
/// several setups' one command, for a run whose PATH is `path`: the setup
/// crate's ([`sluice_setup::bash`]), the first `bash` there of version 4
/// or later, each `bash` it finds asked its version through `programs`,
/// outside the executor.
pub fn bash(
    path: Option<&str>,
    programs: &crate::programs::Programs,
) -> std::result::Result<PathBuf, sluice_setup::NoBash> {
    sluice_setup::bash(path.map(std::ffi::OsStr::new), |bash| {
        let mut command = programs.command(bash);
        command
            .args(sluice_setup::BASH_VERSION)
            .env_clear()
            .stdin(std::process::Stdio::null());
        let out = programs.output("equip", command).ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    })
}

/// [`bash`] on the PATH that a run started on this thread takes, as
/// [`environment`] gives it: a pool's job names its chain's bash by it.
pub fn runs_bash(
    programs: &crate::programs::Programs,
) -> std::result::Result<PathBuf, sluice_setup::NoBash> {
    bash(run_var("PATH").as_deref(), programs)
}

/// The toolchain step: the bash that sources what it prints named on the
/// PATH of `env` ([`bash`]), then `[tests] toolchain` run in the place,
/// outside the executor, and what it prints kept in `script`; that bash,
/// where the step passed. Its words are its error stream alone, since its
/// output is the script. A PATH with no bash to source the script fails
/// the step, in the words that name each `bash` it holds, before the
/// toolchain runs.
fn toolchain(
    argv: &[String],
    place: &Path,
    env: &BTreeMap<String, String>,
    script: &Path,
    programs: &crate::programs::Programs,
) -> Result<(EquipStep, Option<PathBuf>)> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| anyhow!("[tests] toolchain names no command"))?;
    let bash = match bash(env.get("PATH").map(String::as_str), programs) {
        Ok(bash) => bash,
        Err(none) => return Ok((failed(TOOLCHAIN, &none.to_string(), ""), None)),
    };
    let mut command = programs.command(program);
    command
        .args(args)
        .current_dir(place)
        .env_clear()
        .envs(env)
        .stdin(std::process::Stdio::null());
    let out = match programs.output("equip", command) {
        Ok(out) => out,
        Err(e) => {
            let step = failed(TOOLCHAIN, &format!("could not be run: {e}"), "");
            return Ok((step, None));
        }
    };
    let said = printed(&[&out.stderr]);
    match why(out.status) {
        Some(reason) => Ok((failed(TOOLCHAIN, &reason, &said), None)),
        None => {
            std::fs::write(script, out.stdout)
                .with_context(|| format!("writing {}", script.display()))?;
            Ok((passed(TOOLCHAIN, said), Some(bash)))
        }
    }
}

/// An error that says what it read was not there, as a run's folder or
/// its request removed.
fn gone(e: &anyhow::Error) -> bool {
    e.chain().any(|c| {
        c.downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound)
    })
}

/// What an equip step printed, each of `parts` as text and trimmed, one to
/// a line, the empty ones left out.
pub fn printed(parts: &[&[u8]]) -> String {
    parts
        .iter()
        .map(|p| String::from_utf8_lossy(p).trim().to_string())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Why a step's command did not pass, `exited <code>` or `ended by signal
/// <n>`; `None` where it exited 0.
pub fn why(status: std::process::ExitStatus) -> Option<String> {
    use std::os::unix::process::ExitStatusExt as _;
    if status.success() {
        return None;
    }
    Some(match (status.code(), status.signal()) {
        (Some(code), _) => format!("exited {code}"),
        (None, Some(signal)) => format!("ended by signal {signal}"),
        (None, None) => format!("ended {status}"),
    })
}

/// The step `name` as `out` judges it: its words are what it printed, its
/// output then its error stream, each trimmed, and one that did not pass is
/// given its exit, or the signal that ended it, before them.
pub fn judged(name: &str, out: &std::process::Output) -> EquipStep {
    let said = printed(&[&out.stdout, &out.stderr]);
    match why(out.status) {
        None => passed(name, said),
        Some(reason) => failed(name, &reason, &said),
    }
}

/// The step `name`, passed, with what it printed.
pub fn passed(name: &str, printed: String) -> EquipStep {
    EquipStep {
        step: name.into(),
        passed: true,
        words: printed,
    }
}

/// The step `name`, failed for `reason`, with what it printed after it
/// where it printed anything.
pub fn failed(name: &str, reason: &str, printed: &str) -> EquipStep {
    EquipStep {
        step: name.into(),
        passed: false,
        words: match printed {
            "" => reason.into(),
            said => format!("{reason}: {said}"),
        },
    }
}

/// The one sequence that equips a working copy before sluice runs
/// anything there, the request's place
/// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`): the
/// toolchain `[tests]` names, then the steps of the runner it names, each
/// with the stop it belongs to, then, where the request is held from the
/// network and the place's top holds `Cargo.lock` beside `Cargo.toml`,
/// the fetch, `cargo fetch`, which belongs to [`Through::Running`]; each run
/// outside the executor with `env`. Asked
/// through [`Through::Reading`] and later through [`Through::Running`],
/// it runs only the steps it had not run, so a run's equipping is one
/// sequence whose middle is the runner's queries. No step runs after one
/// that failed.
pub struct Equipping<'a> {
    request: &'a RunRequest,
    env: &'a BTreeMap<String, String>,
    jobs: usize,
    /// `[tests] toolchain`, where set.
    toolchain: Option<Vec<String>>,
    /// Where what the toolchain prints is kept.
    script: &'a Path,
    /// The bash that sources what the toolchain printed, once its step
    /// passed.
    bash: Option<PathBuf>,
    /// The runner's steps, in order.
    runner: Vec<moon::Step>,
    /// Whether the fetch ends the sequence: the run is held from the
    /// network and its place's top holds `Cargo.lock` beside `Cargo.toml`.
    fetch: bool,
    /// The steps run so far, in order.
    steps: Vec<EquipStep>,
    /// What runs each step's command.
    programs: &'a crate::programs::Programs,
    /// The host's caches, whose secrets no step's words hold.
    caches: &'a [HostCache],
}

impl<'a> Equipping<'a> {
    /// The sequence for `request`'s place by its `[tests]`, each step run
    /// with `env` through `programs`, the toolchain's output kept in `script`,
    /// and its words cleaned of the secrets of `caches`.
    /// Runs nothing.
    pub fn new(
        request: &'a RunRequest,
        env: &'a BTreeMap<String, String>,
        jobs: usize,
        script: &'a Path,
        programs: &'a crate::programs::Programs,
        caches: &'a [HostCache],
    ) -> Result<Self> {
        let toolchain = toolchain_argv(&request.tests)?;
        let runner = match text(&request.tests, "runner")? {
            Some("moon") => Moon.steps(&request.place.path),
            Some("command") => Vec::new(),
            Some(other) => {
                bail!(unknown_runner(other))
            }
            None => bail!(NO_RUNNER),
        };
        let top = &request.place.path;
        let fetch = held(request.limits.network)
            && top.join("Cargo.lock").is_file()
            && top.join("Cargo.toml").is_file();
        Ok(Equipping {
            request,
            env,
            jobs,
            toolchain,
            script,
            bash: None,
            runner,
            fetch,
            steps: Vec::new(),
            programs,
            caches,
        })
    }

    /// Run each step not yet run up to `stop`, in order, stopping at the
    /// first that fails. `Err` is sluice's own failure, never a step's.
    pub fn through(&mut self, stop: Through) -> Result<()> {
        while let Some(next) = self.next(stop) {
            let mut sourced = None;
            let mut step = match next {
                Next::Toolchain(argv) => {
                    let (step, bash) = toolchain(
                        argv,
                        &self.request.place.path,
                        self.env,
                        self.script,
                        self.programs,
                    )?;
                    sourced = bash;
                    step
                }
                Next::Runner(step) => (step.run)(&Moon, &self.context(), step.name),
                Next::Fetch => fetch(&self.context()),
            };
            // The toolchain's own step sources nothing.
            step.words = self.context().cleaned(&step.words);
            if sourced.is_some() {
                self.bash = sourced;
            }
            self.steps.push(step);
        }
        Ok(())
    }

    /// The step to run next on the way to `stop`: the toolchain where it
    /// is named and has not run, else the runner's next step that belongs
    /// to `stop`, else the fetch where it ends the sequence and `stop` is
    /// [`Through::Running`]; none once a step failed.
    fn next(&self, stop: Through) -> Option<Next<'_>> {
        if self.failed().is_some() {
            return None;
        }
        let first = usize::from(self.toolchain.is_some());
        match (&self.toolchain, self.steps.len().checked_sub(first)) {
            (Some(argv), None) => Some(Next::Toolchain(argv)),
            (_, Some(i)) => match self.runner.get(i) {
                Some(step) => (step.through <= stop).then_some(Next::Runner(step)),
                None => (i == self.runner.len() && self.fetch && stop == Through::Running)
                    .then_some(Next::Fetch),
            },
            (None, None) => unreachable!("with no toolchain the runner's steps are first"),
        }
    }

    /// [`Equipping::through`], failing with the step's name and its words
    /// where a step failed: a run whose working copy could not be equipped
    /// could not start.
    pub fn ready(&mut self, stop: Through) -> Result<()> {
        self.through(stop)?;
        match self.failed() {
            Some(step) => bail!("{}: {}", step.step, step.words),
            None => Ok(()),
        }
    }

    /// The step that failed, where one did.
    pub fn failed(&self) -> Option<&EquipStep> {
        self.steps.iter().find(|s| !s.passed)
    }

    /// The `Context` the runner's queries, plan and run use: the place and
    /// environment the steps had, with the toolchain's script sourced, by
    /// the bash its step named, where the toolchain ran and passed.
    pub fn context(&self) -> Context<'a> {
        Context {
            request: self.request,
            env: self.env,
            toolchain: self.bash.clone().map(|bash| Sourced {
                script: self.script,
                bash,
            }),
            jobs: self.jobs,
            programs: self.programs,
            caches: self.caches,
        }
    }

    /// The steps run, in order.
    pub fn equipped(self) -> Equipped {
        Equipped { steps: self.steps }
    }
}

/// The step [`Equipping::through`] runs next.
enum Next<'a> {
    /// `[tests] toolchain`, this command.
    Toolchain(&'a [String]),
    /// One of the runner's steps.
    Runner(&'a moon::Step),
    /// The fetch of the place's locked dependencies.
    Fetch,
}

/// The fetch step's name, as sluice runs it.
const FETCH: &str = "cargo fetch";

/// The fetch step, last of the sequence before a run held from the network
/// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`): every
/// package the `Cargo.lock` at the place's top names, for every platform,
/// fetched into the cargo home the run's environment names. cargo is asked
/// from its caches alone first, and with the network only where that call
/// did not pass, so a warm cache costs no network call; each call holds
/// `--locked`, so cargo fetches no package the lock does not name and
/// never writes it. The step is its last call's, judged as every step is:
/// any refusal, a lock its manifests outgrew among them, fails it.
fn fetch(cx: &Context) -> EquipStep {
    let offline = fetch_call(cx, &["cargo", "fetch", "--locked", "--offline"]);
    if offline.passed {
        return offline;
    }
    fetch_call(cx, &["cargo", "fetch", "--locked"])
}

/// `argv` run as the step [`FETCH`] at the place's top, outside the
/// executor, with the toolchain sourced and the sequence's environment.
fn fetch_call(cx: &Context, argv: &[&str]) -> EquipStep {
    let argv = cx.argv(argv);
    let mut command = cx.programs.command(&argv[0]);
    command
        .args(&argv[1..])
        .current_dir(&cx.request.place.path)
        .env_clear()
        .envs(cx.env)
        .stdin(std::process::Stdio::null());
    match cx.programs.output("equip", command) {
        Ok(out) => judged(FETCH, &out),
        Err(e) => failed(FETCH, &format!("could not be run: {e}"), ""),
    }
}

/// What a check may need of sluice's own environment: paths, the user,
/// the locale, the terminal, the tool homes `PATH` points into, and where
/// moon's and proto's plugins come from.
const KEEP: [&str; 12] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "LANG",
    "TERM",
    // A proto shim on PATH resolves its tool under its home.
    "PROTO_HOME",
    "MOON_HOME",
    // Where moon and proto fetch their own plugins from, which a fresh home
    // has none of. Each names the registry's owner and changes no check.
    moon::MOONS_PLUGINS_FROM.0,
    moon::PROTOS_PLUGINS_FROM.0,
];

/// Whether a run keeps `name` of the environment it is started from, `KEEP`
/// and the locale's `LC_*`: what sluice's host process keeps of its
/// starter's, beside the host's own settings.
pub fn run_keeps(name: &str) -> bool {
    KEEP.contains(&name) || name.starts_with("LC_")
}

/// The variables that a run with the container engine takes of the
/// environment it is started from, so the engine's client finds the engine
/// as the user's does.
const DOCKER: [&str; 6] = [
    "DOCKER_HOST",
    "DOCKER_CONTEXT",
    "DOCKER_CONFIG",
    "DOCKER_TLS_VERIFY",
    "DOCKER_TLS",
    "DOCKER_CERT_PATH",
];

thread_local! {
    /// The caller's run variables while `sluice host` runs a session's
    /// command on this thread.
    static RUN_ENV: std::sync::Mutex<Option<BTreeMap<String, String>>> =
        const { std::sync::Mutex::new(None) };
}

/// The variables of this process's environment that a run keeps, and
/// [`MOVES`], which choose what it is kept from: what a session's command
/// sends `sluice host` as its caller's.
pub fn run_env_here() -> BTreeMap<String, String> {
    std::env::vars()
        .filter(|(k, _)| {
            let k = k.as_str();
            run_keeps(k) || DOCKER.contains(&k) || MOVES.contains(&k)
        })
        .collect()
}

/// Run `f` with `env` as the caller's run variables on this thread: a run
/// started in it takes those of `env` in place of this process's own.
pub fn with_run_env<T>(env: BTreeMap<String, String>, f: impl FnOnce() -> T) -> T {
    let before = RUN_ENV.with(|c| c.locked().replace(env));
    let ran = f();
    RUN_ENV.with(|c| *c.locked() = before);
    ran
}

/// The run variables a run started on this thread takes: the caller's where
/// a session's command runs on it, else this process's own.
pub(crate) fn run_vars() -> BTreeMap<String, String> {
    RUN_ENV
        .with(|c| c.locked().clone())
        .unwrap_or_else(|| std::env::vars().collect())
}

/// `name` of the run variables, as [`run_vars`] gives them.
fn run_var(name: &str) -> Option<String> {
    match RUN_ENV.with(|c| c.locked().as_ref().map(|env| env.get(name).cloned())) {
        Some(value) => value,
        None => std::env::var(name).ok(),
    }
}

/// What a development shell sets that the host process keeps none of, by
/// prefix, whatever else would keep it: the shell's own settings name the
/// shell's working copy, which no repository the host process holds is. Their
/// names stay here, in the check profile, since no code outside a profile
/// names a tool (`each-seam-is-bound-by-naming-one-profile`).
pub const SHELL_ONLY: [&str; 5] = ["DEVENV_", "DIRENV_", "IN_NIX_SHELL", "NIX_", "MOON_"];

/// Whether sluice sets `name` for every run itself: what it keeps of its
/// own environment, the locale's `LC_*`, its own `SLUICE_*` and the nix
/// settings of [`nix_bound`]. A host's cache declares none of them, so
/// none is silently replaced.
pub fn sets_itself(name: &str) -> bool {
    KEEP.contains(&name)
        || name.starts_with("LC_")
        || name.starts_with("SLUICE_")
        || nix_bound(1).iter().any(|(set, _)| *set == name)
}

/// The nix settings that hold the builds a run asks the nix daemon for to
/// the run's cores, `jobs`: one build at a time, given all of them, so
/// the builds the daemon runs for the run take its cores and no more
/// (`each-run-gets-the-cores-of-its-cost`). The daemon takes a client's
/// `cores` and `max-jobs` whether it trusts the client or not, so no
/// setting of the host's daemon is needed. devenv sets both itself over
/// `NIX_CONFIG`, from its own variables, which it reads as one byte.
fn nix_bound(jobs: usize) -> [(&'static str, String); 3] {
    [
        ("NIX_CONFIG", format!("cores = {jobs}\nmax-jobs = 1")),
        ("DEVENV_CORES", jobs.min(usize::from(u8::MAX)).to_string()),
        ("DEVENV_MAX_JOBS", "1".into()),
    ]
}

/// The command's environment: what a check may need of sluice's own
/// (`KEEP`), where the plugins of moon and proto come from where sluice
/// runs them for the run ([`Moon::plugins_from`]), the place's paths, its
/// cores as `SLUICE_JOBS` and as the nix settings that hold its builds to
/// them, the variables the host's `caches` declare, and nothing else that
/// names another place or tool: no `GIT_*`, other `MOON_*`, `DEVENV_*` or
/// `DIRENV_*`.
fn environment(
    request: &RunRequest,
    jobs: usize,
    caches: &[HostCache],
) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = run_vars()
        .into_iter()
        .filter(|(k, _)| KEEP.contains(&k.as_str()) || k.starts_with("LC_"))
        .collect();
    // A toolchain's script is sourced over these, so a value of the
    // repository's own shell wins, as one of the host's does here.
    if matches!(request.tests.get("runner"), Some(Setting::Text(r)) if r == "moon") {
        for (name, owner) in Moon.plugins_from(&request.place.path) {
            env.entry(name.into()).or_insert_with(|| owner.into());
        }
    }
    env.insert(
        "SLUICE_CHECKOUT".into(),
        request.place.path.to_string_lossy().into(),
    );
    env.insert(
        "SLUICE_TMP".into(),
        request.place.tmp.to_string_lossy().into(),
    );
    env.insert("SLUICE_JOBS".into(), jobs.to_string());
    env.extend(nix_bound(jobs).map(|(name, value)| (name.to_string(), value)));
    // The place's short name and its ports.
    env.extend(request.place.env.clone());
    // The host's caches, as its config declares them; none of them is a
    // variable sluice sets itself (`sets_itself`).
    for cache in caches {
        env.extend(cache.env.clone());
    }
    // The container engine's client finds the engine as the user's does,
    // over TLS where the user's would.
    if request.limits.docker {
        for k in DOCKER {
            if let Some(v) = run_var(k) {
                env.insert(k.into(), v);
            }
        }
    }
    env
}

/// A run's command's environment: [`environment`], with `telemetry`, the
/// variables that join what the checks export to the round, and, under the
/// sandbox, `TMPDIR` the place's scratch.
fn run_environment(
    request: &RunRequest,
    jobs: usize,
    caches: &[HostCache],
    kind: Kind,
    telemetry: BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut env = environment(request, jobs, caches);
    env.extend(telemetry);
    if kind == Kind::Sandbox {
        env.insert("TMPDIR".into(), request.place.tmp.to_string_lossy().into());
    }
    env
}

/// A cache whose `dir` is the run's checkout, holds it or lies inside it
/// would let one checkout write another's; the run is refused before
/// anything of it runs.
fn outside_checkout(checkout: &Path, caches: &[HostCache]) -> Result<()> {
    let checkout = resolved(checkout);
    for cache in caches {
        let dir = resolved(&cache.dir);
        let how = if dir == checkout {
            "is"
        } else if checkout.starts_with(&dir) {
            "holds"
        } else if dir.starts_with(&checkout) {
            "lies inside"
        } else {
            continue;
        };
        bail!(
            "the host's [[caches]] dir {} {how} this run's checkout {}: a shared cache lies \
             outside every checkout",
            cache.dir.display(),
            checkout.display()
        );
    }
    Ok(())
}

/// `path` with its longest part that exists resolved, the rest as given.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = path;
    loop {
        if let Ok(real) = std::fs::canonicalize(at) {
            return rest.iter().rev().fold(real, |p, c| p.join(c));
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                at = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// Where a run with `docker = true` reaches the container engine, and where
/// the engine is looked for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Endpoint {
    /// A unix socket, by its path.
    Unix(PathBuf),
    /// A TCP address, over TLS where `tls` says.
    Tcp {
        host: String,
        port: u16,
        tls: Option<EngineTls>,
    },
}

/// How the engine's client speaks TLS to it, as `DOCKER_TLS_VERIFY`,
/// `DOCKER_TLS` and `DOCKER_CERT_PATH` say.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EngineTls {
    /// The engine's certificate is verified against `ca.pem`.
    pub verify: bool,
    /// Where `ca.pem`, `cert.pem` and `key.pem` are.
    pub certs: PathBuf,
}

impl std::fmt::Display for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Endpoint::Unix(path) => write!(f, "{}", path.display()),
            Endpoint::Tcp { port, .. } => write!(f, "tcp://{}:{port}", self.host_part()),
        }
    }
}

impl Endpoint {
    /// A TCP endpoint's host as an address names it: an IPv6 address in
    /// brackets.
    fn host_part(&self) -> String {
        match self {
            Endpoint::Tcp { host, .. } if host.contains(':') => format!("[{host}]"),
            Endpoint::Tcp { host, .. } => host.clone(),
            Endpoint::Unix(_) => String::new(),
        }
    }
}

/// The container engine's endpoints a run with `docker = true` may reach,
/// and the ones the engine is looked for at: those [`ENGINE_SOCKETS_VAR`]
/// names where it is set, else `DOCKER_HOST`'s, a unix socket or a TCP
/// address, and the usual places engines on macOS put their sockets; each
/// socket by the path given and the path it resolves to.
pub fn engine_endpoints() -> Vec<Endpoint> {
    let tls = engine_tls();
    let mut found = Vec::new();
    if let Some(v) = std::env::var_os(ENGINE_SOCKETS_VAR) {
        for e in listed(&v.to_string_lossy()) {
            match e.starts_with("tcp://") {
                true => found.extend(docker_host(e, tls.clone())),
                false => found.push(Endpoint::Unix(e.into())),
            }
        }
    } else {
        if let Some(e) = run_var("DOCKER_HOST").and_then(|h| docker_host(&h, tls)) {
            found.push(e);
        }
        found.push(Endpoint::Unix("/var/run/docker.sock".into()));
        if let Some(home) = run_var("HOME").map(PathBuf::from) {
            for p in [
                ".docker/run/docker.sock",
                ".orbstack/run/docker.sock",
                ".colima/default/docker.sock",
            ] {
                found.push(Endpoint::Unix(home.join(p)));
            }
        }
    }
    let mut all = Vec::new();
    for e in found {
        if let Endpoint::Unix(p) = &e {
            if let Ok(real) = std::fs::canonicalize(p) {
                all.push(Endpoint::Unix(real));
            }
        }
        all.push(e);
    }
    all.sort();
    all.dedup();
    all
}

/// The entries of [`ENGINE_SOCKETS_VAR`]: separated by `:` where the next
/// begins with `/` or `tcp://`, so an address's own colons stay in it.
fn listed(v: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (at, _) in v.match_indices(':') {
        let next = &v[at + 1..];
        let starts =
            next.starts_with("tcp://") || (next.starts_with('/') && !next.starts_with("//"));
        if starts && at > from {
            out.push(&v[from..at]);
            from = at + 1;
        }
    }
    if from < v.len() {
        out.push(&v[from..]);
    }
    out
}

/// How the engine's client speaks TLS where it is reached by TCP: verifying
/// the engine under `DOCKER_TLS_VERIFY`, not under `DOCKER_TLS` alone, with
/// the files of `DOCKER_CERT_PATH`, else of `~/.docker`; `None` where
/// neither is set.
fn engine_tls() -> Option<EngineTls> {
    let set = |k: &str| run_var(k).is_some_and(|v| !v.is_empty());
    let verify = set("DOCKER_TLS_VERIFY");
    if !verify && !set("DOCKER_TLS") {
        return None;
    }
    let certs = match run_var("DOCKER_CERT_PATH").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => run_var("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(".docker"),
    };
    Some(EngineTls { verify, certs })
}

/// The endpoint `DOCKER_HOST` names, as the engine's client reads it:
/// `unix://<path>`, or `tcp://<host>[:<port>]`, the port 2376 over TLS and
/// 2375 without where none is given; `None` for any other scheme (`ssh://`,
/// `npipe://`), which the look does not read.
pub fn docker_host(value: &str, tls: Option<EngineTls>) -> Option<Endpoint> {
    if let Some(path) = value.strip_prefix("unix://") {
        return Some(Endpoint::Unix(path.into()));
    }
    let rest = value.strip_prefix("tcp://")?.trim_end_matches('/');
    let (host, port) = match rest.strip_prefix('[') {
        Some(v6) => {
            let (host, after) = v6.split_once(']')?;
            (host, after.strip_prefix(':'))
        }
        None => match rest.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (rest, None),
        },
    };
    let port = match port {
        Some(p) => p.parse().ok()?,
        None if tls.is_some() => 2376,
        None => 2375,
    };
    (!host.is_empty()).then(|| Endpoint::Tcp {
        host: host.into(),
        port,
        tls,
    })
}

/// The tests' way to name where a fake container engine listens, as a list
/// of unix sockets' paths and `tcp://` addresses: where set, these replace
/// the host's endpoints both where the engine is looked for and where the
/// sandbox lets a run reach it, so the look finds only what the run would
/// reach. A host names its engine by `DOCKER_HOST`.
pub const ENGINE_SOCKETS_VAR: &str = "SLUICE_ENGINE_SOCKETS";

/// The link NixOS and nix-darwin keep to the active system's store path,
/// pointed at another by every switch. A host where it is no link is one
/// Nix doesn't manage, and nothing of its system is read.
pub const SYSTEM_LINK: &str = "/run/current-system";

/// The tests' way to name the link the active system is read from, in
/// place of [`SYSTEM_LINK`], as [`ENGINE_SOCKETS_VAR`] names the
/// engine's sockets.
pub const SYSTEM_LINK_VAR: &str = "SLUICE_SYSTEM_LINK";

/// The store path `link` names, read as a link and nothing more, no command
/// run; `None` where it is no link, or cannot be read.
fn nix_system(link: &Path) -> Option<PathBuf> {
    std::fs::read_link(link).ok()
}

/// The words of a switch of the host's system during a run
/// (`a-run-the-hosts-system-switched-under-has-no-outcome`), where the run
/// noted a system as it `began` and the link names another `now`; `None`
/// where it noted none, the link names none now, or both name one.
fn switch(began: Option<&Path>, now: Option<&Path>) -> Option<String> {
    let (from, to) = (began?, now?);
    (from != to).then(|| {
        format!(
            "the host's system was switched during the run, from {} to {}",
            from.display(),
            to.display()
        )
    })
}

/// How long the engine look waits for an endpoint to take its connection,
/// and again for its answer.
const ENGINE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// `None` when a container engine answers at one of `endpoints`, by the
/// Docker Engine API's `GET /_ping` over each unix socket that exists
/// and each TCP address, the first answering `200` ending the look;
/// otherwise why not, beginning with what is missing: `no container
/// engine answers: `, then each endpoint tried with what it said, or,
/// where none was, the paths looked at. It runs as the process that
/// would run the checks, so it finds what their run would reach. Each
/// ping reaches its engine by `transport`.
fn engine_unmet_over(transport: &dyn engine::Transport, endpoints: &[Endpoint]) -> Option<String> {
    let mut said = Vec::new();
    let mut looked = std::collections::BTreeSet::new();
    for e in endpoints {
        if let Endpoint::Unix(socket) = e {
            if !socket.exists() {
                continue;
            }
            // A path and the path it resolves to are one socket.
            let real = std::fs::canonicalize(socket).unwrap_or_else(|_| socket.clone());
            if !looked.insert(real) {
                continue;
            }
        }
        match transport.ping(e) {
            Ok(()) => return None,
            Err(why) => said.push(format!("{e} {why}")),
        }
    }
    let said = if said.is_empty() {
        let paths: Vec<String> = endpoints.iter().map(|e| e.to_string()).collect();
        match paths.is_empty() {
            true => "no socket to look at".into(),
            false => format!("no socket at {}", paths.join(", ")),
        }
    } else {
        said.join("; ")
    };
    Some(format!("no container engine answers: {said}"))
}

/// `GET /_ping` over the unix socket `socket`: `Ok` when it answers `200`,
/// else what it did, in words. The connection is made on a thread of its
/// own, so a socket that never takes it holds the look no longer than
/// [`ENGINE_WAIT`].
fn ping(socket: &Path) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Read, Write};
    enum Step {
        Connected,
        Said(std::io::Result<String>),
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let path = socket.to_path_buf();
    std::thread::spawn(move || {
        let said = (|| {
            let mut s = std::os::unix::net::UnixStream::connect(&path)?;
            let _ = tx.send(Step::Connected);
            s.set_read_timeout(Some(ENGINE_WAIT))?;
            s.set_write_timeout(Some(ENGINE_WAIT))?;
            s.write_all(b"GET /_ping HTTP/1.0\r\nHost: docker\r\n\r\n")?;
            let mut status = String::new();
            BufReader::new(s.take(512)).read_line(&mut status)?;
            Ok(status)
        })();
        let _ = tx.send(Step::Said(said));
    });
    let wait = format!("{}s", ENGINE_WAIT.as_secs());
    let said = match rx.recv_timeout(ENGINE_WAIT) {
        Ok(Step::Connected) => match rx.recv_timeout(ENGINE_WAIT * 2) {
            Ok(Step::Said(said)) => said,
            _ => return Err(format!("gave no answer within {wait}")),
        },
        Ok(Step::Said(said)) => said,
        Err(_) => return Err(format!("took no connection within {wait}")),
    };
    match said {
        Ok(status) => ping_said(&status),
        Err(e) => Err(io_words(&e, &wait)),
    }
}

/// What an engine's answer to `GET /_ping` over a unix socket says, by the
/// status line it began with: `Ok` for `200`, else what it did, in words.
fn ping_said(status: &str) -> Result<(), String> {
    match status.split_whitespace().nth(1) {
        Some("200") => Ok(()),
        Some(_) => Err(format!("answered {}", status.trim())),
        None if status.trim().is_empty() => Err("closed the connection unanswered".into()),
        None => Err(format!("answered {:?}", status.trim())),
    }
}

/// What an engine's answer to `GET /_ping` at a TCP address says, by its
/// `status`: `Ok` for `200`, else what it did, in words.
fn ping_status(status: ureq::http::StatusCode) -> Result<(), String> {
    match status.as_u16() {
        200 => Ok(()),
        _ => Err(format!("answered {status}")),
    }
}

/// What a failed read or write on an engine's unix socket did, in words,
/// an answer waited for up to `wait`.
fn io_words(e: &std::io::Error, wait: &str) -> String {
    match e.kind() {
        std::io::ErrorKind::ConnectionRefused => "refused the connection".into(),
        std::io::ErrorKind::PermissionDenied => "refused this user".into(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
            format!("gave no answer within {wait}")
        }
        _ => e.to_string(),
    }
}

/// `GET /_ping` at the TCP address `host:port`, plain or over `tls`: `Ok`
/// when it answers `200`, else what it did, in words. The look is one try:
/// it asks the host's engine, not a remote.
fn ping_tcp(host: &str, port: u16, tls: Option<&EngineTls>) -> Result<(), String> {
    let wait = format!("{}s", ENGINE_WAIT.as_secs());
    let mut config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(ENGINE_WAIT))
        .timeout_global(Some(ENGINE_WAIT * 3))
        .user_agent("sluice");
    let scheme = match tls {
        Some(t) => {
            config = config.tls_config(engine_tls_config(t)?);
            "https"
        }
        None => "http",
    };
    let agent: ureq::Agent = config.build().into();
    match agent.get(&format!("{scheme}://{host}:{port}/_ping")).call() {
        Ok(r) => ping_status(r.status()),
        Err(e) => Err(tcp_words(e, &wait)),
    }
}

/// What a failed call to an engine at a TCP address did, in words, an
/// answer waited for up to `wait` once [`ENGINE_WAIT`] gave the
/// connection.
fn tcp_words(e: ureq::Error, wait: &str) -> String {
    match e {
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => {
            "refused the connection".into()
        }
        ureq::Error::ConnectionFailed => "refused the connection".into(),
        ureq::Error::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => {
            format!("took no connection within {}s", ENGINE_WAIT.as_secs())
        }
        ureq::Error::Timeout(_) => format!("gave no answer within {wait}"),
        ureq::Error::HostNotFound => "names no host that resolves".into(),
        // A TLS failure is told in TLS's own words.
        ureq::Error::Io(io) => io.to_string(),
        other => other.to_string(),
    }
}

/// The TLS the engine's client speaks: its certificate and key from
/// `cert.pem` and `key.pem` where they are, and the engine verified against
/// `ca.pem` where `verify` asks, else not verified.
fn engine_tls_config(tls: &EngineTls) -> Result<ureq::tls::TlsConfig, String> {
    use ureq::tls::{parse_pem, ClientCert, PemItem, RootCerts, TlsConfig};
    let read = |name: &str| {
        let path = tls.certs.join(name);
        std::fs::read(&path).map_err(|e| format!("could not read {}: {e}", path.display()))
    };
    let certs = |pem: &[u8]| {
        parse_pem(pem)
            .filter_map(|i| match i {
                Ok(PemItem::Certificate(c)) => Some(c),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut config = TlsConfig::builder();
    if let (Ok(cert), Ok(key)) = (read("cert.pem"), read("key.pem")) {
        let key = parse_pem(&key).find_map(|i| match i {
            Ok(PemItem::PrivateKey(k)) => Some(k),
            _ => None,
        });
        if let Some(key) = key {
            config = config.client_cert(Some(ClientCert::new_with_certs(&certs(&cert), key)));
        }
    }
    config = match tls.verify {
        true => config.root_certs(RootCerts::new_with_certs(&certs(&read("ca.pem")?))),
        false => config.disable_verification(true),
    };
    Ok(config.build())
}

/// A path by the path given and, where it differs, the path it resolves to
/// through its nearest directory that exists ([`resolved`]): Seatbelt
/// matches resolved paths, and `/var` is `/private/var`, so a path not made
/// yet under a link is matched where it will lie once made. sluice makes
/// nothing of it.
pub(crate) fn given_and_resolved(path: &Path) -> Vec<PathBuf> {
    let mut paths = vec![path.to_path_buf()];
    let real = resolved(path);
    if real != path {
        paths.push(real);
    }
    paths
}

/// The Seatbelt profile of a run in `place`, and its grant
/// (`a-sandboxed-run-writes-only-where-its-profile-allows`): its checkout and
/// scratch directory writable, each `dir` of the host's `caches`, and each
/// folder of `shared`, where the runner keeps what it shares between runs,
/// moon's store and its task archives, where it lies outside them; the
/// container engine's `engines`, its sockets and its TCP addresses, reachable
/// when `limits` allow it, and each `socket` of the caches, whatever the
/// network. The grant names each shared folder `<runner>`, and each cache's
/// directory and socket by its name under `home` ([`cache_name`]), so a run
/// given another cache or socket has another grant
/// (`a-keys-results-are-weighed-only-under-one-grant`). Each refusal rule
/// carries `mark`, the run's. `user_tmp` is the user's own temporary
/// directory, as [`user_tmp`] reads it of the system: the caller reads it,
/// so the profile renders from what it is given.
#[allow(clippy::too_many_arguments)]
fn sandbox_profile(
    place: &Place,
    limits: &Limits,
    stamps: &[&str],
    caches: &[HostCache],
    home: Option<&Path>,
    shared: &[&Path],
    engines: Vec<Endpoint>,
    mark: Option<&str>,
    user_tmp: Option<PathBuf>,
    credentials: Kept,
    door: Option<PathBuf>,
) -> Profile {
    Reach {
        mark: mark.map(str::to_string),
        credentials,
        door,
        ..sandbox_reach(
            place, limits, stamps, caches, home, shared, engines, user_tmp,
        )
    }
    .profile()
}

/// What [`sandbox_profile`] writes its profile from, with `user_tmp` the
/// user's own temporary directory.
#[allow(clippy::too_many_arguments)]
fn sandbox_reach(
    place: &Place,
    limits: &Limits,
    stamps: &[&str],
    caches: &[HostCache],
    home: Option<&Path>,
    shared: &[&Path],
    engines: Vec<Endpoint>,
    user_tmp: Option<PathBuf>,
) -> Reach {
    let mut writable = vec![
        (Role::Place, resolved(&place.path)),
        (Role::Scratch, resolved(&place.tmp)),
    ];
    // The store the run records, the one its proof is read from, and the
    // folder the runner keeps its task archives in, wherever a link leads
    // it. One in the checkout or its scratch adds nothing, so such a run's
    // profile is the one it is given with none.
    for folder in shared {
        let real = resolved(folder);
        if !writable.iter().any(|(_, w)| real.starts_with(w)) {
            writable.extend(
                given_and_resolved(folder)
                    .into_iter()
                    .map(|p| (Role::Runner, p)),
            );
        }
    }
    let engines = if limits.docker { engines } else { Vec::new() };
    let mut engine_sockets = Vec::new();
    let mut tcp = Vec::new();
    for e in engines {
        match e {
            Endpoint::Unix(p) => engine_sockets.push(p),
            Endpoint::Tcp { host, port, .. } => tcp.push((host, port)),
        }
    }
    // Each cache by its name, in the order of their names, so two hosts
    // that list the same caches in another order give one grant.
    let mut named: Vec<(String, &HostCache)> = caches
        .iter()
        .map(|c| (cache_name(&c.dir, home), c))
        .collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    let mut cache_sockets = Vec::new();
    for (name, cache) in named {
        writable.extend(
            given_and_resolved(&cache.dir)
                .into_iter()
                .map(|p| (Role::Cache(name.clone()), p)),
        );
        if let Some(s) = &cache.socket {
            let name = cache_name(s, home);
            cache_sockets.extend(given_and_resolved(s).into_iter().map(|p| (name.clone(), p)));
        }
    }
    engine_sockets.sort();
    engine_sockets.dedup();
    cache_sockets.sort();
    cache_sockets.dedup();
    cache_sockets.retain(|(_, s)| !engine_sockets.contains(s));
    let sockets = engine_sockets
        .into_iter()
        .map(|p| (Role::EngineSocket, p))
        .chain(
            cache_sockets
                .into_iter()
                .map(|(name, p)| (Role::CacheSocket(name), p)),
        )
        .collect();
    Reach {
        writable,
        stamps: stamps.iter().map(|s| s.to_string()).collect(),
        network: limits.network,
        sockets,
        tcp,
        user_tmp,
        mark: None,
        credentials: Kept::default(),
        door: None,
    }
}

/// The door of a run of `kind` whose folder is `dir`: a sandboxed run's own,
/// where `programs` are those of a host process, which opens it. An open run
/// is confined in nothing else, so it has none and asks at the hook's common
/// socket.
fn own_door(kind: Kind, programs: &crate::programs::Programs, dir: &Path) -> Option<PathBuf> {
    match kind {
        Kind::Sandbox => programs.supervisors().door(dir),
        Kind::Open => None,
    }
}

/// What a run's command is told of the network, `PROTO_OFFLINE=1` where the
/// sandbox holds it from the network, so proto and moon take themselves for
/// offline and ask no host whether they are, which the sandbox would
/// refuse; nothing where the run may reach the network, an open run on its
/// own machine under a held policy among them
/// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`).
fn offline(kind: Kind, network: Option<Network>) -> Option<(String, String)> {
    (kind == Kind::Sandbox && held(network)).then(|| ("PROTO_OFFLINE".to_string(), "1".to_string()))
}

/// Whether a run whose policy says `network` is held from the network:
/// `[executor] network = false` or `"localhost"`. The one test read by the
/// offline word, which only the sandbox's run gets, and by [`Equipping`]'s
/// fetch, which the policy keys on every machine
/// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
fn held(network: Option<Network>) -> bool {
    matches!(network, Some(Network::Denied | Network::Localhost))
}

/// A run's mark, `sluice-run:` and 16 hex characters of the SHA-256 of its
/// directory and the time it started, so no two runs share one.
fn run_mark(dir: &Path, started_ms: i64) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(dir.as_os_str().as_encoded_bytes());
    h.update(b"\0");
    h.update(started_ms.to_string().as_bytes());
    let hex: String = h.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sluice-run:{hex}")
}

/// The watch a sandboxed run's supervisor keeps its sandbox's reports with,
/// `log` streaming every report of `mark`.
fn watch_argv(log: &Path, mark: &str) -> Vec<String> {
    vec![
        log.to_string_lossy().into_owned(),
        "stream".into(),
        "--style".into(),
        "ndjson".into(),
        "--predicate".into(),
        format!("sender == \"Sandbox\" AND eventMessage CONTAINS \"{mark}\""),
    ]
}

/// The program a sandboxed run's reports are streamed with on the host.
const LOG: &str = "/usr/bin/log";

/// `[tests] release`: the command, or `None`.
fn release_argv(tests: &Settings) -> Result<Option<Vec<String>>> {
    command_setting(tests, "release")
}

/// Whether the policy's `[tests]` name a release command, read from them
/// alone, so a release that has none makes and runs nothing.
pub fn names_release(tests: &Settings) -> Result<bool> {
    Ok(release_argv(tests)?.is_some())
}

/// A command `[tests]` names under `key`: a list, the command first, or a
/// string run by `sh -c`.
fn command_setting(tests: &Settings, key: &str) -> Result<Option<Vec<String>>> {
    match tests.get(key) {
        None => Ok(None),
        Some(Setting::Text(t)) => Ok(Some(vec!["/bin/sh".into(), "-c".into(), t.clone()])),
        Some(Setting::List(xs)) if !xs.is_empty() => Ok(Some(xs.clone())),
        Some(_) => bail!("[tests] {key} must be a string or a list, the command first"),
    }
}

/// `[tests] not_run`: a number or a list of them.
fn not_run_exits(tests: &Settings) -> Result<Vec<i32>> {
    let parse = |s: &str| {
        s.parse::<i32>()
            .with_context(|| format!("[tests] not_run lists exits, not {s:?}"))
    };
    match tests.get("not_run") {
        None => Ok(Vec::new()),
        Some(Setting::Text(t)) => Ok(vec![parse(t)?]),
        Some(Setting::List(xs)) => xs.iter().map(|x| parse(x)).collect(),
        Some(_) => bail!("[tests] not_run must be an exit or a list of them"),
    }
}

/// The release command of `place` as the policy's `[tests]` and limits
/// state it now, under the same executor, toolchain and environment its
/// runs had on `machine`, ports and the host's `caches` included; `None`
/// when the policy names no release command. What the toolchain and the
/// executor write goes in `dir`, and its toolchain is entered through
/// `processes`.
#[allow(clippy::too_many_arguments)]
pub fn release_request(
    place: &Place,
    tests: &Settings,
    limits: &Limits,
    machine: Machine,
    jobs: usize,
    caches: &[HostCache],
    kept: &Kept,
    dir: &Path,
    programs: &crate::programs::Programs,
) -> Result<Option<Request>> {
    let Some(release) = release_argv(tests)? else {
        return Ok(None);
    };
    let tool_argv = toolchain_argv(tests)?;
    let kind = choose(limits, machine)?;
    if let Some(why) = crate::credentials::unheld(machine, programs) {
        bail!("{why}");
    }
    let request = RunRequest {
        place: place.clone(),
        revision: sluice_seams::Rev::new(""),
        required: Vec::new(),
        since: None,
        always: Vec::new(),
        beyond: Vec::new(),
        limit: None,
        limits: limits.clone(),
        tests: tests.clone(),
        command: None,
        replay: false,
        listing: None,
        system: None,
        signed: false,
    };
    let mut env = environment(&request, jobs, caches);
    kept.environment(&mut env);
    if kind == Kind::Sandbox {
        env.insert("TMPDIR".into(), place.tmp.to_string_lossy().into());
    }
    let door = own_door(kind, programs, dir);
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let script = dir.join(TOOLCHAIN_SCRIPT);
    // The release's own command and its toolchain's, each held from the
    // computer's credentials as the checks were.
    let held = kept.hold(machine, &dir.join("credentials.sb"), None)?;
    let within = programs.within(held.clone());
    // The working copy was equipped by the run it releases; the release
    // enters its toolchain alone.
    let mut sourced = None;
    if let Some(argv) = &tool_argv {
        let (step, bash) = toolchain(argv, &place.path, &env, &script, &within)?;
        if !step.passed {
            bail!("{}: {}", step.step, cleaned(&step.words, caches));
        }
        sourced = bash;
    }
    let cx = Context {
        request: &request,
        env: &env,
        toolchain: sourced.map(|bash| Sourced {
            script: &script,
            bash,
        }),
        jobs,
        programs: &within,
        caches,
    };
    let r: Vec<&str> = release.iter().map(String::as_str).collect();
    let mut argv = cx.run_argv(&r);
    let entering =
        (cx.toolchain.as_ref()).map(|t| writes_entered(&t.bash, &dir.join(RELEASE_ENTERED)));
    if kind == Kind::Open {
        argv.splice(0..0, held);
    }
    if kind == Kind::Sandbox {
        let profile = dir.join("sandbox.sb");
        let engines = match limits.docker {
            true => engine_endpoints(),
            false => Vec::new(),
        };
        std::fs::write(
            &profile,
            // A release runs no check whose proof sluice reads.
            sandbox_profile(
                place,
                limits,
                &[],
                caches,
                crate::instance::home().as_deref(),
                &[],
                engines,
                None,
                user_tmp(programs),
                kept.clone(),
                door.clone(),
            )
            .text,
        )?;
        argv.splice(
            0..0,
            [
                "/usr/bin/sandbox-exec".to_string(),
                "-f".into(),
                profile.to_string_lossy().into_owned(),
            ],
        );
    }
    argv.splice(0..0, entering.into_iter().flatten());
    // Told to the release's own command, which alone runs in the sandbox.
    if let Some(door) = &door {
        kept.at_door(&mut env, door);
    }
    Ok(Some(Request {
        argv: Vec::new(),
        cwd: place.path.clone(),
        env,
        limit: None,
        grace: 10,
        meta: serde_json::Value::Null,
        release: Some(argv),
        watch: None,
        check_variable: None,
        // Its own cgroup holds the memory its run's did.
        cgroup: crate::cgroups::Held::here(limits.memory),
        door,
    }))
}

/// A scratch directory of one call of the check seam's own, among its
/// runs, removed when it is dropped. The call that made it is the only one
/// that names it, so no other call, in this process or another, writes in
/// it or removes it: `sluice host` equips, reads and keeps out for many
/// working copies at once, all with one process id.
struct Scratch(PathBuf);

impl Scratch {
    /// A new directory `<what>-<process id>-<n>` among `runs`, with a
    /// `tmp` in it, `n` this process's next. A name already there was left
    /// by an earlier process with this id; it is passed over and never
    /// removed, since this call did not make it.
    fn make(runs: &Runs, what: &str) -> Result<Scratch> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let pid = std::process::id();
        let scratch = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = runs.dir(&format!("{what}-{pid}-{n}"));
            if let Some(parent) = dir.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            match std::fs::create_dir(&dir) {
                Ok(()) => break Scratch(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e).with_context(|| format!("creating {}", dir.display())),
            }
        };
        let tmp = scratch.tmp();
        std::fs::create_dir(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        Ok(scratch)
    }

    /// The `tmp` in it, a run's `SLUICE_TMP` there.
    fn tmp(&self) -> PathBuf {
        self.0.join("tmp")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A detached worktree of the repository whose common directory is
/// `common`, made with no hook run, for the runner's affected reading
/// alone, and removed when it is dropped. No place: nothing runs in it but
/// the runner's query.
struct ReadingTree {
    common: PathBuf,
    path: PathBuf,
    /// The child call its git runs through.
    programs: crate::programs::Programs,
}

impl ReadingTree {
    fn make(
        common: &Path,
        path: &Path,
        rev: &Rev,
        programs: &crate::programs::Programs,
    ) -> Result<ReadingTree> {
        let tree = ReadingTree {
            common: common.to_path_buf(),
            path: path.to_path_buf(),
            programs: programs.clone(),
        };
        let at = path
            .to_str()
            .ok_or_else(|| anyhow!("{} is not UTF-8", path.display()))?;
        let out = tree.git(&[
            "-c",
            "core.hooksPath=/dev/null",
            "worktree",
            "add",
            "--detach",
            at,
            rev.as_str(),
        ])?;
        if !out.status.success() {
            bail!(
                "git worktree add {at}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(tree)
    }

    fn git(&self, args: &[&str]) -> Result<std::process::Output> {
        let mut command = self.programs.git();
        command
            .arg("-C")
            .arg(&self.common)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .stdin(std::process::Stdio::null());
        self.programs.output("git", command).context("running git")
    }
}

impl Drop for ReadingTree {
    fn drop(&mut self) {
        if let Some(at) = self.path.to_str() {
            let _ = self.git(&["worktree", "remove", "--force", at]);
        }
        let _ = std::fs::remove_dir_all(&self.path);
        let _ = self.git(&["worktree", "prune"]);
    }
}

pub fn hostname() -> String {
    nix::unistd::gethostname()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "localhost".into())
}

/// `words` that hold what a run left, such as a file's name, cleaned by
/// `scrub`, as [`Checks::scrub_of`] gives it; none of them where it gives
/// none.
fn left_words(scrub: Option<&Scrub>, words: &str) -> String {
    scrub.map_or_else(|| LEFT_UNKNOWN.into(), |scrub| scrub.scrub(words))
}

/// `proof`, whose words can name what the manifests of a run name, cleaned as
/// [`left_words`] cleans them. A file stays named, since that there is one
/// decides who is blamed.
fn cleaned_proof(mut proof: Proof, scrub: Option<&Scrub>) -> Proof {
    for n in proof.unkept.iter_mut().chain(&mut proof.unkept_replays) {
        n.reason = left_words(scrub, &n.reason);
    }
    for r in &mut proof.refused {
        r.why = left_words(scrub, &r.why);
        r.file = r.file.take().map(|file| match scrub {
            Some(scrub) => scrub.scrub_name(&file),
            None => "a file whose name is not shown".into(),
        });
    }
    proof
}

impl Checks {
    /// What the host gives a run that was started with `env`: what the run was
    /// given then, and what a run is given now, since the settings can have
    /// changed.
    fn given(&self, env: &BTreeMap<String, String>) -> impl Iterator<Item = (String, String)> {
        let now = self.instance.caches.iter().flat_map(|c| c.env.clone());
        now.chain(env.clone()).collect::<Variables>().into_iter()
    }

    /// What cleans all that `run`, started with `env`, left beside its output,
    /// before it is in a report, an event, an answer or a log: of the secrets
    /// that its output is cleaned of ([`Checks::logs_by`]), and of each shape
    /// of one (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
    /// `None` where what its toolchain gave it is not known.
    fn scrub_of(&self, run: &RunHandle, env: &BTreeMap<String, String>) -> Option<Scrub> {
        let gave = toolchain_gave(&self.runs.dir(&run.0), RUN_ENTERED, env)?;
        Some(Scrub::giving(self.given(env)).and_toolchain(gave))
    }

    /// What `run` printed, and each of `tasks` of its own, each as `text_of`
    /// reads it, cleaned as an output that is kept here ([`Scrub::kept`]): of
    /// the secrets of sluice's environment, of the host's caches, of what it
    /// was given as it started and of what its toolchain gave it, which only
    /// the run's folder knows, and it goes with the run's place. A toolchain's secret too short to take out is
    /// named in the last line. Where what the toolchain gave is not known, the
    /// last line is [`UNCLEANED`], by which each reader holds it back.
    fn logs_by(
        &self,
        run: &RunHandle,
        tasks: &[String],
        text_of: impl Fn(&[u8]) -> String,
    ) -> Result<RunLogs> {
        let request = match self.runs.request(&run.0) {
            Ok(request) => request,
            Err(e) if gone(&e) => return Ok(RunLogs::default()),
            Err(e) => return Err(e),
        };
        let meta: Meta = serde_json::from_value(request.meta)
            .with_context(|| format!("reading run {}", run.0))?;
        let dir = self.runs.dir(&run.0);
        let out = std::fs::read(dir.join("out.log")).unwrap_or_default();
        let given = self.given(&request.env);
        let gave = toolchain_gave(&dir, RUN_ENTERED, &request.env);
        let unknown = gave.is_none().then(|| UNCLEANED.to_string());
        let scrub = Scrub::kept(given, gave.unwrap_or_default());
        let line = unknown.or_else(|| scrub.left());
        let text_of = |all: &[u8]| {
            // Whole before it is cut, since a cut can leave a part of one.
            let text = text_of(scrub.scrub(&String::from_utf8_lossy(all)).as_bytes());
            match &line {
                Some(line) if !text.is_empty() => format!("{}\n{line}\n", text.trim_end()),
                _ => text,
            }
        };
        Ok(RunLogs {
            run: Some(text_of(&out)),
            tasks: tasks
                .iter()
                .filter_map(|task| {
                    let own = match meta.runner.as_str() {
                        "moon" => Moon.log(&meta.place, task),
                        _ => None,
                    }?;
                    Some(TaskLog {
                        task: task.clone(),
                        text: text_of(&own),
                    })
                })
                .collect(),
        })
    }
}

impl Tests for Checks {
    fn start(&self, request: &RunRequest, part: Part) -> Result<RunHandle> {
        // The run is given the cores of the cost its part holds
        // (`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).
        let jobs = part.cost().cores.max(1);
        // The room its part holds, or none it honours.
        let Some(mut begun) = Begun::of(part) else {
            return Err(AtBound.into());
        };
        let runner = text(&request.tests, "runner")?
            .ok_or_else(|| anyhow!(NO_RUNNER))?
            .to_string();
        toolchain_argv(&request.tests)?;
        // Refuse before anything runs.
        let kind = choose(&request.limits, self.instance.machine)
            .map_err(|e| StartFailed::at(StartFailed::EXECUTOR, e))?;
        if let Some(why) = self.unheld() {
            return Err(StartFailed::at(StartFailed::EXECUTOR, anyhow!(why)));
        }
        outside_checkout(&request.place.path, &self.instance.caches)?;
        // What the checks export is found beside the round.
        let telemetry = crate::telemetry::run_env(&[
            ("sluice.place", &request.place.name),
            ("sluice.revision", request.revision.as_str()),
        ]);
        let kept = self.kept();
        if let Some(why) = kept.refused() {
            return Err(StartFailed::at(StartFailed::EXECUTOR, anyhow!("{why}")));
        }
        let run_env = |caches: &[HostCache]| {
            let mut env = run_environment(request, jobs, caches, kind, telemetry.clone());
            kept.environment(&mut env);
            env
        };
        let env = run_env(&self.instance.caches);
        // A session's place takes a new run each time, and keeps the last.
        let session = crate::runs::is_session(&request.place.name);
        let name = &if session {
            self.runs.next_run(&request.place.name)?
        } else {
            request.place.name.clone()
        };
        let dir = self.runs.prepare(name)?;
        // What equips the place, and what asks its runner, runs the
        // repository's own code, held from the computer's credentials.
        let programs = &self.held(&kept, &dir)?;
        // Its part's entry names the run from now, its hold keeping it
        // counted until the run's supervisor holds the run directory.
        begun.begin(&request.place.name, &dir)?;
        // The host's system as the run begins, before its checkout is
        // equipped, so a switch while it is equipped is one during the run.
        let system = nix_system(&self.system_link());
        let script = dir.join(TOOLCHAIN_SCRIPT);
        // Equipped up to the version check before the runner is asked
        // anything, and through the setup only where it runs a check.
        // A tree whose own `[tests]` differ from the branch's is listed
        // under them first, and the run goes on under the branch's.
        let asked = request.listing.as_ref();
        if let Some(own) = asked.filter(|l| l.tests != request.tests) {
            let of_tree = RunRequest {
                tests: own.tests.clone(),
                ..request.clone()
            };
            let mut env = run_environment(
                &of_tree,
                jobs,
                &self.instance.caches,
                kind,
                telemetry.clone(),
            );
            kept.environment(&mut env);
            let script = dir.join("settings-toolchain.sh");
            passes(listed_under(own, |ask| {
                let mut own = Equipping::new(
                    &of_tree,
                    &env,
                    jobs,
                    &script,
                    programs,
                    &self.instance.caches,
                )?;
                own.ready(Through::Reading)
                    .map_err(|e| StartFailed::at(StartFailed::EQUIP, e))?;
                ask(&moon::InPlace(&own.context()))
                    .map_err(|e| StartFailed::at(StartFailed::RUNNER, e))
            })?)?;
        }
        let mut equipping = Equipping::new(
            request,
            &env,
            jobs,
            &script,
            programs,
            &self.instance.caches,
        )?;
        equipping
            .ready(Through::Reading)
            .map_err(|e| StartFailed::at(StartFailed::EQUIP, e))?;
        let cx = equipping.context();
        let place = moon::InPlace(&cx);
        let asks = moon::ListedOnce::new(&place);
        if let Some(own) = asked.filter(|l| l.tests == request.tests) {
            passes(listed_under(own, |ask| {
                ask(&asks).map_err(|e| StartFailed::at(StartFailed::RUNNER, e))
            })?)?;
        }
        let not_run = not_run_exits(&request.tests)?;
        // A request's command runs in place of the runner's checks, in a
        // working copy equipped by the runner `[tests]` names, and plans as
        // the command runner does.
        let command = match (&request.command, runner.as_str()) {
            (Some(command), _) => Some(command.as_str()),
            (None, "command") => Some(
                text(&request.tests, "command")?
                    .ok_or_else(|| anyhow!("[tests] runner = \"command\" needs a command"))?,
            ),
            (None, _) => None,
        };
        let plan = match (command, runner.as_str()) {
            (None, "moon") => Moon
                .plan_by(&cx, &asks)
                .map_err(|e| StartFailed::at(StartFailed::RUNNER, e))?,
            (Some(command), _) => {
                // The suite's results go to the store, which takes no name
                // that a command of any length would be; those of a run's
                // own command stay here.
                let check = match request.command {
                    None => sluice_core::policy::command_check(command),
                    Some(_) => command.to_string(),
                };
                Plan {
                    argv: Some(cx.run_argv(&["/bin/sh", "-c", command])),
                    targets: vec![check.clone()],
                    holds_processors: false,
                    own_store: false,
                    kept_out: Vec::new(),
                    // Its key is the commit, and it is never replayed.
                    never_cached: vec![check.clone()],
                    deps: BTreeMap::new(),
                    reports: BTreeMap::new(),
                    // The command is the runner's one test.
                    cold: cold_tests(&request.tests)?
                        .iter()
                        .any(|c| c == command || *c == check),
                    // A command in a checkout that lists proto's tools may
                    // run them, moon among them, and proto stamps each
                    // toolchain it runs as used, as a moon run's does.
                    stamps: if request.place.path.join(".prototools").exists() {
                        vec![".last-used"]
                    } else {
                        Vec::new()
                    },
                }
            }
            (None, other) => {
                bail!(unknown_runner(other))
            }
        };
        if plan.argv.is_some() {
            equipping
                .ready(Through::Running)
                .map_err(|e| StartFailed::at(StartFailed::EQUIP, e))?;
        }
        // What the run's results, progress and logs are read by.
        let runner = match command {
            Some(_) => "command".to_string(),
            None => runner,
        };
        let processors = plan.holds_processors.then_some(jobs);
        // Each shell that enters the toolchain for the run writes what it
        // entered, by which what the run prints is cleaned.
        let entering = |file: &str| {
            let toolchain = cx.toolchain.as_ref();
            toolchain.map(|t| writes_entered(&t.bash, &dir.join(file)))
        };
        let run_entering = plan.argv.as_ref().and_then(|_| entering(RUN_ENTERED));
        let release_entering = entering(RELEASE_ENTERED);
        let mut argv = plan.argv.unwrap_or_else(|| vec!["/usr/bin/true".into()]);
        let mut release = release_argv(&request.tests)?.map(|r| {
            let r: Vec<&str> = r.iter().map(String::as_str).collect();
            cx.run_argv(&r)
        });
        // A run holding a cold test, and its release, are given none of the
        // host's caches. What ran to set it up, the toolchain and the
        // runner's own queries, had them and ran no test.
        let caches: &[HostCache] = if plan.cold {
            &[]
        } else {
            &self.instance.caches
        };
        // The bash the toolchain's step named, which sources its script for
        // the store's reading too.
        let bash = cx.toolchain.as_ref().map(|t| t.bash.clone());
        let env = if plan.cold { run_env(caches) } else { env };
        // Where moon keeps this run's manifests, as moon finds it when it
        // starts, from the environment its command starts in: the run's,
        // cold or not, with the toolchain sourced; in its checkout where its
        // command keeps it there, whatever that environment says.
        let store = match runner.as_str() {
            "moon" if plan.own_store => Some(super::moon::own_store(&request.place.path)),
            "moon" => {
                let command = Context {
                    request,
                    env: &env,
                    toolchain: bash.map(|bash| Sourced {
                        script: &script,
                        bash,
                    }),
                    jobs,
                    programs,
                    caches: &self.instance.caches,
                };
                Some(super::moon::store(
                    &request.place.path,
                    &command.command_env()?,
                ))
            }
            _ => None,
        };
        // The folder moon keeps its task archives in, beside its store, so
        // a run's archive is kept where its link leads. A run that keeps all
        // of it in its checkout opens nothing for a link that its command
        // replaces.
        let archives = (runner == "moon").then(|| super::moon::archives(&request.place.path));
        let shared: Vec<&Path> = store
            .iter()
            .chain(&archives)
            .filter(|_| !plan.own_store)
            .map(PathBuf::as_path)
            .collect();
        // A run the policy holds from the network is told so in proto's own
        // word, so moon and the tools proto runs ask no host whether they
        // are offline, which the sandbox refuses. Equipping, outside the
        // executor, is not told.
        let mut env = env;
        env.extend(offline(kind, request.limits.network));
        // Its own door, open while it runs and while its release does; what
        // equipped it, outside the sandbox, was told of none.
        let door = own_door(kind, self.runs.programs(), &dir);
        if let Some(door) = &door {
            kept.at_door(&mut env, door);
        }
        let docker = request.limits.docker;
        let started_ms = chrono::Utc::now().timestamp_millis();
        // The run's mark, and the watch that keeps the system's reports of
        // what it was refused, where Seatbelt holds it.
        let mark = run_mark(&dir, started_ms);
        let hold = match kind {
            Kind::Open => kept.hold(
                self.instance.machine,
                &dir.join("credentials.sb"),
                Some(&mark),
            )?,
            Kind::Sandbox => Vec::new(),
        };
        let reported = kind == Kind::Sandbox || cfg!(target_os = "macos") && !hold.is_empty();
        let mark = reported.then_some(mark);
        let watch = mark
            .as_ref()
            .map(|mark| watch_argv(&PathBuf::from(LOG), mark));
        let executor = match kind {
            Kind::Open => {
                argv.splice(0..0, hold.clone());
                if let Some(r) = &mut release {
                    r.splice(0..0, hold);
                }
                Enforced {
                    kind: "open".into(),
                    confined: false,
                    processors,
                    // Held by the run's cgroup, which [`choose`] has here.
                    memory: request.limits.memory,
                    network: None,
                    docker,
                    // Every open run's.
                    grant: Some("open:1".into()),
                }
            }
            Kind::Sandbox => {
                let network = request.limits.network;
                let profile = dir.join("sandbox.sb");
                let written = sandbox_profile(
                    &request.place,
                    &request.limits,
                    &plan.stamps,
                    caches,
                    // The home the host's settings expand `~/` in, under
                    // which the grant names each cache.
                    crate::instance::home().as_deref(),
                    // The store the run's record names, and its
                    // release's, which runs under this profile; and
                    // moon's task archives.
                    &shared,
                    match request.limits.docker {
                        true => self.engines(),
                        false => Vec::new(),
                    },
                    mark.as_deref(),
                    user_tmp(self.runs.programs()),
                    kept.clone(),
                    door.clone(),
                );
                std::fs::write(&profile, &written.text)?;
                let sandbox = [
                    "/usr/bin/sandbox-exec".to_string(),
                    "-f".into(),
                    profile.to_string_lossy().into_owned(),
                ];
                argv.splice(0..0, sandbox.clone());
                if let Some(r) = &mut release {
                    r.splice(0..0, sandbox);
                }
                // A session on this host can still write the place; and a
                // run that reaches the container engine is held by nothing.
                Enforced {
                    kind: "sandbox".into(),
                    confined: false,
                    processors,
                    memory: None,
                    network: network.filter(|n| *n != Network::Allowed),
                    docker,
                    // The profile it ran under, by role.
                    grant: Some(written.grant),
                }
            }
        };
        argv.splice(0..0, run_entering.into_iter().flatten());
        if let Some(r) = &mut release {
            r.splice(0..0, release_entering.into_iter().flatten());
        }
        // moon names in each task's processes the task they run for, by
        // which the supervisor tells a check's processes; the command
        // runner's run is its one check.
        let check_variable = (runner == "moon").then(|| super::moon::CHECK_VARIABLE.to_string());
        let meta = Meta {
            runner,
            revision: request.revision.to_string(),
            place: request.place.path.clone(),
            targets: plan.targets,
            executor,
            host: hostname(),
            started_ms,
            not_run,
            kept_out: plan.kept_out,
            never_cached: plan.never_cached,
            deps: plan.deps,
            reports: plan.reports,
            store,
            nix_system: system,
            mark,
            moves: run_vars()
                .into_iter()
                .filter(|(k, _)| MOVES.contains(&k.as_str()))
                .collect(),
        };
        let meta = serde_json::to_value(&meta)?;
        // The room goes with the start, which lets it go once the run's
        // supervisor holds the run directory, and gives it back where it
        // ends without one. In `sluice host` that is later than this call.
        // An error is the executor's: its supervisor could not start.
        self.runs
            .start(
                name,
                &Request {
                    // Nothing affected: nothing of the repository's is run.
                    argv,
                    cwd: request.place.path.clone(),
                    env,
                    limit: request.limit.map(|d| d.as_secs().max(1)),
                    grace: 10,
                    meta,
                    release,
                    watch,
                    check_variable,
                    cgroup: crate::cgroups::Held::here(request.limits.memory),
                    door,
                },
                begun.0,
            )
            .map_err(|e| StartFailed::at(StartFailed::EXECUTOR, e))?;
        Ok(RunHandle(name.clone()))
    }

    /// A limit the executor cannot hold, in the words its start would refuse
    /// it with, before any socket is looked at; then a computer that cannot
    /// keep its credentials from a run; then, for a run that may
    /// reach the container engine, one that answers where the run would reach
    /// it (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`).
    fn unmet(&self, limits: &Limits) -> Result<Option<String>> {
        if let Err(refused) = choose(limits, self.instance.machine) {
            return Ok(Some(format!("{refused:#}")));
        }
        if let Some(why) = self.unheld() {
            return Ok(Some(why));
        }
        if !limits.docker {
            return Ok(None);
        }
        Ok(engine_unmet_over(self.engine.as_ref(), &self.engines()))
    }

    /// The system the run noted as it began against the one the link names
    /// now; nothing read where the run noted none.
    fn switched(&self, run: &RunHandle) -> Result<Option<String>> {
        let request = self.runs.request(&run.0)?;
        let meta: Meta = serde_json::from_value(request.meta.clone())
            .with_context(|| format!("reading run {}", run.0))?;
        let Some(began) = meta.nix_system else {
            return Ok(None);
        };
        Ok(switch(
            Some(&began),
            nix_system(&self.system_link()).as_deref(),
        ))
    }

    /// What the sandbox refused the run, read from the reports of the run's
    /// mark its watch kept, and from nothing a check printed
    /// (`a-refusal-is-read-from-the-executors-own-report`), a credential of
    /// the computer by its name alone. A run that carries no mark, as an open
    /// one on Linux, answers `None`; a watch that was not ready,
    /// or a report that cannot be read, `Unread` with its words. It runs
    /// nothing, so reading a run again reads the same.
    fn refused(&self, run: &RunHandle) -> Result<Refusals> {
        let request = self.runs.request(&run.0)?;
        let meta: Meta = serde_json::from_value(request.meta.clone())
            .with_context(|| format!("reading run {}", run.0))?;
        let Some(mark) = &meta.mark else {
            return Ok(Refusals::None);
        };
        let dir = self.runs.dir(&run.0);
        let said = dir.join("watch-error");
        match std::fs::read_to_string(&said) {
            Ok(words) => return Ok(Refusals::Unread(words.trim().to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Ok(Refusals::Unread(format!("reading {}: {e}", said.display()))),
        }
        let path = dir.join("watch.out");
        let kept = match std::fs::read(&path) {
            Ok(k) => String::from_utf8_lossy(&k).into_owned(),
            Err(e) => return Ok(Refusals::Unread(format!("reading {}: {e}", path.display()))),
        };
        let refusals = super::refusals::read(&kept, mark);
        Ok(match refusals.is_empty() {
            true => Refusals::None,
            // A path or a program can be named for what the run was given.
            false => {
                let kept = self.kept_from(&meta.kept_by(&request.env));
                let words = super::refusals::words(&refusals, &kept);
                let scrub = self.scrub_of(run, &request.env);
                Refusals::Refused(left_words(scrub.as_ref(), &words))
            }
        })
    }

    /// The supervisor's run for the checkout, by its own files
    /// ([`crate::runs::Runs::found`]); a session's place, whose runs are
    /// each their own, has none to find.
    fn found(&self, place: &str) -> Result<Option<Found>> {
        if crate::runs::is_session(place) {
            return Ok(None);
        }
        Ok(self.runs.found(place)?.map(|since| Found {
            run: RunHandle(place.to_string()),
            since,
        }))
    }

    fn held_in(&self, place: &str, clones: &[PathBuf]) -> Result<bool> {
        Ok(clones.iter().any(|c| crate::runs::held_in(c, place)))
    }

    fn lost_with_its_host(&self, run: &RunHandle) -> Result<bool> {
        let ours = i32::try_from(std::process::id())
            .ok()
            .and_then(crate::protect::started)
            .and_then(|at| i64::try_from(at).ok());
        let began = self
            .runs
            .found(&run.0)?
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(&at).ok());
        Ok(matches!((began, ours), (Some(began), Some(ours)) if began.timestamp() < ours))
    }

    fn progress(&self, run: &RunHandle) -> Result<Progress> {
        let ended = match self.runs.state(&run.0)? {
            // A run whose supervisor's start is not yet heard reads as
            // going.
            RunState::Starting | RunState::Running => return Ok(Progress::Running),
            RunState::Lost => return Ok(Progress::Lost),
            // Its checks ended, and its files are being pushed.
            RunState::Finished(_)
                if self.runs.programs().ends().at(&self.runs.dir(&run.0)) == Some(At::Going) =>
            {
                return Ok(Progress::Running)
            }
            RunState::Finished(e) => e,
        };
        let request = self.runs.request(&run.0)?;
        let meta: Meta = serde_json::from_value(request.meta.clone())
            .with_context(|| format!("reading run {}", run.0))?;
        // A runner that never started judged nothing.
        let mut detail = None;
        let mut dependencies = Vec::new();
        let mut failed_by = Vec::new();
        // The checks a signal ended, which the run did not judge.
        let mut signalled = Vec::new();
        let (mut tasks, mut not_run) = match &ended.error {
            Some(e) => (Vec::new(), could_not_start(&meta, e)),
            None => match meta.runner.as_str() {
                "moon" => {
                    // In a run its time limit ended, nothing is read
                    // through a dependency, since one the limit ended
                    // reports the exit it took on the signal, which is
                    // no fail.
                    let none = BTreeMap::new();
                    let deps = if ended.timed_out { &none } else { &meta.deps };
                    let mut read =
                        Moon.read(&meta.place, &meta.targets, deps, &meta.not_run, &meta.host)?;
                    let scrub = self.scrub_of(run, &request.env);
                    let scrub = scrub.as_ref();
                    // Each ran task's test report, written in this run.
                    for results in [&mut read.tasks, &mut read.dependencies] {
                        let since = meta.started_ms;
                        Moon.tests(&meta.place, &meta.reports, since, scrub, results);
                        Moon.figures(&ended.measured, results);
                    }
                    detail = read.detail;
                    // The files that moon's report gives as changed.
                    if let Some(detail) = &mut detail {
                        let files = std::mem::take(&mut detail.changed).into_iter();
                        let files = files.filter_map(|f| scrub.map(|s| s.scrub_name(&f)));
                        detail.changed = files.collect();
                    }
                    dependencies = read.dependencies;
                    failed_by = read.failed_by;
                    signalled = read.signalled;
                    (read.tasks, read.not_run)
                }
                _ => command_result(&meta, &ended),
            },
        };
        // In a run the memory killer ended, they are left to its words.
        if ended.memory_kill.is_none() && !ended.timed_out {
            not_run.append(&mut signalled);
        }
        let missing: Vec<String> = if ended.timed_out {
            // What ended before the limit keeps its outcome; a task the
            // limit cut off has none, and is named as left without one. One
            // never started is not named.
            match (meta.runner.as_str(), request.limit) {
                ("moon", Some(limit)) => {
                    let started = meta.started_ms;
                    let out =
                        std::fs::read(self.runs.dir(&run.0).join("out.log")).unwrap_or_default();
                    let judged: Vec<String> = meta
                        .targets
                        .iter()
                        .filter(|t| !not_run.iter().any(|n| &n.task == *t))
                        .cloned()
                        .collect();
                    let limit_ms = started.saturating_add(
                        i64::try_from(limit)
                            .unwrap_or(i64::MAX)
                            .saturating_mul(1000),
                    );
                    let cut = Moon.cut_off(&meta.place, &out, &judged, &tasks, started, limit_ms);
                    tasks.retain(|t| !cut.contains(&t.task));
                    // One a signal ended before the limit was not judged.
                    signalled.retain(|n| !cut.contains(&n.task));
                    not_run.append(&mut signalled);
                    cut
                }
                _ => Vec::new(),
            }
        } else {
            meta.targets
                .iter()
                .filter(|t| !tasks.iter().any(|r| &r.task == *t))
                .filter(|t| !not_run.iter().any(|n| &n.task == *t))
                .filter(|t| !failed_by.iter().any(|f| &f.task == *t))
                .cloned()
                .collect()
        };
        not_run.sort_by(|a, b| a.task.cmp(&b.task));
        let report = RunReport {
            detail,
            kept_out: meta.kept_out,
            never_cached: meta.never_cached,
            tasks,
            executor: meta.executor,
            missing,
            not_run,
            dependencies,
            failed_by,
            timed_out: ended.timed_out,
            refusals_unread: None,
            refused: None,
        };
        Ok(Progress::Finished(match &ended.memory_kill {
            Some(kill) if !ended.timed_out => killed_for_memory(report, kill),
            _ => report,
        }))
    }

    fn hold(
        &self,
        kind: RunKind,
        branch: &str,
        cost: &sluice_seams::DeclaredCost,
    ) -> Result<Option<Part>> {
        self.room()?.hold(kind, &self.common, branch, cost)
    }

    fn hold_take(
        &self,
        branch: &str,
        goes_last: &sluice_seams::GoesLast,
        cost: &sluice_seams::DeclaredCost,
    ) -> Result<Option<Part>> {
        self.room()?
            .hold_take(&self.common, branch, goes_last, cost)
    }

    fn bound(&self) -> Result<usize> {
        Ok(self.instance.bound)
    }

    /// The build that signs for a pool on CodeBuild reads its policy at the
    /// default branch, as this repository last read it of the remote.
    fn workflow_branch(&self, signer: &(String, Setting), remote: Option<&str>) -> Option<String> {
        use super::github::actions::{branch_of, ref_of};
        match signer.0.as_str() {
            "github" => Some(branch_of(&ref_of(signer)).to_string()),
            KMS => {
                let local = super::local_refs::LocalRefs::open(&self.common).ok()?;
                local.default_branch_of(remote.unwrap_or("origin")).ok()?
            }
            _ => None,
        }
    }

    fn cannot_ask(&self, kind: &str, pool: &str, remote: Option<&str>) -> Option<String> {
        match self.pools.get(kind) {
            Some(p) => p.cannot_ask(pool, remote),
            None => Some(self.cannot_ask_of(kind, pool).to_string()),
        }
    }

    /// To the launcher of the pool's kind; a kind no launcher is bound for
    /// starts nothing, naming the kind.
    fn launch(&self, launch: &sluice_seams::Launch) -> Result<()> {
        match self.pools.get(&launch.kind.0) {
            Some(p) => p.launch(launch),
            None if launch.kind.0 == "github" => anyhow::bail!(
                "this host has no pool of kind github for {}: name the app it reaches GitHub as \
                 under [forge]",
                launch.pool
            ),
            None if launch.kind.0 == CODEBUILD => {
                Err(self.cannot_ask_of(&launch.kind.0, &launch.pool))
            }
            None => anyhow::bail!(
                "this host has no pool of kind {} for {}",
                launch.kind.0,
                launch.pool
            ),
        }
    }

    fn job(
        &self,
        kind: &(String, Setting),
        runners: &BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> Result<sluice_seams::Job> {
        match self.pools.get(&kind.0) {
            Some(p) => p.job(kind, runners, claim, remote),
            // Its jobs are not read, so nothing of them is known: no claim
            // lapses by it, and no run is taken for sent
            // (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
            None => {
                let pool = claim.split('/').nth(1).unwrap_or_default();
                Err(self.cannot_ask_of(&kind.0, pool))
            }
        }
    }

    fn wake(&self, kind: &(String, Setting), branch: &str, remote: Option<&str>) -> Result<()> {
        match self.pools.get(&kind.0) {
            Some(p) => p.wake(kind, branch, remote),
            None => Ok(()),
        }
    }

    /// Read from the tree's files alone, on any host: one bound to no app of
    /// GitHub's reads a pool's workflow as one bound to it does.
    fn workflows(
        &self,
        of: &sluice_seams::WorkflowsOf,
    ) -> Result<Vec<sluice_seams::SettingsRefusal>> {
        super::github::readable::refusals(of)
    }

    fn platform(&self) -> Result<sluice_seams::Platform> {
        let (os, arch) = crate::instance::this_system();
        Ok(sluice_seams::Platform {
            os: os.into(),
            arch: arch.into(),
        })
    }

    fn running(&self) -> Result<Running> {
        self.host_count()?.running()
    }

    /// The host's allocation from its settings, and what the entries of
    /// its registry hold, each part held for a run about to start among
    /// them.
    fn host_room(&self) -> Result<sluice_seams::HostRoom> {
        let allocation = self.instance.allocation();
        let share = sluice_core::costs::even_share(allocation.cores, self.instance.bound);
        let holds = self.host_count()?.holds(share)?;
        // The host process's own room says so; no other reader starts runs.
        let drained = match self.room.get() {
            Some(RoomHandle::Here(room)) => room.lock().drained().is_some(),
            _ => false,
        };
        Ok(sluice_seams::HostRoom {
            allocation,
            holds: holds.total(),
            share,
            queue: holds.queue,
            sessions: holds.sessions,
            drained,
        })
    }

    /// A command runner's one key is sluice's own, so every task is proven.
    /// A moon task's key is checked against the candidate's tree by its
    /// manifest, read where the run's moon kept it, in the checkout or in
    /// the shared store moon's own settings place it: each manifest the
    /// walk needs, the key's own and each dependency's, is read in the
    /// store the run's record names and, where that store is not the
    /// checkout's own `.moon/cache` and lacks it, in the checkout's own,
    /// which this run's moon alone writes. Either is held to the same proof
    /// by its content.
    ///
    /// A ran check that passed whose manifest, or a dependency's, is
    /// missing there is unkept: the run kept no proof of it, which says
    /// nothing of the work, so it is not warned of and has no outcome. It
    /// names the missing manifest's key, and its reason whose manifest is
    /// missing, the record's store and what that store says of itself, read
    /// from the store with nothing run, never from what moon printed. A
    /// replay whose manifest is missing is said so apart, among
    /// `unkept_replays`. A fail and a task a check was failed by are in
    /// neither.
    ///
    /// Every other key the check refuses is one the tree does not bear out,
    /// in neither list and warned of; one refused for a cause other than a
    /// missing manifest is answered in `refused` with its key and the
    /// check's words for why, so the submission blamed for it says why.
    fn proven(&self, run: &RunHandle, report: &RunReport) -> Result<Proof> {
        let request = self.runs.request(&run.0)?;
        let meta: Meta = serde_json::from_value(request.meta)
            .with_context(|| format!("reading run {}", run.0))?;
        let tasks = report.tasks.iter().chain(&report.dependencies);
        if meta.runner != "moon" {
            return Ok(Proof {
                proven: tasks.map(|t| t.task.clone()).collect(),
                ..Proof::default()
            });
        }
        let scrub = self.scrub_of(run, &request.env);
        let store = moon_store(&meta, run)?;
        let blob = moon_blobs(&meta, &store);
        let files = moon::Kept::new(&meta.place, &store);
        let left = |key: &str| left_file(&files, key);
        let tree = super::moon::Tree::new(&meta.place, &meta.revision);
        let read = |p: &str| tree.file(p);
        let walk = super::moon::Walk::new(&blob, &read);
        // A task a check was failed by is no check of the run.
        let checks = report.tasks.iter().map(|t| (t, true));
        let dependencies = report.dependencies.iter().map(|t| (t, false));
        let mut proof = Proof::default();
        // How many of the run's keys moon kept a manifest of, in either
        // store, read once a pass is found unkept.
        let kept = std::cell::OnceCell::new();
        for (t, check) in checks.chain(dependencies) {
            let e = match walk.check(&t.hash, &t.task) {
                Ok(()) => {
                    borne_out(&mut proof, &walk, t, check, &left);
                    continue;
                }
                Err(e) => e,
            };
            let passed = check && t.outcome == Outcome::Pass;
            let missing = e.downcast_ref::<moon::NoManifest>().filter(|_| passed);
            if let Some(missing) = missing {
                let whose = if missing.task == t.task {
                    "it".to_string()
                } else {
                    format!("{}, which it depends on", missing.task)
                };
                let kept = *kept.get_or_init(|| {
                    report
                        .tasks
                        .iter()
                        .chain(&report.dependencies)
                        .filter(|t| blob(&t.hash).is_some())
                        .count()
                });
                let fact = super::moon::store_fact(&store, &missing.key, kept);
                let (among, said) = match t.source {
                    Source::Ran { .. } => (
                        &mut proof.unkept,
                        "it passed, but nothing the run kept proves it ran",
                    ),
                    Source::Replayed { .. } => (
                        &mut proof.unkept_replays,
                        "it was replayed, but nothing the run kept proves its key",
                    ),
                };
                among.push(NotRun {
                    task: t.task.clone(),
                    reason: format!(
                        "{said}: moon's manifest of {whose} is not in {}, {fact}",
                        store.display()
                    ),
                    key: Some(missing.key.clone()),
                    file: None,
                });
                continue;
            }
            if e.downcast_ref::<moon::NoManifest>().is_none() {
                proof.refused.push(sluice_seams::Refused {
                    task: t.task.clone(),
                    key: t.hash.clone(),
                    why: format!("{e:#}"),
                    file: e.downcast_ref::<moon::NotHeld>().map(|n| n.path.clone()),
                });
            }
            tracing::warn!(
                sluice.task = %t.task,
                sluice.hash = %t.hash,
                "a key the combination's tree does not bear out is not signed: {}",
                left_words(scrub.as_ref(), &format!("{e:#}"))
            );
        }
        Ok(cleaned_proof(proof, scrub.as_ref()))
    }

    /// For a moon run, each manifest its keys' walk reads, the key's own
    /// and each dependency's, from the stores [`proven`] reads, under
    /// `blobs/` as moon's store keeps them, so the sign job holds each key
    /// to the same proof by its content with nothing run.
    ///
    /// [`proven`]: Tests::proven
    fn keep_proof(&self, run: &RunHandle, report: &RunReport, dir: &Path) -> Result<()> {
        let meta: Meta = serde_json::from_value(self.runs.request(&run.0)?.meta)
            .with_context(|| format!("reading run {}", run.0))?;
        std::fs::create_dir_all(dir)?;
        if meta.runner != "moon" {
            return Ok(());
        }
        let store = moon_store(&meta, run)?;
        let kept = moon_blobs(&meta, &store);
        let read = std::cell::RefCell::new(BTreeMap::new());
        let blob = |k: &str| {
            let bytes = kept(k)?;
            read.borrow_mut().insert(k.to_string(), bytes.clone());
            Some(bytes)
        };
        let tree = super::moon::Tree::new(&meta.place, &meta.revision);
        let file = |p: &str| tree.file(p);
        let walk = super::moon::Walk::new(&blob, &file);
        for t in report.tasks.iter().chain(&report.dependencies) {
            // What the walk reads is kept whatever it finds; the sign job
            // judges each key again.
            let _ = walk.check(&t.hash, &t.task);
        }
        for (key, bytes) in read.into_inner() {
            let at = dir.join("blobs").join(&key[..2]);
            std::fs::create_dir_all(&at)?;
            std::fs::write(at.join(&key[2..]), bytes)?;
        }
        Ok(())
    }

    /// moon's archive of each check that ran and passed and whose manifest
    /// declares outputs, which moon names by the check's key. moon's archive
    /// of another check holds its log alone, and is no file of it. They are
    /// copied under the run's own executor, once the run and each process of
    /// it has ended ([`copy_request`]). Where moon keeps a check's files by
    /// digest alone, its archive is packed here ([`moon::by_digest`]).
    fn keep_files(&self, run: &RunHandle, report: &RunReport, dir: &Path) -> Result<Vec<NotRun>> {
        match self.files_copy(run, report, dir)? {
            Some(copy) => copy.run(self.runs.programs(), &Halt::default()),
            None => Ok(Vec::new()),
        }
    }

    fn files(
        &self,
        run: &RunHandle,
        report: &RunReport,
    ) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
        let (_, made) = self.made(run, report)?;
        if let Some(untaken) = made.untaken.first() {
            bail!("{}: {}", untaken.task, untaken.reason);
        }
        // Named as a push would give them.
        let mut files = crate::run_push::digests(&made.archives, moon::digest_without_log)?;
        for (_, key) in &made.by_digest {
            let mut sum = sha2::Sha256::default();
            moon::by_digest::pack(&made.store, key, crate::run_push::MOST, &mut sum)?;
            let sum = sha2::Digest::finalize(sum);
            let sum = sum.iter().map(|b| format!("{b:02x}")).collect();
            files.insert(key.clone(), [(moon::archive_name(key), sum)].into());
        }
        Ok(files)
    }

    fn end(&self, run: &RunHandle, ending: &sluice_seams::RunEnding<'_>) -> Result<Ending> {
        let dir = self.runs.dir(&run.0);
        if let Some(signed) = crate::run_push::pushed(&dir)? {
            return Ok(Ending::Pushed(signed));
        }
        let ends = self.runs.programs().ends().clone();
        if let Some(at) = ends.at(&dir) {
            return at.ending();
        }
        let signer = self
            .signer
            .clone()
            .ok_or_else(|| anyhow!("this host has no signer, so it pushes no file of {}", run.0))?;
        // What an end that this host stopped at left.
        let into = dir.join("ending");
        match std::fs::remove_dir_all(&into) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(e).with_context(|| format!("removing {}", into.display()))
            }
            _ => {}
        }
        let files = into.join("files");
        let copy = self
            .files_copy(run, ending.report, &files)?
            .ok_or_else(|| anyhow!("the files of {} are gone", run.0))?;
        let programs = self.runs.programs().clone();
        let end = crate::run_push::End {
            run: dir.clone(),
            files,
            folder: into.join("push"),
            into,
            branch: ending.branch.to_string(),
            lines: parse_lines(ending.lines)?,
            push: ending.push.to_string(),
            checkout: (ending.checkout)()?,
        };
        ends.start(&dir, move |halt| {
            let take = |halt: &Halt| {
                crate::run_push::fits(&copy.made.archives, crate::run_push::MOST)?;
                match copy.run(&programs, halt)?.first() {
                    Some(untaken) => bail!("{}: {}", untaken.task, untaken.reason),
                    None => Ok(()),
                }
            };
            end.work(&programs, &take, &*signer, halt)
        });
        Ok(Ending::Going)
    }

    /// Each key of a run job's `report` checked against the tree of
    /// `revision`, which this repository holds, by the manifests the job
    /// kept in `dir`, as [`proven`] checks a run's own: a command runner's
    /// keys are sluice's own; a moon key whose manifest the job kept none
    /// of is unkept where it is a ran pass, and any other the tree does
    /// not bear out is refused with why. A ran pass whose manifest declares
    /// outputs and whose archive is not in `files` is unkept too. The runner
    /// is the policy's, never the job's.
    ///
    /// [`proven`]: Tests::proven
    fn proven_from(
        &self,
        dir: &Path,
        files: &Path,
        revision: &sluice_seams::Rev,
        tests: &sluice_seams::Settings,
        report: &RunReport,
    ) -> Result<Proof> {
        let tasks = report.tasks.iter().chain(&report.dependencies);
        if text(tests, "runner")? != Some("moon") {
            return Ok(Proof {
                proven: tasks.map(|t| t.task.clone()).collect(),
                ..Proof::default()
            });
        }
        // The run's folder is on the machine that ran it, which cleaned the
        // report; this one knows its own secrets.
        let scrub = Some(Scrub::giving(self.given(&BTreeMap::new())));
        let blob = |k: &str| super::moon::blob_in(dir, k);
        // The run job hands over archives alone, those it packed among them.
        let left = |key: &str| Ok(moon::archive_in(files, key).is_some());
        let tree = super::moon::Tree::new(&self.common, revision.as_str());
        let read = |p: &str| tree.file(p);
        let walk = super::moon::Walk::new(&blob, &read);
        let checks = report.tasks.iter().map(|t| (t, true));
        let dependencies = report.dependencies.iter().map(|t| (t, false));
        let mut proof = Proof::default();
        for (t, check) in checks.chain(dependencies) {
            let e = match walk.check(&t.hash, &t.task) {
                Ok(()) => {
                    borne_out(&mut proof, &walk, t, check, &left);
                    continue;
                }
                Err(e) => e,
            };
            let ran_pass =
                check && matches!(t.source, Source::Ran { .. }) && t.outcome == Outcome::Pass;
            if let Some(missing) = e.downcast_ref::<moon::NoManifest>() {
                if ran_pass {
                    let whose = if missing.task == t.task {
                        "it".to_string()
                    } else {
                        format!("{}, which it depends on", missing.task)
                    };
                    proof.unkept.push(NotRun {
                        task: t.task.clone(),
                        reason: format!(
                            "it passed, but nothing the run job handed over proves it ran: \
                             moon's manifest of {whose} is not among what it kept"
                        ),
                        key: Some(missing.key.clone()),
                        file: None,
                    });
                }
                continue;
            }
            proof.refused.push(sluice_seams::Refused {
                task: t.task.clone(),
                key: t.hash.clone(),
                why: format!("{e:#}"),
                file: e.downcast_ref::<moon::NotHeld>().map(|n| n.path.clone()),
            });
            tracing::warn!(
                sluice.task = %t.task,
                sluice.hash = %t.hash,
                "a key the combination's tree does not bear out is not signed: {}",
                left_words(scrub.as_ref(), &format!("{e:#}"))
            );
        }
        Ok(cleaned_proof(proof, scrub.as_ref()))
    }

    fn session_runs(&self) -> Result<Vec<HostRun>> {
        Ok(self
            .host_sessions()?
            .running()?
            .into_iter()
            .map(|r| HostRun {
                worktree: r.worktree,
                branch: r.branch,
                started: r.started,
                command: r.command,
                tasks: r.tasks,
            })
            .collect())
    }

    /// The end of the run's `out.log`, and moon's own log of each task
    /// asked that has one; a `[tests] command` run's tasks print nothing of
    /// their own. A run whose folder or request is gone, as a lost run's
    /// may be, answers nothing.
    fn logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
        self.logs_by(run, tasks, log_tail)
    }

    /// Cleaned of the secrets of sluice's environment and of the host's
    /// caches, since an event holds the words that are cut from it.
    fn whole_logs(&self, run: &RunHandle, tasks: &[String]) -> Result<RunLogs> {
        let given = self.instance.caches.iter().flat_map(|c| c.env.clone());
        let scrub = Scrub::giving(given);
        let mut logs = self.logs_by(run, tasks, |all| String::from_utf8_lossy(all).into_owned())?;
        let texts = logs.tasks.iter_mut().map(|l| &mut l.text);
        for text in texts.chain(&mut logs.run) {
            *text = scrub.scrub(text);
        }
        Ok(logs)
    }

    /// Moon asked in the worktree as a run's place is set up, the run's
    /// environment and `[tests] toolchain` included, with the toolchain's
    /// script in a scratch directory of sluice's state, gone once moon has
    /// answered. Outside any executor, as `plan`'s own `moon query` is. A
    /// command runner keeps nothing out.
    fn kept_out(
        &self,
        worktree: &Path,
        tests: &Settings,
        required: &[String],
    ) -> Result<Vec<KeptOutTask>> {
        if text(tests, "runner")? != Some("moon") {
            return Ok(Vec::new());
        }
        let scratch = Scratch::make(&self.runs, "kept-out")?;
        let at = sluice_seams::Rev::new("");
        self.asked_in(&scratch, worktree, &at, tests, required, |cx| {
            Moon.kept_out(cx)
        })
    }

    /// The moon runner's affected reading, in a worktree of the first
    /// change's second revision made for it under the check seam's own
    /// directory and removed once moon has answered, with the run's
    /// environment and `[tests] toolchain` set up as `kept_out` sets them
    /// up, outside any executor. It takes no place and is admitted
    /// against no bound: it runs no check. The command runner's one check
    /// reads everything.
    fn reads(&self, reading: &Reading) -> Result<Vec<Reads>> {
        if text(&reading.tests, "runner")? != Some("moon") || reading.pairs.is_empty() {
            // The tree's own runner may name checks where the branch's
            // does not.
            if let (Some(own), Some((_, at))) = (&reading.listing, reading.pairs.first()) {
                passes(self.listed(at, own)?)?;
            }
            return Ok(vec![Reads::Every; reading.pairs.len()]);
        }
        let scratch = Scratch::make(&self.runs, "reading")?;
        let at = &reading.pairs[0].1;
        let tree = self.tree_at(&scratch, at)?;
        // A tree whose own `[tests]` differ is listed under them, in the
        // same checkout.
        let asked = reading.listing.as_ref();
        if let Some(own) = asked.filter(|l| l.tests != reading.tests) {
            passes(self.listed_at(&scratch, &tree.path, at, own)?)?;
        }
        let tests = &reading.tests;
        self.asked_in(&scratch, &tree.path, at, tests, &reading.required, |cx| {
            let place = moon::InPlace(cx);
            let asks = moon::ListedOnce::new(&place);
            if let Some(own) = asked.filter(|l| l.tests == reading.tests) {
                passes(listed_under(own, |ask| ask(&asks))?)?;
            }
            Moon.reads_by(cx, &asks, &reading.pairs)
        })
    }

    fn one_command(&self, tests: &Settings) -> Result<bool> {
        Ok(text(tests, "runner")? == Some("command"))
    }

    /// moon's tasks of each required check, read in a tree of `of.at`
    /// equipped through `Reading`, as the affected reading reads them; each
    /// check its own one task under another runner.
    fn tasks_of(&self, of: &TasksOf) -> Result<BTreeMap<String, TasksHeld>> {
        if text(&of.tests, "runner")? != Some("moon") {
            return Ok(of
                .required
                .iter()
                .map(|c| (c.clone(), TasksHeld::itself(c)))
                .collect());
        }
        let scratch = Scratch::make(&self.runs, "reading")?;
        let tree = self.tree_at(&scratch, &of.at)?;
        self.asked_in(
            &scratch,
            &tree.path,
            &of.at,
            &of.tests,
            &of.required,
            |cx| Moon.tasks_of(cx, &of.required, of.run_alone),
        )
    }

    /// moon's own list in a tree of `at` made as the affected reading makes
    /// one; a runner that names no checks is asked nothing, and no tree is
    /// made.
    fn listed(&self, at: &sluice_seams::Rev, listing: &Listing) -> Result<Listed> {
        if text(&listing.tests, "runner")? != Some("moon") {
            return listed_under(listing, |_| unreachable!("asked of no moon"));
        }
        let scratch = Scratch::make(&self.runs, "reading")?;
        let tree = self.tree_at(&scratch, at)?;
        self.listed_at(&scratch, &tree.path, at, listing)
    }

    /// moon's own list in the worktree, asked as [`Tests::kept_out`] asks.
    fn listed_in(&self, worktree: &Path, listing: &Listing) -> Result<Listed> {
        let scratch = Scratch::make(&self.runs, "kept-out")?;
        self.listed_at(&scratch, worktree, &sluice_seams::Rev::new(""), listing)
    }

    /// `equip.working_copy` equipped through `equip.through` in a scratch
    /// directory of this equip's own, `.runs/equip-<pid>-<n>/`, which no
    /// other equip names, removed before it answers, with the environment a
    /// run there starts from, of a place named `equip` with no ports. It
    /// takes no place and is admitted against no bound: it runs no check.
    fn equip(&self, equip: &Equip) -> Result<Equipped> {
        let scratch = Scratch::make(&self.runs, "equip")?;
        let tmp = scratch.tmp();
        let request = RunRequest {
            place: Place {
                name: "equip".into(),
                path: equip.working_copy.clone(),
                tmp,
                env: BTreeMap::new(),
            },
            revision: sluice_seams::Rev::new(""),
            required: Vec::new(),
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Limits {
                network: equip.network,
                ..Limits::default()
            },
            tests: equip.tests.clone(),
            command: None,
            replay: false,
            signed: false,
            listing: None,
            system: None,
        };
        let jobs = self.instance.jobs();
        let kept = self.kept();
        let mut env = environment(&request, jobs, &self.instance.caches);
        kept.environment(&mut env);
        let script = scratch.0.join("toolchain.sh");
        let programs = self.held(&kept, &scratch.0)?;
        let mut equipping = Equipping::new(
            &request,
            &env,
            jobs,
            &script,
            &programs,
            &self.instance.caches,
        )?;
        equipping.through(equip.through)?;
        // The toolchain's own step came before any shell entered it; the last
        // one's values are the nearest to those that it printed.
        let last = equipping.context().toolchain.map(|t| t.entered());
        let mut equipped = equipping.equipped();
        let first = equipped.steps.first_mut();
        if let (Some(entered), Some(step)) = (last.and_then(|at| entered(&at)), first) {
            let scrub = Scrub::shapes().and_toolchain(changed(&env, entered));
            step.words = scrub.scrub(&step.words);
        }
        Ok(equipped)
    }

    /// The moon runner's tasks while the run goes; the command runner's one
    /// task is the run itself, so it says nothing.
    fn tasks(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
        if !matches!(self.runs.state(&run.0)?, RunState::Running) {
            return Ok(Vec::new());
        }
        let meta: Meta = serde_json::from_value(self.runs.request(&run.0)?.meta)
            .with_context(|| format!("reading run {}", run.0))?;
        Ok(self.moon_tasks(run, &meta))
    }

    /// A finished run's checks as its runner timed them: moon's from moon's
    /// records in the place, as [`Tests::tasks`] reads them while the run
    /// goes, and the `command` runner's one check from the run's own start
    /// and end; nothing for a run still going or lost.
    fn timed(&self, run: &RunHandle) -> Result<Vec<TaskProgress>> {
        let RunState::Finished(ended) = self.runs.state(&run.0)? else {
            return Ok(Vec::new());
        };
        let meta: Meta = serde_json::from_value(self.runs.request(&run.0)?.meta)
            .with_context(|| format!("reading run {}", run.0))?;
        Ok(match meta.runner.as_str() {
            "moon" => self.moon_tasks(run, &meta),
            _ => command_timed(&meta, &ended),
        })
    }
}

/// What a tree's list says of `listing`, moon asked through what `ask`
/// gives where its `[tests]` name moon. One command names no checks, so
/// nothing is asked; and a runner sluice does not know lists nothing, in a
/// round's own words, which each round would refuse the tree with.
fn listed_under(
    listing: &Listing,
    ask: impl FnOnce(&dyn Fn(&dyn moon::Asks) -> Result<Listed>) -> Result<Listed>,
) -> Result<Listed> {
    match text(&listing.tests, "runner")? {
        Some("moon") => ask(&|asks| Moon.listed_by(asks, &listing.entries)),
        Some("command") => Ok(Listed::NotAsked),
        None => Ok(Listed::Refused(NO_RUNNER.into())),
        Some(other) => Ok(Listed::Refused(unknown_runner(other))),
    }
}

/// `listed`, an error where the tree does not pass.
fn passes(listed: Listed) -> Result<()> {
    match listed.refused() {
        Some(refused) => Err(refused.into()),
        None => Ok(()),
    }
}

/// Why `[tests]` with no runner start nothing.
const NO_RUNNER: &str = "[tests] names no runner: \"moon\" or \"command\"";

/// Why `[tests]` whose runner is `other` start nothing.
fn unknown_runner(other: &str) -> String {
    format!("[tests] runner = {other:?} names no runner: \"moon\" or \"command\"")
}

impl Checks {
    /// A worktree of `at` made in `scratch` for the runner to be asked in,
    /// gone as it is dropped.
    fn tree_at(&self, scratch: &Scratch, at: &sluice_seams::Rev) -> Result<ReadingTree> {
        ReadingTree::make(
            &self.common,
            &scratch.0.join("tree"),
            at,
            self.runs.programs(),
        )
    }

    /// `ask` of the runner in the working copy `path` at `at`, equipped for
    /// reading by `tests` as a run's place is, the run's environment
    /// included, with the toolchain's script in `scratch`: outside any
    /// executor, taking no place and admitted against no bound.
    fn asked_in<T>(
        &self,
        scratch: &Scratch,
        path: &Path,
        at: &sluice_seams::Rev,
        tests: &Settings,
        required: &[String],
        ask: impl FnOnce(&Context) -> Result<T>,
    ) -> Result<T> {
        let request = RunRequest {
            place: Place {
                name: "reading".into(),
                path: path.to_path_buf(),
                tmp: scratch.tmp(),
                env: BTreeMap::new(),
            },
            revision: at.clone(),
            required: required.to_vec(),
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Limits::default(),
            tests: tests.clone(),
            command: None,
            replay: false,
            listing: None,
            system: None,
            signed: false,
        };
        let jobs = self.instance.jobs();
        let kept = self.kept();
        let mut env = environment(&request, jobs, &self.instance.caches);
        kept.environment(&mut env);
        let script = scratch.0.join("toolchain.sh");
        let programs = self.held(&kept, &scratch.0)?;
        let mut equipping = Equipping::new(
            &request,
            &env,
            jobs,
            &script,
            &programs,
            &self.instance.caches,
        )?;
        equipping.ready(Through::Reading)?;
        ask(&equipping.context())
    }

    /// What the working copy `path` at `at` lists of `listing`, equipped by
    /// the listing's own `[tests]`.
    fn listed_at(
        &self,
        scratch: &Scratch,
        path: &Path,
        at: &sluice_seams::Rev,
        listing: &Listing,
    ) -> Result<Listed> {
        listed_under(listing, |ask| {
            self.asked_in(scratch, path, at, &listing.tests, &[], |cx| {
                ask(&moon::InPlace(cx))
            })
        })
    }
}

/// Moon's manifest under a key, from `store`, where the run `meta` kept
/// them, or from the store of the run's own checkout.
fn moon_blobs<'a>(meta: &Meta, store: &'a Path) -> impl Fn(&str) -> Option<Vec<u8>> + 'a {
    let own = meta.place.join(".moon/cache");
    move |k| {
        super::moon::blob_in(store, k).or_else(|| {
            (store != own)
                .then(|| super::moon::blob_in(&own, k))
                .flatten()
        })
    }
}

/// Whether `kept` holds files of the task whose key is `key`: its archive, or
/// a manifest with the bytes of each file it names. Files that are kept and
/// cannot be taken are refused with why.
fn left_file(kept: &moon::Kept, key: &str) -> Result<bool> {
    match kept.held(key)? {
        None => Ok(false),
        Some(moon::Held::Archive(_)) => Ok(true),
        Some(moon::Held::ByDigest) => {
            moon::by_digest::check(&kept.own(), key, crate::run_push::MOST).map(|()| true)
        }
    }
}

/// `t`, whose key `walk` found borne out, in `proof`: proven, and named where
/// its task declares outputs. A `check` that ran and passed, declares
/// outputs and by `left`, asked with its key, left no file, or one that cannot
/// be taken, has no outcome.
fn borne_out(
    proof: &mut Proof,
    walk: &moon::Walk<'_>,
    t: &TaskResult,
    check: bool,
    left: &dyn Fn(&str) -> Result<bool>,
) {
    if check && walk.makes_files(&t.hash) {
        let ran_pass = matches!(t.source, Source::Ran { .. }) && t.outcome == Outcome::Pass;
        let untaken = match ran_pass.then(|| left(&t.hash)) {
            None | Some(Ok(true)) => None,
            Some(Ok(false)) => Some(NotRun {
                task: t.task.clone(),
                reason: "it passed, but left no file: its task declares outputs, and moon \
                         kept neither an archive nor a manifest of them"
                    .into(),
                key: None,
                file: None,
            }),
            Some(Err(e)) => Some(untaken(&t.task, &e)),
        };
        if let Some(untaken) = untaken {
            proof.unkept.push(untaken);
            return;
        }
        proof.makes_files.push(t.task.clone());
    }
    proof.proven.push(t.task.clone());
}

/// The check `task`, which passed, and whose files cannot be taken for `why`.
fn untaken(task: &str, why: &anyhow::Error) -> NotRun {
    NotRun {
        task: task.to_string(),
        reason: format!("it passed, but its files cannot be taken: {why:#}"),
        key: None,
        file: None,
    }
}

/// The files of a run's checks that ran and passed.
#[derive(Default)]
struct MadeFiles {
    /// moon's archives.
    archives: Vec<PathBuf>,
    /// Each check, with its key, that moon wrote no archive of and keeps by
    /// digest in `store`.
    by_digest: Vec<(String, String)>,
    store: PathBuf,
    /// Each check whose files lie outside the checkout.
    untaken: Vec<NotRun>,
}

impl MadeFiles {
    /// Of `tasks`, as `kept` holds them. A key that is no plain
    /// name, an archive that is no regular file, such as a link that a check
    /// left, and a check that moon keeps nothing of are passed over.
    fn of<'a>(tasks: impl IntoIterator<Item = &'a TaskResult>, kept: &moon::Kept) -> MadeFiles {
        let mut made = MadeFiles {
            store: kept.own(),
            ..MadeFiles::default()
        };
        let passed =
            |t: &&TaskResult| t.outcome == Outcome::Pass && matches!(t.source, Source::Ran { .. });
        for t in tasks.into_iter().filter(passed) {
            match kept.held(&t.hash) {
                Ok(Some(moon::Held::Archive(archive))) => made.archives.push(archive),
                Ok(Some(moon::Held::ByDigest)) => {
                    made.by_digest.push((t.task.clone(), t.hash.clone()))
                }
                Ok(None) => {}
                Err(e) => made.untaken.push(untaken(&t.task, &e)),
            }
        }
        made
    }

    fn is_empty(&self) -> bool {
        self.archives.is_empty() && self.by_digest.is_empty() && self.untaken.is_empty()
    }
}

/// The script that copies its arguments after the first, each a regular file
/// and no link, into the folder that the first names.
const COPY: &str = "set -e; to=$1; shift; for f do \
     if [ -f \"$f\" ] && [ ! -L \"$f\" ]; then cp -P \"$f\" \"$to/\"; fi; done";

/// The profile of the copy of a run's files, in the run's folder.
const COPY_PROFILE: &str = "copy.sb";

/// What holds an open run's copy from the computer's credentials, in the
/// run's folder.
const COPY_HOLD: &str = "copy-credentials.sb";

/// How long the copy of a run's files may take.
const COPY_WITHIN: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// The command that copies `files`, which a run's checks made, into `dir`,
/// under the executor `kind` that the run was held to, and the profile it is
/// held to under the sandbox: it reads what the run's checks could read,
/// none of the computer's `credentials` among it, and writes `dir` alone,
/// with no network.
pub(super) fn copy_request(
    kind: &str,
    files: &[PathBuf],
    dir: &Path,
    credentials: &Kept,
) -> (Vec<String>, Option<String>) {
    let argv = ["/bin/sh", "-c", COPY, "sh"]
        .into_iter()
        .map(String::from)
        .chain([dir.to_string_lossy().into_owned()])
        .chain(files.iter().map(|f| f.to_string_lossy().into_owned()))
        .collect();
    let profile = (kind == "sandbox").then(|| {
        Reach {
            writable: vec![(Role::Scratch, resolved(dir))],
            network: Some(Network::Denied),
            credentials: credentials.clone(),
            ..Reach::default()
        }
        .profile()
        .text
    });
    (argv, profile)
}

/// Where the moon run `run`, recorded as `meta`, keeps its manifests, which
/// its request names.
fn moon_store(meta: &Meta, run: &RunHandle) -> Result<PathBuf> {
    meta.store
        .clone()
        .ok_or_else(|| anyhow!("run {} names no store of moon's", run.0))
}

/// The copy of the files of a run that has ended: moon's archives under the
/// executor that the run was held to, and an archive packed of each check that
/// moon keeps by digest.
struct FilesCopy {
    made: MadeFiles,
    /// The folder that they are copied into.
    into: PathBuf,
    argv: Vec<String>,
    /// The sandbox's profile, and the file that it is written to.
    profile: Option<(PathBuf, String)>,
    /// The words that keep an open run's copy from the computer's
    /// credentials ([`Kept::hold`]); none under the sandbox, whose profile
    /// does.
    hold: Vec<String>,
    place: PathBuf,
    env: BTreeMap<String, String>,
    /// What cleans its words, as [`Checks::scrub_of`] gives it.
    scrub: Option<Scrub>,
}

impl FilesCopy {
    /// Take the files, or as many as `halt` lets it. Each check whose files
    /// cannot be taken is answered with why, and
    /// leaves nothing in the folder.
    fn run(&self, programs: &crate::programs::Programs, halt: &Halt) -> Result<Vec<NotRun>> {
        if !self.made.archives.is_empty() {
            self.copy(programs, halt)?;
        }
        let mut all = self.made.untaken.clone();
        for (task, key) in &self.made.by_digest {
            if halt.halted() {
                break;
            }
            let at = self.into.join(moon::archive_name(key));
            let packed = std::fs::File::create(&at)
                .with_context(|| format!("writing {}", at.display()))
                .map(std::io::BufWriter::new)?;
            let most = crate::run_push::MOST;
            if let Err(e) = moon::by_digest::pack(&self.made.store, key, most, packed) {
                std::fs::remove_file(&at).with_context(|| format!("removing {}", at.display()))?;
                all.push(untaken(task, &e));
            }
        }
        // They can name the files that a check made.
        for n in &mut all {
            n.reason = left_words(self.scrub.as_ref(), &n.reason);
        }
        Ok(all)
    }

    fn copy(&self, programs: &crate::programs::Programs, halt: &Halt) -> Result<()> {
        let programs = &programs.within(self.hold.clone());
        let mut command = match &self.profile {
            Some((at, text)) => {
                std::fs::write(at, text).with_context(|| format!("writing {}", at.display()))?;
                let mut command = programs.command("/usr/bin/sandbox-exec");
                command.arg("-f").arg(at).arg(&self.argv[0]);
                command
            }
            None => programs.command(&self.argv[0]),
        };
        command
            .args(&self.argv[1..])
            .current_dir(&self.place)
            .env_clear()
            .envs(&self.env);
        let what = "the copy of the run's files";
        let call = weir_resident::children::Call::new(what, command, COPY_WITHIN);
        let ended = programs
            .ended_unless(call, halt)
            .and_then(|ended| crate::programs::exited(what, &self.argv[0], ended))
            .context("copying the run's files")?;
        if !ended.status.success() {
            bail!(
                "{what} ended {}: {}",
                ended.status,
                left_words(self.scrub.as_ref(), &printed(&[&ended.stderr]))
            );
        }
        // What a check printed stays on the machine that ran it.
        for name in self.made.archives.iter().filter_map(|f| f.file_name()) {
            let copied = self.into.join(name);
            if copied.exists() {
                moon::leave_out_log(&copied)?;
            }
        }
        Ok(())
    }
}

impl Checks {
    /// Of `run`, the files that the checks of `report` made, where moon keeps
    /// them.
    fn made(&self, run: &RunHandle, report: &RunReport) -> Result<(Meta, MadeFiles)> {
        let meta: Meta = serde_json::from_value(self.runs.request(&run.0)?.meta)
            .with_context(|| format!("reading run {}", run.0))?;
        if meta.runner != "moon" {
            return Ok((meta, MadeFiles::default()));
        }
        let store = moon_store(&meta, run)?;
        let blob = moon_blobs(&meta, &store);
        let tree = super::moon::Tree::new(&meta.place, &meta.revision);
        let read = |p: &str| tree.file(p);
        let walk = super::moon::Walk::new(&blob, &read);
        let making = report.tasks.iter().filter(|t| {
            // The key's proof is judged where the result is.
            let _ = walk.check(&t.hash, &t.task);
            walk.makes_files(&t.hash)
        });
        let made = MadeFiles::of(making, &moon::Kept::new(&meta.place, &store));
        Ok((meta, made))
    }

    /// The copy into `dir`, made here, of each file that a check of
    /// `report`, run `run`'s, made; none where none made any.
    fn files_copy(
        &self,
        run: &RunHandle,
        report: &RunReport,
        dir: &Path,
    ) -> Result<Option<FilesCopy>> {
        let (meta, made) = self.made(run, report)?;
        if made.is_empty() {
            return Ok(None);
        }
        let RunState::Finished(_) = self.runs.state(&run.0)? else {
            bail!("run {} has not ended, so its files may still change", run.0);
        };
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
        let env = self.runs.request(&run.0)?.env;
        let kept = self.kept_from(&meta.kept_by(&env));
        let (argv, profile) = copy_request(&meta.executor.kind, &made.archives, dir, &kept);
        let hold = match &profile {
            Some(_) => Vec::new(),
            None => kept.hold(
                self.instance.machine,
                &self.runs.dir(&run.0).join(COPY_HOLD),
                None,
            )?,
        };
        Ok(Some(FilesCopy {
            scrub: self.scrub_of(run, &env),
            made,
            into: dir.to_path_buf(),
            argv,
            profile: profile.map(|text| (self.runs.dir(&run.0).join(COPY_PROFILE), text)),
            hold,
            place: meta.place,
            env,
        }))
    }

    /// Where each check of a moon run has got, from moon's records in the
    /// place and the run's output, as it goes or once it has ended; nothing
    /// for another runner's run, or one moon never started.
    fn moon_tasks(&self, run: &RunHandle, meta: &Meta) -> Vec<TaskProgress> {
        if meta.runner != "moon" {
            return Vec::new();
        }
        let started = meta.started_ms;
        let out = std::fs::read(self.runs.dir(&run.0).join("out.log")).unwrap_or_default();
        let times = self.runs.times(&run.0).unwrap_or_default();
        Moon.progress(&meta.place, &out, &times, &meta.targets, started)
    }
}

/// The `command` runner's one check, timed by the run's own start and end
/// (`result.json`); none where the command could not be started, which
/// ran nothing.
fn command_timed(meta: &Meta, ended: &Ended) -> Vec<TaskProgress> {
    if ended.error.is_some() {
        return Vec::new();
    }
    meta.targets
        .iter()
        .map(|t| TaskProgress {
            target: t.clone(),
            state: match ended.passed() {
                true => TaskState::Passed,
                false => TaskState::Failed,
            },
            started: Some(ended.started.clone()),
            ended: Some(ended.ended.clone()),
            exit: ended.exit,
        })
        .collect()
}

/// A run the kernel's memory killer ended, before its time limit did,
/// judged nothing it did not pass: each check that failed, was failed by a
/// task it depends on or was left without a result has no outcome, the
/// kill its reason, and is held by a follow-up run, as after a switch of
/// the host's system; a pass stands, and a check the runner keeps out of
/// its CI mode stays missing
/// (`a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`).
fn killed_for_memory(mut report: RunReport, kill: &crate::cgroups::MemoryKill) -> RunReport {
    let reason = kill.words();
    let (unpassed, passed): (Vec<TaskResult>, Vec<TaskResult>) = std::mem::take(&mut report.tasks)
        .into_iter()
        .partition(|t| t.outcome == Outcome::Fail);
    report.tasks = passed;
    // A task a check was failed by has no outcome either, and is recorded
    // nowhere.
    report.dependencies.clear();
    let (kept, left): (Vec<String>, Vec<String>) = std::mem::take(&mut report.missing)
        .into_iter()
        .partition(|m| report.kept_out.contains(m));
    report.missing = kept;
    let failed_by = std::mem::take(&mut report.failed_by);
    report.not_run.extend(
        unpassed
            .into_iter()
            .map(|t| t.task)
            .chain(failed_by.into_iter().map(|f| f.task))
            .chain(left)
            .map(|task| NotRun {
                task,
                reason: reason.clone(),
                key: None,
                file: None,
            }),
    );
    report
}

/// The `command` runner's one check: its key is the command and the
/// candidate, its outcome the exit, and its figures the whole run's; a run
/// ended by its time limit observed nothing, and an exit `[tests] not_run`
/// names, or an end by a signal, judged nothing
/// (`a-check-the-run-did-not-judge-has-no-outcome`). One the memory killer
/// ended is left to its words ([`killed_for_memory`]).
fn command_result(meta: &Meta, ended: &Ended) -> (Vec<TaskResult>, Vec<NotRun>) {
    if ended.timed_out {
        return (Vec::new(), Vec::new());
    }
    let not_judged = match ended.exit.filter(|c| meta.not_run.contains(c)) {
        Some(code) => Some(not_run_reason(code)),
        None if ended.memory_kill.is_some() => None,
        None => command_signalled(ended),
    };
    if let Some(reason) = not_judged {
        let not_run = meta
            .targets
            .iter()
            .map(|t| NotRun {
                task: t.clone(),
                reason: reason.clone(),
                key: None,
                file: None,
            })
            .collect();
        return (Vec::new(), not_run);
    }
    let tasks = meta
        .targets
        .iter()
        .map(|t| TaskResult {
            took_ms: took_ms(&ended.started, &ended.ended),
            attempts: None,
            tests: None,
            task: t.clone(),
            hash: meta.revision.clone(),
            outcome: if ended.passed() {
                Outcome::Pass
            } else {
                Outcome::Fail
            },
            source: Source::Ran {
                host: meta.host.clone(),
            },
            // The run's processes are all its one check's.
            figures: sluice_seams::CheckFigures {
                cpu_ms: ended.measured.figures.map(|f| f.cpu_ms),
                peak_memory: ended.measured.figures.map(|f| f.peak_memory),
                unmeasured: ended.measured.unmeasured.clone(),
                ..Default::default()
            },
        })
        .collect();
    (tasks, Vec::new())
}

/// Each check of a run whose runner never started, which judged nothing,
/// with why it could not start.
fn could_not_start(meta: &Meta, why: &str) -> Vec<NotRun> {
    meta.targets
        .iter()
        .map(|t| NotRun {
            task: t.clone(),
            reason: why.to_string(),
            key: None,
            file: None,
        })
        .collect()
}

/// Why a check that exited `code` could not run.
pub fn not_run_reason(code: i32) -> String {
    format!("exited {code}, which [tests] not_run names: it could not run here")
}

/// The exits a shell gives for a command that INT, KILL or TERM ended.
const SHELL_SIGNAL_EXITS: [i32; 3] = [130, 137, 143];

/// Why a check that a signal ended was not judged: one with no exit, which
/// `no_exit` says in its runner's words, or with the exit a shell between
/// them gives for the signal. `None` for every other exit.
pub fn signalled_reason(exit: Option<i32>, no_exit: &str) -> Option<String> {
    let how = match exit {
        None => no_exit.to_string(),
        Some(code) if SHELL_SIGNAL_EXITS.contains(&code) => {
            format!("exited {code}, as a shell does when a signal ended its command")
        }
        Some(_) => return None,
    };
    Some(format!("{how}: it was not judged"))
}

/// Why the `command` runner's check was not judged, where a signal ended
/// it. sluice started the command itself, so it names the signal.
fn command_signalled(ended: &Ended) -> Option<String> {
    match (ended.exit, ended.signal) {
        (None, None) => None,
        (None, Some(signal)) => signalled_reason(None, &format!("ended by signal {signal}")),
        (exit, _) => signalled_reason(exit, ""),
    }
}

/// Milliseconds between two RFC 3339 times, the command runner's time for its
/// one command.
fn took_ms(started: &str, ended: &str) -> Option<u64> {
    let a = chrono::DateTime::parse_from_rfc3339(started).ok()?;
    let b = chrono::DateTime::parse_from_rfc3339(ended).ok()?;
    u64::try_from((b - a).num_milliseconds()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The record of a `command` run of `targets` on an open executor,
    /// its policy's `not_run` exits `not_run`.
    fn meta(targets: &[&str], not_run: &[i32]) -> Meta {
        serde_json::from_value(serde_json::json!({
            "runner": "command",
            "revision": "c0ffee",
            "place": "/place",
            "targets": targets,
            "executor": {"kind": "open", "confined": false},
            "host": "host-a",
            "started_ms": 1_780_000_000_000_i64,
            "not_run": not_run,
        }))
        .unwrap()
    }

    /// How a run ended: its exit, whether its limit ended it, and why it
    /// could not start, 300 ms after it began.
    fn ended(exit: Option<i32>, timed_out: bool, error: Option<&str>) -> Ended {
        Ended {
            exit,
            signal: None,
            timed_out,
            error: error.map(str::to_string),
            started: "2026-12-02T10:00:00.000Z".into(),
            ended: "2026-12-02T10:00:00.300Z".into(),
            measured: crate::runs::Measured::default(),
            memory_kill: None,
        }
    }

    /// A finished run of the `command` runner is timed as its one check,
    /// from the run's own start to its end, with its outcome; a command
    /// that fails is timed the same, and its result takes the same time.
    #[test]
    fn a_command_run_is_timed_by_its_start_and_end() {
        for (exit, state, outcome) in [
            (0, TaskState::Passed, Outcome::Pass),
            (3, TaskState::Failed, Outcome::Fail),
        ] {
            let (m, e) = (meta(&["make test"], &[]), ended(Some(exit), false, None));
            let timed = command_timed(&m, &e);
            assert_eq!(timed.len(), 1, "{timed:?}");
            let t = &timed[0];
            assert_eq!(
                (t.target.as_str(), t.state, t.exit),
                ("make test", state, Some(exit))
            );
            assert_eq!(
                (t.started.as_deref(), t.ended.as_deref()),
                (Some(e.started.as_str()), Some(e.ended.as_str()))
            );
            let (results, not_run) = command_result(&m, &e);
            assert!(not_run.is_empty());
            assert_eq!(results[0].outcome, outcome);
            assert_eq!(results[0].took_ms, Some(300));
        }
    }

    /// check-costs' "A command on any host": the command runner's one check
    /// keeps the CPU time and peak memory of every process of its run, as
    /// the supervisor measured them with no read of an environment, on a
    /// host that hides its processes' environments as on any other.
    #[test]
    fn a_commands_one_check_keeps_the_runs_figures() {
        let m = meta(&["cargo build"], &[]);
        let e = Ended {
            measured: crate::runs::Measured {
                figures: Some(crate::runs::Figures {
                    cpu_ms: 45_000,
                    peak_memory: 3 << 30,
                }),
                ..Default::default()
            },
            ..ended(Some(0), false, None)
        };
        let (results, not_run) = command_result(&m, &e);
        assert!(not_run.is_empty());
        assert_eq!(results.len(), 1, "{results:?}");
        assert_eq!(
            results[0].figures,
            sluice_seams::CheckFigures {
                cpu_ms: Some(45_000),
                peak_memory: Some(3 << 30),
                ..Default::default()
            }
        );
    }

    /// A check whose program could not be started did not judge it: it is
    /// timed by nothing, and named as not run with why it could not start,
    /// so no fail is recorded under its key.
    #[test]
    fn a_check_that_could_not_start_judged_nothing() {
        let m = meta(&["true"], &[]);
        let why = "starting bash: No such file or directory";
        assert!(command_timed(&m, &ended(None, false, Some(why))).is_empty());
        let not_run = could_not_start(&m, why);
        assert_eq!(not_run.len(), 1);
        assert_eq!(
            (not_run[0].task.as_str(), not_run[0].reason.as_str()),
            ("true", why)
        );
    }

    /// A run over its time limit is ended with no outcome observed.
    #[test]
    fn a_run_its_limit_ended_observed_nothing() {
        let (results, not_run) =
            command_result(&meta(&["sleep 300"], &[]), &ended(None, true, None));
        assert!(results.is_empty() && not_run.is_empty());
    }

    /// A run the kernel's memory killer ended judged nothing it did not
    /// pass: its fail, the check a task it depends on failed and the check
    /// it left without a result have no outcome, naming the kill, and so
    /// has the task they were failed by; its pass stands, and a check kept
    /// out of the CI mode stays missing.
    #[test]
    fn a_run_the_memory_killer_ended_judged_nothing_it_did_not_pass() {
        let result = |task: &str, outcome| TaskResult {
            task: task.into(),
            hash: "h".into(),
            outcome,
            source: Source::Ran {
                host: "host-a".into(),
            },
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
        };
        let report = RunReport {
            tasks: vec![
                result("a:test", Outcome::Pass),
                result("b:test", Outcome::Fail),
            ],
            executor: Enforced {
                kind: "open".into(),
                confined: false,
                processors: None,
                memory: Some(64 << 20),
                network: None,
                docker: false,
                grant: Some("open:1".into()),
            },
            missing: vec!["c:test".into(), "d:e2e".into()],
            not_run: vec![],
            dependencies: vec![result("lib:build", Outcome::Fail)],
            failed_by: vec![sluice_seams::FailedBy {
                task: "e:test".into(),
                by: vec!["lib:build".into()],
            }],
            timed_out: false,
            detail: None,
            kept_out: vec!["d:e2e".into()],
            never_cached: Vec::new(),
            refusals_unread: None,
            refused: None,
        };
        let kill = crate::cgroups::MemoryKill {
            limit: Some(64 << 20),
        };
        let read = killed_for_memory(report, &kill);
        assert_eq!(read.tasks, vec![result("a:test", Outcome::Pass)]);
        assert!(read.dependencies.is_empty() && read.failed_by.is_empty());
        assert_eq!(read.missing, ["d:e2e"]);
        let not_run: Vec<(&str, &str)> = read
            .not_run
            .iter()
            .map(|n| (n.task.as_str(), n.reason.as_str()))
            .collect();
        let why = "the kernel's memory killer ended the run at its [executor] memory of \
                   67108864 bytes";
        assert_eq!(not_run, [("b:test", why), ("e:test", why), ("c:test", why)]);
        assert!(read.not_run.iter().all(|n| n.key.is_none()));

        // A command the host's running out of memory killed has no
        // outcome either, saying so.
        let m = meta(&["make test"], &[]);
        let e = Ended {
            signal: Some(9),
            memory_kill: Some(crate::cgroups::MemoryKill { limit: None }),
            ..ended(None, false, None)
        };
        assert!(!e.passed());
        let (results, not_run) = command_result(&m, &e);
        let report = RunReport {
            tasks: results,
            not_run,
            missing: vec![],
            dependencies: vec![],
            failed_by: vec![],
            kept_out: vec![],
            ..read
        };
        let read = killed_for_memory(report, e.memory_kill.as_ref().unwrap());
        assert!(read.tasks.is_empty(), "{read:?}");
        assert_eq!(
            (
                read.not_run[0].task.as_str(),
                read.not_run[0].reason.as_str()
            ),
            (
                "make test",
                "the host ran out of memory, and the kernel's memory killer ended the run"
            )
        );
    }

    /// An exit the policy's `not_run` names says the check could not
    /// run here, so no fail is under its key. Any other exit is the
    /// check's own.
    #[test]
    fn an_exit_the_policy_names_records_no_fail() {
        let m = meta(&["make test"], &[77]);
        let (results, not_run) = command_result(&m, &ended(Some(77), false, None));
        assert!(results.is_empty(), "{results:?}");
        assert_eq!(not_run.len(), 1);
        assert_eq!(not_run[0].task, "make test");
        assert!(not_run[0].reason.contains("exited 77"), "{not_run:?}");
        let (results, not_run) = command_result(&m, &ended(Some(1), false, None));
        assert!(not_run.is_empty());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].outcome, Outcome::Fail);
    }

    /// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a command
    /// that a signal ended, or that gave the exit a shell gives for one, has
    /// no outcome, saying which. Any other exit is a fail, and a command that
    /// its time limit ended is left to the limit, whatever signal ended it.
    #[test]
    fn a_command_a_signal_ended_is_not_judged() {
        let m = meta(&["make test"], &[]);
        let by = |signal| Ended {
            signal: Some(signal),
            ..ended(None, false, None)
        };
        let shell = |code| ended(Some(code), false, None);
        for (e, how) in [
            (by(15), "ended by signal 15"),
            (by(9), "ended by signal 9"),
            (by(11), "ended by signal 11"),
            (
                shell(130),
                "exited 130, as a shell does when a signal ended its command",
            ),
            (
                shell(137),
                "exited 137, as a shell does when a signal ended its command",
            ),
            (
                shell(143),
                "exited 143, as a shell does when a signal ended its command",
            ),
        ] {
            let (results, not_run) = command_result(&m, &e);
            assert!(results.is_empty(), "{results:?}");
            let [n] = not_run.as_slice() else {
                panic!("{not_run:?}");
            };
            assert_eq!(n.task, "make test");
            assert_eq!(n.reason, format!("{how}: it was not judged"));
        }
        for code in [1, 101, 127, 139] {
            let (results, not_run) = command_result(&m, &shell(code));
            assert!(not_run.is_empty(), "{not_run:?}");
            assert_eq!(results.len(), 1, "{code}");
            assert_eq!(results[0].outcome, Outcome::Fail, "{code}");
        }
        let limit = Ended {
            timed_out: true,
            ..by(15)
        };
        let (results, not_run) = command_result(&m, &limit);
        assert!(results.is_empty() && not_run.is_empty());
    }

    /// A run whose system's link moved from one store path to another says
    /// the host's system was switched, naming both; a link that stood, or
    /// that went, since a switch replaces the link and never removes it,
    /// says nothing.
    #[test]
    fn a_switch_names_both_systems_and_a_link_that_stood_or_went_none() {
        let (a, b) = (Path::new("/nix/store/aaa"), Path::new("/nix/store/bbb"));
        assert_eq!(
            switch(Some(a), Some(b)).as_deref(),
            Some("the host's system was switched during the run, from /nix/store/aaa to /nix/store/bbb")
        );
        assert_eq!(switch(Some(a), Some(a)), None);
        assert_eq!(switch(Some(a), None), None);
        assert_eq!(switch(None, Some(b)), None);
    }

    /// A limit the open executor cannot hold refuses the run before
    /// anything runs, naming the limit; a network the policy allows needs
    /// no holding.
    #[test]
    fn the_open_executor_refuses_what_it_cannot_hold() {
        let refused = |limits: Limits, word: &str| {
            let e = format!("{:#}", choose(&limits, Machine::Shared).unwrap_err());
            assert!(e.contains(word), "{word}: {e}");
        };
        refused(
            Limits {
                memory: Some(1 << 30),
                ..Limits::default()
            },
            "memory",
        );
        for network in [Network::Denied, Network::Localhost] {
            refused(
                Limits {
                    network: Some(network),
                    ..Limits::default()
                },
                "network",
            );
        }
        refused(
            Limits {
                executor: Some("container".into()),
                ..Limits::default()
            },
            "container",
        );
        // On macOS the sandbox cannot hold memory; where it is not built
        // yet, it refuses the run for that.
        refused(
            Limits {
                executor: Some("sandbox".into()),
                memory: Some(1 << 30),
                ..Limits::default()
            },
            if cfg!(target_os = "macos") {
                "memory"
            } else {
                "not built"
            },
        );
        assert!(choose(
            &Limits {
                network: Some(Network::Allowed),
                ..Limits::default()
            },
            Machine::Shared
        )
        .is_ok());
    }

    /// On the run's own machine a policy's `sandbox` is the open executor,
    /// and a memory limit the runner cannot hold is refused before anything
    /// runs, named, under any executor the policy names; the container
    /// executor stays refused. The machine holds the network, so a network
    /// held to the host, denied or allowed runs open, whichever executor the
    /// policy names
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`).
    #[test]
    fn a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network() {
        let executors = [None, Some("open"), Some("sandbox")];
        for executor in executors {
            let limits = Limits {
                executor: executor.map(str::to_string),
                memory: Some(1 << 30),
                ..Limits::default()
            };
            let e = format!("{:#}", choose(&limits, Machine::RunsOwn).unwrap_err());
            assert!(e.contains("memory"), "{executor:?}: {e}");
            assert!(e.contains("open executor"), "{executor:?}: {e}");
            if executor == Some("sandbox") {
                assert!(e.contains("own machine"), "{e}");
            }
        }
        let e = format!(
            "{:#}",
            choose(
                &Limits {
                    executor: Some("container".into()),
                    ..Limits::default()
                },
                Machine::RunsOwn
            )
            .unwrap_err()
        );
        assert!(e.contains("container") && e.contains("not built"), "{e}");
        for executor in executors {
            for network in [Network::Denied, Network::Localhost, Network::Allowed] {
                let limits = Limits {
                    executor: executor.map(str::to_string),
                    network: Some(network),
                    ..Limits::default()
                };
                assert_eq!(
                    choose(&limits, Machine::RunsOwn).unwrap(),
                    Kind::Open,
                    "{executor:?} {network:?}"
                );
            }
        }
    }

    /// On a shared machine, a host's or a runner that outlives its run, the
    /// policy's executor holds: `sandbox` is the sandbox where sluice builds
    /// it, and refused as not built yet on any other system, as on any
    /// host; `open` is the open executor.
    #[test]
    fn a_run_on_a_shared_machine_keeps_the_policys_executor() {
        let limits = Limits {
            executor: Some("sandbox".into()),
            network: Some(Network::Allowed),
            ..Limits::default()
        };
        let chosen = choose(&limits, Machine::Shared);
        if cfg!(target_os = "macos") {
            assert_eq!(chosen.unwrap(), Kind::Sandbox);
        } else {
            let e = format!("{:#}", chosen.unwrap_err());
            assert!(e.contains("not built"), "{e}");
        }
        let open = Limits {
            executor: Some("open".into()),
            ..limits
        };
        assert_eq!(choose(&open, Machine::Shared).unwrap(), Kind::Open);
    }

    /// In a host process that gives each run a cgroup of its own, the open
    /// executor holds a stated memory, on a shared machine and on the run's
    /// own, whichever of `open` and the machine's `sandbox` the policy
    /// names; the sandbox, which never runs in one, still refuses it, and
    /// a network the open executor cannot hold is refused as before.
    #[test]
    fn the_open_executor_holds_memory_in_a_cgroup_of_the_runs_own() {
        let memory = |executor: Option<&str>| Limits {
            executor: executor.map(str::to_string),
            memory: Some(64 << 20),
            ..Limits::default()
        };
        for executor in [None, Some("open")] {
            for machine in [Machine::Shared, Machine::RunsOwn] {
                assert_eq!(
                    choose_with(&memory(executor), machine, true).unwrap(),
                    Kind::Open,
                    "{executor:?} {machine:?}"
                );
            }
        }
        assert_eq!(
            choose_with(&memory(Some("sandbox")), Machine::RunsOwn, true).unwrap(),
            Kind::Open
        );
        let e = format!(
            "{:#}",
            choose_with(&memory(Some("sandbox")), Machine::Shared, true).unwrap_err()
        );
        assert!(
            e.contains(if cfg!(target_os = "macos") {
                "memory"
            } else {
                "not built"
            }),
            "{e}"
        );
        let held_off = Limits {
            network: Some(Network::Denied),
            ..memory(None)
        };
        let e = format!(
            "{:#}",
            choose_with(&held_off, Machine::Shared, true).unwrap_err()
        );
        assert!(e.contains("network"), "{e}");
    }

    /// A run whose folder is gone, its place released or the folder
    /// removed, has no outcome: its progress reads as lost, so the round
    /// runs its checks again, and never fails for it.
    #[test]
    fn a_run_whose_folder_is_gone_reads_as_lost() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let host = Host::new(kit.state(), "run-gone");
            let checks = Checks::new(
                &host.dir("repo.git"),
                PathBuf::from("sluice"),
                Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let run = RunHandle("p1".into());
            assert!(matches!(checks.progress(&run).unwrap(), Progress::Lost));
            assert!(checks.tasks(&run).unwrap().is_empty());
        })
    }

    /// The checks of a host of the test's own, named `name`.
    fn checks_of(
        kit: &weir_resident::kit::Kit,
        programs: &crate::programs::Programs,
        name: &str,
    ) -> (Host, Checks) {
        let host = Host::new(kit.state(), name);
        let checks = Checks::new(
            &host.dir("repo.git"),
            PathBuf::from("sluice"),
            Instance::from_file(None, 4).unwrap(),
            programs.clone(),
        );
        (host, checks)
    }

    /// The run of the place `name` as its supervisor leaves its folder: a
    /// run of `runner` in `place`, and each of `files`.
    fn left_run(
        checks: &Checks,
        name: &str,
        runner: &str,
        place: &Path,
        files: &[(&str, &str)],
    ) -> RunHandle {
        let dir = checks.runs().dir(name);
        std::fs::create_dir_all(&dir).unwrap();
        let mut meta = serde_json::to_value(meta(&["a:test"], &[])).unwrap();
        meta["runner"] = runner.into();
        meta["place"] = place.display().to_string().into();
        let request = crate::runs::Request {
            argv: vec!["sh".into(), "-c".into(), "exit 1".into()],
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
        for (file, text) in files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        RunHandle(name.into())
    }

    /// `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`:
    /// a run's logs hold the end of its own output beside what each task
    /// asked printed of its own, moon's log of it; a task that printed
    /// nothing of its own, and each of a `[tests] command` run's, is left
    /// to the run's output.
    #[test]
    fn runs_logs_hold_its_output_beside_each_tasks_own() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let (host, checks) = checks_of(&kit, &programs, "run-logs");
            let place = host.dir("place");
            let state = host.dir("place/.moon/cache/states/a/test");
            std::fs::write(state.join("stdout.log"), "assertion failed\n").unwrap();
            let run = left_run(
                &checks,
                "p1",
                "moon",
                &place,
                &[("out.log", "moon ran a:test and b:test\n")],
            );
            let logs = checks
                .logs(&run, &["a:test".into(), "b:test".into()])
                .unwrap();
            assert_eq!(logs.run.as_deref(), Some("moon ran a:test and b:test\n"));
            let tasks: Vec<(&str, &str)> = logs
                .tasks
                .iter()
                .map(|t| (t.task.as_str(), t.text.as_str()))
                .collect();
            assert_eq!(tasks, [("a:test", "--- stdout ---\nassertion failed\n")]);

            let run = left_run(
                &checks,
                "p2",
                "command",
                &place,
                &[("out.log", "cannot reach the database\n")],
            );
            let logs = checks.logs(&run, &["make test".into()]).unwrap();
            assert_eq!(logs.run.as_deref(), Some("cannot reach the database\n"));
            assert!(logs.tasks.is_empty(), "{logs:?}");
        })
    }

    /// `a-run-whose-executor-stopped-has-no-outcome`: a run whose
    /// supervisor stopped before it reported reads as lost, and its logs
    /// still hold what it printed until it stopped, so a run read failed
    /// past the bound keeps it.
    #[test]
    fn runs_logs_of_a_lost_run_hold_what_it_printed() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let (host, checks) = checks_of(&kit, &programs, "run-logs-lost");
            let place = host.dir("place");
            let run = left_run(
                &checks,
                "p1",
                "moon",
                &place,
                &[("out.log", "waiting for the data")],
            );
            // Its supervisor let go of it with no result.
            std::fs::File::create(checks.runs().dir("p1").join("lock")).unwrap();
            assert!(matches!(checks.progress(&run).unwrap(), Progress::Lost));
            let logs = checks.logs(&run, &["a:test".into()]).unwrap();
            assert_eq!(logs.run.as_deref(), Some("waiting for the data"));
            assert!(logs.tasks.is_empty(), "{logs:?}");
        })
    }

    /// A log longer than what is kept of it is given by its end, and whole
    /// where it is asked for so.
    #[test]
    fn a_long_log_is_whole_where_it_is_asked_for_so() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let (host, checks) = checks_of(&kit, &programs, "run-logs-whole");
            let long = format!("first{}last", "x".repeat(sluice_seams::LOG_LIMIT));
            let place = host.dir("place");
            let run = left_run(&checks, "p1", "command", &place, &[("out.log", &long)]);
            let end = checks.logs(&run, &[]).unwrap().run.unwrap();
            assert!(end.len() == sluice_seams::LOG_LIMIT && end.ends_with("last"));
            let whole = checks.whole_logs(&run, &[]).unwrap().run.unwrap();
            assert!(whole == long);
        })
    }

    /// The environment that a shell writes where it enters a toolchain, each of
    /// `variables` a line of `env -0`.
    fn wrote(variables: &[(&str, &str)]) -> String {
        let line = |(k, v): &(&str, &str)| format!("{k}={v}\0");
        variables.iter().map(line).collect()
    }

    /// A secret that a run's toolchain alone gave it is in none of what is
    /// read of its output, by a host process that started later too, nor in
    /// the words of a step that fails once the toolchain is entered; one too
    /// short to take out is named. Each shell is given another value, and what
    /// it printed is cleaned of its own. Where its shell never wrote what the
    /// toolchain gave it, the output is kept with the line by which each
    /// reader holds it back.
    #[test]
    fn no_secret_that_only_the_toolchain_gives_is_read() {
        crate::in_kit(|kit, _| {
            use std::os::unix::process::ExitStatusExt as _;
            let host = Host::new(kit.state(), "toolchain-secret");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let mut answer = moon_answers(Default::default());
            let fails = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let failing = fails.clone();
            let mut shells = 0;
            fake.running(move |c, input| {
                let argv: Vec<_> = c.get_args().map(|a| a.to_string_lossy()).collect();
                let mut token = String::new();
                if argv.get(1).is_some_and(|shell| *shell == STEP) {
                    shells += 1;
                    token = format!("made-up-in-shell-{shells}");
                    let wrote = wrote(&[("SHELL_PASSWORD", &token)]);
                    std::fs::write(format!("{}.env", argv[2]), wrote).unwrap();
                }
                if said(c) == "moon setup" && failing.load(std::sync::atomic::Ordering::SeqCst) {
                    return Ok(std::process::Output {
                        status: std::process::ExitStatus::from_raw(1 << 8),
                        stdout: Vec::new(),
                        stderr: format!("refused {token}").into_bytes(),
                    });
                }
                answer(c, input)
            });
            let run = started(&checks, &moon_run(&host, "p1"));
            let dir = checks.runs().dir("p1");
            let printed = "login made-up-by-this-test with SHELL_KEY=ab\n";
            std::fs::write(dir.join("out.log"), printed).unwrap();
            let gave = [
                ("SHELL_PASSWORD", "made-up-by-this-test"),
                ("SHELL_KEY", "ab"),
            ];
            std::fs::write(dir.join(RUN_ENTERED), wrote(&gave)).unwrap();
            let later = faked(&host, Vec::new(), crate::runs::fake::Host::new());
            for checks in [&checks, &later] {
                for (logs, clean) in [
                    (
                        checks.logs(&run, &[]),
                        "login [redacted: SHELL_PASSWORD] with SHELL_KEY=[redacted: SHELL_KEY]\n",
                    ),
                    (
                        checks.whole_logs(&run, &[]),
                        "login [redacted] with SHELL_KEY=[redacted]\n",
                    ),
                ] {
                    let text = logs.unwrap().run.unwrap();
                    assert!(text.starts_with(clean), "{text}");
                    assert!(text.contains("The toolchain gives SHELL_KEY a"), "{text}");
                }
            }

            std::fs::write(dir.join(RUN_ENTERED), "").unwrap();
            let kept = checks.logs(&run, &[]).unwrap().run.unwrap();
            assert!(kept.starts_with(printed), "{kept}");
            assert!(kept.trim_end().ends_with(UNCLEANED), "{kept}");
            let event = checks.whole_logs(&run, &[]).unwrap().run.unwrap();
            assert_eq!(event, TOOLCHAIN_UNKNOWN);

            fails.store(true, std::sync::atomic::Ordering::SeqCst);
            let part = checks
                .hold(
                    RunKind::Queue,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE,
                )
                .unwrap()
                .expect("a part of the room");
            let e = checks.start(&moon_run(&host, "p2"), part).unwrap_err();
            let failed = sluice_seams::start_failed(&e).expect("a start failed at a step");
            assert!(
                failed.words.contains("refused [redacted]"),
                "{}",
                failed.words
            );
        })
    }

    /// A pull request's report of a failed check holds no secret that its
    /// run's toolchain alone gave it, inside an address either: neither the
    /// host's settings nor this process knows it.
    #[test]
    fn a_pull_requests_report_holds_no_secret_of_the_toolchain() {
        crate::in_kit(|kit, _| {
            use crate::profiles::github::render;
            let host = Host::new(kit.state(), "toolchain-secret-report");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            fake.running(moon_answers(Default::default()));
            let run = started(&checks, &moon_run(&host, "p1"));
            let gave = wrote(&[("SHELL_TOKEN", "made-up-by-this-test")]);
            std::fs::write(checks.runs().dir("p1").join(RUN_ENTERED), gave).unwrap();
            let printed = "GET https://ci:made-up-by-this-test@files.example/a: 403\n";
            std::fs::write(checks.runs().dir("p1").join("out.log"), printed).unwrap();
            let log = checks.logs(&run, &[]).unwrap().run;
            let report = render::report(
                &render::tests::blamed(),
                &render::Context {
                    names: &BTreeMap::new(),
                    repo_url: "https://github.com/o/r".into(),
                    log_lines: Some(5),
                    read_log: &|_| log.clone(),
                    scrub: &Scrub::shapes(),
                },
            );
            let clean = "GET https://ci:[redacted]@files.example/a: 403";
            assert!(report.contains(clean), "{report}");
            assert!(!report.contains("made-up-by-this-test"), "{report}");
        })
    }

    /// The kept output of a failed check holds no value that sluice knows,
    /// of the host's caches or of the run's toolchain, and names the variable
    /// in its place; a token's shape stays in it.
    #[test]
    fn a_kept_output_is_cleaned_of_each_known_value() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "kept-output-clean");
            let cache = HostCache {
                dir: "/caches/a".into(),
                socket: None,
                env: [("CACHE_PASSWORD".to_string(), "made-by-the-host".into())].into(),
            };
            let checks = faked(&host, vec![cache], crate::runs::fake::Host::new());
            // Made here, so that no file holds a word of a token's form.
            let shaped = format!("{}_{}", "ghp", "a1B2".repeat(9));
            let printed = format!("made-by-the-host made-by-the-shell {shaped}\n");
            let place = host.dir("place");
            let run = left_run(&checks, "p1", "command", &place, &[("out.log", &printed)]);
            let dir = checks.runs().dir("p1");
            std::fs::write(dir.join(TOOLCHAIN_SCRIPT), "export X=1\n").unwrap();
            let gave = wrote(&[("NPM_TOKEN", "made-by-the-shell")]);
            std::fs::write(dir.join(RUN_ENTERED), gave).unwrap();
            let clean = format!("[redacted: CACHE_PASSWORD] [redacted: NPM_TOKEN] {shaped}\n");
            assert_eq!(checks.logs(&run, &[]).unwrap().run, Some(clean));
        })
    }

    /// Nothing that a run leaves for its result names a secret that its
    /// toolchain gave it: neither its tests' names, nor the files that moon's
    /// report gives as changed, nor what the sandbox refused it. Where what
    /// the toolchain gave is not known, none of the three is given.
    #[test]
    fn what_a_run_left_names_no_secret_it_was_given() {
        crate::in_kit(|kit, _| {
            use sluice_seams::{TaskTests, Tests as _};
            let host = Host::new(kit.state(), "left-clean");
            let checks = faked(&host, Vec::new(), crate::runs::fake::Host::new());
            let made = "made-up-by-this-test";
            let place = host.dir("place");
            std::fs::create_dir_all(place.join(".moon/cache")).unwrap();
            let report = serde_json::json!({
                "actions": [{
                    "label": "RunTask(a:test)",
                    "status": "failed",
                    "operations": [
                        {"meta": {"type": "hash-generation", "hash": "h1"}},
                        {"meta": {"type": "task-execution", "exitCode": 1}, "status": "failed"},
                    ],
                }],
                "context": {"changedFiles": [format!("a/{made}.txt")]},
            });
            let at = place.join(".moon/cache/runReport.json");
            std::fs::write(at, report.to_string()).unwrap();
            let junit = format!(
                r#"<testsuite><testcase classname="a" name="opens[{made}]"><failure/></testcase></testsuite>"#
            );
            std::fs::write(place.join("a.xml"), junit).unwrap();
            let refusal = serde_json::json!({
                "eventMessage": format!("Sandbox: cp(1) deny(1) file-write-create /x/{made}\nm1"),
            });
            let end = serde_json::to_string(&ended(Some(1), false, None)).unwrap();
            let files = [
                ("result.json", end.as_str()),
                ("watch.out", &refusal.to_string()),
                (TOOLCHAIN_SCRIPT, "export X=1\n"),
                (RUN_ENTERED, &wrote(&[("SHELL_PASSWORD", made)])),
            ];
            let run = left_run(&checks, "p1", "moon", &place, &files);
            let dir = checks.runs().dir("p1");
            let at = dir.join("request.json");
            let mut request: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&at).unwrap()).unwrap();
            request["meta"]["reports"] = serde_json::json!({"a:test": ["a.xml"]});
            request["meta"]["mark"] = "m1".into();
            std::fs::write(&at, request.to_string()).unwrap();
            let left = || {
                let Progress::Finished(report) = checks.progress(&run).unwrap() else {
                    panic!("the run ended")
                };
                let Refusals::Refused(refused) = checks.refused(&run).unwrap() else {
                    panic!("the sandbox refused it")
                };
                let changed = report.detail.map(|d| d.changed).unwrap_or_default();
                (report.tasks[0].tests.clone().unwrap(), changed, refused)
            };

            let (tests, changed, refused) = left();
            let named = TaskTests::Read {
                failed: vec!["a::opens[[redacted]]".into()],
                flaky: Vec::new(),
                passed: Vec::new(),
            };
            assert_eq!(tests, named);
            assert_eq!(changed, ["a/[redacted].txt"]);
            assert!(refused.contains("/x/[redacted] (by cp)"), "{refused}");

            std::fs::write(dir.join(RUN_ENTERED), "").unwrap();
            let (tests, changed, refused) = left();
            let why = LEFT_UNKNOWN.to_string();
            assert_eq!(tests, TaskTests::Unread { why });
            assert_eq!(changed, Vec::<String>::new());
            assert_eq!(refused, LEFT_UNKNOWN);
        })
    }

    /// The words of a run's proof name no secret, and a refused key's file
    /// stays named, whatever is known of the run.
    #[test]
    fn a_proofs_words_name_no_secret_the_run_was_given() {
        let made = "made-up-by-this-test";
        let not_run = |reason: String| NotRun {
            task: "a:test".into(),
            reason,
            key: None,
            file: None,
        };
        let proof = || Proof {
            unkept: vec![not_run(format!("no {made}"))],
            unkept_replays: vec![not_run(format!("nor {made}"))],
            refused: vec![sluice_seams::Refused {
                task: "a:test".into(),
                key: "k".into(),
                why: format!("the tree lacks {made}.txt"),
                file: Some(format!("{made}.txt")),
            }],
            ..Proof::default()
        };
        let given = [("APP_PASSWORD".to_string(), made.to_string())];
        let scrub = Scrub::with(std::iter::empty(), given.into_iter());
        let clean = cleaned_proof(proof(), Some(&scrub));
        assert_eq!(clean.unkept[0].reason, "no [redacted]");
        assert_eq!(clean.unkept_replays[0].reason, "nor [redacted]");
        assert_eq!(clean.refused[0].why, "the tree lacks [redacted].txt");
        assert_eq!(clean.refused[0].file.as_deref(), Some("[redacted].txt"));
        let unknown = cleaned_proof(proof(), None);
        assert_eq!(unknown.refused[0].why, LEFT_UNKNOWN);
        assert!(unknown.refused[0].file.is_some());
        assert!(!format!("{unknown:?}").contains(made));
    }

    /// What a run was given as it started is taken out of its output after
    /// the settings gave another value, and so is the present one.
    #[test]
    fn a_credential_changed_while_a_run_goes_is_taken_out() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "changed-credential");
            let cache = |value: &str| HostCache {
                dir: "/caches/a".into(),
                socket: None,
                env: [("CACHE_PASSWORD".to_string(), value.to_string())].into(),
            };
            let fake = crate::runs::fake::Host::new();
            fake.running(moon_answers(Default::default()));
            let before = faked(&host, vec![cache("made-up-before")], fake);
            let run = started(&before, &placed(&host, "p1", command_tests("make test")));
            let after = faked(
                &host,
                vec![cache("made-up-after")],
                crate::runs::fake::Host::new(),
            );
            let printed = "login made-up-before, then made-up-after\n";
            std::fs::write(after.runs().dir("p1").join("out.log"), printed).unwrap();
            for (logs, mark) in [
                (after.logs(&run, &[]), "[redacted: CACHE_PASSWORD]"),
                (after.whole_logs(&run, &[]), "[redacted]"),
            ] {
                assert_eq!(
                    logs.unwrap().run.unwrap(),
                    format!("login {mark}, then {mark}\n")
                );
            }
        })
    }

    /// A key of several lines that the host gives a run is in no line of its
    /// output, printed whole or indented: neither in the kept log nor in what
    /// an event's words are cut from.
    #[test]
    fn no_line_of_a_key_is_in_a_runs_logs() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "key-of-lines");
            let (one, two) = ("made-line-one-of-a-key", "made-line-two-of-a-key");
            let cache = HostCache {
                dir: "/caches/a".into(),
                socket: None,
                env: [("CACHE_KEY".to_string(), format!("{one}\n{two}\nend\n"))].into(),
            };
            let checks = faked(&host, vec![cache], crate::runs::fake::Host::new());
            let printed = format!("{one}\n{two}\nend\nkey:\n  {one}\n  {two}\n");
            let place = host.dir("place");
            let run = left_run(&checks, "p1", "command", &place, &[("out.log", &printed)]);
            for (logs, mark) in [
                (checks.logs(&run, &[]), "[redacted: CACHE_KEY]"),
                (checks.whole_logs(&run, &[]), "[redacted]"),
            ] {
                assert_eq!(
                    logs.unwrap().run.unwrap(),
                    format!("{mark}\nkey:\n  {mark}\n  {mark}\n")
                );
            }
        })
    }

    /// The whole of what a run printed, which an event's words are cut from,
    /// holds no secret that the host's caches give every run.
    #[test]
    fn a_whole_log_holds_no_secret_of_the_hosts() {
        crate::in_kit(|kit, _| {
            use sluice_seams::Tests as _;
            let host = Host::new(kit.state(), "run-logs-clean");
            let made = "made-up-by-this-test";
            let cache = HostCache {
                dir: "/caches/a".into(),
                socket: None,
                env: [("CACHE_PASSWORD".to_string(), made.to_string())].into(),
            };
            let checks = faked(&host, vec![cache], crate::runs::fake::Host::new());
            let printed = format!("login {made}\n");
            let place = host.dir("place");
            let run = left_run(&checks, "p1", "command", &place, &[("out.log", &printed)]);
            let whole = checks.whole_logs(&run, &[]).unwrap().run;
            assert_eq!(whole.as_deref(), Some("login [redacted]\n"));
        })
    }

    /// A lost run that began before this host process did was lost with the
    /// one that ran it; one that this process ran was lost alone.
    #[test]
    fn a_run_from_before_this_process_is_lost_with_its_host() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let (host, checks) = checks_of(&kit, &programs, "run-host-ended");
            let run = left_run(&checks, "p1", "moon", &host.dir("place"), &[]);
            let started = checks.runs().dir("p1").join("started");
            let now = (chrono::Utc::now() + chrono::TimeDelta::seconds(1)).to_rfc3339();
            for (at, with_its_host) in [(now.as_str(), false), ("2026-01-01T00:00:00.000Z", true)] {
                std::fs::write(&started, at).unwrap();
                assert_eq!(checks.lost_with_its_host(&run).unwrap(), with_its_host);
            }
        })
    }

    /// A run whose folder, or its request, is gone answers no output, and
    /// never fails the round that asks.
    #[test]
    fn runs_logs_of_a_gone_run_hold_nothing() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let (_host, checks) = checks_of(&kit, &programs, "run-logs-gone");
            let asked = ["a:test".to_string()];
            let gone = RunHandle("p1".into());
            assert_eq!(checks.logs(&gone, &asked).unwrap(), RunLogs::default());
            let dir = checks.runs().dir("p2");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("out.log"), "printed\n").unwrap();
            let unrequested = RunHandle("p2".into());
            assert_eq!(
                checks.logs(&unrequested, &asked).unwrap(),
                RunLogs::default()
            );
        })
    }

    /// What the sandbox refused a run is read from the reports of the run's
    /// mark that its watch kept, and from nothing a check printed. A run
    /// with no mark, as an open one is, refuses nothing; a watch that said
    /// why it could not read leaves the refusals unread, with its words; a
    /// watch that kept no report of the run's mark refuses nothing.
    #[test]
    fn a_runs_refusals_are_read_from_its_watch() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let host = Host::new(kit.state(), "refusals-read");
            let checks = Checks::new(
                &host.dir("repo.git"),
                PathBuf::from("sluice"),
                Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let run = |name: &str, mark: Option<&str>, files: &[(&str, &str)]| -> RunHandle {
                let dir = checks.runs().dir(name);
                std::fs::create_dir_all(&dir).unwrap();
                let mut meta = serde_json::to_value(meta(&["exit 1"], &[])).unwrap();
                if let Some(mark) = mark {
                    meta["mark"] = mark.into();
                }
                let request = crate::runs::Request {
                    argv: vec!["sh".into(), "-c".into(), "exit 1".into()],
                    cwd: "/place".into(),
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
                for (file, text) in files {
                    std::fs::write(dir.join(file), text).unwrap();
                }
                RunHandle(name.into())
            };
            assert_eq!(
                checks.refused(&run("open", None, &[])).unwrap(),
                Refusals::None
            );
            assert_eq!(
                checks
                    .refused(&run(
                        "unread",
                        Some("m1"),
                        &[("watch-error", "no log here\n")]
                    ))
                    .unwrap(),
                Refusals::Unread("no log here".into())
            );
            assert_eq!(
                checks
                    .refused(&run("clean", Some("m1"), &[("watch.out", "")]))
                    .unwrap(),
                Refusals::None
            );
        })
    }

    /// A sandboxed command may open a pseudo-terminal, as a test that
    /// starts a terminal multiplexer does: the profile opens `/dev/ptmx`,
    /// and the `ttys` it gives.
    #[test]
    fn the_seatbelt_profile_lets_a_command_open_a_pseudo_terminal() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "pseudo-terminal");
            let place = host.place("a");
            let reach = sandbox_reach(
                &place,
                &sandbox(Some(Network::Denied), false),
                &[],
                &[],
                None,
                &[],
                Vec::new(),
                None,
            );
            let profile = seatbelt(&reach, false);
            assert!(profile.contains("(literal \"/dev/ptmx\")"), "{profile}");
            assert!(profile.contains("(regex #\"^/dev/ttys\")"), "{profile}");
        })
    }

    /// A launcher that says which it is in `calls` at each call.
    struct Named(&'static str, std::sync::Arc<std::sync::Mutex<Vec<String>>>);

    impl Launcher for Named {
        fn launch(&self, launch: &sluice_seams::Launch) -> Result<()> {
            self.1
                .locked()
                .push(format!("{} launch {}", self.0, launch.claim));
            Ok(())
        }

        fn job(
            &self,
            _kind: &(String, Setting),
            runners: &BTreeMap<String, String>,
            claim: &str,
            _remote: Option<&str>,
        ) -> Result<sluice_seams::Job> {
            let on: Vec<&String> = runners.values().collect();
            self.1
                .locked()
                .push(format!("{} job {claim} {on:?}", self.0));
            Ok(sluice_seams::Job::None)
        }

        fn wake(
            &self,
            _kind: &(String, Setting),
            branch: &str,
            _remote: Option<&str>,
        ) -> Result<()> {
            self.1.locked().push(format!("{} wake {branch}", self.0));
            Ok(())
        }
    }

    /// A host with no pool of a kind bound reads none of that kind's jobs as
    /// waiting: it says that it cannot ask the pool, and what to do.
    #[test]
    fn a_host_that_cannot_ask_a_pool_says_so_of_each_read() {
        let dir = tempfile::tempdir().unwrap();
        let checks = Checks::new(
            dir.path(),
            "sluice".into(),
            Instance::from_file(None, 4).unwrap(),
            crate::programs::Programs::of_command().unwrap(),
        );
        let kind = ("github".to_string(), Setting::Text(String::new()));
        let words = checks
            .cannot_ask("github", "forge", None)
            .expect("no pool is bound");
        assert!(words.contains("under [forge]"), "{words}");
        let job = checks.job(&kind, &BTreeMap::new(), "pool/forge/1", None);
        assert_eq!(job.unwrap_err().to_string(), words);
        let revision = sluice_seams::Rev::new("b".repeat(40));
        let handed = checks.handed(&Asked {
            kind: &kind,
            signer: &kind,
            runners: &BTreeMap::new(),
            remote: None,
            of: crate::pool_hand_over::Of {
                claim: "pool/forge/1",
                branch: "main",
                revision: &revision,
                system: None,
                checks: &[],
                bases: &[],
                sinces: &[],
            },
        });
        assert_eq!(handed.unwrap_err().to_string(), words);
        let named = Named("forge", Default::default());
        let checks = checks.with_pool("github", Box::new(named));
        assert_eq!(checks.cannot_ask("github", "forge", None), None);
    }

    /// A run keeps the archive of each check that ran and passed, by its
    /// key, and no other file of moon's folder.
    #[test]
    fn a_run_keeps_the_archives_of_its_passed_checks() {
        use sluice_seams::{Outcome, Source, TaskResult};
        let checkout = tempfile::tempdir().unwrap();
        let from = moon::archives(checkout.path());
        std::fs::create_dir_all(&from).unwrap();
        let task = |hash: &str, outcome: Outcome, source: Source| TaskResult {
            task: format!("a:{hash}"),
            hash: hash.into(),
            outcome,
            source,
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
        };
        let ran = || Source::Ran { host: "h".into() };
        let replayed = Source::Replayed { from_run_at: None };
        let tasks = [
            task("aa11", Outcome::Pass, ran()),
            task("bb22", Outcome::Fail, ran()),
            task("cc33", Outcome::Pass, replayed),
            task("dd44", Outcome::Pass, ran()),
            task("ee55", Outcome::Pass, ran()),
            task("../aa11", Outcome::Pass, ran()),
        ];
        for key in ["aa11", "bb22", "cc33", "ff66"] {
            std::fs::write(from.join(format!("{key}.tar.gz")), key).unwrap();
        }
        // ee55's is a link, and dd44 has none.
        std::os::unix::fs::symlink("/etc/hosts", from.join("ee55.tar.gz")).unwrap();
        let kept = moon::Kept::new(checkout.path(), &moon::own_store(checkout.path()));
        let made = MadeFiles::of(&tasks, &kept);
        assert_eq!(made.archives, [from.join("aa11.tar.gz")]);
        assert_eq!((made.by_digest, made.untaken), (vec![], vec![]));
    }

    /// The command runner's one check reads every change, asked of nothing.
    #[test]
    fn the_command_runner_reads_every_check() {
        crate::in_kit(|_kit, programs| {
            use sluice_seams::{Reading, Reads, Rev, Tests as _};
            let checks = Checks::new(
                Path::new("/nonexistent/repo.git"),
                PathBuf::from("sluice"),
                Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let tests = Settings::from([
                ("runner".into(), Setting::Text("command".into())),
                ("command".into(), Setting::Text("true".into())),
            ]);
            let reads = checks
                .reads(&Reading {
                    required: vec!["true".into()],
                    tests,
                    pairs: vec![(Rev::new("a"), Rev::new("b"))],
                    listing: None,
                })
                .unwrap();
            assert_eq!(reads, [Reads::Every]);
        })
    }

    /// A pool's launch, job and wake go to the launcher bound for its kind,
    /// a job with the pool's runners; a kind no launcher is bound for
    /// reads none of its jobs and refuses a launch, each naming the kind.
    #[test]
    fn a_pool_is_reached_by_its_kind() {
        crate::in_kit(|_kit, programs| {
            use sluice_seams::Tests as _;
            let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let checks = Checks::new(
                Path::new("/nonexistent/repo.git"),
                PathBuf::from("sluice"),
                Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            )
            .with_pool("github", Box::new(Named("actions", calls.clone())))
            .with_pool("another", Box::new(Named("fleet", calls.clone())));
            let kind = |k: &str| (k.to_string(), Setting::Text(String::new()));
            let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
            let launch = |k: &str, claim: &str| sluice_seams::Launch {
                pool: k.into(),
                kind: kind(k),
                signer: kind("ssh"),
                runner: "ubuntu-24.04".into(),
                remote: Some("origin".into()),
                branch: "main".into(),
                base: sluice_seams::Rev::new("ba5e"),
                candidate: Some("c3".into()),
                combination: sluice_seams::Rev::new("c0ffee"),
                checks: vec!["#gate".into()],
                since: None,
                always: Vec::new(),
                system: Some("linux-x64".into()),
                no_replay: false,
                claim: claim.into(),
            };
            checks.launch(&launch("another", "pool/another/4")).unwrap();
            checks.launch(&launch("github", "pool/forge/5")).unwrap();
            checks
                .job(&kind("another"), &runners, "pool/another/4", None)
                .unwrap();
            checks
                .job(&kind("github"), &runners, "pool/forge/5", None)
                .unwrap();
            checks.wake(&kind("another"), "main", None).unwrap();
            assert_eq!(
                *calls.locked(),
                [
                    "fleet launch pool/another/4",
                    "actions launch pool/forge/5",
                    "fleet job pool/another/4 [\"ubuntu-24.04\"]",
                    "actions job pool/forge/5 [\"ubuntu-24.04\"]",
                    "fleet wake main",
                ]
            );
            let e = checks.job(&kind("gitlab"), &runners, "pool/gl/1", None);
            let e = format!("{:#}", e.unwrap_err());
            assert!(e.contains("cannot ask a pool of kind gitlab"), "{e}");
            let e = format!(
                "{:#}",
                checks.launch(&launch("gitlab", "pool/gl/1")).unwrap_err()
            );
            assert!(e.contains("no pool of kind gitlab"), "{e}");
            checks.wake(&kind("gitlab"), "main", None).unwrap();
            assert_eq!(calls.locked().len(), 5);
        })
    }

    /// A run's request that noted no system, as on a host Nix doesn't
    /// manage, reads no switch whatever the link names now.
    #[test]
    fn a_run_noted_with_no_system_reads_no_switch() {
        let noted = serde_json::json!({
            "runner": "moon",
            "revision": "0123456789abcdef0123456789abcdef01234567",
            "place": "/tmp/sluice/try/main/4",
            "targets": ["a:test"],
            "executor": {"kind": "sandbox", "confined": false},
            "host": "a-host",
            "started_ms": 1_780_000_000_000_i64,
        });
        let meta: Meta = serde_json::from_value(noted).unwrap();
        assert_eq!(meta.nix_system, None);
        for now in [
            Some(Path::new("/nix/store/bbb-darwin-system")),
            Some(Path::new("/nix/store/aaa-darwin-system")),
            None,
        ] {
            assert_eq!(switch(meta.nix_system.as_deref(), now), None, "{now:?}");
        }
    }

    /// A host's paths for a sandboxed run, made under a directory of the
    /// test's own in the kit's state folder and reached through a link, so
    /// each given path differs from where it resolves, as `/tmp` is
    /// `/private/tmp`.
    struct Host {
        root: PathBuf,
        link: PathBuf,
    }

    impl Host {
        fn new(state: &Path, name: &str) -> Host {
            let root = state.join(name);
            std::fs::create_dir_all(root.join("real")).unwrap();
            let link = root.join("link");
            std::os::unix::fs::symlink(root.join("real"), &link).unwrap();
            Host { root, link }
        }

        /// `rel` made under the host's real directory, named through the
        /// link.
        fn dir(&self, rel: &str) -> PathBuf {
            std::fs::create_dir_all(self.root.join("real").join(rel)).unwrap();
            self.link.join(rel)
        }

        fn place(&self, at: &str) -> Place {
            Place {
                name: "p".into(),
                path: self.dir(&format!("{at}/checkout")),
                tmp: self.dir(&format!("{at}/tmp")),
                env: BTreeMap::new(),
            }
        }

        /// The host's home, where its settings expand `~/`.
        fn home(&self) -> PathBuf {
            self.dir("home")
        }

        /// A cache at `rel` in the host's home, with `socket`.
        fn cache(&self, rel: &str, socket: Option<&Path>) -> HostCache {
            HostCache {
                dir: self.dir(&format!("home/{rel}")),
                socket: socket.map(Path::to_path_buf),
                env: BTreeMap::new(),
            }
        }

        /// `n` caches in the host's home, each with a socket.
        fn caches(&self, n: usize) -> Vec<HostCache> {
            (0..n)
                .map(|i| {
                    let dir = self.dir(&format!("home/caches/{i}"));
                    self.cache(&format!("caches/{i}"), Some(&dir.join("server.sock")))
                })
                .collect()
        }
    }

    fn sandbox(network: Option<Network>, docker: bool) -> Limits {
        Limits {
            executor: Some("sandbox".into()),
            memory: None,
            network,
            docker,
        }
    }

    /// Two candidates' stacks side by side under the sandbox
    /// (`a-sandboxed-run-writes-only-where-its-profile-allows@4735b5caf8bd`).
    /// Each run's profile lets it reach the container engine's socket,
    /// listen and connect on localhost, where its own server and the
    /// other's answer, and start a browser, whose one socket is in the
    /// user's own temporary directory. Each writes its own place and
    /// scratch and never the other's, and both runs are given one grant.
    #[test]
    fn two_stacks_side_by_side_reach_the_engine_and_a_browser_from_their_own_places() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "two-stacks");
            let engine = host.dir("engine").join("docker.sock");
            let user_tmp = std::fs::canonicalize(host.dir("user-tmp")).unwrap();
            let profile = |place: &Place| {
                sandbox_reach(
                    place,
                    &sandbox(Some(Network::Localhost), true),
                    &[],
                    &[],
                    None,
                    &[],
                    vec![Endpoint::Unix(engine.clone())],
                    Some(user_tmp.clone()),
                )
                .profile()
            };
            let (a, b) = (host.place("a"), host.place("b"));
            let (of_a, of_b) = (profile(&a), profile(&b));
            let named = |p: &Path| [p.to_path_buf(), resolved(p)];
            for (own, other, p) in [(&a, &b, &of_a), (&b, &a, &of_b)] {
                let text = &p.text;
                assert!(
                    text.contains(&format!(
                        "(allow network-outbound (remote unix-socket (path-literal \"{}\")))",
                        engine.display()
                    )),
                    "the engine's socket: {text}"
                );
                assert!(
                    text.contains(
                        "(allow network-bind network-inbound (local ip \"localhost:*\"))"
                    ) && text.contains("(allow network-outbound (remote ip \"localhost:*\"))"),
                    "localhost: {text}"
                );
                assert!(
                    text.contains(&format!(
                        "(regex #\"^{}/\\.?(com\\.google\\.[Cc]hrome|org\\.chromium\\.[Cc]hromium)",
                        regex_quote(&user_tmp.to_string_lossy())
                    )),
                    "the browser's socket: {text}"
                );
                for dir in [&own.path, &own.tmp] {
                    let real = resolved(dir);
                    assert!(
                        text.contains(&format!("(subpath \"{}\")", real.display())),
                        "{text}"
                    );
                }
                for dir in [&other.path, &other.tmp].into_iter().flat_map(|d| named(d)) {
                    assert!(
                        !text.contains(&*dir.to_string_lossy()),
                        "{}: {text}",
                        dir.display()
                    );
                }
            }
            assert_eq!(of_a.grant, of_b.grant);
        })
    }

    /// The text a run's grant digests is the profile it writes with each
    /// path named by its role, so each role put back for its paths gives
    /// the written profile's rules.
    #[test]
    fn the_grant_renders_the_profile_the_run_writes() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "grant-renders");
            let place = host.place("a");
            let caches = host.caches(2);
            let store = host.dir("home/.moon/cache/shared");
            let engines = vec![
                Endpoint::Unix(host.dir("engine").join("docker.sock")),
                Endpoint::Tcp {
                    host: "localhost".into(),
                    port: 2375,
                    tls: None,
                },
                Endpoint::Tcp {
                    host: "engine.example".into(),
                    port: 2376,
                    tls: None,
                },
            ];
            let reach = sandbox_reach(
                &place,
                &sandbox(Some(Network::Localhost), true),
                &[".last-used"],
                &caches,
                Some(&host.home()),
                &[&store],
                engines,
                Some(std::fs::canonicalize(host.dir("user-tmp")).unwrap()),
            );
            let written = seatbelt(&reach, false);
            let roles = seatbelt(&reach, true);
            for path in [&place.path, &place.tmp, &caches[0].dir, &store] {
                let real = std::fs::canonicalize(path).unwrap();
                assert!(written.contains(&*real.to_string_lossy()), "{written}");
                assert!(!roles.contains(&*real.to_string_lossy()), "{roles}");
            }
            for named in [
                "(subpath \"<cache ~/caches/0>\")",
                "(subpath \"<cache ~/caches/1>\")",
                "(path-literal \"<cache-socket ~/caches/1/server.sock>\")",
            ] {
                assert!(roles.contains(named), "{named}: {roles}");
            }

            let back = |role: &Role| -> Vec<String> {
                match role {
                    Role::UserTmp => reach
                        .user_tmp
                        .iter()
                        .map(|t| regex_quote(&t.to_string_lossy()))
                        .collect(),
                    Role::EngineTcp => vec!["localhost:2375".into(), "*:2376".into()],
                    _ => reach
                        .writable
                        .iter()
                        .chain(&reach.sockets)
                        .filter(|(r, _)| r == role)
                        .map(|(_, p)| p.to_string_lossy().into_owned())
                        .collect(),
                }
            };
            // Every role the reach names a path by, each cache's by its name.
            let mut all: Vec<Role> = reach
                .writable
                .iter()
                .chain(&reach.sockets)
                .map(|(r, _)| r.clone())
                .chain([Role::EngineTcp, Role::UserTmp])
                .collect();
            all.sort();
            all.dedup();
            let mut put_back = std::collections::BTreeSet::new();
            for line in roles.lines() {
                let named: Vec<&Role> = all.iter().filter(|r| line.contains(&r.token())).collect();
                match named.as_slice() {
                    [] => {
                        put_back.insert(line.to_string());
                    }
                    [role] => {
                        let paths = back(role);
                        assert!(!paths.is_empty(), "{role:?} names no path");
                        for p in paths {
                            put_back.insert(line.replace(&role.token(), &p));
                        }
                    }
                    more => panic!("{line} names {more:?}"),
                }
            }
            let rules: std::collections::BTreeSet<String> =
                written.lines().map(str::to_string).collect();
            assert_eq!(put_back, rules);

            let profile = reach.profile();
            assert_eq!(profile.text, written);
            use sha2::{Digest, Sha256};
            let hex: String = Sha256::digest(roles.as_bytes())[..16]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(profile.grant, format!("sb2:{hex}"));
            assert_eq!(profile.grant.len(), "sb2:".len() + 32);
        })
    }

    /// Two checkouts, two scratch directories, the same caches in two
    /// homes, listed in two orders, each given and resolved, with their
    /// sockets and the Nix daemon's at one path outside both homes, the
    /// runner's store under two homes outside the checkout, and two
    /// temporary directories give one grant: two hosts whose cache folders
    /// differ (`a-keys-results-are-weighed-only-under-one-grant`). A store in
    /// the checkout gives the grant of a run given none.
    #[test]
    fn one_profile_gives_one_grant_wherever_it_runs() {
        crate::in_kit(|kit, _| {
            let (one, two) = (
                Host::new(kit.state(), "grant-one"),
                Host::new(kit.state(), "grant-two"),
            );
            let daemon = kit.state().join("nix/var/nix/daemon-socket/socket");
            let limits = sandbox(Some(Network::Localhost), false);
            let grant = |host: &Host, at: &str, caches: &[HostCache], store: Option<&Path>| {
                sandbox_reach(
                    &host.place(at),
                    &limits,
                    &[".last-used"],
                    caches,
                    Some(&host.home()),
                    store.as_slice(),
                    Vec::new(),
                    Some(std::fs::canonicalize(host.dir(&format!("{at}/user-tmp"))).unwrap()),
                )
                .profile()
            };
            let caches = |host: &Host| {
                let mut caches = host.caches(2);
                caches.push(host.cache(".cache/nix", Some(&daemon)));
                caches
            };
            let mut reversed = caches(&two);
            reversed.reverse();
            let a = grant(
                &one,
                "a",
                &caches(&one),
                Some(&one.dir("home-a/.moon/cache/shared")),
            );
            let b = grant(&two, "b", &reversed, Some(&two.dir("b-home/cache/shared")));
            assert_ne!(a.text, b.text);
            assert_eq!(a.grant, b.grant);
            assert!(a.grant.starts_with("sb2:"), "{}", a.grant);

            let none = grant(&one, "c", &[], None);
            let inside = grant(&two, "d", &[], Some(&two.dir("d/checkout/.moon/cache")));
            assert_eq!(inside.grant, none.grant);
            assert_ne!(none.grant, a.grant);
        })
    }

    /// A run given one more cache, the same cache at another path in the
    /// home, or one more socket gives another grant: a run given the Nix
    /// cache and the Nix daemon's socket, and one given neither, are under
    /// two grants, so a fail of one is never weighed with a pass of the
    /// other (`a-keys-results-are-weighed-only-under-one-grant`).
    #[test]
    fn a_run_given_one_more_cache_or_socket_gives_another_grant() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "grant-cache");
            let place = host.place("a");
            let home = host.home();
            let daemon = kit.state().join("nix/var/nix/daemon-socket/socket");
            let grant = |caches: &[HostCache]| {
                sandbox_reach(
                    &place,
                    &sandbox(Some(Network::Denied), false),
                    &[],
                    caches,
                    Some(&home),
                    &[],
                    Vec::new(),
                    None,
                )
                .profile()
                .grant
            };
            let given = host.caches(2);
            let with = |more: HostCache| [given.clone(), vec![more]].concat();
            let mut no_socket = given.clone();
            no_socket[1].socket = None;
            let moved = vec![
                given[0].clone(),
                host.cache("caches/9", given[1].socket.as_deref()),
            ];
            let cases = [
                ("the caches", grant(&given)),
                (
                    "one more cache",
                    grant(&with(host.cache(".cache/nix", None))),
                ),
                (
                    "one more cache and its socket",
                    grant(&with(host.cache(".cache/nix", Some(&daemon)))),
                ),
                ("one socket fewer", grant(&no_socket)),
                ("a cache at another path in the home", grant(&moved)),
            ];
            let grants: std::collections::BTreeSet<&String> =
                cases.iter().map(|(_, g)| g).collect();
            assert_eq!(grants.len(), cases.len(), "{cases:#?}");
        })
    }

    /// A run's network, whether it may reach the container engine, and
    /// whether it is given any cache each give another grant.
    #[test]
    fn a_profile_that_reaches_more_gives_another_grant() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "grant-more");
            let place = host.place("a");
            let caches = host.caches(1);
            let engines = vec![Endpoint::Unix(host.dir("engine").join("docker.sock"))];
            let grant = |limits: Limits, caches: &[HostCache]| {
                sandbox_reach(
                    &place,
                    &limits,
                    &[],
                    caches,
                    None,
                    &[],
                    engines.clone(),
                    None,
                )
                .profile()
                .grant
            };
            let networks: std::collections::BTreeSet<String> =
                [Network::Denied, Network::Localhost, Network::Allowed]
                    .into_iter()
                    .map(|n| grant(sandbox(Some(n), false), &caches))
                    .collect();
            assert_eq!(networks.len(), 3, "{networks:?}");
            assert_ne!(
                grant(sandbox(None, true), &caches),
                grant(sandbox(None, false), &caches)
            );
            assert_ne!(
                grant(sandbox(None, false), &caches),
                grant(sandbox(None, false), &[])
            );
        })
    }

    /// A run that may reach the network is refused every unix socket but the
    /// system's three, the git hook's, its own and the ones that the
    /// computer's settings give; one held from the network is refused the
    /// system's too, and with none at all its own, by the refusal of its whole
    /// network. The run's own door is opened under each, the hook's common
    /// socket and another run's door under none, and the engine's only where
    /// the policy asks for it. The refusal comes before each rule that opens
    /// one, since the last that matches decides.
    #[test]
    fn a_sandboxed_run_is_refused_every_other_socket() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "sockets");
            let place = host.place("a");
            let engine = host.dir("engine").join("docker.sock");
            let caches = host.caches(1);
            let cache = caches[0].socket.clone().expect("a cache with a socket");
            let kept = Kept::here(
                &crate::instance::Instance::from_file(None, 4).unwrap(),
                Path::new("/repo/.git"),
                &BTreeMap::new(),
            );
            let hook = kept.hook().expect("the hook's socket").to_path_buf();
            let door = hook.with_file_name("0123456789-0123456789.sock");
            let anothers = hook.with_file_name("0123456789-9876543210.sock");
            let opens = |text: &str, socket: &Path| {
                let rule = format!(
                    "(allow network-outbound (remote unix-socket (path-literal \"{}\")))",
                    socket.display()
                );
                text.lines().position(|l| l == rule)
            };
            for network in [
                None,
                Some(Network::Allowed),
                Some(Network::Localhost),
                Some(Network::Denied),
            ] {
                for docker in [false, true] {
                    let text = Reach {
                        credentials: kept.clone(),
                        door: Some(door.clone()),
                        ..sandbox_reach(
                            &place,
                            &sandbox(network, docker),
                            &[],
                            &caches,
                            None,
                            &[],
                            vec![Endpoint::Unix(engine.clone())],
                            None,
                        )
                    }
                    .profile()
                    .text;
                    let reaches = !held(network);
                    let refuses = match reaches {
                        true => "(deny network-outbound (remote unix-socket))",
                        false => "(deny network*)",
                    };
                    let refused = text
                        .lines()
                        .position(|l| l == refuses)
                        .unwrap_or_else(|| panic!("{network:?}: {text}"));
                    let after = |socket: &Path| opens(&text, socket).map(|at| at > refused);
                    for socket in SYSTEM_SOCKETS.iter().map(Path::new) {
                        assert_eq!(
                            after(socket),
                            reaches.then_some(true),
                            "{network:?}: {text}"
                        );
                    }
                    assert_eq!(after(&door), Some(true), "{network:?}: {text}");
                    for socket in [&hook, &anothers] {
                        let named = socket.display().to_string();
                        assert!(!text.contains(&named), "{network:?}: {text}");
                    }
                    assert_eq!(after(&cache), Some(true), "{network:?}: {text}");
                    assert_eq!(
                        after(&engine),
                        docker.then_some(true),
                        "{network:?}: {text}"
                    );
                    let own = format!(
                        "(allow network-outbound (remote unix-socket (subpath \"{}\")))",
                        resolved(&place.tmp).display()
                    );
                    assert_eq!(
                        text.lines().any(|l| l == own),
                        network != Some(Network::Denied),
                        "{network:?}: {text}"
                    );
                }
            }
        })
    }

    /// Under each network, and in the profile of the copy of a run's files, a
    /// sandboxed run is kept from every job of the user's launchd by the same
    /// lines, which stand before the credentials' own: no service that these
    /// open is one that those refuse. An open run's hold has none of them.
    #[test]
    fn a_runs_profile_keeps_it_from_each_job_of_launchd() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "launchd");
            let place = host.place("a");
            let kept = Kept::here(
                &crate::instance::Instance::from_file(None, 4).unwrap(),
                Path::new("/repo/.git"),
                &BTreeMap::new(),
            );
            let lines = launchd(|what| format!("(deny {what})\n"));
            for refused in [
                "(deny process-exec* (literal \"/bin/launchctl\"))",
                "(deny process-info-pidinfo)",
                "(deny mach-lookup)",
                "(deny mach-lookup (global-name \"com.apple.system.notification_center\") \
                 (with no-report))",
                "(deny mach-lookup (global-name-prefix \"com.apple.distributed_notifications\") \
                 (with no-report))",
                "(deny mach-lookup (global-name \"com.apple.xpc.smd\"))",
            ] {
                assert!(lines.lines().any(|l| l == refused), "{refused}: {lines}");
            }
            let (_, copy) = copy_request("sandbox", &[], &place.tmp, &kept);
            let runs = [
                None,
                Some(Network::Allowed),
                Some(Network::Localhost),
                Some(Network::Denied),
            ]
            .map(|network| {
                Reach {
                    credentials: kept.clone(),
                    ..sandbox_reach(
                        &place,
                        &sandbox(network, false),
                        &[],
                        &[],
                        None,
                        &[],
                        Vec::new(),
                        None,
                    )
                }
                .profile()
                .text
            });
            for text in runs.into_iter().chain(copy) {
                let (_, after) = text.split_once(&lines).unwrap_or_else(|| panic!("{text}"));
                assert!(
                    after.contains("(deny mach-lookup (global-name \"com.apple.SecurityServer\"))"),
                    "{text}"
                );
                assert!(!after.contains("(allow mach-lookup"), "{text}");
            }
            assert!(!kept.seatbelt(None, false).contains("launchctl"));
        })
    }

    /// Under each network, every refusal rule of a run's profile carries
    /// the run's mark but those for `/dev/dtracehelper` and for the services of
    /// notifications, which report nothing; two marks give one grant.
    #[test]
    fn each_refusal_of_the_profile_carries_the_runs_mark() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "grant-mark");
            let place = host.place("a");
            let mark = "sluice-run:0123456789abcdef";
            for network in [
                None,
                Some(Network::Denied),
                Some(Network::Localhost),
                Some(Network::Allowed),
            ] {
                let reach = Reach {
                    mark: Some(mark.into()),
                    ..sandbox_reach(
                        &place,
                        &sandbox(network, false),
                        &[],
                        &host.caches(1),
                        None,
                        &[],
                        Vec::new(),
                        None,
                    )
                };
                let text = reach.profile().text;
                let denies: Vec<&str> = text.lines().filter(|l| l.starts_with("(deny")).collect();
                assert_eq!(denies.len(), 9, "{network:?}: {text}");
                for d in denies {
                    if d.contains("/dev/dtracehelper") {
                        assert_eq!(
                            d,
                            "(deny file-write-data (literal \"/dev/dtracehelper\") (with no-report))"
                        );
                    } else if NOTIFICATIONS.iter().any(|service| d.contains(service)) {
                        assert!(d.ends_with(" (with no-report))"), "{network:?}: {d}");
                    } else {
                        assert!(
                            d.ends_with(&format!("(with message \"{mark}\"))")),
                            "{network:?}: {d}"
                        );
                    }
                }
                assert!(seatbelt(&reach, true).contains("(with message \"<mark>\")"));
                let other = Reach {
                    mark: Some("sluice-run:fedcba9876543210".into()),
                    ..reach.clone()
                };
                assert_ne!(other.profile().text, reach.profile().text);
                assert_eq!(other.profile().grant, reach.profile().grant);
            }
            let dir = Path::new("/tmp/sluice/.runs/p");
            assert_ne!(run_mark(dir, 1), run_mark(dir, 2));
            assert!(run_mark(dir, 1).starts_with("sluice-run:"));
            assert_eq!(run_mark(dir, 1).len(), "sluice-run:".len() + 16);
        })
    }

    /// A sandboxed run held from the network is told it is offline
    /// in proto's word; one that may reach it, and an open run, are
    /// told nothing.
    #[test]
    fn a_run_held_from_the_network_is_told_it_is_offline() {
        let told = Some(("PROTO_OFFLINE".to_string(), "1".to_string()));
        assert_eq!(offline(Kind::Sandbox, Some(Network::Localhost)), told);
        assert_eq!(offline(Kind::Sandbox, Some(Network::Denied)), told);
        assert_eq!(offline(Kind::Sandbox, Some(Network::Allowed)), None);
        assert_eq!(offline(Kind::Sandbox, None), None);
        assert_eq!(offline(Kind::Open, None), None);
        assert!(held(Some(Network::Denied)));
        assert!(held(Some(Network::Localhost)));
        assert!(!held(Some(Network::Allowed)));
        assert!(!held(None));
    }

    /// Moon's task archives, in the checkout's `.moon/cache/outputs`, a
    /// link to a folder outside the checkout, are opened where the link
    /// leads, and add nothing where they lie in the checkout.
    #[test]
    fn the_profile_opens_moons_archives_where_their_link_leads() {
        crate::in_kit(|kit, _| {
            let root = kit.state().join("archives");
            let (checkout, tmp, common) = (
                root.join("checkout"),
                root.join("tmp"),
                root.join("repo.git"),
            );
            for d in [
                &checkout.join(".moon/cache"),
                &tmp,
                &common.join("moon-outputs"),
            ] {
                std::fs::create_dir_all(d).unwrap();
            }
            let place = Place {
                name: "p".into(),
                path: checkout.clone(),
                tmp,
                env: BTreeMap::new(),
            };
            let opened = |shared: &[&Path]| -> std::collections::BTreeSet<PathBuf> {
                sandbox_profile(
                    &place,
                    &Limits::default(),
                    &[],
                    &[],
                    None,
                    shared,
                    Vec::new(),
                    None,
                    None,
                    Kept::default(),
                    None,
                )
                .text
                .split("(subpath \"")
                .skip(1)
                .filter_map(|s| s.split("\")").next())
                .map(PathBuf::from)
                .collect()
            };
            let archives = super::super::moon::archives(&checkout);
            assert_eq!(archives, checkout.join(".moon/cache/outputs"));
            // In the checkout: the profile is the one given none.
            std::fs::create_dir_all(&archives).unwrap();
            assert_eq!(opened(&[&archives]), opened(&[]));
            // A link out of the checkout: opened where it leads.
            std::fs::remove_dir_all(&archives).unwrap();
            std::os::unix::fs::symlink(common.join("moon-outputs"), &archives).unwrap();
            let with = opened(&[&archives]);
            let real = std::fs::canonicalize(common.join("moon-outputs")).unwrap();
            assert!(with.contains(&real), "{with:?}");
            assert!(
                !with.contains(&std::fs::canonicalize(&common).unwrap()),
                "{with:?}"
            );
        })
    }

    /// A store outside the checkout is opened by its path and where it
    /// resolves, and neither moon's home nor a directory beside the store
    /// is; one not made yet under a link is opened where it will resolve,
    /// and nothing of it is made; one in the checkout or its scratch leaves
    /// the profile the one written with none.
    #[test]
    fn the_profile_opens_the_runners_store_outside_the_place() {
        crate::in_kit(|kit, _| {
            let root = kit.state().join("store");
            let real = root.join("real");
            let (checkout, tmp, home) =
                (real.join("checkout"), real.join("tmp"), real.join("home"));
            for d in [
                &checkout,
                &tmp,
                &home.join("cache/shared"),
                &home.join("cache/beside"),
            ] {
                std::fs::create_dir_all(d).unwrap();
            }
            // The home reached through a link, as `/tmp` is `/private/tmp`.
            let link = root.join("link");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            let canon = |p: &Path| std::fs::canonicalize(p).unwrap();
            let place = Place {
                name: "p".into(),
                path: checkout.clone(),
                tmp: tmp.clone(),
                env: BTreeMap::new(),
            };
            let profile = |store: Option<&Path>| {
                sandbox_profile(
                    &place,
                    &Limits::default(),
                    &[],
                    &[],
                    None,
                    store.as_slice(),
                    Vec::new(),
                    None,
                    None,
                    Kept::default(),
                    None,
                )
                .text
            };
            let opened = |p: &str| -> std::collections::BTreeSet<PathBuf> {
                p.split("(subpath \"")
                    .skip(1)
                    .filter_map(|s| s.split("\")").next())
                    .map(PathBuf::from)
                    .collect()
            };
            let none = opened(&profile(None));

            // Only the store is opened, by its path and where it resolves.
            let store = link.join("home/cache/shared");
            let with = opened(&profile(Some(&store)));
            let added: Vec<_> = with.difference(&none).cloned().collect();
            let mut want = vec![store.clone(), canon(&real).join("home/cache/shared")];
            want.sort();
            assert_eq!(added, want);
            for not in [&home, &home.join("cache"), &home.join("cache/beside")] {
                for p in [not.clone(), canon(not)] {
                    assert!(!with.contains(&p), "{} is opened", p.display());
                }
            }

            // A store moon has not made yet, under the link.
            let fresh = link.join("fresh/cache/shared");
            let with = opened(&profile(Some(&fresh)));
            let added: Vec<_> = with.difference(&none).cloned().collect();
            let mut want = vec![fresh.clone(), canon(&real).join("fresh/cache/shared")];
            want.sort();
            assert_eq!(added, want);
            assert!(!real.join("fresh").exists(), "sluice made the store");

            // A store in the checkout, or in its scratch, by any path, adds
            // nothing.
            for inside in [
                checkout.join(".moon/cache"),
                link.join("checkout/.moon/cache"),
                tmp.join("store"),
            ] {
                assert_eq!(
                    profile(Some(&inside)),
                    profile(None),
                    "{}",
                    inside.display()
                );
            }
        })
    }

    /// A run's request under `tests`, its place `p` at `/w` with the port
    /// `web`, its scratch `/w-tmp`.
    fn run_request(tests: Settings) -> RunRequest {
        RunRequest {
            place: Place {
                name: "p".into(),
                path: "/w".into(),
                tmp: "/w-tmp".into(),
                env: BTreeMap::from([("SLUICE_PORT_WEB".to_string(), "20000".to_string())]),
            },
            revision: sluice_seams::Rev::new(""),
            required: Vec::new(),
            since: None,
            always: Vec::new(),
            beyond: Vec::new(),
            limit: None,
            limits: Limits::default(),
            tests,
            command: None,
            replay: false,
            listing: None,
            system: None,
            signed: false,
        }
    }

    /// `[tests]` naming `runner`, and a toolchain where `toolchain`.
    fn equipped_by(runner: &str, toolchain: bool) -> Settings {
        let mut tests = Settings::from([("runner".into(), Setting::Text(runner.into()))]);
        if toolchain {
            tests.insert(
                "toolchain".into(),
                Setting::List(vec!["devenv".into(), "print-dev-env".into()]),
            );
        }
        tests
    }

    /// The steps `e` has run once it is walked to `stop`, each step it
    /// comes to passing but the one named `fails`, which runs nothing.
    fn walk(e: &mut Equipping, stop: Through, fails: &str) -> Vec<String> {
        while let Some(next) = e.next(stop) {
            let name = match next {
                Next::Toolchain(_) => TOOLCHAIN,
                Next::Runner(step) => step.name,
                Next::Fetch => FETCH,
            };
            e.steps.push(match name == fails {
                true => failed(name, "exited 1", ""),
                false => passed(name, String::new()),
            });
        }
        e.steps.iter().map(|s| s.step.clone()).collect()
    }

    /// A working copy that pins its tools is equipped by the toolchain,
    /// `proto install` and `moon --version` for reading, and through `moon
    /// setup` once it runs, those it ran for reading not run again.
    #[test]
    fn equipping_runs_the_toolchain_then_the_runners_steps_each_to_its_stop() {
        crate::in_kit(|_kit, programs| {
            let request = run_request(equipped_by("moon", true));
            let env = BTreeMap::new();
            let script = Path::new("/w-tmp/toolchain.sh");
            let fake = programs.clone();
            let mut e = Equipping::new(&request, &env, 1, script, &fake, &[]).unwrap();
            e.runner = Moon::sequence(true);
            assert_eq!(
                walk(&mut e, Through::Reading, ""),
                ["toolchain", "proto install", "moon --version"]
            );
            assert_eq!(
                walk(&mut e, Through::Running, ""),
                ["toolchain", "proto install", "moon --version", "moon setup"]
            );
        })
    }

    /// A working copy with no `.prototools` runs no `proto install`,
    /// `moon --version` following the toolchain.
    #[test]
    fn a_working_copy_that_pins_nothing_installs_nothing() {
        crate::in_kit(|_kit, programs| {
            let request = run_request(equipped_by("moon", true));
            let env = BTreeMap::new();
            let script = Path::new("/w-tmp/toolchain.sh");
            let fake = programs.clone();
            let mut e = Equipping::new(&request, &env, 1, script, &fake, &[]).unwrap();
            e.runner = Moon::sequence(false);
            assert_eq!(
                walk(&mut e, Through::Running, ""),
                ["toolchain", "moon --version", "moon setup"]
            );
        })
    }

    /// Under the command runner the toolchain is the one step; with no
    /// toolchain there is none.
    #[test]
    fn the_command_runner_is_equipped_by_its_toolchain_alone() {
        crate::in_kit(|_kit, programs| {
            let env = BTreeMap::new();
            let script = Path::new("/w-tmp/toolchain.sh");
            let fake_programs = programs.clone();
            let request = run_request(equipped_by("command", true));
            let mut e = Equipping::new(&request, &env, 1, script, &fake_programs, &[]).unwrap();
            assert_eq!(walk(&mut e, Through::Running, ""), ["toolchain"]);
            let request = run_request(equipped_by("command", false));
            let mut e = Equipping::new(&request, &env, 1, script, &fake_programs, &[]).unwrap();
            assert!(walk(&mut e, Through::Running, "").is_empty());
        })
    }

    /// The toolchain's script is sourced by the bash its step names on the
    /// run's PATH, the first there of version 4 or later, by its path,
    /// each `bash` before it asked its version and passed over where it is
    /// older (`tools-at-their-pinned-versions@274efe1244ff`); a PATH with
    /// none fails the step in words that name each `bash` there and its
    /// version, and the toolchain is not run.
    #[test]
    fn the_toolchain_is_sourced_by_the_first_current_bash_on_the_runs_path() {
        crate::in_kit(|kit, _| {
            use std::os::unix::fs::PermissionsExt as _;
            use std::os::unix::process::ExitStatusExt as _;
            let folder = |name: &str| {
                let folder = kit.state().join(name);
                std::fs::create_dir_all(&folder).unwrap();
                let bash = folder.join("bash");
                std::fs::write(&bash, "").unwrap();
                std::fs::set_permissions(&bash, std::fs::Permissions::from_mode(0o755)).unwrap();
                folder
            };
            let (old, current) = (folder("old-bash"), folder("current-bash"));
            let host = crate::runs::fake::Host::new();
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen = asked.clone();
            let older = old.join("bash");
            host.running(move |c, _| {
                seen.lock().unwrap().push(said(c));
                let version = match c.get_program() == older.as_os_str() {
                    true => "3.2.57(1)-release (arm64-apple-darwin25)",
                    false => "5.2.37(1)-release (aarch64-apple-darwin25)",
                };
                let stdout = match c.get_args().next().is_some_and(|a| a == "--version") {
                    true => format!("GNU bash, version {version}\n"),
                    false => "export ENTERED=yes\n".into(),
                };
                Ok(std::process::Output {
                    status: std::process::ExitStatus::from_raw(0),
                    stdout: stdout.into_bytes(),
                    stderr: Vec::new(),
                })
            });
            let programs = host.programs();
            let request = run_request(equipped_by("command", true));
            let script = kit.state().join("toolchain.sh");
            let equipped = |path: String| {
                asked.lock().unwrap().clear();
                let env = BTreeMap::from([("PATH".to_string(), path)]);
                let mut e = Equipping::new(&request, &env, 1, &script, &programs, &[]).unwrap();
                e.through(Through::Running).unwrap();
                let argv = e.context().argv(&["true"]);
                (e.equipped().steps, argv, asked.lock().unwrap().clone())
            };
            let version = |folder: &Path| format!("{} --version", folder.join("bash").display());

            let (steps, argv, asked_of) =
                equipped(format!("{}:{}", old.display(), current.display()));
            assert!(steps[0].passed, "{steps:?}");
            assert_eq!(argv[0], current.join("bash").to_string_lossy(), "{argv:?}");
            assert_eq!(argv[3], script.to_string_lossy(), "{argv:?}");
            assert_eq!(
                asked_of,
                [
                    version(&old),
                    version(&current),
                    "devenv print-dev-env".into()
                ]
            );

            std::fs::remove_file(&script).unwrap();
            let (steps, argv, asked_of) = equipped(old.display().to_string());
            assert_eq!(steps.len(), 1, "{steps:?}");
            assert!(!steps[0].passed, "{steps:?}");
            assert_eq!(
                steps[0].words,
                format!(
                    "no bash of version 4 or later is on the run's PATH to source its \
                     toolchain: {}/bash is bash 3.2.57",
                    old.display()
                )
            );
            assert_eq!(argv, ["true"], "nothing is sourced");
            assert_eq!(asked_of, [version(&old)], "the toolchain ran");
            assert!(!script.exists());
        })
    }

    /// No step runs after one that failed, a toolchain's or the runner's,
    /// and a run's working copy that could not be equipped fails its start
    /// with the step's name and words.
    #[test]
    fn no_step_runs_after_one_that_failed() {
        crate::in_kit(|_kit, programs| {
            let request = run_request(equipped_by("moon", true));
            let env = BTreeMap::new();
            let script = Path::new("/w-tmp/toolchain.sh");
            let fake = programs.clone();
            let fresh = || {
                let mut e = Equipping::new(&request, &env, 1, script, &fake, &[]).unwrap();
                e.runner = Moon::sequence(true);
                e
            };
            assert_eq!(
                walk(&mut fresh(), Through::Running, "toolchain"),
                ["toolchain"]
            );
            let mut e = fresh();
            assert_eq!(
                walk(&mut e, Through::Running, "proto install"),
                ["toolchain", "proto install"]
            );
            let err = e.ready(Through::Running).unwrap_err();
            assert_eq!(format!("{err:#}"), "proto install: exited 1");
        })
    }

    /// A run's command and each step that equips its working copy start
    /// from its place, its scratch, its share of the cores, its ports and
    /// the host's caches' variables, with nothing of the caller's
    /// environment but the paths, the user and the locale a check may need.
    #[test]
    fn a_runs_environment_is_its_place_and_nothing_of_the_callers() {
        let request = run_request(equipped_by("command", false));
        let caches = [HostCache {
            dir: "/caches/sccache".into(),
            socket: None,
            env: [("SCCACHE_DIR".to_string(), "/caches/sccache".to_string())].into(),
        }];
        let caller = [
            ("PATH", "/usr/bin"),
            ("LC_ALL", "C"),
            ("MOON_FORCE", "1"),
            ("GIT_DIR", "/elsewhere/.git"),
            ("DEVENV_ROOT", "/elsewhere"),
            ("RUSTC_WRAPPER", "sccache"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()));
        let env = with_run_env(caller.into(), || environment(&request, 4, &caches));
        assert_eq!(
            env,
            [
                ("DEVENV_CORES", "4"),
                ("DEVENV_MAX_JOBS", "1"),
                ("LC_ALL", "C"),
                ("NIX_CONFIG", "cores = 4\nmax-jobs = 1"),
                ("PATH", "/usr/bin"),
                ("SCCACHE_DIR", "/caches/sccache"),
                ("SLUICE_CHECKOUT", "/w"),
                ("SLUICE_JOBS", "4"),
                ("SLUICE_PORT_WEB", "20000"),
                ("SLUICE_TMP", "/w-tmp"),
            ]
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .into()
        );
    }

    /// Of moon's and proto's own variables a run keeps their homes and where
    /// their plugins come from, as the host names it, and none that could
    /// change what a check does. Where the host names no owner of the
    /// plugins, sluice names `titon` for each tool that it runs itself:
    /// moon's under the moon runner, proto's where the place pins its tools
    /// too, and neither for a plain command.
    #[test]
    fn a_run_says_where_moons_and_protos_plugins_come_from() {
        crate::in_kit(|kit, _programs| {
            let pinned = kit.state().join("pinned");
            let bare = kit.state().join("bare");
            for place in [&pinned, &bare] {
                std::fs::create_dir_all(place).unwrap();
            }
            std::fs::write(pinned.join(".prototools"), "moon = \"2.6.1\"\n").unwrap();
            let of = |runner: &str, place: &Path, caller: &[(&str, &str)]| {
                let mut request = run_request(equipped_by(runner, false));
                request.place.path = place.to_path_buf();
                let caller = caller.iter().map(|(k, v)| (k.to_string(), v.to_string()));
                with_run_env(caller.collect(), || environment(&request, 4, &[]))
                    .into_iter()
                    .filter(|(k, _)| k.starts_with("MOON_") || k.starts_with("PROTO_"))
                    .collect::<Vec<_>>()
            };
            let named = |vars: &[(&str, &str)]| -> Vec<(String, String)> {
                let vars = vars.iter().map(|(k, v)| (k.to_string(), v.to_string()));
                vars.collect()
            };
            let moons = ("MOON_BUILTIN_REGISTRY_NAMESPACE", "titon");
            let protos = ("PROTO_BUILTIN_REGISTRY_NAMESPACE", "titon");
            assert_eq!(of("moon", &pinned, &[]), named(&[moons, protos]));
            assert_eq!(of("moon", &bare, &[]), named(&[moons]));
            assert_eq!(of("command", &pinned, &[]), named(&[]));

            let host = [
                ("MOON_BUILTIN_REGISTRY_NAMESPACE", "a-mirror"),
                ("MOON_CACHE", "off"),
                ("MOON_HOME", "/moon-home"),
                ("MOON_LOG", "trace"),
                ("PROTO_HOME", "/proto-home"),
                ("PROTO_LOG", "trace"),
            ];
            let mirror = ("MOON_BUILTIN_REGISTRY_NAMESPACE", "a-mirror");
            let homes = [("MOON_HOME", "/moon-home"), ("PROTO_HOME", "/proto-home")];
            assert_eq!(
                of("moon", &pinned, &host),
                named(&[mirror, homes[0], protos, homes[1]])
            );
            assert_eq!(
                of("command", &pinned, &host),
                named(&[mirror, homes[0], homes[1]])
            );
        })
    }

    /// A run's command is given the telemetry variables that join its
    /// checks to the round, beside its place's own; under the sandbox its
    /// temporary folder is its scratch, and in the open the caller's.
    #[test]
    fn a_runs_environment_takes_its_telemetry_and_under_seatbelt_its_scratch() {
        let request = run_request(equipped_by("command", false));
        let caller = [("PATH", "/usr/bin"), ("TMPDIR", "/caller-tmp")]
            .map(|(k, v)| (k.to_string(), v.to_string()));
        let telemetry: BTreeMap<String, String> = [
            (
                "OTEL_RESOURCE_ATTRIBUTES",
                "sluice.place=p,sluice.revision=c0ffee",
            ),
            (
                "TRACEPARENT",
                "00-0123456789abcdef0123456789abcdef-0123456789abcdef-01",
            ),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into();
        let env = |kind| {
            with_run_env(caller.clone().into(), || {
                run_environment(&request, 4, &[], kind, telemetry.clone())
            })
        };
        for kind in [Kind::Open, Kind::Sandbox] {
            let env = env(kind);
            for (k, v) in &telemetry {
                assert_eq!(env.get(k), Some(v), "{kind:?}: {k}");
            }
            assert_eq!(env["SLUICE_CHECKOUT"], "/w", "{kind:?}");
            assert_eq!(env["SLUICE_PORT_WEB"], "20000", "{kind:?}");
        }
        assert_eq!(env(Kind::Sandbox)["TMPDIR"], "/w-tmp");
        assert_eq!(env(Kind::Open)["TMPDIR"], "/caller-tmp");
    }

    /// A session's place's release, built now from the policy's `[tests]`,
    /// runs in the place with the environment its runs had, its ports and
    /// short name among it, under the open executor as the command is
    /// written; a policy that names none builds nothing.
    #[test]
    fn a_release_is_built_in_its_place_with_its_environment() {
        crate::in_kit(|kit, programs| {
            let dir = kit.state().join("release-built");
            let place = Place {
                name: "session//w".into(),
                path: dir.join("w"),
                tmp: dir.join("tmp"),
                env: BTreeMap::from([
                    ("SLUICE_PORT_WEB".to_string(), "20001".to_string()),
                    ("SLUICE_PLACE".to_string(), "sluice-0123456789".to_string()),
                ]),
            };
            let tests = Settings::from([("release".into(), Setting::Text("scripts/down".into()))]);
            let built = release_request(
                &place,
                &tests,
                &Limits::default(),
                Machine::Shared,
                2,
                &[],
                &Kept::default(),
                &dir.join("r"),
                &programs,
            )
            .unwrap()
            .expect("the policy names a release");
            assert_eq!(built.cwd, place.path);
            assert_eq!(
                built.release.as_deref(),
                Some(&["/bin/sh".to_string(), "-c".into(), "scripts/down".into()][..])
            );
            for (k, v) in [
                ("SLUICE_PORT_WEB", "20001"),
                ("SLUICE_PLACE", "sluice-0123456789"),
                ("SLUICE_JOBS", "2"),
            ] {
                assert_eq!(built.env.get(k).map(String::as_str), Some(v), "{k}");
            }
            assert_eq!(
                built.env["SLUICE_CHECKOUT"],
                place.path.to_string_lossy().as_ref()
            );
            let none = release_request(
                &place,
                &Settings::new(),
                &Limits::default(),
                Machine::Shared,
                2,
                &[],
                &Kept::default(),
                &dir.join("r"),
                &programs,
            );
            assert!(none.unwrap().is_none());
        })
    }

    /// The copy of a sandboxed run's files is kept from each of the
    /// computer's credentials as the run was, by the last rules of its
    /// profile, so a link that a check left leads it to none.
    #[test]
    fn the_copy_of_a_runs_files_reaches_no_credential() {
        let kept = Kept::here(
            &crate::instance::Instance::from_file(None, 4).unwrap(),
            Path::new("/repo/.git"),
            &BTreeMap::new(),
        );
        let files = [PathBuf::from("/no-such-folder/place/k1.tar.gz")];
        let into = Path::new("/no-such-folder/ending/files");
        let (_, profile) = copy_request("sandbox", &files, into, &kept);
        let profile = profile.expect("a sandboxed copy's profile");
        let refusals = kept.seatbelt(None, false);
        assert!(!refusals.is_empty());
        assert!(profile.ends_with(&refusals), "{profile}");
    }

    /// A sandboxed release has a door of its own, where a host process runs
    /// it: its profile opens that one and not the hook's common socket, and
    /// its command is told where it is. An open one is given none, and so
    /// asks at the common socket.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_sandboxed_release_is_given_a_door_and_an_open_one_none() {
        crate::in_kit(|kit, programs| {
            let dir = kit.state().join("release-door");
            let place = Place {
                name: "session//w".into(),
                path: dir.join("w"),
                tmp: dir.join("tmp"),
                env: BTreeMap::new(),
            };
            let kept = Kept::here(
                &crate::instance::Instance::from_file(None, 4).unwrap(),
                Path::new("/repo/.git"),
                &BTreeMap::new(),
            );
            let hook = kept.hook().expect("the hook's socket").to_path_buf();
            let scope = kit.tasks().scope();
            let doors = std::sync::Arc::new(crate::host_process::doors::Doors::new(
                &dir.join("u/0123456789.sock"),
                scope.clone(),
            ));
            let edge = crate::runs::EdgeSupervisors::new(
                crate::runs::edge::Fake::doing(&[], scope.token().clone()),
                scope,
                std::sync::Arc::new(|_: &Path, _| {}),
            )
            .with_doors(doors.clone());
            let hosts = crate::programs::Programs::new(
                std::sync::Arc::new(kit.scripted()),
                None,
                std::sync::Arc::new(edge),
            );
            let tests = Settings::from([("release".into(), Setting::Text("scripts/down".into()))]);
            let release = |machine, into: &str, programs: &crate::programs::Programs| {
                let limits = sandbox(None, false);
                let into = dir.join(into);
                release_request(
                    &place,
                    &tests,
                    &limits,
                    machine,
                    2,
                    &[],
                    &kept,
                    &into,
                    programs,
                )
                .unwrap()
                .expect("the policy names a release")
            };
            let built = release(Machine::Shared, "sandboxed", &hosts);
            let door = doors.at(&dir.join("sandboxed"));
            assert_eq!(built.door.as_deref(), Some(door.as_path()));
            assert_eq!(
                crate::credentials::told_door(
                    &hook,
                    built.env[crate::credentials::DOOR_VAR].as_ref()
                ),
                Some(door.clone())
            );
            let text = std::fs::read_to_string(dir.join("sandboxed/sandbox.sb")).unwrap();
            let named = |at: &Path| text.contains(&format!("(path-literal \"{}\")", at.display()));
            assert!(named(&door), "{text}");
            assert!(!named(&hook), "{text}");

            let open = release(Machine::RunsOwn, "open", &hosts);
            // No host process runs this one, so none would open a door.
            let alone = release(Machine::Shared, "alone", &programs);
            for built in [open, alone] {
                assert_eq!(built.door, None);
                assert!(!built.env.contains_key(crate::credentials::DOOR_VAR));
            }
        })
    }

    /// On the run's own machine a release under a policy naming the
    /// sandbox, its network held to the host, runs with no sandbox around
    /// it, writes no sandbox profile and is told nothing of being offline,
    /// as the run it releases was; on a shared machine where sluice builds
    /// the sandbox, the same release runs in it
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`).
    #[test]
    fn a_release_on_its_own_machine_runs_open() {
        crate::in_kit(|kit, programs| {
            let dir = kit.state().join("release-own-machine");
            let place = Place {
                name: "session//w".into(),
                path: dir.join("w"),
                tmp: dir.join("tmp"),
                env: BTreeMap::new(),
            };
            let tests = Settings::from([("release".into(), Setting::Text("scripts/down".into()))]);
            let limits = sandbox(Some(Network::Localhost), false);
            let release = |machine: Machine, into: &str| {
                release_request(
                    &place,
                    &tests,
                    &limits,
                    machine,
                    2,
                    &[],
                    &Kept::default(),
                    &dir.join(into),
                    &programs,
                )
                .unwrap()
                .expect("the policy names a release")
            };
            let built = release(Machine::RunsOwn, "own");
            assert_eq!(built.env.get("PROTO_OFFLINE"), None, "{:?}", built.env);
            let own = built.release.expect("a release command");
            assert!(!own.iter().any(|a| a.contains("sandbox-exec")), "{own:?}");
            assert!(!dir.join("own/sandbox.sb").exists());
            if cfg!(target_os = "macos") {
                let shared = release(Machine::Shared, "shared")
                    .release
                    .expect("a release command");
                assert_eq!(shared[0], "/usr/bin/sandbox-exec", "{shared:?}");
                assert!(dir.join("shared/sandbox.sb").exists());
            }
        })
    }

    /// A release enters its toolchain alone, through the host's processes:
    /// what the toolchain prints is the script the release runs under, and
    /// a toolchain that fails refuses the release in its words.
    #[test]
    fn a_releases_toolchain_is_entered_through_the_hosts_processes() {
        crate::in_kit(|kit, _| {
            use std::os::unix::process::ExitStatusExt;
            let dir = kit.state().join("release-toolchain");
            let place = Place {
                name: "session//w".into(),
                path: dir.join("w"),
                tmp: dir.join("tmp"),
                env: BTreeMap::new(),
            };
            let tests = Settings::from([
                ("release".into(), Setting::Text("scripts/down".into())),
                (
                    "toolchain".into(),
                    Setting::List(vec!["devenv".into(), "print-dev-env".into()]),
                ),
            ]);
            let host = crate::runs::fake::Host::new();
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen = asked.clone();
            host.running(move |c, _| {
                if let Some(version) = bash_version(c) {
                    return Ok(version);
                }
                let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().into()).collect();
                seen.lock().unwrap().push(args);
                Ok(std::process::Output {
                    status: std::process::ExitStatus::from_raw(0),
                    stdout: b"export PATH=/tools\n".to_vec(),
                    stderr: Vec::new(),
                })
            });
            let built = release_request(
                &place,
                &tests,
                &Limits::default(),
                Machine::Shared,
                2,
                &[],
                &Kept::default(),
                &dir.join("r"),
                &host.programs(),
            )
            .unwrap()
            .expect("the policy names a release");
            let asked = asked.lock().unwrap().clone();
            assert_eq!(asked.len(), 1, "{asked:?}");
            assert!(asked[0].iter().any(|a| a == "print-dev-env"), "{asked:?}");
            let script = dir.join("r/toolchain.sh");
            assert_eq!(
                std::fs::read_to_string(&script).unwrap(),
                "export PATH=/tools\n"
            );
            let release = built.release.expect("a release command").join(" ");
            // The release's own shell writes what its toolchain gave it.
            let file = dir.join("r").join(RELEASE_ENTERED);
            assert!(release.contains(&*file.to_string_lossy()), "{release}");
            assert!(release.contains(WRITES_ENTERED), "{release}");
            assert!(release.contains(&*script.to_string_lossy()), "{release}");

            host.running(|c, _| {
                if let Some(version) = bash_version(c) {
                    return Ok(version);
                }
                Ok(std::process::Output {
                    status: std::process::ExitStatus::from_raw(1 << 8),
                    stdout: Vec::new(),
                    stderr: b"devenv: no such shell\n".to_vec(),
                })
            });
            let e = release_request(
                &place,
                &tests,
                &Limits::default(),
                Machine::Shared,
                2,
                &[],
                &Kept::default(),
                &dir.join("r"),
                &host.programs(),
            )
            .unwrap_err();
            let e = format!("{e:#}");
            assert!(e.starts_with("toolchain: "), "{e}");
            assert!(e.contains("devenv: no such shell"), "{e}");
        })
    }

    /// A host of 8 cores whose bound is 2, declaring `caches`.
    fn instance(caches: Vec<HostCache>) -> Instance {
        Instance {
            bound: 2,
            reserved: 0,
            processors: 8,
            memory: 16 << 30,
            forge: None,
            signing: None,
            peers: Default::default(),
            systems: None,
            caches,
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            managed: false,
            clones: Default::default(),
            early_check: None,
            aws: None,
            credentials: Default::default(),
            machine: crate::instance::Machine::Shared,
        }
    }

    /// The check profile of `host`'s repository, on a host that declares
    /// `caches`, holding its runs' parts of a room of its own, each run's
    /// supervisor, release and group those of `fake`.
    fn faked(
        host: &Host,
        caches: Vec<HostCache>,
        fake: std::sync::Arc<crate::runs::fake::Host>,
    ) -> Checks {
        Checks::new(
            &host.dir("repo.git"),
            "sluice".into(),
            instance(caches),
            fake.programs(),
        )
        .with_running(host.dir("running"))
        .with_processes(fake)
    }

    /// `request` started by `checks` on a part of its room.
    fn started(checks: &Checks, request: &RunRequest) -> RunHandle {
        let part = checks
            .hold(
                RunKind::Queue,
                "main",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .expect("a part of the room");
        checks.start(request, part).unwrap()
    }

    /// The `command` runner's `[tests]` running `command`.
    fn command_tests(command: &str) -> Settings {
        Settings::from([
            ("runner".into(), Setting::Text("command".into())),
            ("command".into(), Setting::Text(command.into())),
        ])
    }

    /// A run in the place `name` under `host` of `tests`, its checkout and
    /// scratch made.
    fn placed(host: &Host, name: &str, tests: Settings) -> RunRequest {
        RunRequest {
            place: Place {
                name: name.into(),
                ..host.place(name)
            },
            tests,
            ..run_request(Settings::new())
        }
    }

    /// A command `[tests] cold` lists is given none of the host's
    /// declared variables, nor is its release; a command it does not list
    /// is given them.
    #[test]
    fn a_cold_command_gets_no_cache() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "cold-command");
            let caches = vec![HostCache {
                dir: "/caches/sccache".into(),
                socket: None,
                env: [("SCCACHE_DIR".to_string(), "/caches/sccache".to_string())].into(),
            }];
            let checks = faked(&host, caches, crate::runs::fake::Host::new());
            let probe = "env > \"$SLUICE_TMP/env\"";
            let given = |name: &str, cold: &str| {
                let mut tests = command_tests(probe);
                tests.insert("cold".into(), Setting::List(vec![cold.to_string()]));
                let run = started(&checks, &placed(&host, name, tests));
                checks.runs().request(&run.0).unwrap().env
            };
            assert!(
                !given("p1", probe).contains_key("SCCACHE_DIR"),
                "a cold command got the cache"
            );
            assert_eq!(
                given("p2", "tests/bench")
                    .get("SCCACHE_DIR")
                    .map(String::as_str),
                Some("/caches/sccache"),
                "a warm command got no cache"
            );
        })
    }

    /// A run over its time limit is held to it, ended at it, and reported
    /// timed out with no outcome observed.
    #[test]
    fn a_command_over_its_limit_times_out() {
        crate::in_kit(|kit, _| {
            use crate::runs::fake::{Script, Supervises};
            let host = Host::new(kit.state(), "command-limit");
            let fake = crate::runs::fake::Host::new();
            fake.supervising(Supervises::Runs(vec![Script::runs()]));
            let checks = faked(&host, Vec::new(), fake);
            let mut request = placed(&host, "p1", command_tests("sleep 300"));
            request.limit = Some(std::time::Duration::from_secs(1));
            let run = started(&checks, &request);
            assert_eq!(checks.runs().request(&run.0).unwrap().limit, Some(1));
            match checks.progress(&run).unwrap() {
                Progress::Finished(report) => {
                    assert!(report.timed_out, "{report:?}");
                    assert!(
                        report.tasks.is_empty() && report.missing.is_empty(),
                        "{report:?}"
                    );
                }
                other => panic!("{other:?}"),
            }
        })
    }

    /// The command runner's report names its one check as never cached; a
    /// run started before its request held the names reads with none.
    #[test]
    fn a_command_runners_check_is_never_cached() {
        crate::in_kit(|kit, _| {
            use crate::runs::fake::{Script, Supervises};
            let host = Host::new(kit.state(), "command-never-cached");
            let fake = crate::runs::fake::Host::new();
            fake.supervising(Supervises::Runs(vec![Script::exits(
                std::time::Duration::ZERO,
                0,
            )]));
            let checks = faked(&host, Vec::new(), fake);
            let run = started(&checks, &placed(&host, "p1", command_tests("make test")));
            match checks.progress(&run).unwrap() {
                Progress::Finished(report) => {
                    assert_eq!(report.tasks[0].task, "make test", "{report:?}");
                    assert_eq!(report.never_cached, ["make test"]);
                }
                other => panic!("{other:?}"),
            }
        });
        let before = meta(&["make test"], &[]);
        assert!(before.never_cached.is_empty());
        let written = serde_json::to_value(&before).unwrap();
        assert!(written.get("never_cached").is_none(), "{written}");
    }

    /// What `moon query tasks` answers: `app:build`, which declares an output,
    /// and `app:test`, which declares none.
    const TASKS: &str = r#"{"tasks":{"app":{
        "build":{"target":"app:build","tags":[],"options":{},
            "outputFiles":{"app/dist/app.js":{"optional":false}}},
        "test":{"target":"app:test","tags":[],"options":{}}}}}"#;

    /// What a command a unit answers ran: its program and arguments, past
    /// the toolchain's `<bash> -c 'source …'` before them.
    fn said(command: &std::process::Command) -> String {
        let mut argv: Vec<String> = std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        while argv.len() > 4 && is_bash(&argv[0]) && argv[1] == "-c" {
            argv.drain(..4);
        }
        argv.join(" ")
    }

    /// Whether `program` is a bash, by its file's name.
    fn is_bash(program: &str) -> bool {
        Path::new(program).file_name() == Some(std::ffi::OsStr::new("bash"))
    }

    /// What a bash 5 says to [`sluice_setup::BASH_VERSION`], where
    /// `command` asks a bash its version: the toolchain step's ask of each
    /// `bash` on the run's PATH, which a unit answers apart from the
    /// commands it counts.
    fn bash_version(command: &std::process::Command) -> Option<std::process::Output> {
        use std::os::unix::process::ExitStatusExt as _;
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        (is_bash(&command.get_program().to_string_lossy()) && args == sluice_setup::BASH_VERSION)
            .then(|| std::process::Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: b"GNU bash, version 5.2.37(1)-release\n".to_vec(),
                stderr: Vec::new(),
            })
    }

    /// The toolchain, proto, moon, cargo and git as a unit answers them,
    /// each command it was asked noted in `asked`, the toolchain's by its
    /// program: `devenv` prints its script, `moon --version` a version moon
    /// is run at, `moon query tasks` [`TASKS`], none of them affected by a
    /// change, `cargo fetch` exits 0 printing nothing, and `git diff` the
    /// paths `changed`, each ended by a NUL.
    fn moon_answers(
        asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) -> impl FnMut(&std::process::Command, Option<&[u8]>) -> std::io::Result<std::process::Output>
           + Send
           + 'static {
        use std::os::unix::process::ExitStatusExt as _;
        move |command, _input| {
            if let Some(version) = bash_version(command) {
                return Ok(version);
            }
            let line = said(command);
            asked.lock().unwrap().push(line.clone());
            let stdout = match line.as_str() {
                l if l.starts_with("devenv") => "export ENTERED=yes\n",
                "moon --version" => "moon 2.6.1\n",
                l if l.starts_with("moon query tasks --affected") => r#"{"tasks":{}}"#,
                "moon query tasks" => TASKS,
                l if l.starts_with("cargo fetch") => "",
                _ => "",
            };
            Ok(std::process::Output {
                status: std::process::ExitStatus::from_raw(0),
                stdout: stdout.as_bytes().to_vec(),
                stderr: Vec::new(),
            })
        }
    }

    /// A moon run of `app:test` in the place `name` under `host`, its
    /// checkout pinning its tools, its toolchain `devenv print-dev-env`.
    fn moon_run(host: &Host, name: &str) -> RunRequest {
        let request = RunRequest {
            required: vec!["app:test".into()],
            revision: Rev::new("head"),
            ..placed(host, name, equipped_by("moon", true))
        };
        std::fs::write(request.place.path.join(".prototools"), "moon = \"2.6.1\"\n").unwrap();
        request
    }

    /// The commands `f` asked of `fake`, answered as [`moon_answers`]
    /// answers them.
    fn asked_by(fake: &crate::runs::fake::Host, f: impl FnOnce()) -> Vec<String> {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        fake.running(moon_answers(asked.clone()));
        f();
        let asked = asked.lock().unwrap().clone();
        asked
    }

    const TOOLCHAIN_AND_VERSION: [&str; 3] = [
        "devenv print-dev-env",
        "proto install --config-mode upwards",
        "moon --version",
    ];

    /// A run that affects a required check has its working copy set
    /// up after moon's queries and before the check runs, which runs
    /// the check.
    #[test]
    fn a_run_that_runs_a_check_is_set_up() {
        crate::in_kit(|kit, _| {
            use std::sync::atomic::{AtomicBool, Ordering};
            let host = Host::new(kit.state(), "equip-run-set-up");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = moon_run(&host, "p1");
            let run = checks.runs().dir("p1").join("request.json");
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let mut answer = moon_answers(asked.clone());
            let set_up_first = std::sync::Arc::new(AtomicBool::new(false));
            let first = set_up_first.clone();
            fake.running(move |c, input| {
                if said(c) == "moon setup" {
                    first.store(!run.exists(), Ordering::SeqCst);
                }
                answer(c, input)
            });
            let handle = started(&checks, &request);
            let mut want = TOOLCHAIN_AND_VERSION.to_vec();
            want.extend(["moon query tasks", "moon setup", "env -0"]);
            assert_eq!(*asked.lock().unwrap(), want);
            assert!(
                set_up_first.load(Ordering::SeqCst),
                "the run started before its setup"
            );
            let argv = checks.runs().request(&handle.0).unwrap().argv;
            assert!(argv.iter().any(|a| a == "app:test"), "{argv:?}");
        })
    }

    /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
    /// a run whose files are signed keeps all that moon keeps of it in its own
    /// checkout: the command that starts moon, once the toolchain's script is
    /// sourced, turns moon's shared store off and puts a folder in the place
    /// of each link there, what a link led to is as it was, and the sandbox
    /// opens nothing outside for it.
    #[test]
    fn a_run_that_signs_files_keeps_them_in_its_checkout() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "own-store");
            let shared = std::fs::canonicalize(host.dir("repo.git/moon-outputs")).unwrap();
            std::fs::write(shared.join("aa11.tar.gz"), "another run's").unwrap();
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let start = |name: &str, signed: bool, check: &str, request: RunRequest| {
                let request = RunRequest {
                    signed,
                    required: vec![check.into()],
                    ..request
                };
                let cache = request.place.path.join(".moon/cache");
                std::fs::create_dir_all(&cache).unwrap();
                for folder in ["outputs", "manifests", "blobs"] {
                    std::os::unix::fs::symlink(&shared, cache.join(folder)).unwrap();
                }
                let mut record = None;
                asked_by(&fake, || {
                    let run = match request.limits.executor {
                        Some(_) => started_sandboxed(&checks, &fake, &request),
                        None => started(&checks, &request),
                    };
                    record = Some(checks.runs().request(&run.0).unwrap());
                });
                let profile = checks.runs().dir(name).join("sandbox.sb");
                (
                    cache,
                    record.unwrap(),
                    std::fs::read_to_string(profile).ok(),
                )
            };
            let moon_at = |argv: &[String]| argv.iter().position(|a| a == "moon").unwrap();

            let (cache, record, _) = start("p1", true, "app:build", moon_run(&host, "p1"));
            assert_eq!(record.meta["store"], serde_json::json!(cache));
            // What is run past the toolchain's script, as moon's own words.
            let argv = record.argv;
            let mut own = argv[argv.iter().position(|a| a == "/bin/sh").unwrap()..].to_vec();
            own.truncate(moon_at(&own));
            own.extend(["/usr/bin/env".to_string()]);
            let programs = crate::programs::Programs::of_command().unwrap();
            let place = cache.ancestors().nth(2).expect("the checkout");
            let ran = || {
                let mut command = programs.command(&own[0]);
                command
                    .args(&own[1..])
                    .env("MOON_CACHE_SHARED_WORKTREE_CACHE", "true")
                    .current_dir(place);
                let ended = programs.output("moon", command).unwrap();
                assert!(ended.status.success(), "{ended:?}");
                let said = String::from_utf8(ended.stdout).unwrap();
                let off = "MOON_CACHE_SHARED_WORKTREE_CACHE=false";
                assert!(said.lines().any(|l| l == off), "{said}");
                for folder in ["", "outputs", "manifests", "blobs"] {
                    let kind = std::fs::symlink_metadata(cache.join(folder)).unwrap();
                    assert!(kind.is_dir(), "{folder}: a folder of the checkout's own");
                }
            };
            ran();
            // A link in the place of the whole folder.
            std::fs::rename(&cache, place.join("cache-before")).unwrap();
            std::os::unix::fs::symlink(&shared, &cache).unwrap();
            ran();
            let left: Vec<_> = std::fs::read_dir(&shared)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(left, ["aa11.tar.gz"], "the shared folder is as it was");

            for (name, signed, check) in [("p2", false, "app:build"), ("p3", true, "app:test")] {
                let (_, record, _) = start(name, signed, check, moon_run(&host, name));
                let argv = record.argv;
                assert!(!argv.iter().any(|a| a == "/bin/sh"), "{argv:?}");
            }

            if cfg!(target_os = "macos") {
                let held = |name| held_run(moon_run(&host, name), Network::Localhost);
                let opened = shared.to_string_lossy().into_owned();
                let (_, _, profile) = start("p4", true, "app:build", held("p4"));
                let profile = profile.expect("a sandboxed run's profile");
                assert!(!profile.contains(&opened), "{profile}");
                let (_, _, profile) = start("p5", false, "app:build", held("p5"));
                let profile = profile.expect("a sandboxed run's profile");
                assert!(profile.contains(&opened), "{profile}");
            }
        })
    }

    /// `request` held from the network to `network` under the sandbox, the
    /// one executor that holds a run's network, its checkout's top holding
    /// `Cargo.toml` and `Cargo.lock`.
    fn held_run(request: RunRequest, network: Network) -> RunRequest {
        locked(&request.place.path);
        RunRequest {
            limits: sandbox(Some(network), false),
            ..request
        }
    }

    /// `top` holding a cargo workspace's manifest and its lock.
    fn locked(top: &Path) {
        std::fs::write(top.join("Cargo.toml"), "[package]\nname = \"app\"\n").unwrap();
        std::fs::write(top.join("Cargo.lock"), "version = 4\n").unwrap();
    }

    /// `request`, a sandboxed run, started by `checks` on a part of its
    /// room, `fake`'s supervisor running its watch, which writes its first
    /// line at once, then its command, which exits 0.
    fn started_sandboxed(
        checks: &Checks,
        fake: &crate::runs::fake::Host,
        request: &RunRequest,
    ) -> RunHandle {
        use crate::runs::fake::{append, Script, Supervises};
        let watch = checks.runs().dir(&request.place.name).join("watch.out");
        fake.supervising(Supervises::Runs(vec![
            Script::runs().doing(std::time::Duration::ZERO, append(&watch, "ready\n")),
            Script::exits(std::time::Duration::ZERO, 0),
        ]));
        started(checks, request)
    }

    /// As [`moon_answers`], each command asked noted in `asked`, but each
    /// `cargo` call answered by the next of `cargo`, its exit and what it
    /// prints on its error stream, in order, and once none is left by an
    /// exit 0 printing nothing.
    fn cargo_answers(
        asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        cargo: Vec<(i32, &'static str)>,
    ) -> impl FnMut(&std::process::Command, Option<&[u8]>) -> std::io::Result<std::process::Output>
           + Send
           + 'static {
        use std::os::unix::process::ExitStatusExt as _;
        let mut cargo = std::collections::VecDeque::from(cargo);
        let mut answer = moon_answers(asked);
        move |command, input| {
            let out = answer(command, input)?;
            if !said(command).starts_with("cargo") {
                return Ok(out);
            }
            let (code, words) = cargo.pop_front().unwrap_or((0, ""));
            Ok(std::process::Output {
                status: std::process::ExitStatus::from_raw(code << 8),
                stdout: Vec::new(),
                stderr: words.as_bytes().to_vec(),
            })
        }
    }

    /// The cargo calls among `asked`.
    fn cargo_calls(asked: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
        let asked = asked.lock().unwrap();
        asked
            .iter()
            .filter(|a| a.starts_with("cargo"))
            .cloned()
            .collect()
    }

    /// The last step of `request`'s working copy equipped by `checks`'
    /// equip through the setup, held from the network, `fake` answering
    /// its cargo calls with `cargo` as [`cargo_answers`] does; and the
    /// cargo calls it made.
    fn held_fetch(
        checks: &Checks,
        fake: &crate::runs::fake::Host,
        request: &RunRequest,
        cargo: Vec<(i32, &'static str)>,
    ) -> (Vec<String>, EquipStep) {
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        fake.running(cargo_answers(asked.clone(), cargo));
        let mut equipped = checks
            .equip(&Equip {
                working_copy: request.place.path.clone(),
                tests: request.tests.clone(),
                through: Through::Running,
                network: Some(Network::Localhost),
            })
            .unwrap();
        let last = equipped.steps.pop().expect("a step");
        (cargo_calls(&asked), last)
    }

    /// The steps up to a moon run's setup, its queries among them, as a
    /// run that runs a check asks them.
    fn through_setup() -> Vec<&'static str> {
        let mut want = TOOLCHAIN_AND_VERSION.to_vec();
        want.extend(["moon query tasks", "moon setup"]);
        want
    }

    /// A held run whose checkout's top holds a lock beside its manifest is
    /// fetched for last, after `moon setup` and before the run starts,
    /// offline first and naming no platform; the run still runs its check
    /// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the sandbox executor is built on macOS alone"
    )]
    fn a_held_run_fetches_its_locked_dependencies_last() {
        crate::in_kit(|kit, _| {
            use std::sync::atomic::{AtomicBool, Ordering};
            let host = Host::new(kit.state(), "fetch-held-run");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = held_run(moon_run(&host, "p1"), Network::Localhost);
            let run = checks.runs().dir("p1").join("request.json");
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let mut answer = moon_answers(asked.clone());
            let fetched_first = std::sync::Arc::new(AtomicBool::new(false));
            let first = fetched_first.clone();
            let top = request.place.path.clone();
            fake.running(move |c, input| {
                if said(c).starts_with("cargo fetch") {
                    assert_eq!(c.get_current_dir(), Some(top.as_path()));
                    first.store(!run.exists(), Ordering::SeqCst);
                }
                answer(c, input)
            });
            let handle = started_sandboxed(&checks, &fake, &request);
            let asked = asked.lock().unwrap().clone();
            let mut want = through_setup();
            want.push("cargo fetch --locked --offline");
            assert_eq!(asked[..want.len().min(asked.len())], want, "{asked:?}");
            assert!(
                !asked[want.len()..].iter().any(|a| a.starts_with("cargo")),
                "{asked:?}"
            );
            assert!(
                fetched_first.load(Ordering::SeqCst),
                "the run started before its fetch"
            );
            let argv = checks.runs().request(&handle.0).unwrap().argv;
            assert!(argv.iter().any(|a| a == "app:test"), "{argv:?}");
        })
    }

    /// A run whose working copy could not be equipped fails its start at
    /// equip, and one whose limit its executor cannot hold at the executor,
    /// each in the words a start that failed has always said
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    #[test]
    fn a_start_that_failed_names_its_step() {
        crate::in_kit(|kit, _| {
            use std::os::unix::process::ExitStatusExt as _;
            let host = Host::new(kit.state(), "start-failed-step");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let mut answer = moon_answers(Default::default());
            fake.running(move |c, input| {
                if said(c) == "moon setup" {
                    return Ok(std::process::Output {
                        status: std::process::ExitStatus::from_raw(1 << 8),
                        stdout: Vec::new(),
                        stderr: b"error: no such toolchain".to_vec(),
                    });
                }
                answer(c, input)
            });
            let failed_at = |request: &RunRequest| {
                let part = checks
                    .hold(
                        RunKind::Queue,
                        "main",
                        &sluice_seams::DeclaredCost::EVEN_SHARE,
                    )
                    .unwrap()
                    .expect("a part of the room");
                let e = checks.start(request, part).unwrap_err();
                let failed = sluice_seams::start_failed(&e).expect("a start failed at a step");
                assert_eq!(format!("{e:#}"), failed.words, "its words alone");
                failed.clone()
            };
            let equip = failed_at(&moon_run(&host, "p1"));
            assert_eq!(equip.step, StartFailed::EQUIP);
            assert!(equip.words.starts_with("moon setup: "), "{}", equip.words);
            assert!(equip.words.contains("no such toolchain"), "{}", equip.words);

            let mut request = moon_run(&host, "p2");
            request.limits.memory = Some(1 << 30);
            let executor = failed_at(&request);
            assert_eq!(executor.step, StartFailed::EXECUTOR);
            assert!(
                executor.words.contains("cannot hold a memory limit"),
                "{}",
                executor.words
            );
        })
    }

    /// What a step before the checks printed is cleaned as a failed check's
    /// output is: of a secret the host's caches give every run, split by a
    /// colour code or not, in the start's words, in an equip's steps and
    /// where moon refuses the list; and a secret too short to take out is
    /// named by its variable
    /// (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
    #[test]
    fn a_step_before_the_checks_says_no_secret_of_the_hosts() {
        crate::in_kit(|kit, _| {
            use std::os::unix::process::ExitStatusExt as _;
            let host = Host::new(kit.state(), "start-failed-secret");
            let fake = crate::runs::fake::Host::new();
            let made = "made-up-by-this-test";
            let env = |pairs: &[(&str, &str)]| {
                pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect()
            };
            let cache = HostCache {
                dir: "/caches/a".into(),
                socket: None,
                env: env(&[("CACHE_PASSWORD", made), ("CACHE_KEY", "ab")]),
            };
            let checks = faked(&host, vec![cache], fake.clone());
            // The step that fails, printing the secret.
            let fails = std::sync::Arc::new(std::sync::Mutex::new("moon setup"));
            let (failing, mut answer) = (fails.clone(), moon_answers(Default::default()));
            fake.running(move |c, input| {
                let line = said(c);
                if line.starts_with(*failing.lock().unwrap()) {
                    return Ok(std::process::Output {
                        status: std::process::ExitStatus::from_raw(1 << 8),
                        stdout: Vec::new(),
                        stderr: b"refused made-up-\x1b[31mby-this-test\x1b[0m, \
                                  made-up-by-this-test and CACHE_KEY=ab"
                            .to_vec(),
                    });
                }
                answer(c, input)
            });
            let clean = |words: &str| {
                assert!(
                    words.contains("refused [redacted], [redacted] and CACHE_KEY=[redacted]"),
                    "{words}"
                );
                assert!(words.contains("gives CACHE_KEY a secret"), "{words}");
                assert!(!words.contains("this-test"), "{words}");
            };
            for (name, step, at) in [
                ("p1", "moon setup", StartFailed::EQUIP),
                ("p2", "devenv", StartFailed::EQUIP),
                ("p3", "moon query tasks", StartFailed::RUNNER),
            ] {
                *fails.lock().unwrap() = step;
                let part = checks
                    .hold(
                        RunKind::Queue,
                        "main",
                        &sluice_seams::DeclaredCost::EVEN_SHARE,
                    )
                    .unwrap()
                    .expect("a part of the room");
                let e = checks.start(&moon_run(&host, name), part).unwrap_err();
                let failed = sluice_seams::start_failed(&e).expect("a start failed at a step");
                assert_eq!(failed.step, at, "{step}: {}", failed.words);
                clean(&failed.words);
            }

            *fails.lock().unwrap() = "moon setup";
            let request = moon_run(&host, "p4");
            let equipped = checks
                .equip(&Equip {
                    working_copy: request.place.path.clone(),
                    tests: request.tests.clone(),
                    through: Through::Running,
                    network: None,
                })
                .unwrap();
            clean(&equipped.failed().expect("a failed step").words);

            *fails.lock().unwrap() = "moon query tasks";
            let listing = Listing {
                entries: vec!["app:test".into()],
                tests: request.tests.clone(),
            };
            match checks.listed_in(&request.place.path, &listing).unwrap() {
                Listed::Refused(words) => clean(&words),
                other => panic!("not refused: {other:?}"),
            }
        })
    }

    /// A held run whose fetch the registry refuses could not start: its
    /// start fails at equip with the step's name and cargo's words, and its
    /// check is never run (`a-run-whose-gate-never-started-blames-no-one`).
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the sandbox executor is built on macOS alone"
    )]
    fn a_refused_fetch_could_not_start() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-refused");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let refused = "error: failed to download winreg v0.56.0";
            fake.running(cargo_answers(
                Default::default(),
                vec![
                    (101, "error: no matching package named `winreg` found"),
                    (101, refused),
                ],
            ));
            let request = held_run(moon_run(&host, "p1"), Network::Localhost);
            let part = checks
                .hold(
                    RunKind::Queue,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE,
                )
                .unwrap()
                .expect("a part of the room");
            let e = checks.start(&request, part).unwrap_err();
            let failed = sluice_seams::start_failed(&e).expect("a start failed at a step");
            assert_eq!(format!("{e:#}"), failed.words, "its words alone");
            assert_eq!(failed.step, StartFailed::EQUIP);
            assert!(
                failed.words.starts_with("cargo fetch: exited 101"),
                "{}",
                failed.words
            );
            assert!(failed.words.contains(refused), "{}", failed.words);
            assert!(
                !checks.runs().dir("p1").join("request.json").exists(),
                "the run started"
            );
        })
    }

    /// A run that affects no required check passes with nothing run, and
    /// its working copy is never set up: one whose changed files moon
    /// reads as affecting none, and one that changes no file, which asks
    /// moon nothing.
    #[test]
    fn a_run_that_runs_nothing_is_never_set_up() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "equip-run-nothing");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = RunRequest {
                since: Some(Rev::new("base")),
                ..moon_run(&host, "p1")
            };
            // The place's repository, whose `head` changes `docs/note`
            // alone since `base`, read with gix.
            let repo = crate::scratch_repo::ScratchRepo::at(&request.place.path);
            let base = repo.commit(&[], &[("README", "r\n")]);
            let head = repo.commit(&[&base], &[("README", "r\n"), ("docs/note", "n\n")]);
            repo.set_ref("refs/tags/base", &base);
            repo.set_ref("refs/tags/head", &head);
            let asked = asked_by(&fake, || {
                started(&checks, &request);
            });
            let mut want = TOOLCHAIN_AND_VERSION.to_vec();
            want.extend([
                "moon query tasks",
                "moon query tasks --affected --downstream deep",
                "env -0",
            ]);
            assert_eq!(asked, want);
            let argv = checks.runs().request("p1").unwrap().argv;
            assert_eq!(argv, ["/usr/bin/true"]);

            let request = RunRequest {
                since: Some(Rev::new("head")),
                ..moon_run(&host, "p2")
            };
            let repo = crate::scratch_repo::ScratchRepo::at(&request.place.path);
            let head = repo.commit(&[], &[("README", "r\n")]);
            repo.set_ref("refs/tags/head", &head);
            let asked = asked_by(&fake, || {
                started(&checks, &request);
            });
            assert!(!asked.iter().any(|a| a.contains("--affected")), "{asked:?}");
            assert!(!asked.iter().any(|a| a == "moon setup"), "{asked:?}");
        })
    }

    /// A held run that affects no required check passes with nothing run,
    /// its working copy equipped up to `moon --version` and never fetched
    /// for, though its top holds a lock beside its manifest: one whose
    /// changed files moon reads as affecting none, and one that changes no
    /// file.
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the sandbox executor is built on macOS alone"
    )]
    fn a_held_run_that_runs_nothing_is_never_fetched_for() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-run-nothing");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = held_run(
                RunRequest {
                    since: Some(Rev::new("base")),
                    ..moon_run(&host, "p1")
                },
                Network::Localhost,
            );
            let repo = crate::scratch_repo::ScratchRepo::at(&request.place.path);
            let base = repo.commit(&[], &[("README", "r\n")]);
            let head = repo.commit(&[&base], &[("README", "r\n"), ("docs/note", "n\n")]);
            repo.set_ref("refs/tags/base", &base);
            repo.set_ref("refs/tags/head", &head);
            let asked = asked_by(&fake, || {
                started_sandboxed(&checks, &fake, &request);
            });
            let mut want = TOOLCHAIN_AND_VERSION.to_vec();
            want.extend([
                "moon query tasks",
                "moon query tasks --affected --downstream deep",
            ]);
            assert_eq!(asked[..want.len().min(asked.len())], want, "{asked:?}");
            assert!(!asked.iter().any(|a| a.starts_with("cargo")), "{asked:?}");
            assert!(!asked.iter().any(|a| a == "moon setup"), "{asked:?}");
            let argv = checks.runs().request("p1").unwrap().argv;
            assert_eq!(argv.last().map(String::as_str), Some("/usr/bin/true"));

            let request = held_run(
                RunRequest {
                    since: Some(Rev::new("head")),
                    ..moon_run(&host, "p2")
                },
                Network::Localhost,
            );
            let repo = crate::scratch_repo::ScratchRepo::at(&request.place.path);
            let head = repo.commit(&[], &[("README", "r\n")]);
            repo.set_ref("refs/tags/head", &head);
            let asked = asked_by(&fake, || {
                started_sandboxed(&checks, &fake, &request);
            });
            assert!(!asked.iter().any(|a| a.starts_with("cargo")), "{asked:?}");
            assert!(!asked.iter().any(|a| a == "moon setup"), "{asked:?}");
        })
    }

    /// The fetch asks cargo from the caches alone first, and with the
    /// network only where that call did not pass: with every package in
    /// the caches its one call passes; with one they lack, the second call
    /// fetches it and its words are the step's. Each call holds the lock
    /// and names no platform.
    #[test]
    fn a_fetch_reaches_the_network_only_for_what_the_caches_lack() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-caches");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = moon_run(&host, "p1");
            locked(&request.place.path);
            let (calls, step) = held_fetch(&checks, &fake, &request, vec![(0, "")]);
            assert_eq!(calls, ["cargo fetch --locked --offline"]);
            assert_eq!(step, passed(FETCH, String::new()));

            let (calls, step) = held_fetch(
                &checks,
                &fake,
                &request,
                vec![
                    (101, "error: no matching package named `winreg` found"),
                    (0, "Downloaded winreg v0.56.0"),
                ],
            );
            assert_eq!(
                calls,
                ["cargo fetch --locked --offline", "cargo fetch --locked"]
            );
            for call in &calls {
                let args: Vec<&str> = call.split(' ').collect();
                assert!(args.contains(&"--locked"), "{call}");
                assert!(!args.contains(&"--target"), "{call}");
            }
            assert_eq!(step, passed(FETCH, "Downloaded winreg v0.56.0".into()));
        })
    }

    /// A lock its manifests outgrew fails the fetch with cargo's words,
    /// both calls refusing to write it, and cargo is asked nothing more.
    #[test]
    fn a_lock_its_manifests_outgrew_fails_the_fetch() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-outgrown-lock");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = moon_run(&host, "p1");
            locked(&request.place.path);
            let refused = "error: cannot update the lock file Cargo.lock \
                because --locked was passed to prevent this";
            let (calls, step) = held_fetch(
                &checks,
                &fake,
                &request,
                vec![(101, refused), (101, refused)],
            );
            assert_eq!(
                calls,
                ["cargo fetch --locked --offline", "cargo fetch --locked"]
            );
            assert_eq!(step, failed(FETCH, "exited 101", refused));
            assert_eq!(step.words, format!("exited 101: {refused}"));
        })
    }

    /// The fetch runs with the environment a run starts from, the host's
    /// caches' variables among them, and is not told it is offline, which
    /// only the run's own command is.
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the sandbox executor is built on macOS alone"
    )]
    fn the_fetch_gets_a_runs_environment_and_no_offline_word() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-environment");
            let home = host.dir("cargo-home");
            let cargo_home = home.to_string_lossy().into_owned();
            let caches = vec![HostCache {
                dir: home.clone(),
                socket: None,
                env: [("CARGO_HOME".to_string(), cargo_home.clone())].into(),
            }];
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, caches, fake.clone());
            let envs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen = envs.clone();
            let mut answer = cargo_answers(
                Default::default(),
                vec![
                    (101, "error: no matching package named `winreg` found"),
                    (0, "Downloaded winreg v0.56.0"),
                ],
            );
            fake.running(move |c, input| {
                if said(c).starts_with("cargo") {
                    let env: BTreeMap<String, Option<String>> = c
                        .get_envs()
                        .map(|(k, v)| {
                            (
                                k.to_string_lossy().into_owned(),
                                v.map(|v| v.to_string_lossy().into_owned()),
                            )
                        })
                        .collect();
                    seen.lock().unwrap().push(env);
                }
                answer(c, input)
            });
            let request = held_run(moon_run(&host, "p1"), Network::Localhost);
            let run = started_sandboxed(&checks, &fake, &request);
            let envs = envs.lock().unwrap().clone();
            assert_eq!(envs.len(), 2, "{envs:?}");
            for env in &envs {
                assert_eq!(
                    env.get("CARGO_HOME"),
                    Some(&Some(cargo_home.clone())),
                    "{env:?}"
                );
                assert!(
                    !matches!(env.get("PROTO_OFFLINE"), Some(Some(_))),
                    "{env:?}"
                );
            }
            let env = checks.runs().request(&run.0).unwrap().env;
            assert_eq!(env.get("PROTO_OFFLINE").map(String::as_str), Some("1"));
        })
    }

    /// A session's or a preview's command runs in place of the runner's
    /// checks, in a working copy equipped through the setup by the runner
    /// its branch's policy names, and moon is asked nothing of its checks.
    #[test]
    fn a_run_with_a_command_is_equipped_by_its_branchs_runner() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "equip-command");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let command = "echo command";
            let request = RunRequest {
                command: Some(command.into()),
                ..moon_run(&host, "p1")
            };
            let mut handle = None;
            let asked = asked_by(&fake, || handle = Some(started(&checks, &request)));
            let mut want = TOOLCHAIN_AND_VERSION.to_vec();
            want.push("moon setup");
            assert_eq!(asked, want);
            let run = checks.runs().request(&handle.unwrap().0).unwrap();
            assert_eq!(run.argv[run.argv.len() - 3..], ["/bin/sh", "-c", command]);
            assert_eq!(run.meta["targets"], serde_json::json!([command]));
            assert_eq!(run.meta["runner"], "command");
        })
    }

    /// A session's command in a worktree its branch's policy holds from
    /// the network, holding a lock beside its manifest, is fetched for
    /// after `moon setup` and before the command runs.
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the sandbox executor is built on macOS alone"
    )]
    fn a_held_command_is_fetched_for_first() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-held-command");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let command = "cargo clippy";
            let request = held_run(
                RunRequest {
                    command: Some(command.into()),
                    ..moon_run(&host, "p1")
                },
                Network::Denied,
            );
            let mut handle = None;
            let asked = asked_by(&fake, || {
                handle = Some(started_sandboxed(&checks, &fake, &request))
            });
            let mut want = TOOLCHAIN_AND_VERSION.to_vec();
            want.extend(["moon setup", "cargo fetch --locked --offline"]);
            assert_eq!(asked[..want.len().min(asked.len())], want, "{asked:?}");
            assert!(
                !asked[want.len()..].iter().any(|a| a.starts_with("cargo")),
                "{asked:?}"
            );
            let run = checks.runs().request(&handle.unwrap().0).unwrap();
            assert_eq!(run.argv[run.argv.len() - 3..], ["/bin/sh", "-c", command]);
        })
    }

    /// Under the command runner, a held run's steps are its toolchain and
    /// then the fetch, before its command runs.
    #[test]
    #[cfg_attr(
        not(target_os = "macos"),
        ignore = "the sandbox executor is built on macOS alone"
    )]
    fn a_held_run_under_the_command_runner_fetches_after_the_toolchain() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-command-runner");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let mut tests = command_tests("cargo test");
            tests.extend(equipped_by("command", true));
            let request = held_run(placed(&host, "p1", tests), Network::Localhost);
            let asked = asked_by(&fake, || {
                started_sandboxed(&checks, &fake, &request);
            });
            let want = ["devenv print-dev-env", "cargo fetch --locked --offline"];
            assert_eq!(asked[..want.len().min(asked.len())], want, "{asked:?}");
            assert!(
                !asked[want.len()..].iter().any(|a| a.starts_with("cargo")),
                "{asked:?}"
            );
        })
    }

    /// No cargo is run in equipping a run that may reach the network, its
    /// policy saying so or naming no network, though its checkout holds a
    /// lock beside its manifest; nor a held working copy whose top holds a
    /// manifest and no lock.
    #[test]
    fn a_run_that_may_reach_the_network_fetches_nothing() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "fetch-nothing");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            for (name, network) in [("p1", Some(Network::Allowed)), ("p2", None)] {
                let mut request = moon_run(&host, name);
                locked(&request.place.path);
                request.limits.network = network;
                let asked = asked_by(&fake, || {
                    started(&checks, &request);
                });
                let mut want = through_setup();
                want.push("env -0");
                assert_eq!(asked, want, "{network:?}");
            }
            let request = moon_run(&host, "p3");
            locked(&request.place.path);
            std::fs::remove_file(request.place.path.join("Cargo.lock")).unwrap();
            let mut equipped = None;
            let asked = asked_by(&fake, || {
                equipped = Some(
                    checks
                        .equip(&Equip {
                            working_copy: request.place.path.clone(),
                            tests: request.tests.clone(),
                            through: Through::Running,
                            network: Some(Network::Localhost),
                        })
                        .unwrap(),
                );
            });
            assert!(!asked.iter().any(|a| a.starts_with("cargo")), "{asked:?}");
            let steps: Vec<_> = equipped
                .unwrap()
                .steps
                .into_iter()
                .map(|s| s.step)
                .collect();
            assert_eq!(steps.last().map(String::as_str), Some("moon setup"));
        })
    }

    /// A submitter's worktree, read for the checks moon keeps out of CI, is
    /// equipped up to the version check and never set up.
    #[test]
    fn the_submitters_read_is_never_set_up() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "equip-submitters-read");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = moon_run(&host, "p1");
            let mut kept = None;
            let asked = asked_by(&fake, || {
                kept = Some(
                    checks
                        .kept_out(&request.place.path, &request.tests, &["app:test".into()])
                        .unwrap(),
                );
            });
            assert!(kept.unwrap().is_empty());
            let mut want = TOOLCHAIN_AND_VERSION.to_vec();
            want.push("moon query tasks");
            assert_eq!(asked, want);
        })
    }

    /// A run is refused by its tree's own list once its checkout is equipped
    /// for reading, before anything is planned, set up or started: an entry
    /// no task gives, and moon refusing to list, in its words. A list that
    /// passes is read once for the check and the plan. A tree whose own
    /// `[tests]` differ is listed under them first. The other three
    /// questions answer the same, and one command is asked for no list.
    #[test]
    fn a_refused_list_starts_no_task() {
        crate::in_kit(|kit, _| {
            use std::os::unix::process::ExitStatusExt as _;
            let host = Host::new(kit.state(), "settings-list");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            // moon lists its tasks, or refuses to where `refuses` is set.
            let refuses = std::sync::Arc::new(std::sync::Mutex::new(false));
            let (mut answer, refuse) = (moon_answers(asked.clone()), refuses.clone());
            fake.running(move |c, input| {
                let mut out = answer(c, input)?;
                if said(c) == "moon query tasks" && *refuse.lock().unwrap() {
                    out.status = std::process::ExitStatus::from_raw(1 << 8);
                    out.stderr = b"app/moon.yml: unknown field\n".to_vec();
                }
                Ok(out)
            });
            // What was asked of the host since the last look, git's own
            // calls for a reading's checkout left out.
            let asks = || {
                let mut asked = asked.lock().unwrap();
                asked.retain(|a| !a.starts_with("git"));
                std::mem::take(&mut *asked)
            };
            let start = |name: &str, entries: &[&str], own: Option<Settings>| {
                let mut request = moon_run(&host, name);
                request.listing = Some(Listing {
                    entries: entries.iter().map(|e| e.to_string()).collect(),
                    tests: own.unwrap_or_else(|| request.tests.clone()),
                });
                let part = checks
                    .hold(
                        RunKind::Queue,
                        "main",
                        &sluice_seams::DeclaredCost::EVEN_SHARE,
                    )
                    .unwrap()
                    .expect("a part of the room");
                let started = checks.start(&request, part).map_err(|e| {
                    sluice_seams::settings_refused(&e)
                        .unwrap_or_else(|| panic!("{e:#}"))
                        .clone()
                });
                (started, checks.runs().dir(name).join("request.json"))
            };
            use sluice_seams::SettingsRefused::{Missing, Refused};
            let mut listed_once = TOOLCHAIN_AND_VERSION.to_vec();
            listed_once.push("moon query tasks");

            let (run, made) = start("missing", &["app:test", "#nope", "app:gone"], None);
            assert_eq!(
                run.unwrap_err(),
                Missing(vec!["#nope".into(), "app:gone".into()])
            );
            assert!(!made.exists(), "a refused list starts nothing");
            assert_eq!(asks(), listed_once);

            *refuses.lock().unwrap() = true;
            let words = "app/moon.yml: unknown field";
            let (run, made) = start("refused", &["app:test"], None);
            assert_eq!(run.unwrap_err(), Refused(words.into()));
            assert!(!made.exists());
            assert_eq!(asks(), listed_once);
            *refuses.lock().unwrap() = false;

            // It passes: one list for the check and the plan.
            let (run, made) = start("passes", &["app:test"], None);
            run.unwrap();
            assert!(made.exists());
            let once = asks();
            assert_eq!(
                once.iter().filter(|a| *a == "moon query tasks").count(),
                1,
                "{once:?}"
            );

            // The tree's own `[tests]`, with no toolchain, are entered first;
            // a runner sluice does not know is refused, asking nothing.
            let own = || Some(equipped_by("moon", false));
            let (run, made) = start("own", &["app:gone"], own());
            assert_eq!(run.unwrap_err(), Missing(vec!["app:gone".into()]));
            assert!(!made.exists());
            assert_eq!(asks(), listed_once[1..]);
            start("own-passes", &["app:test"], own()).0.unwrap();
            let both = asks();
            assert_eq!(both[..3], listed_once[1..]);
            assert_eq!(both[3..7], listed_once[..]);
            let (run, _) = start("unknown", &[], Some(equipped_by("make", false)));
            assert!(matches!(run.unwrap_err(), Refused(w) if w.contains("\"make\"")));
            assert_eq!(asks(), [""; 0]);

            // In a scratch checkout, a worktree, and with a reading.
            let listing = |runner: &str| Listing {
                entries: vec!["app:gone".into()],
                tests: equipped_by(runner, false),
            };
            let gone = Listed::Given {
                missing: vec!["app:gone".into()],
            };
            let at = Rev::new("head");
            let worktree = moon_run(&host, "worktree").place.path;
            assert_eq!(checks.listed(&at, &listing("moon")).unwrap(), gone);
            assert_eq!(checks.listed_in(&worktree, &listing("moon")).unwrap(), gone);
            asks();
            let reading = |branch: &str, tree: &str| {
                checks.reads(&Reading {
                    required: vec!["app:test".into()],
                    tests: equipped_by(branch, false),
                    pairs: vec![(Rev::new("base"), at.clone())],
                    listing: Some(listing(tree)),
                })
            };
            for branch in ["moon", "command"] {
                let e = reading(branch, "moon").unwrap_err();
                assert_eq!(
                    sluice_seams::settings_refused(&e),
                    Some(&Missing(vec!["app:gone".into()]))
                );
                let asked = asks();
                assert_eq!(asked.last().unwrap(), "moon query tasks", "{asked:?}");
            }

            let command = listing("command");
            assert_eq!(checks.listed(&at, &command).unwrap(), Listed::NotAsked);
            let in_it = checks.listed_in(&worktree, &command).unwrap();
            assert_eq!(in_it, Listed::NotAsked);
            reading("command", "command").unwrap();
            assert_eq!(asks(), [""; 0]);
        })
    }

    /// An equip keeps nothing once it answers: the scratch directory its
    /// toolchain ran in, among the check seam's runs, is gone, and nothing
    /// of its own is left there.
    #[test]
    fn equip_keeps_nothing() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "equip-keeps-nothing");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let request = moon_run(&host, "p1");
            let tmp = std::sync::Arc::new(std::sync::Mutex::new(None));
            let seen = tmp.clone();
            let mut answer = moon_answers(Default::default());
            fake.running(move |c, input| {
                if said(c).starts_with("devenv") {
                    *seen.lock().unwrap() = c
                        .get_envs()
                        .find(|(k, _)| *k == "SLUICE_TMP")
                        .and_then(|(_, v)| v.map(PathBuf::from));
                }
                answer(c, input)
            });
            let equipped = checks
                .equip(&Equip {
                    working_copy: request.place.path.clone(),
                    tests: request.tests.clone(),
                    through: Through::Running,
                    network: None,
                })
                .unwrap();
            assert!(equipped.steps.iter().all(|s| s.passed), "{equipped:?}");
            let tmp = tmp
                .lock()
                .unwrap()
                .clone()
                .expect("the toolchain's SLUICE_TMP");
            let runs = checks.runs().dir("x").parent().unwrap().to_path_buf();
            assert!(tmp.starts_with(&runs), "{}", tmp.display());
            assert!(!tmp.exists(), "{} is left", tmp.display());
            let left: Vec<_> = std::fs::read_dir(&runs)
                .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name()).collect())
                .unwrap_or_default();
            assert!(left.is_empty(), "{left:?}");
        })
    }

    /// Two equips at once in one process, as `sluice host` runs them, each
    /// have a scratch directory of their own: each one's toolchain runs
    /// while the other's does, in a directory the other neither names nor
    /// removes, both pass, and neither leaves anything.
    #[test]
    fn two_equips_at_once_in_one_process_each_have_their_own_scratch() {
        use std::sync::{Arc, Condvar, Mutex};
        use weir_resident::children::{Call, Ended, Halt, Run};
        /// Answers as [`moon_answers`] does, but holds each toolchain until
        /// both are running, and keeps where each ran. Unlike the fake
        /// host's, its calls run side by side.
        struct Meeting {
            tmps: Mutex<Vec<PathBuf>>,
            met: Condvar,
        }
        impl Run for Meeting {
            fn output(&self, call: Call, _: &Halt) -> std::io::Result<Ended> {
                let command = call.command();
                if said(command).starts_with("devenv") {
                    let tmp = command
                        .get_envs()
                        .find(|(k, _)| *k == "SLUICE_TMP")
                        .and_then(|(_, v)| v.map(PathBuf::from))
                        .expect("the toolchain's SLUICE_TMP");
                    let mut tmps = self.tmps.lock().unwrap();
                    tmps.push(tmp.clone());
                    self.met.notify_all();
                    let (tmps, waited) = self
                        .met
                        .wait_timeout_while(tmps, std::time::Duration::from_secs(30), |t| {
                            t.len() < 2
                        })
                        .unwrap();
                    if waited.timed_out() {
                        return Err(std::io::Error::other("the other equip never ran"));
                    }
                    drop(tmps);
                    if !tmp.exists() {
                        return Err(std::io::Error::other(format!(
                            "{} was removed while its toolchain ran",
                            tmp.display()
                        )));
                    }
                }
                let out = moon_answers(Default::default())(command, call.input())?;
                Ok(Ended {
                    status: Some(out.status),
                    stopped: None,
                    stdout: out.stdout,
                    stderr: out.stderr,
                    stdout_cut: false,
                    stderr_cut: false,
                })
            }
        }
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "equip-two-at-once");
            let fake = crate::runs::fake::Host::new();
            let meeting = Arc::new(Meeting {
                tmps: Mutex::default(),
                met: Condvar::new(),
            });
            let checks = Checks::new(
                &host.dir("repo.git"),
                "sluice".into(),
                instance(Vec::new()),
                crate::programs::Programs::new(meeting.clone(), None, fake.clone()),
            )
            .with_running(host.dir("running"))
            .with_processes(fake);
            let request = moon_run(&host, "p1");
            let equip = Equip {
                working_copy: request.place.path.clone(),
                tests: request.tests.clone(),
                through: Through::Running,
                network: None,
            };
            let [first, second] = std::thread::scope(|s| {
                let both = [
                    s.spawn(|| checks.equip(&equip)),
                    s.spawn(|| checks.equip(&equip)),
                ];
                both.map(|e| e.join().expect("an equip's thread"))
            });
            for equipped in [first, second] {
                let equipped = equipped.unwrap();
                assert!(equipped.steps.iter().all(|s| s.passed), "{equipped:?}");
            }
            let tmps = meeting.tmps.lock().unwrap().clone();
            assert_eq!(tmps.len(), 2, "{tmps:?}");
            assert_ne!(tmps[0], tmps[1], "the two equips shared one scratch");
            let runs = checks.runs().dir("x").parent().unwrap().to_path_buf();
            let left: Vec<_> = std::fs::read_dir(&runs)
                .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name()).collect())
                .unwrap_or_default();
            assert!(left.is_empty(), "{left:?}");
        })
    }

    /// A run that may reach the container engine is given the caller's
    /// settings of the engine's client, so it finds the engine as the
    /// user's client does; a run that may not is given none.
    #[test]
    fn a_run_that_may_reach_the_engine_takes_the_callers_docker_settings() {
        let caller = [
            ("DOCKER_HOST", "tcp://127.0.0.1:2375"),
            ("PATH", "/usr/bin"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()));
        let env = |docker: bool| {
            let mut request = run_request(equipped_by("command", false));
            request.limits.docker = docker;
            with_run_env(caller.clone().into(), || environment(&request, 4, &[]))
        };
        assert_eq!(
            env(true).get("DOCKER_HOST").map(String::as_str),
            Some("tcp://127.0.0.1:2375")
        );
        assert!(!env(false).contains_key("DOCKER_HOST"));
    }

    /// The nix settings of a run's environment, by name: what holds the
    /// builds it asks the nix daemon for to its cores.
    fn nix_settings(env: &BTreeMap<String, String>) -> [Option<&str>; 3] {
        ["NIX_CONFIG", "DEVENV_CORES", "DEVENV_MAX_JOBS"].map(|k| env.get(k).map(String::as_str))
    }

    /// A run is given the cores of the cost its part holds: the even share,
    /// the allocation's cores divided by `[runs] max`, for checks with no
    /// declared cost, and eight cores for a release build that declares
    /// eight; a command, which holds no share, is recorded so. The nix
    /// builds it asks for take those cores: nix and devenv are each given
    /// one build at a time, with all the run's cores.
    #[test]
    fn a_run_is_given_the_cores_of_its_cost() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "cores-of-cost");
            let checks = faked(&host, Vec::new(), crate::runs::fake::Host::new());
            let run = started(&checks, &placed(&host, "p1", command_tests("true")));
            let request = checks.runs().request(&run.0).unwrap();
            assert_eq!(checks.instance().jobs(), 4);
            assert_eq!(
                request.env.get("SLUICE_JOBS").map(String::as_str),
                Some("4")
            );
            assert_eq!(
                nix_settings(&request.env),
                [Some("cores = 4\nmax-jobs = 1"), Some("4"), Some("1")]
            );
            let meta: Meta = serde_json::from_value(request.meta).unwrap();
            assert_eq!(meta.executor.processors, None);
            let release = sluice_seams::DeclaredCost {
                cores: 8,
                memory: 0,
                undeclared: false,
            };
            let part = checks
                .hold(RunKind::Queue, "main", &release)
                .unwrap()
                .expect("a part of the room");
            assert_eq!(part.cost().cores, 8);
            let built = checks
                .start(&placed(&host, "p2", command_tests("true")), part)
                .unwrap();
            let request = checks.runs().request(&built.0).unwrap();
            assert_eq!(
                request.env.get("SLUICE_JOBS").map(String::as_str),
                Some("8")
            );
            assert_eq!(
                nix_settings(&request.env),
                [Some("cores = 8\nmax-jobs = 1"), Some("8"), Some("1")]
            );
        })
    }

    /// devenv reads the cores it gives each build as one byte, so a run of
    /// more cores gives it the most one byte holds, and nix the run's own.
    #[test]
    fn devenv_is_given_no_more_cores_than_it_reads() {
        let request = run_request(equipped_by("command", false));
        let env = with_run_env(BTreeMap::new(), || environment(&request, 300, &[]));
        assert_eq!(
            nix_settings(&env),
            [Some("cores = 300\nmax-jobs = 1"), Some("255"), Some("1")]
        );
    }

    /// A cost of `cores` and `gib` GiB, declared.
    fn costing(cores: usize, gib: u64) -> sluice_seams::DeclaredCost {
        sluice_seams::DeclaredCost {
            cores,
            memory: gib << 30,
            undeclared: false,
        }
    }

    /// `part` started on a moon run of the place `name` under `host`, and
    /// the `SLUICE_JOBS` and the `--concurrency` that run is given.
    fn moon_cores(
        checks: &Checks,
        fake: &crate::runs::fake::Host,
        host: &Host,
        name: &str,
        part: Part,
    ) -> (String, String) {
        fake.running(moon_answers(Default::default()));
        let run = checks.start(&moon_run(host, name), part).unwrap();
        let request = checks.runs().request(&run.0).unwrap();
        let concurrency = request
            .argv
            .windows(2)
            .find(|w| w[0] == "--concurrency")
            .map(|w| w[1].clone())
            .unwrap_or_else(|| panic!("no --concurrency in {:?}", request.argv));
        (request.env["SLUICE_JOBS"].clone(), concurrency)
    }

    /// run-bound's "A release build": a run whose largest declared cost is
    /// eight cores is given eight cores, from the part the host's room
    /// holds for it to the run moon starts: `SLUICE_JOBS=8` and
    /// `--concurrency 8`.
    #[test]
    fn a_release_build_runs_moon_on_eight_cores() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "release-eight");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            let part = checks
                .hold(RunKind::Queue, "main", &costing(8, 0))
                .unwrap()
                .expect("a part of the room");
            assert_eq!(part.cost().cores, 8);
            assert_eq!(
                moon_cores(&checks, &fake, &host, "p1", part),
                ("8".into(), "8".into())
            );
        })
    }

    /// run-bound's "A release build on a small host": on an allocation of
    /// eight cores and 16 GiB, a run costing twelve cores and 12 GiB waits
    /// while another run holds a core, then counts as eight cores and 12
    /// GiB, starts, and is given eight cores: `SLUICE_JOBS=8` and moon's
    /// `--concurrency 8`.
    #[test]
    fn a_release_build_on_a_small_host_takes_the_whole_allocation() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "release-small");
            let fake = crate::runs::fake::Host::new();
            let checks = faked(&host, Vec::new(), fake.clone());
            assert_eq!(
                (checks.instance().processors, checks.instance().memory),
                (8, 16 << 30)
            );
            let release = costing(12, 12);
            let other = checks
                .hold(RunKind::Queue, "main", &costing(1, 0))
                .unwrap()
                .expect("a part of the room");
            assert!(
                checks
                    .hold(RunKind::Queue, "main", &release)
                    .unwrap()
                    .is_none(),
                "the release build waits while another run holds a core"
            );
            drop(other);
            let part = checks
                .hold(RunKind::Queue, "main", &release)
                .unwrap()
                .expect("the release build starts once no run holds a core");
            assert_eq!(
                part.cost(),
                sluice_seams::Cost {
                    cores: 8,
                    memory: 12 << 30
                }
            );
            assert_eq!(
                moon_cores(&checks, &fake, &host, "p1", part),
                ("8".into(), "8".into())
            );
        })
    }

    /// On the run's own machine a policy naming the sandbox, its network
    /// held to the host as sluice's own policy holds it, runs its checks and
    /// their release with no sandbox around them, writes no sandbox profile,
    /// and tells the run's command nothing of being offline; the run is
    /// recorded as every open run is, not confined, holding no network,
    /// under the grant `open:1`. The lead's question reads the run as one
    /// this process takes, and a memory limit the runner cannot hold as unmet
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`).
    #[test]
    fn a_run_on_its_own_machine_runs_under_the_open_executor() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "own-machine");
            let fake = crate::runs::fake::Host::new();
            let checks = Checks::new(
                &host.dir("repo.git"),
                "sluice".into(),
                Instance {
                    machine: Machine::RunsOwn,
                    ..instance(Vec::new())
                },
                fake.programs(),
            )
            .with_running(host.dir("running"))
            .with_processes(fake);
            let mut tests = command_tests("true");
            tests.insert("release".into(), Setting::Text("scripts/down".into()));
            let mut request = placed(&host, "p1", tests);
            request.limits = sandbox(Some(Network::Localhost), false);
            assert_eq!(checks.unmet(&request.limits).unwrap(), None);
            let run = started(&checks, &request);
            let started = checks.runs().request(&run.0).unwrap();
            let sandboxed = |argv: &[String]| argv.iter().any(|a| a.contains("sandbox-exec"));
            assert!(!sandboxed(&started.argv), "{:?}", started.argv);
            let release = started.release.expect("the policy names a release");
            assert!(!sandboxed(&release), "{release:?}");
            assert!(!checks.runs().dir(&run.0).join("sandbox.sb").exists());
            assert_eq!(started.env.get("PROTO_OFFLINE"), None, "{:?}", started.env);
            let meta: Meta = serde_json::from_value(started.meta).unwrap();
            assert_eq!(meta.executor.kind, "open");
            assert!(!meta.executor.confined);
            assert_eq!(meta.executor.network, None);
            assert_eq!(meta.executor.grant.as_deref(), Some("open:1"));
            let memory = Limits {
                memory: Some(1 << 30),
                ..sandbox(Some(Network::Localhost), false)
            };
            let unmet = checks
                .unmet(&memory)
                .unwrap()
                .expect("a memory limit it cannot hold");
            assert!(unmet.contains("memory"), "{unmet}");
        })
    }

    /// A profile bound with no room, as in any process but `sluice host`,
    /// holds no part of the host's bound for a queue's run or a session's.
    #[test]
    fn a_profile_bound_with_no_room_holds_no_part() {
        crate::in_kit(|_kit, programs| {
            let checks = Checks::new(
                Path::new("/r.git"),
                PathBuf::from("sluice"),
                instance(Vec::new()),
                programs.clone(),
            );
            for kind in [RunKind::Queue, RunKind::Session] {
                let even = sluice_seams::DeclaredCost::EVEN_SHARE;
                let e = format!("{:#}", checks.hold(kind, "main", &even).unwrap_err());
                assert_eq!(
                    e, "a run's part of the host's bound is held only in sluice's host process",
                    "{kind:?}"
                );
            }
        })
    }

    /// An engine named by its host, not by an address, is opened on its
    /// port alone, to any host, with the resolver's socket that finds it;
    /// one at an address needs no resolver.
    #[test]
    fn an_engine_named_by_its_host_is_opened_on_its_port_with_the_resolver() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "engine-named");
            let place = host.place("a");
            let profile = |engine: &str| {
                let engines = vec![Endpoint::Tcp {
                    host: engine.into(),
                    port: 2376,
                    tls: None,
                }];
                let reach = sandbox_reach(
                    &place,
                    &sandbox(Some(Network::Denied), true),
                    &[],
                    &[],
                    None,
                    &[],
                    engines,
                    None,
                );
                seatbelt(&reach, false)
            };
            let resolver = "/private/var/run/mDNSResponder";
            let named = profile("build-engine");
            assert!(
                named.contains("(allow network-outbound (remote tcp \"*:2376\"))"),
                "{named}"
            );
            assert!(named.contains(resolver), "{named}");
            let local = profile("127.0.0.1");
            assert!(
                local.contains("(allow network-outbound (remote tcp \"localhost:2376\"))"),
                "{local}"
            );
            assert!(!local.contains(resolver), "{local}");
        })
    }

    /// The limits of a run that may reach the container engine.
    fn docker() -> Limits {
        Limits {
            docker: true,
            ..Limits::default()
        }
    }

    /// The check profile of `host`'s repository, looking for the container
    /// engine at `sockets` and reaching it through `engines`, the fake.
    fn engine_faked(
        host: &Host,
        sockets: Vec<PathBuf>,
        engines: &engine::fake::Engines,
        programs: crate::programs::Programs,
    ) -> Checks {
        Checks::new(
            &host.dir("repo.git"),
            "sluice".into(),
            instance(Vec::new()),
            programs,
        )
        .with_engine_sockets(sockets)
        .with_engine_transport(Box::new(engines.clone()))
    }

    /// An engine that answers `200` to `GET /_ping` at a socket the run
    /// would reach meets a run that asks for one; a path with no socket
    /// beside it is passed over, unasked.
    #[test]
    fn an_engine_that_answers_meets_a_run_that_asks_for_one() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let host = Host::new(kit.state(), "engine-answers");
            let dir = host.dir("engine");
            let socket = engine::fake::socket_at(dir.join("e.sock"));
            let engines = engine::fake::Engines::default();
            engines.serve(Endpoint::Unix(socket.clone()));
            let checks = engine_faked(
                &host,
                vec![dir.join("none.sock"), socket.clone()],
                &engines,
                programs.clone(),
            );
            assert_eq!(checks.unmet(&docker()).unwrap(), None);
            assert_eq!(engines.asked(), [format!("{} ping", socket.display())]);
        })
    }

    /// A limit the executor cannot hold leaves a run unmet in the words its
    /// start refuses it with, the open executor's and the macOS sandbox's,
    /// before any socket is looked at, though an engine answers there;
    /// limits the executor holds are met.
    #[test]
    fn a_limit_the_executor_cannot_hold_leaves_a_run_unmet_before_any_socket() {
        crate::in_kit(|kit, programs| {
            use sluice_seams::Tests as _;
            let host = Host::new(kit.state(), "limits-unmet");
            let socket = engine::fake::socket_at(host.dir("engine").join("e.sock"));
            let engines = engine::fake::Engines::default();
            engines.serve(Endpoint::Unix(socket.clone()));
            let c = engine_faked(&host, vec![socket], &engines, programs.clone());
            let gig = Some(1 << 30);
            let open = Limits {
                memory: gig,
                ..docker()
            };
            assert_eq!(
                c.unmet(&open).unwrap().as_deref(),
                Some("[executor] memory = 1073741824 bytes: the open executor cannot hold a memory limit")
            );
            let offline = Limits {
                network: Some(Network::Denied),
                ..docker()
            };
            assert_eq!(
                c.unmet(&offline).unwrap().as_deref(),
                Some("[executor] network = Denied: the open executor cannot hold a run's network")
            );
            if cfg!(target_os = "macos") {
                assert_eq!(
                    c.unmet(&Limits {
                        memory: gig,
                        ..sandbox(None, true)
                    })
                    .unwrap()
                    .as_deref(),
                    Some(
                        "[executor] memory = 1073741824 bytes: the sandbox executor on macOS cannot \
                         hold a memory limit"
                    )
                );
                assert_eq!(
                    c.unmet(&sandbox(Some(Network::Denied), false)).unwrap(),
                    None
                );
            }
            assert!(engines.asked().is_empty(), "{:?}", engines.asked());
        })
    }

    /// A socket whose engine answers anything but `200`, one nothing
    /// listens on, and none at all each leave a run that asks for an engine
    /// unmet, saying where the look found none and what it found there,
    /// each endpoint in turn; the socket nothing listens on stays.
    #[test]
    fn a_host_whose_engine_does_not_answer_does_not_meet_it() {
        crate::in_kit(|kit, _| {
            let host = Host::new(kit.state(), "engine-unanswered");
            let dir = host.dir("engine");
            let engines = engine::fake::Engines::default();
            let failing = engine::fake::socket_at(dir.join("f.sock"));
            engines
                .serve(Endpoint::Unix(failing.clone()))
                .failing_ping("answered HTTP/1.0 500 Internal Server Error");
            let closed = engine::fake::socket_at(dir.join("c.sock"));
            let none = dir.join("n.sock");
            let unmet = |sockets: &[&PathBuf]| {
                let endpoints: Vec<_> = sockets
                    .iter()
                    .map(|s| Endpoint::Unix(s.to_path_buf()))
                    .collect();
                engine_unmet_over(&engines, &endpoints)
            };
            assert_eq!(
                unmet(&[&failing, &closed]),
                Some(format!(
                    "no container engine answers: {} answered HTTP/1.0 500 Internal Server Error; \
                     {} refused the connection",
                    failing.display(),
                    closed.display()
                ))
            );
            assert!(closed.exists(), "the socket nothing listens on stays");
            assert_eq!(
                unmet(&[&none]),
                Some(format!(
                    "no container engine answers: no socket at {}",
                    none.display()
                ))
            );
        })
    }

    /// An engine answering `200` at a TCP address meets a run that asks for
    /// one, with no file looked for; an address nothing listens on, and one
    /// answering `500`, leave it unmet, naming the address and what it did.
    #[test]
    fn an_engine_at_a_tcp_address_is_looked_for_there() {
        let at = |port| Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port,
            tls: None,
        };
        let engines = engine::fake::Engines::default();
        engines.serve(at(2375));
        engines
            .serve(at(2377))
            .failing_ping("answered 500 Internal Server Error");
        assert_eq!(engine_unmet_over(&engines, &[at(2375)]), None);
        assert_eq!(
            engine_unmet_over(&engines, &[at(2376)]).as_deref(),
            Some("no container engine answers: tcp://127.0.0.1:2376 refused the connection")
        );
        assert_eq!(
            engine_unmet_over(&engines, &[at(2377)]).as_deref(),
            Some("no container engine answers: tcp://127.0.0.1:2377 answered 500 Internal Server Error")
        );
    }

    /// An engine's answer to `GET /_ping` is read by its status, `200`
    /// alone answering; any other is told by what it said, over a unix
    /// socket its status line, at a TCP address its status; a connection
    /// closed before a status line is told so.
    #[test]
    fn a_ping_is_answered_by_its_status() {
        use ureq::http::StatusCode;
        assert_eq!(ping_said("HTTP/1.0 200 OK\r\n"), Ok(()));
        assert_eq!(
            ping_said("HTTP/1.0 500 Internal Server Error\r\n"),
            Err("answered HTTP/1.0 500 Internal Server Error".into())
        );
        assert_eq!(
            ping_said(""),
            Err("closed the connection unanswered".into())
        );
        assert_eq!(ping_said("OK\r\n"), Err("answered \"OK\"".into()));
        assert_eq!(ping_status(StatusCode::OK), Ok(()));
        assert_eq!(
            ping_status(StatusCode::INTERNAL_SERVER_ERROR),
            Err("answered 500 Internal Server Error".into())
        );
    }

    /// A connection that fails is told in words, a unix socket's and a TCP
    /// address's alike: refused, refused this user, no connection taken or
    /// no answer within its wait, a host that does not resolve, and a TLS
    /// failure in TLS's own words.
    #[test]
    fn a_failed_connection_is_told_in_words() {
        use std::io::{Error, ErrorKind};
        assert_eq!(
            io_words(&Error::from(ErrorKind::ConnectionRefused), "2s"),
            "refused the connection"
        );
        assert_eq!(
            io_words(&Error::from(ErrorKind::PermissionDenied), "2s"),
            "refused this user"
        );
        for kind in [ErrorKind::WouldBlock, ErrorKind::TimedOut] {
            assert_eq!(
                io_words(&Error::from(kind), "4s"),
                "gave no answer within 4s"
            );
        }
        for refused in [
            ureq::Error::Io(Error::from(ErrorKind::ConnectionRefused)),
            ureq::Error::ConnectionFailed,
        ] {
            assert_eq!(tcp_words(refused, "6s"), "refused the connection");
        }
        assert_eq!(
            tcp_words(ureq::Error::Timeout(ureq::Timeout::Connect), "6s"),
            "took no connection within 2s"
        );
        assert_eq!(
            tcp_words(ureq::Error::Timeout(ureq::Timeout::Global), "6s"),
            "gave no answer within 6s"
        );
        assert_eq!(
            tcp_words(ureq::Error::HostNotFound, "6s"),
            "names no host that resolves"
        );
        let tls = Error::other("invalid peer certificate: UnknownIssuer");
        assert_eq!(
            tcp_words(ureq::Error::Io(tls), "6s"),
            "invalid peer certificate: UnknownIssuer"
        );
    }

    /// The engine's client speaks TLS with the certificate and key
    /// `DOCKER_CERT_PATH` holds, where it holds both, and verifies the
    /// engine against its `ca.pem` alone, so an engine another CA signed is
    /// not trusted; under `DOCKER_TLS` without `DOCKER_TLS_VERIFY` it
    /// verifies nothing, and a verify with no `ca.pem` is refused, naming
    /// the file.
    #[test]
    fn the_engines_tls_is_the_clients_certificate_verified_by_its_ca() {
        crate::in_kit(|kit, _| {
            use ureq::tls::RootCerts;
            let host = Host::new(kit.state(), "engine-tls");
            let certs = host.dir("certs");
            let made = |name: &str| {
                let made = rcgen::generate_simple_self_signed(vec![name.to_string()]).unwrap();
                (made.cert, made.signing_key)
            };
            let (ca, _) = made("ca");
            let (client, key) = made("client");
            std::fs::write(certs.join("ca.pem"), ca.pem()).unwrap();
            std::fs::write(certs.join("cert.pem"), client.pem()).unwrap();
            std::fs::write(certs.join("key.pem"), key.serialize_pem()).unwrap();
            let config = |verify, certs: &Path| {
                engine_tls_config(&EngineTls {
                    verify,
                    certs: certs.to_path_buf(),
                })
            };
            let ders = |certs: &[ureq::tls::Certificate<'static>]| -> Vec<Vec<u8>> {
                certs.iter().map(|c| c.der().to_vec()).collect()
            };

            let verified = config(true, &certs).unwrap();
            let presented = verified.client_cert().expect("the client's certificate");
            assert_eq!(ders(presented.certs()), [client.der().to_vec()]);
            match verified.root_certs() {
                RootCerts::Specific(roots) => assert_eq!(ders(roots), [ca.der().to_vec()]),
                other => panic!("{other:?}"),
            }
            assert!(!verified.disable_verification());

            let unverified = config(false, &certs).unwrap();
            assert!(unverified.disable_verification());
            assert!(unverified.client_cert().is_some());

            let bare = host.dir("bare");
            std::fs::copy(certs.join("ca.pem"), bare.join("ca.pem")).unwrap();
            assert!(config(true, &bare).unwrap().client_cert().is_none());

            let none = host.dir("none");
            let refused = config(true, &none).map(|_| ()).unwrap_err();
            assert!(
                refused.starts_with(&format!(
                    "could not read {}: ",
                    none.join("ca.pem").display()
                )),
                "{refused}"
            );
        })
    }
}
