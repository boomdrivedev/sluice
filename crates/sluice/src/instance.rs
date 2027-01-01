//! The host's own settings, never a policy's: how many checks run on it
//! at once and how many cores each is given, and the identity it pushes
//! as on a forge (`what-is-the-hosts-is-set-in-the-hosts-own-settings`).
//!
//! `[runs] max` is the host's bound, shared by every repository on it and
//! every instance of sluice serving them: a run of any of them starts only
//! while the host's count of running checks, kept in its state
//! (`crate::host_count`), is under it
//! (`the-hosts-bound-is-one-count-that-sluice-host-keeps`). Each run is
//! given the cores sluice may use divided by the bound, so the bound's runs
//! together use what sluice may use and no more
//! (`each-run-gets-the-cores-sluice-may-use-divided-by-the-bound`).
//!
//! What sluice may use is what the host gives it, its affinity or its
//! cgroup quota on Linux; where the host gives no such limit, as a Mac
//! never does, `[runs] cores` states it, and stated nowhere it is all the
//! host's cores. With no `max`, the bound is a quarter of what sluice may
//! use, never fewer than one. Memory follows the same rule: the host's
//! cgroup memory limit where it gives one, else `[runs] memory`, a size
//! such as `"48G"`, else all the host's memory. The cores and the memory
//! sluice may use are the gate's allocation on the host.
//!
//! `$XDG_CONFIG_HOME/sluice/config.toml` (default `~/.config`):
//!
//! ```toml
//! [runs]
//! max = 2
//! cores = 12
//! memory = "48G"
//! reserved = 1
//!
//! [forge]
//! app_id = 123456
//! key = "~/.config/sluice/app.pem"
//! # or, in place of key, a command that gives the app's token:
//! # credential = ["/opt/forge/bin/token-helper", "--app", "sluice"]
//! discovery = "60s"
//!
//! [signing]
//! signer = "box"
//! key = "~/.config/sluice/signing"
//!
//! [peers]
//! lease = "5m"
//! alive = "2m"
//!
//! [deliveries]
//! expire_after = "168h"
//!
//! [daemon]
//! managed = true
//!
//! [[caches]]                       # a compile server's cache
//! dir = "~/.cache/sccache"
//! socket = "~/.cache/sccache/server.sock"
//! env = { RUSTC_WRAPPER = "sccache", SCCACHE_DIR = "/Users/me/.cache/sccache" }
//!
//! [[caches]]                       # the task runner's shared cache
//! dir = "~/.moon/cache/shared"
//! env = { MOON_CACHE_SHARED_WORKTREE_CACHE = "true" }
//!
//! [telemetry]
//! send = true
//! collector = "http://localhost:4318"
//! logs = "tail"
//! logs_tail_bytes = 4096
//!
//! [telemetry.attributes]
//! "deployment.environment" = "prod"
//!
//! [clones]
//! root = "~/.local/share/boomdrive/repositories"
//! refresh = true
//! refresh_interval = "5m"
//!
//! [conflicts]
//! early_check = true
//! early_check_interval = "5m"
//!
//! [credentials]
//! deny = ["~/.config/acme/deploy-key"]
//!
//! [[credentials.give]]
//! repository = "~/code/acme"
//! file = "~/.config/acme/registry-reads"
//! variable = "ACME_REGISTRY_FILE"
//! ```
//!
//! `reserved` keeps that many runs of the bound for submissions, which
//! session runs never take, so submissions' runs start first.
//! `[runs] systems` names the systems this host runs, of those the
//! policy names; `[signing]` the signer it signs its runs as and its SSH
//! key; `[peers]` the lease and the bound on a host's sign of life, the
//! host's and never a branch's
//! (`the-lease-and-the-sign-of-life-bound-are-the-hosts-settings`);
//! `[deliveries] expire_after` how long an outcome its rounds record is
//! owed before it expires, a week where unset; `[daemon] managed` that the
//! host's service manager keeps `sluice daemon` running for this user, so
//! no command starts a host process of its own, false where unset
//! (`the-service-manager-starts-each-resident@d0e66e466414`).
//!
//! `[[caches]]` are the host's shared caches, as its keeper declares them
//! (`shared-caches-are-the-hosts-and-change-no-outcome`): each a directory
//! outside every checkout, `dir`, with `~/` expanded; the socket of the
//! cache's server where it has one, `socket`, written the same way; and the
//! variables the cache's clients read, `env`, each taken exactly as
//! written. Every run sluice starts on the host is given them, and a
//! sandboxed run may write each `dir` and reach each `socket`. A sandboxed
//! moon run may also write where moon keeps what it shares for the run, as
//! sluice finds it to read the run's manifests, whatever `dir` says: an
//! `env` that turns moon's sharing on need not name that store as a `dir`
//! (`a-sandboxed-run-writes-only-where-its-profile-allows`). sluice names
//! no cache's tool and runs no cache's server: the keeper does, as it runs
//! the container engine.
//!
//! `[forge]` names the app and one way to its token on this host: `key`,
//! the path of its private key, or `credential`, a command that gives the
//! token, written as a list of its program and then each argument, which
//! sluice runs with no shell as git runs a credential helper
//! ([`crate::identity::CredentialCommand`]). A host with no `[forge]` that
//! an account's `host.toml` attaches to a drive pushes as the cloud's app,
//! whose token for each repository the cloud mints
//! ([`crate::profiles::github::cloud`]); one that names a `[forge]` pushes
//! as that app, attached or not.
//!
//! `[telemetry]` says whether sluice sends its telemetry, where, as what,
//! which signals and how much of a failure
//! (`sluices-telemetry-is-the-hosts-own-setting`): [`HostTelemetry`], each
//! key unset where the file leaves it out, and no table at all where the
//! file holds none. A command's own flag or variable chooses over it, for
//! that command alone (`crate::telemetry::Settings::choose`).
//!
//! `[clones] root` names the folder of the host's one clone of each
//! repository, read as flume host reads its `[host] clones`, and
//! `[clones] refresh` turns on the refresh of each clone under it, once in
//! each `refresh_interval`, and is off where unset. The early check of
//! each held worktree with work against its branch, once in each
//! `[conflicts] early_check_interval`, is on where `early_check` is unset
//! or `true`, and off only where it is `false`. Each interval is five
//! minutes where unset and a minute at least
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
//! items 1 and 5): [`Clones`], [`Instance::early_check`].
//!
//! `[credentials] deny` adds files and folders to the list of what no check
//! on the host reaches ([`crate::credentials::LIST`]), which nothing takes
//! from, one under `~/` in each of the host's [`Homes`]. Each `[[credentials.give]]` is a credential made for the checks of
//! one repository: its `file`, and the `variable` that tells the runs of
//! `repository` alone its path. A file that the list holds is refused there
//! (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
//!
//! Branch protection's hook reads only `[forge]`, how sluice reaches a
//! branch's remote, and passes over every other table and field, known
//! or not, [`Instance::guarding`]
//! (`the-protection-passes-what-it-cannot-read-said-once`). Every other
//! command reads the settings in full and refuses a field it does not know.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use sluice_core::unread::{from_toml, ordinal};

use sluice_seams::LOG_LIMIT;

use crate::telemetry::Logs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// The most checks running on the host at once, every repository's together.
    pub bound: usize,
    /// The runs of the bound kept for submissions, which session runs never take.
    pub reserved: usize,
    /// The cores sluice may use: the host's limit, its affinity or its
    /// cgroup quota, where it gives one; else `[runs] cores` where the
    /// host's settings state it; else all the host's cores.
    pub processors: usize,
    /// The memory sluice may use, in bytes: the host's cgroup limit where
    /// it gives one; else `[runs] memory` where the host's settings state
    /// it; else all the host's memory.
    pub memory: u64,
    /// The app sluice pushes as, where the host names one.
    pub forge: Option<Forge>,
    /// The signer this host signs its runs as, where it names one.
    pub signing: Option<Signing>,
    /// The lease and the sign-of-life bound.
    pub peers: Peers,
    /// The systems this host runs, by the policy's names; `None` for the
    /// one system it is.
    pub systems: Option<Vec<String>>,
    /// The host's shared caches, which every run is given.
    pub caches: Vec<HostCache>,
    /// How long an outcome this host's rounds record is owed before it
    /// expires, `[deliveries] expire_after`.
    pub expire_after: Duration,
    /// Where sluice's telemetry goes, `[telemetry]`; `None` where the file
    /// holds no table, which is not a table with nothing set.
    pub telemetry: Option<HostTelemetry>,
    /// Whether the host's service manager keeps `sluice daemon` running,
    /// `[daemon] managed`: no command then starts a host process.
    pub managed: bool,
    /// The root of the host's clones and their refresh, `[clones]`.
    pub clones: Clones,
    /// The early check's interval where `[conflicts] early_check` is on,
    /// which it is where unset or `true`; none only where it is `false`,
    /// so no caller reads the switch apart from its interval
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
    /// item 5).
    pub early_check: Option<Duration>,
    /// What the host adds to the credentials that no check reaches, and
    /// what it gives the checks of one repository, `[credentials]`.
    pub credentials: Credentials,
    /// How this host reaches AWS to start builds, `[aws]`; `None` where it
    /// starts none.
    pub aws: Option<Aws>,
    /// The machine this process runs on: [`Machine::Shared`] wherever the
    /// host's settings are read, since no setting names it, and
    /// [`Machine::RunsOwn`] only where a pool's job states it
    /// (`crate::job::bound_instance`).
    pub machine: Machine,
}

/// Whether the machine a process runs on outlives its run. A pool's runner
/// that the job service makes for the one run and discards after it holds
/// a policy's sandbox and its network limit by being the run's own machine,
/// so the run's checks and its release command run there under the open
/// executor; every other machine holds the run to the executor the policy
/// names
/// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Machine {
    /// A machine that outlives the run, a host's, a self-hosted runner's or
    /// a build fleet's warm instance.
    #[default]
    Shared,
    /// A machine made for this one run and gone after it, which
    /// `sluice job run --own-machine` states.
    RunsOwn,
}

/// The host's `[aws]` table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aws {
    /// The profile of `~/.aws/config` that the host reaches AWS as; `None`
    /// for the machine's own identity.
    pub profile: Option<String>,
}

/// The host's `[credentials]` table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credentials {
    /// Files and folders that no check reaches, beside sluice's own list.
    pub deny: Vec<Denied>,
    /// The credentials made for the checks of one repository.
    pub give: Vec<Given>,
}

/// One path of `[credentials] deny`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Denied {
    /// Where it is, `~/` expanded in the home that sluice was started with.
    pub at: PathBuf,
    /// What follows `~/` where it is given so: it is kept in each of
    /// [`Homes`].
    pub under_home: Option<PathBuf>,
}

impl From<PathBuf> for Denied {
    /// The whole path `at`.
    fn from(at: PathBuf) -> Denied {
        Denied {
            at,
            under_home: None,
        }
    }
}

impl Denied {
    /// Its paths where the homes are `homes`, the one of `at` first.
    pub(crate) fn paths(&self, homes: &Homes) -> Vec<PathBuf> {
        let under = self.under_home.iter();
        let each = under.flat_map(|under| homes.each().into_iter().map(move |h| h.join(under)));
        std::iter::once(self.at.clone()).chain(each).collect()
    }

    /// Whether, given by `~`, it holds the whole of `home` in one of `homes`.
    pub(crate) fn holds(&self, home: Option<&Path>, homes: &Homes) -> bool {
        self.under_home.is_some()
            && home.is_some_and(|h| self.paths(homes).iter().any(|at| h.starts_with(at)))
    }
}

/// One `[[credentials.give]]`: a credential made for the checks of one
/// repository, which sluice never reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    /// The repository's folder, or its common git directory.
    pub repository: PathBuf,
    pub file: PathBuf,
    /// The variable that gives a run the file's path.
    pub variable: String,
}

impl Given {
    /// Whether it is given to the repository whose common directory is
    /// `common`.
    pub fn is_for(&self, common: &Path) -> bool {
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let common = real(common);
        real(&self.repository) == common || real(&self.repository.join(".git")) == common
    }
}

/// The host's `[clones]` table: the folder of the host's one clone of
/// each repository, `<root>/<owner>/<name>/<name>.git`, and the refresh of
/// each clone under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clones {
    /// `[clones] root`, read at the home; none where unset.
    pub root: Option<PathBuf>,
    /// The refresh's interval where `[clones] refresh` is on; none where
    /// it is off. Set only where `root` is.
    pub refresh: Option<Duration>,
}

/// The interval of the refresh and of the early check where the host
/// sets none.
pub const INTERVAL: Duration = Duration::from_secs(300);

/// The least interval of the refresh and of the early check
/// (`the-refresh-and-the-early-checks-intervals-are-a-minute-at-least`).
pub const LEAST_INTERVAL: Duration = Duration::from_secs(60);

/// The host's `[telemetry]` table: each key as the file sets it, `None`
/// where it leaves it out, so sluice's default, or a command's own choice,
/// holds (`crate::telemetry::Settings::choose`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostTelemetry {
    /// Whether telemetry is sent; nothing is while unset or `false`.
    pub send: Option<bool>,
    /// The `http://` address sluice sends OTLP to, its final `/` taken off;
    /// set wherever `send` is `true`, since a table that sends and names
    /// none is refused.
    pub collector: Option<String>,
    /// The service sluice reports as; `sluice` where unset.
    pub service: Option<String>,
    /// Whether traces are sent; `true` where unset.
    pub traces: Option<bool>,
    /// Whether metrics are sent; `true` where unset.
    pub metrics: Option<bool>,
    /// How much of a failed check's output is sent; `summary` where unset.
    pub logs: Option<Logs>,
    /// At `tail`, the most of a failed check's output sent, in bytes, 1 to
    /// 65536; 8192 where unset.
    pub logs_tail_bytes: Option<usize>,
    /// More resource attributes, each a string.
    pub attributes: BTreeMap<String, String>,
}

/// One of the host's `[[caches]]`: a directory outside every checkout,
/// the socket of its server where it has one, and the variables its
/// clients read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostCache {
    pub dir: PathBuf,
    pub socket: Option<PathBuf>,
    pub env: BTreeMap<String, String>,
}

/// The host's `[signing]` table: the policy's name for this host's key,
/// and the path of its SSH private key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signing {
    pub signer: String,
    pub key: PathBuf,
}

/// The host's `[peers]` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peers {
    /// How long a branch's records stand unwritten before another
    /// instance may take it.
    pub lease: Duration,
    /// How often this host shows it is alive; a claim lapses after it
    /// passes with no sign.
    pub alive: Duration,
    /// What this host is called among the hosts of a remote; its host
    /// name when unset.
    pub name: Option<String>,
}

impl Default for Peers {
    fn default() -> Self {
        Peers {
            lease: Duration::from_secs(300),
            alive: Duration::from_secs(120),
            name: None,
        }
    }
}

/// The operating system and architecture this host is, as the toolchain
/// names them: `macos`, `linux`; `aarch64`, `x86_64`.
pub fn this_system() -> (&'static str, &'static str) {
    (std::env::consts::OS, std::env::consts::ARCH)
}

/// [`this_system`] by Nix's name for it, such as `aarch64-darwin`: the name
/// that a signed run gives its platform, which a reader outside the repository
/// knows (`every-record-a-signer-signs-is-a-kind-from-in-totos-catalogue`).
pub fn this_platform() -> String {
    let (os, arch) = this_system();
    let os = if os == "macos" { "darwin" } else { os };
    format!("{arch}-{os}")
}

/// The host's `[forge]` table: the app sluice is on the forge, how this
/// host gives sluice its token, which no repository holds, and how often a
/// branch's open pull requests are asked for while nothing on the host moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forge {
    pub app_id: u64,
    pub source: Source,
    pub discovery: Duration,
}

/// How the host gives sluice the app's token: the path of the app's
/// private key, which sluice mints tokens with, or a command that gives one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Key(PathBuf),
    Credential(Command),
}

/// A command the host names: its program, then each argument, run with no shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    pub args: Vec<String>,
}

impl std::fmt::Display for Command {
    /// The program and its arguments, space-separated.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.program.display())?;
        for a in &self.args {
            write!(f, " {a}")?;
        }
        Ok(())
    }
}

/// How often a branch's open pull requests are asked for where the host
/// sets no `[forge] discovery`.
pub const DISCOVERY: Duration = Duration::from_secs(60);

/// The least `[forge] discovery` a host may set.
pub const LEAST_DISCOVERY: Duration = Duration::from_secs(10);

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ConfigForm {
    #[serde(default)]
    runs: RunsForm,
    forge: Option<ForgeForm>,
    signing: Option<SigningForm>,
    #[serde(default)]
    peers: PeersForm,
    #[serde(default)]
    deliveries: DeliveriesForm,
    #[serde(default)]
    caches: Vec<CacheForm>,
    telemetry: Option<TelemetryForm>,
    #[serde(default)]
    daemon: DaemonForm,
    #[serde(default)]
    clones: ClonesForm,
    #[serde(default)]
    conflicts: ConflictsForm,
    #[serde(default)]
    credentials: CredentialsForm,
    aws: Option<AwsForm>,
}

/// `[aws]` as the file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AwsForm {
    profile: Option<String>,
}

/// `[credentials]` as the file writes it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct CredentialsForm {
    #[serde(default)]
    deny: Vec<String>,
    /// Each read on its own, so what is wrong with one is named by its
    /// place among them.
    #[serde(default)]
    give: Vec<toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GivenForm {
    repository: String,
    file: String,
    variable: String,
}

/// `[clones]` as the file writes it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ClonesForm {
    /// Read whole, so a value that is no string is refused in sluice's
    /// words, not serde's.
    root: Option<toml::Value>,
    refresh: Option<bool>,
    refresh_interval: Option<String>,
}

/// `[conflicts]` as the file writes it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ConflictsForm {
    early_check: Option<bool>,
    early_check_interval: Option<String>,
}

/// `[daemon]` as the file writes it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct DaemonForm {
    managed: Option<bool>,
}

/// What [`managed`] reads, every other table passed over.
#[derive(Deserialize, Default)]
struct ManagedForm {
    #[serde(default)]
    daemon: ManagedDaemonForm,
}

/// `[daemon]` as [`managed`] reads it, any other field of it passed over.
#[derive(Deserialize, Default)]
struct ManagedDaemonForm {
    managed: Option<bool>,
}

/// `[telemetry]` as the file writes it.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct TelemetryForm {
    send: Option<bool>,
    collector: Option<String>,
    service: Option<String>,
    traces: Option<bool>,
    metrics: Option<bool>,
    logs: Option<String>,
    logs_tail_bytes: Option<i64>,
    #[serde(default)]
    attributes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CacheForm {
    dir: Option<String>,
    socket: Option<String>,
    #[serde(default)]
    env: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SigningForm {
    signer: String,
    key: String,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct PeersForm {
    lease: Option<String>,
    alive: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct DeliveriesForm {
    expire_after: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ForgeForm {
    app_id: u64,
    key: Option<String>,
    /// Read whole, so a string is refused in sluice's words, not serde's.
    credential: Option<toml::Value>,
    discovery: Option<String>,
}

/// What [`Instance::guarding_from`] reads, every other table passed over.
#[derive(Deserialize, Default)]
struct GuardingForm {
    forge: Option<GuardingForgeForm>,
}

/// `[forge]` as guarding reads it, any other field of it passed over.
#[derive(Deserialize)]
struct GuardingForgeForm {
    app_id: u64,
    key: Option<String>,
    credential: Option<toml::Value>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RunsForm {
    max: Option<i64>,
    cores: Option<i64>,
    /// Read whole, so a value that is no size is refused in sluice's words.
    memory: Option<toml::Value>,
    reserved: Option<i64>,
    systems: Option<Vec<String>>,
}

impl Instance {
    /// The instance's settings from its configuration file, or the
    /// defaults where it has none: a quarter of the cores sluice may use,
    /// never fewer than one.
    pub fn read() -> Result<Instance> {
        let (given, all) = host_cores();
        Instance::from_host(config_path().as_deref(), given, all)
    }

    /// The settings on a host that gives sluice all of its `processors`
    /// cores.
    pub fn from_file(path: Option<&Path>, processors: usize) -> Result<Instance> {
        Instance::from_host(path, processors, processors)
    }

    /// The settings on a host of `all` cores that gives sluice `given` of
    /// them: fewer where its affinity or quota limits sluice. Its memory is
    /// the host's own, [`host_memory`].
    pub fn from_host(path: Option<&Path>, given: usize, all: usize) -> Result<Instance> {
        Instance::read_in(
            &settings_text(path)?,
            path,
            given,
            all,
            host_memory(),
            &Homes::here(),
        )
    }

    /// As [`Instance::read_in`], for a test whose one home is `home`.
    #[cfg(test)]
    pub(crate) fn from_text(
        text: &str,
        path: Option<&Path>,
        given: usize,
        all: usize,
        memory: HostMemory,
        home: Option<&Path>,
    ) -> Result<Instance> {
        Instance::read_in(text, path, given, all, memory, &Homes::one(home))
    }

    /// As [`Instance::from_host`], from the settings' `text`, read from
    /// `path`, on a host of `memory`, with `~/` expanded in the home that
    /// sluice was started with, of `homes`: so a test gives each, and sets
    /// no `HOME` beside the tests on other threads, and a take-up binds the
    /// text it read.
    pub(crate) fn read_in(
        text: &str,
        path: Option<&Path>,
        given: usize,
        all: usize,
        memory: HostMemory,
        homes: &Homes,
    ) -> Result<Instance> {
        let home = homes.started.as_deref();
        let form: ConfigForm = from_toml(text)
            .with_context(|| format!("reading {}", path.unwrap_or(Path::new("")).display()))?;
        // What sluice may use: the host's limit where it gives one, the
        // keeper's `cores` where it gives none, and all its cores otherwise.
        let processors = match form.runs.cores {
            None if given < all => given,
            None => all,
            Some(n) if n < 1 => bail!("[runs] cores must be at least 1, not {n}"),
            Some(n) if n as usize > all => {
                bail!("[runs] cores = {n} is more than this host's {all} cores")
            }
            Some(n) if given < all => bail!(
                "[runs] cores = {n}, but this host already gives sluice {given} of its {all} \
                 cores by its affinity or quota, and that is what sluice may use: leave cores out"
            ),
            Some(n) => n as usize,
        };
        let memory = allocated_memory(form.runs.memory, memory)?;
        let bound = match form.runs.max {
            None => (processors / 4).max(1),
            Some(n) if n >= 1 => n as usize,
            Some(n) => bail!("[runs] max must be at least 1, not {n}"),
        };
        let reserved = match form.runs.reserved {
            None => 0,
            Some(n) if n >= 0 && (n as usize) < bound => n as usize,
            Some(n) if n < 0 => bail!("[runs] reserved must be at least 0, not {n}"),
            Some(n) => bail!(
                "[runs] reserved = {n} leaves no run of [runs] max = {bound} for session runs: \
                 it must be less than the bound"
            ),
        };
        let forge = form.forge.map(|f| forge(f, home)).transpose()?;
        let signing = match form.signing {
            None => None,
            Some(s) => Some(Signing {
                key: private_key("[signing] key", &s.key, home)?,
                signer: s.signer,
            }),
        };
        let d = Peers::default();
        let duration = |v: Option<String>, name: &str, default: Duration| -> Result<Duration> {
            match v {
                None => Ok(default),
                Some(t) => {
                    let d = duration_of(&t, &format!("[peers] {name}"))?;
                    if d.is_zero() {
                        bail!("[peers] {name} must be longer than nothing");
                    }
                    Ok(d)
                }
            }
        };
        if let Some(n) = &form.peers.name {
            if n.is_empty() || n.contains(['/', ' ']) {
                bail!("[peers] name must be one word with no /");
            }
        }
        let peers = Peers {
            lease: duration(form.peers.lease, "lease", d.lease)?,
            alive: duration(form.peers.alive, "alive", d.alive)?,
            name: form.peers.name,
        };
        if peers.alive >= peers.lease {
            bail!(
                "[peers] alive must be shorter than lease, so a host that runs a branch's queue and \
                 is alive keeps running it"
            );
        }
        let systems = match form.runs.systems {
            Some(s) if s.is_empty() => {
                bail!("[runs] systems names no system; leave it out for the one this host is")
            }
            s => s,
        };
        let caches = caches(form.caches, home)?;
        let expire_after = expire_after(form.deliveries.expire_after)?;
        let telemetry = form.telemetry.map(telemetry).transpose()?;
        let clones = clones(form.clones, home)?;
        let early_check = switched(
            form.conflicts.early_check,
            true,
            form.conflicts.early_check_interval,
            "[conflicts] early_check_interval",
        )?;
        let own = signing
            .iter()
            .map(|s| s.key.as_path())
            .chain(match forge.as_ref().map(|f| &f.source) {
                Some(Source::Key(key)) => Some(key.as_path()),
                _ => None,
            })
            .collect::<Vec<_>>();
        let credentials = credentials(form.credentials, &own, &caches, homes)?;
        let aws = form.aws.map(|f| Aws { profile: f.profile });
        if aws.iter().any(|a| a.profile.as_deref() == Some("")) {
            bail!("[aws] profile names no profile; leave it out for the machine's own identity");
        }
        Ok(Instance {
            bound,
            reserved,
            processors,
            memory,
            forge,
            signing,
            peers,
            systems,
            caches,
            expire_after,
            telemetry,
            managed: form.daemon.managed.unwrap_or(false),
            clones,
            early_check,
            credentials,
            aws,
            machine: Machine::Shared,
        })
    }

    /// The host's settings as branch protection reads them: `[forge]`
    /// alone, every other table and field passed over, known or not, and
    /// the defaults for the rest, no `[signing]` among them.
    pub fn guarding() -> Result<Instance> {
        Instance::guarding_from(config_path().as_deref())
    }

    /// As [`Instance::guarding`], from the settings at `path`.
    pub fn guarding_from(path: Option<&Path>) -> Result<Instance> {
        let form: GuardingForm = from_toml(&settings_text(path)?)
            .with_context(|| format!("reading {}", path.unwrap_or(Path::new("")).display()))?;
        let forge = form
            .forge
            .map(|f| {
                let f = ForgeForm {
                    app_id: f.app_id,
                    key: f.key,
                    credential: f.credential,
                    discovery: None,
                };
                forge(f, home().as_deref())
            })
            .transpose()?;
        Ok(Instance {
            bound: 1,
            reserved: 0,
            processors: 1,
            memory: 0,
            forge,
            signing: None,
            peers: Peers::default(),
            systems: None,
            caches: Vec::new(),
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            managed: false,
            clones: Clones::default(),
            early_check: None,
            credentials: Credentials::default(),
            aws: None,
            machine: Machine::Shared,
        })
    }

    /// The gate's allocation: the cores and the memory sluice may use.
    pub fn allocation(&self) -> sluice_seams::Cost {
        sluice_seams::Cost {
            cores: self.processors,
            memory: self.memory,
        }
    }

    /// The even share: the allocation's cores divided by `[runs] max`,
    /// never less than one, the cores a check with no declared cost takes
    /// and what equipping, reads and a release are given
    /// (`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).
    pub fn jobs(&self) -> usize {
        (self.processors / self.bound).max(1)
    }

    /// The tables whose settings differ between these and `other`, in the
    /// configuration reference's order: `[runs]` for the bound, the
    /// reserve, the cores and memory sluice may use and the systems; `[forge]`;
    /// `[signing]`; `[peers]`; `[deliveries]` for the span an outcome is
    /// owed; `[telemetry]`, compared whole; `[daemon]`;
    /// `[[caches]]`; `[clones]`; `[conflicts]`; `[credentials]`; `[aws]`. What a process
    /// that took `other` up says it took up, and, where one of [`AFRESH`]
    /// is among them, takes up only by starting afresh
    /// (`host-settings-apply-from-the-next-round`).
    pub fn changed_tables(&self, other: &Instance) -> Vec<&'static str> {
        [
            (
                "[runs]",
                (
                    self.bound,
                    self.reserved,
                    self.processors,
                    self.memory,
                    &self.systems,
                ) != (
                    other.bound,
                    other.reserved,
                    other.processors,
                    other.memory,
                    &other.systems,
                ),
            ),
            ("[forge]", self.forge != other.forge),
            ("[signing]", self.signing != other.signing),
            ("[peers]", self.peers != other.peers),
            ("[deliveries]", self.expire_after != other.expire_after),
            ("[telemetry]", self.telemetry != other.telemetry),
            ("[daemon]", self.managed != other.managed),
            ("[[caches]]", self.caches != other.caches),
            ("[clones]", self.clones != other.clones),
            ("[conflicts]", self.early_check != other.early_check),
            ("[credentials]", self.credentials != other.credentials),
            ("[aws]", self.aws != other.aws),
        ]
        .into_iter()
        .filter_map(|(table, differs)| differs.then_some(table))
        .collect()
    }
}

/// The tables no binding takes up in place, as [`Instance::changed_tables`]
/// names them: `[telemetry]`, whose subscriber and providers are set once
/// in a process, which also took the caller's OTLP variables out of its
/// own environment where the table named a collector. A process takes a
/// change of one of these up by starting afresh.
pub const AFRESH: [&str; 1] = ["[telemetry]"];

/// The host's `[clones]`: the root read at the home, and the refresh's
/// interval where it is on; refused, naming the keys, where `refresh =
/// true` names no root, which the refresh would have no clones under.
fn clones(form: ClonesForm, home: Option<&Path>) -> Result<Clones> {
    let root = form.root.map(|r| clone_root(r, home)).transpose()?;
    let refresh = switched(
        form.refresh,
        false,
        form.refresh_interval,
        "[clones] refresh_interval",
    )?;
    if refresh.is_some() && root.is_none() {
        bail!(
            "[clones] refresh = true names no [clones] root: name the folder of the host's \
             clones, as \"~/.local/share/boomdrive/repositories\", or leave refresh out"
        );
    }
    Ok(Clones { root, refresh })
}

/// `[clones] root`, as flume host reads its `[host] clones`: an absolute
/// path, or `~` or a path under `~/`, read at the home; any other value
/// refused naming the key and the forms it takes
/// (`flume-hosts-clone-is-the-hosts-one-clone-of-a-repository@687b55780d3a`).
fn clone_root(value: toml::Value, home: Option<&Path>) -> Result<PathBuf> {
    const FORMS: &str = "it is an absolute path, or one under ~/, naming the folder of the \
                         host's clones, as \"~/.local/share/boomdrive/repositories\"";
    let toml::Value::String(root) = value else {
        bail!("[clones] root is no path: {FORMS}");
    };
    let under = match root.as_str() {
        "~" => Some(""),
        r => r.strip_prefix("~/"),
    };
    match (under, home) {
        (Some(rest), Some(home)) => Ok(home.join(rest)),
        (Some(_), None) => bail!("[clones] root: no home directory to expand ~ in"),
        (None, _) if Path::new(&root).is_absolute() => Ok(PathBuf::from(root)),
        (None, _) => bail!("[clones] root is no absolute path: {FORMS}"),
    }
}

/// The interval of a schedule: `Some` where `on` is `true`, or is unset
/// and the switch's `default` is on, [`INTERVAL`] where `interval` is
/// unset. An interval that is no duration, or is under [`LEAST_INTERVAL`],
/// is refused naming `key` and `1m`, whether or not the switch is on.
fn switched(
    on: Option<bool>,
    default: bool,
    interval: Option<String>,
    key: &str,
) -> Result<Option<Duration>> {
    let interval = match interval {
        None => INTERVAL,
        Some(text) => {
            let d = sluice_core::policy::parse_duration(&text)
                .map_err(|_| anyhow!("{key} is no duration, such as \"5m\", of 1m at least"))?;
            if d < LEAST_INTERVAL {
                bail!("{key} = {text:?} is under 1m, the least it takes");
            }
            d
        }
    };
    Ok(on.unwrap_or(default).then_some(interval))
}

/// `text`, the setting `key`, as a duration; refused naming the key, and
/// never the text, which is then no duration but anything that was written
/// there.
fn duration_of(text: &str, key: &str) -> Result<Duration> {
    sluice_core::policy::parse_duration(text)
        .map_err(|_| anyhow!("{key} is not a duration such as \"20m\""))
}

/// `[deliveries] expire_after`, a duration as sluice's settings write
/// one, a week where unset; refused, naming the setting, where it does not
/// read or is under a second, which weir's span cannot be.
fn expire_after(text: Option<String>) -> Result<Duration> {
    let Some(text) = text else {
        return Ok(sluice_core::EXPIRE_AFTER);
    };
    let span = duration_of(&text, "[deliveries] expire_after")?;
    if span < Duration::from_secs(1) {
        bail!(
            "[deliveries] expire_after = {text:?} is under a second, the least an outcome is owed"
        );
    }
    Ok(span)
}

/// The host's `[telemetry]`, each key as written, the collector's final
/// `/` taken off; refused, naming `[telemetry]` and the key, where a key
/// does not read as a value of its kind, or where `send = true` names no
/// `collector`, so the table never sends where the caller's
/// `OTEL_EXPORTER_OTLP_*` say, a session's collector and its headers
/// among them (`sluices-telemetry-is-the-hosts-own-setting`).
fn telemetry(form: TelemetryForm) -> Result<HostTelemetry> {
    let collector = form.collector.as_deref().map(collector).transpose()?;
    if form.send == Some(true) && collector.is_none() {
        bail!(
            "[telemetry] collector is unset while send = true: name the http:// address \
             sluice sends to, such as \"http://localhost:4318\", since sluice never sends \
             the table's telemetry where the caller's OTEL_EXPORTER_OTLP_* say"
        );
    }
    if form.service.as_deref() == Some("") {
        bail!("[telemetry] service is empty: name the service sluice reports as, or leave it out for sluice");
    }
    let logs = form
        .logs
        .map(|word| {
            Logs::deserialize(toml::Value::String(word))
                .map_err(|_| anyhow!("[telemetry] logs is none of off, summary or tail"))
        })
        .transpose()?;
    let logs_tail_bytes = match form.logs_tail_bytes {
        None => None,
        Some(n) if (1..=LOG_LIMIT as i64).contains(&n) => Some(n as usize),
        Some(n) => bail!(
            "[telemetry] logs_tail_bytes = {n} is outside 1 to {LOG_LIMIT}: \
             the most of a failed check's output sent, in bytes"
        ),
    };
    for name in form.attributes.keys() {
        match name.as_str() {
            "" => bail!("[telemetry] attributes names an attribute with no name"),
            "service.name" | "service.version" => bail!(
                "[telemetry] attributes names {name}, which sluice sets itself: \
                 the service is named by [telemetry] service"
            ),
            _ => {}
        }
    }
    Ok(HostTelemetry {
        send: form.send,
        collector,
        service: form.service,
        traces: form.traces,
        metrics: form.metrics,
        logs,
        logs_tail_bytes,
        attributes: form.attributes,
    })
}

/// `[telemetry] collector`: an `http://` address naming a host, its final
/// `/` taken off: sluice sends plain HTTP to a receiver on the host, which
/// forwards over TLS.
fn collector(text: &str) -> Result<String> {
    let Some(rest) = text.strip_prefix("http://") else {
        bail!(
            "[telemetry] collector is no http:// address: sluice sends plain HTTP \
             to a receiver on the host, which forwards over TLS"
        );
    };
    let rest = rest.trim_end_matches('/');
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    if host.is_empty() {
        bail!(
            "[telemetry] collector names no host: give http://, a host, a port and at most a path"
        );
    }
    Ok(format!("http://{rest}"))
}

/// The host's `[[caches]]`, `~` expanded in each `dir` and `socket`;
/// refused, naming the entry and the key, where sluice cannot honour one:
/// a path that is neither absolute nor under `~/`, a value that is not a
/// string, a variable sluice sets for a run itself, or one two entries set.
fn caches(forms: Vec<CacheForm>, home: Option<&Path>) -> Result<Vec<HostCache>> {
    let mut out = Vec::new();
    let mut set: BTreeMap<String, usize> = BTreeMap::new();
    for (i, form) in forms.into_iter().enumerate() {
        let which = format!("the {} [[caches]]", ordinal(i + 1));
        let path = |key: &str, p: &str| -> Result<PathBuf> {
            match (p.strip_prefix("~/"), home) {
                (Some(rest), Some(home)) => Ok(home.join(rest)),
                (Some(_), None) => bail!("{which} {key}: no home directory to expand ~ in"),
                (None, _) if Path::new(p).is_absolute() => Ok(PathBuf::from(p)),
                (None, _) => {
                    bail!("{which} {key} must be an absolute path, or one under ~/")
                }
            }
        };
        let Some(dir) = &form.dir else {
            bail!("{which} has no dir: the directory the cache keeps, outside every checkout");
        };
        let mut env = BTreeMap::new();
        for (name, value) in form.env {
            let toml::Value::String(value) = value else {
                bail!(
                    "{which} env {name} must be a string, not {}",
                    value.type_str()
                );
            };
            if crate::profiles::checks::sets_itself(&name) {
                bail!("{which} env sets {name}, which sluice sets for every run itself");
            }
            if let Some(first) = set.insert(name.clone(), i) {
                bail!(
                    "{name} is set by both the {} and {which}: a variable has one value for every run",
                    ordinal(first + 1)
                );
            }
            env.insert(name, value);
        }
        out.push(HostCache {
            dir: path("dir", dir)?,
            socket: form
                .socket
                .as_deref()
                .map(|s| path("socket", s))
                .transpose()?,
            env,
        });
    }
    Ok(out)
}

/// The host's `[credentials]`, `~/` expanded in each path, and in each of
/// `homes` for a `deny`; refused, naming the key, where a path is neither
/// absolute nor under `~/`, where `deny` names a folder that holds the home,
/// and where a `give` names a file that no check reaches, by the list, by
/// `deny` or as one of sluice's `own` keys, or a variable that is set
/// already.
fn credentials(
    form: CredentialsForm,
    own: &[&Path],
    caches: &[HostCache],
    homes: &Homes,
) -> Result<Credentials> {
    let home = homes.started.as_deref();
    let path = |which: &str, p: &str| -> Result<PathBuf> {
        match (p.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) => Ok(home.join(rest)),
            (Some(_), None) => bail!("{which} {p}: no home directory to expand ~ in"),
            (None, _) if Path::new(p).is_absolute() => Ok(PathBuf::from(p)),
            (None, _) => bail!("{which} {p:?} must be an absolute path, or one under ~/"),
        }
    };
    let mut deny = Vec::new();
    for text in &form.deny {
        let denied = Denied {
            at: path("[credentials] deny", text)?,
            under_home: text.strip_prefix("~/").map(PathBuf::from),
        };
        if home.is_some_and(|h| h.starts_with(&denied.at)) || denied.holds(home, homes) {
            bail!(
                "[credentials] deny {text:?} holds the whole home, which each check needs: name \
                 the credential's own file or folder"
            );
        }
        deny.push(denied);
    }
    let mut give: Vec<Given> = Vec::new();
    for (i, value) in form.give.into_iter().enumerate() {
        let which = format!("the {} [[credentials.give]]", ordinal(i + 1));
        let form: GivenForm = value
            .try_into()
            .map_err(|e: toml::de::Error| anyhow!("{which}: {}", e.message().trim()))?;
        let file = path(&format!("{which} file"), &form.file)?;
        let of_own = own.iter().any(|k| *k == file);
        let kept = crate::credentials::keeps(&file, &deny, homes)
            .or_else(|| of_own.then(|| "sluice's own keys".to_string()));
        if let Some(kept) = kept {
            bail!(
                "{which} file {:?} is of {kept}, which no check reaches: make a credential for \
                 the checks, one that only reads, in a file of its own",
                form.file
            );
        }
        let name = form.variable;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if name.is_empty() || !name.chars().all(plain) {
            bail!("{which} variable {name:?} is no name of a variable");
        }
        if crate::profiles::checks::sets_itself(&name)
            || crate::credentials::AGENT_VARIABLES.contains(&name.as_str())
        {
            bail!("{which} variable {name} is one that sluice decides for every run itself");
        }
        if caches.iter().any(|c| c.env.contains_key(&name)) {
            bail!("{which} variable {name} is set by a [[caches]] too: a variable has one value");
        }
        let given = Given {
            repository: path(&format!("{which} repository"), &form.repository)?,
            file,
            variable: name,
        };
        if give
            .iter()
            .any(|g| g.variable == given.variable && g.repository == given.repository)
        {
            bail!(
                "{which} variable {} is given that repository already: a variable has one value",
                given.variable
            );
        }
        give.push(given);
    }
    Ok(Credentials { deny, give })
}

/// The settings file's text; none where there is no file.
pub(crate) fn settings_text(path: Option<&Path>) -> Result<String> {
    match path.map(std::fs::read_to_string) {
        Some(Ok(t)) => Ok(t),
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("reading {}", path.unwrap().display()))
        }
        _ => Ok(String::new()),
    }
}

/// The `[forge]` table, its key's path, or its credential command's
/// program, with `~` expanded. A table that names both or neither is
/// refused, naming both; so is a key anyone but its owner may read, a
/// credential that is no list of its program and arguments, and a
/// `discovery` shorter than [`LEAST_DISCOVERY`].
fn forge(form: ForgeForm, home: Option<&Path>) -> Result<Forge> {
    let source = match (form.key, form.credential) {
        (Some(_), Some(_)) => bail!(
            "[forge] names both key and credential: name one, the app's private key or the \
             command that gives its token"
        ),
        (None, None) => bail!(
            "[forge] names neither key, the app's private key, nor credential, a command that \
             gives its token: name one"
        ),
        (Some(key), None) => Source::Key(private_key("[forge] key", &key, home)?),
        (None, Some(c)) => Source::Credential(credential(c, home)?),
    };
    let discovery = match form.discovery {
        None => DISCOVERY,
        Some(t) => {
            let d = duration_of(&t, "[forge] discovery")?;
            if d < LEAST_DISCOVERY {
                bail!(
                    "[forge] discovery = {t:?} is shorter than ten seconds, the least it takes: \
                     GitHub's allowance of calls is shared by every repository of the app's \
                     installation"
                );
            }
            d
        }
    };
    Ok(Forge {
        app_id: form.app_id,
        source,
        discovery,
    })
}

/// `[forge] credential`: a list of the command's program and then each
/// argument, the program absolute, under `~/`, which is expanded, or a
/// name the PATH finds; the arguments as written. Whether an argument is
/// a token's text is the module's to guard, where the file lands in the
/// store (`sluices-flake-module-writes-the-hosts-own-settings-alone`).
fn credential(value: toml::Value, home: Option<&Path>) -> Result<Command> {
    let words = match value {
        toml::Value::String(_) => bail!(
            "[forge] credential is a string: name the command as a list of its program and then \
             each argument, which sluice runs with no shell, \
             credential = [\"<program>\", \"<argument>\"]"
        ),
        toml::Value::Array(words) => words,
        _ => bail!("[forge] credential is no list of strings"),
    };
    let mut words = words
        .into_iter()
        .map(|w| match w {
            toml::Value::String(s) => Ok(s),
            _ => Err(anyhow!("[forge] credential is no list of strings")),
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter();
    let Some(program) = words.next().filter(|p| !p.is_empty()) else {
        bail!("[forge] credential names no program");
    };
    let program = match (program.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        (Some(_), None) => {
            bail!("[forge] credential's program: no home directory to expand ~ in")
        }
        (None, _) if program.starts_with('/') || !program.contains('/') => PathBuf::from(program),
        (None, _) => bail!(
            "[forge] credential's program is a relative path: name it absolutely, \
             under ~/, or by a name the PATH finds"
        ),
    };
    Ok(Command {
        program,
        args: words.collect(),
    })
}

/// A private key's path, `~` expanded; refused when anyone but its owner
/// may read it. What names no file is not said, since it may be a key
/// written in its path's place.
fn private_key(what: &str, path: &str, home: Option<&Path>) -> Result<PathBuf> {
    let key = match (path.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        (Some(_), None) => bail!("{what}: no home directory to expand ~ in"),
        (None, _) => PathBuf::from(path),
    };
    let meta = std::fs::metadata(&key)
        .with_context(|| format!("{what} is not the path of a file that sluice can read"))?;
    let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777;
    if mode & 0o077 != 0 {
        bail!(
            "{what} {} has mode {mode:04o}, which lets others read it: \
             give it mode 0600 (chmod 600 {})",
            key.display(),
            key.display()
        );
    }
    Ok(key)
}

/// The cores the host gives sluice and all the host's cores: its affinity
/// and cgroup quota, which macOS has neither of, and its online logical
/// CPUs, taken as the first where the host cannot say or says fewer.
pub fn host_cores() -> (usize, usize) {
    let given = std::thread::available_parallelism().map_or(1, |n| n.get());
    // SAFETY: sysconf reads a value and touches no memory of ours.
    let online = unsafe { nix::libc::sysconf(nix::libc::_SC_NPROCESSORS_ONLN) };
    let all = usize::try_from(online).map_or(given, |n| n.max(given));
    (given, all)
}

/// The host's memory and the memory its cgroup's limit gives sluice, in
/// bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostMemory {
    /// All the host's memory.
    pub all: u64,
    /// The memory the host gives sluice by its cgroup's limit, where that
    /// limit is below all of it; none on a Mac, which sets no such limit.
    pub given: Option<u64>,
}

impl HostMemory {
    /// A host of `all` bytes that sets sluice no limit.
    pub fn all(all: u64) -> HostMemory {
        HostMemory { all, given: None }
    }
}

/// The host's memory and the limit its cgroup gives sluice, if any, read
/// through `sysinfo`: on Linux a cgroup's `memory.max` below the host's
/// memory, and on macOS never a limit.
pub fn host_memory() -> HostMemory {
    let mut system = sysinfo::System::new();
    system.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
    let all = system.total_memory();
    let given = if all == 0 {
        None
    } else {
        system
            .cgroup_limits()
            .map(|l| l.total_memory)
            .filter(|&m| m < all)
    };
    HostMemory { all, given }
}

/// The memory sluice may use on a host of `memory`, from `[runs] memory`
/// as the settings state it: the host's limit where it gives one, the
/// stated size where it gives none, and all its memory otherwise. Stated
/// memory sluice cannot honour is refused naming the setting and the
/// host's memory, as stated cores are.
fn allocated_memory(stated: Option<toml::Value>, memory: HostMemory) -> Result<u64> {
    use sluice_core::policy::show_size;
    let all = show_size(memory.all);
    let Some(stated) = stated else {
        return Ok(memory.given.unwrap_or(memory.all));
    };
    let text = stated.as_str().unwrap_or_default();
    let Ok(size) = sluice_core::policy::parse_size(text) else {
        bail!("[runs] memory is not a size such as \"48G\"; this host has {all}")
    };
    if size == 0 {
        bail!("[runs] memory = {text:?} gives sluice no memory; this host has {all}")
    }
    if size > memory.all {
        bail!("[runs] memory = {text:?} is more than this host's {all}")
    }
    if let Some(given) = memory.given {
        bail!(
            "[runs] memory = {text:?}, but this host already gives sluice {} of its {all} by \
             its cgroup's limit, and that is what sluice may use: memory is for a host that \
             gives none, so leave it out",
            show_size(given)
        )
    }
    Ok(size)
}

/// The home `~/` is expanded in, where the host has one.
pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// The variable that gives a test's sluice the home of its account, so no
/// test reads or names the one of the person who runs it. Only a build with
/// debug assertions reads it, so no release of sluice does.
pub const TESTS_ACCOUNT_HOME_VAR: &str = "SLUICE_TESTS_ACCOUNT_HOME";

/// The variables of the command that asked for a run by which its credentials
/// lie elsewhere than the list says. They choose what the run is kept from and
/// are recorded beside it, and [`Homes::of_run`] alone reads them: none is
/// given to a check for it.
pub(crate) const MOVES: [&str; 6] = [
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_RUNTIME_DIR",
    "DOCKER_CONFIG",
    "SSH_AUTH_SOCK",
];

/// The homes in which a credential that is given by `~` is kept from a check,
/// whose rights are the account's in each
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`). They are
/// one where all three are the same folder.
#[derive(Clone, Debug, Default)]
pub(crate) struct Homes {
    /// The one that sluice was started with, [`home`].
    pub(crate) started: Option<PathBuf>,
    /// The one that the run's checks get: of the command that asked for it.
    pub(crate) asked: Option<PathBuf>,
    /// What that command's own [`MOVES`] name, each a whole path.
    pub(crate) moved: BTreeMap<&'static str, PathBuf>,
    /// The account's, by the system's own record of users and by no variable,
    /// or why that record gives none.
    pub(crate) account: Option<Result<PathBuf, String>>,
}

impl Homes {
    /// This process's, of no run.
    pub(crate) fn here() -> Homes {
        Homes {
            started: home(),
            account: Some(account_home()),
            ..Homes::default()
        }
    }

    /// As [`Homes::here`], with those of a run that gets the variables `run`.
    pub(crate) fn of_run(run: &BTreeMap<String, String>) -> Homes {
        let named = |name: &str| {
            let at = run.get(name).map(PathBuf::from);
            at.filter(|at| at.is_absolute())
        };
        Homes {
            asked: named("HOME"),
            moved: (MOVES.into_iter())
                .filter_map(|name| Some((name, named(name)?)))
                .collect(),
            ..Homes::here()
        }
    }

    /// A test's, whose sluice was started with its account's home.
    #[cfg(test)]
    pub(crate) fn one(home: Option<&Path>) -> Homes {
        Homes {
            started: home.map(Path::to_path_buf),
            ..Homes::default()
        }
    }

    /// Each of them once, the one that sluice was started with first.
    pub(crate) fn each(&self) -> Vec<&Path> {
        let account = self.account.iter().flatten();
        let mut each: Vec<&Path> = Vec::new();
        for home in self.started.iter().chain(&self.asked).chain(account) {
            if !each.contains(&home.as_path()) {
                each.push(home);
            }
        }
        each
    }
}

/// What `sluice status` warns of where the system's record of users gives no
/// home for the account that sluice runs as.
pub(crate) fn no_account_home() -> Option<String> {
    let why = account_home().err()?;
    Some(format!(
        "{why}: a credential in that account's home is kept from the checks only where it is \
         the home that sluice or the command that asks is started with"
    ))
}

/// The home of the account that this process runs as, by the system's own
/// record of users, or why it gives none. One that was read stands while the
/// process does.
fn account_home() -> Result<PathBuf, String> {
    use nix::errno::Errno;
    if cfg!(debug_assertions) {
        if let Some(home) = std::env::var_os(TESTS_ACCOUNT_HOME_VAR) {
            return home_of(Ok(Some(home.into())));
        }
    }
    if cfg!(test) {
        return Ok("/no-such-folder/account".into());
    }
    static READ: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(home) = READ.get() {
        return Ok(home.clone());
    }
    let record = match nix::unistd::User::from_uid(nix::unistd::Uid::current()) {
        Ok(user) => Ok(user.map(|user| user.dir)),
        // Some systems say that they have no record by one of these.
        Err(Errno::ENOENT | Errno::ESRCH) => Ok(None),
        Err(e) => Err(e.to_string()),
    };
    home_of(record).map(|home| READ.get_or_init(|| home).clone())
}

/// The home that `record`, the system's of an account, gives: an absolute
/// path, and otherwise why it gives none.
fn home_of(record: Result<Option<PathBuf>, String>) -> Result<PathBuf, String> {
    let what = "the system's record of the account that sluice runs as";
    match record {
        Ok(Some(home)) if home.is_absolute() => Ok(home),
        Ok(Some(_)) => Err(format!("{what} gives no whole path of a home")),
        Ok(None) => Err("the system has no record of the account that sluice runs as".into()),
        Err(why) => Err(format!("{what} could not be read ({why})")),
    }
}

/// The host's own state, shared by every repository on it:
/// `$XDG_STATE_HOME/sluice` (default `~/.local/state/sluice`).
pub fn state_dir() -> Result<PathBuf> {
    let state = match std::env::var_os("XDG_STATE_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?)
            .join(".local")
            .join("state"),
    };
    Ok(state.join("sluice"))
}

/// The host's settings file, `$XDG_CONFIG_HOME/sluice/config.toml` (default
/// `~/.config`); none where the host has no home to name it in.
pub(crate) fn config_path() -> Option<PathBuf> {
    config_path_in(|k| std::env::var_os(k))
}

/// flume's accounts folder, where each account's `host.toml` attaches the
/// host to it (`a-hosts-attachment-lies-in-flumes-configuration-folder`), in an
/// environment whose variables `var` reads: `$XDG_CONFIG_HOME/flume/accounts`
/// where `XDG_CONFIG_HOME` names an absolute folder, else
/// `$HOME/.config/flume/accounts`; none where the host has no home to name
/// it in.
pub(crate) fn flume_accounts_in(
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let base = match var("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(d) if d.is_absolute() => d,
        _ => PathBuf::from(var("HOME").filter(|h| !h.is_empty())?).join(".config"),
    };
    Some(base.join("flume").join("accounts"))
}

/// [`config_path`] in an environment whose variables `var` reads: a
/// command's, which a test gives apart from its own.
pub(crate) fn config_path_in(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let base = match var("XDG_CONFIG_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => PathBuf::from(var("HOME").filter(|h| !h.is_empty())?).join(".config"),
    };
    Some(base.join("sluice").join("config.toml"))
}

/// `[daemon] managed` of the settings at `path`, read alone, every other
/// table passed over: whether the host's service manager keeps `sluice
/// daemon` running, so a command starts no host process. False where the
/// file is not there, cannot be read or is no TOML; the host process a
/// command then starts refuses the file in its own words.
pub fn managed(path: Option<&Path>) -> bool {
    settings_text(path)
        .ok()
        .and_then(|t| toml::from_str::<ManagedForm>(&t).ok())
        .and_then(|f| f.daemon.managed)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(state: &Path, text: &str, processors: usize) -> Result<Instance> {
        on(state, text, processors, processors)
    }

    /// `text` written as the host's settings, at a path of the test's own.
    fn settings(state: &Path, what: &str, text: &str) -> PathBuf {
        let dir = state.join(what);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, text).unwrap();
        path
    }

    /// Every command but the hook reads the host's settings in full, and
    /// refuses a field it does not know, naming the file and the field; the
    /// hook reads what it guards by, passing over settings it does not
    /// know, so they change nothing it guards; settings it cannot read at
    /// all are refused naming the file, which the hook says once and lets
    /// the transaction through
    /// (`the-protection-passes-what-it-cannot-read-said-once`).
    #[test]
    fn the_hook_reads_past_settings_it_does_not_know_and_no_other_command_does() {
        crate::in_kit(|kit, _| {
            let path = settings(kit.state(), "later", "[runs]\nlater = 1\n");
            let e = format!("{:#}", Instance::from_file(Some(&path), 4).unwrap_err());
            assert!(
                e.contains(&path.display().to_string()) && e.contains("later"),
                "{e}"
            );
            let path = settings(
                kit.state(),
                "known",
                "[runs]\ncores = 12\n\n[later]\nx = 1\n",
            );
            Instance::guarding_from(Some(&path)).unwrap();
            let path = settings(kit.state(), "unread", "[runs\nnot toml");
            let e = format!("{:#}", Instance::guarding_from(Some(&path)).unwrap_err());
            assert!(e.contains(&path.display().to_string()), "{e}");
        })
    }

    /// The settings `text` gives on a host of `all` cores that gives sluice
    /// `given` of them.
    fn on(state: &Path, text: &str, given: usize, all: usize) -> Result<Instance> {
        static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = state.join("instance");
        std::fs::create_dir_all(&dir).unwrap();
        let n = FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = dir.join(format!("{n}.toml"));
        std::fs::write(&path, text).unwrap();
        let out = Instance::from_host(Some(&path), given, all);
        let _ = std::fs::remove_file(&path);
        out
    }

    /// `[daemon] managed` reads as a boolean, false where unset; a value
    /// that is no boolean, and a key `[daemon]` does not know, are refused;
    /// and a change of it is a change of `[daemon]`.
    #[test]
    fn the_daemon_table_says_whether_the_service_manager_keeps_it() {
        crate::in_kit(|kit, _| {
            assert!(!with(kit.state(), "", 4).unwrap().managed);
            let managed = with(kit.state(), "[daemon]\nmanaged = true\n", 4).unwrap();
            assert!(managed.managed);
            assert!(
                !with(kit.state(), "[daemon]\nmanaged = false\n", 4)
                    .unwrap()
                    .managed
            );
            let e = format!(
                "{:#}",
                with(kit.state(), "[daemon]\nmanaged = \"yes\"\n", 4).unwrap_err()
            );
            assert!(e.contains("managed"), "{e}");
            let e = format!(
                "{:#}",
                with(kit.state(), "[daemon]\nkept = true\n", 4).unwrap_err()
            );
            assert!(e.contains("kept"), "{e}");
            assert_eq!(
                managed.changed_tables(&with(kit.state(), "", 4).unwrap()),
                vec!["[daemon]"]
            );
        })
    }

    /// A command reads `[daemon] managed` alone, every other table passed
    /// over, known or not; and a file that is not there, or that is no
    /// TOML, or whose `managed` is no boolean, gives false.
    #[test]
    fn a_command_reads_daemon_managed_alone() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("managed");
            std::fs::create_dir_all(&dir).unwrap();
            let at = |name: &str, text: &str| {
                let path = dir.join(name);
                std::fs::write(&path, text).unwrap();
                managed(Some(&path))
            };
            assert!(at(
                "others.toml",
                "[runs]\nmax = 0\n\n[unknown]\nkey = 1\n\n[daemon]\nmanaged = true\nother = 2\n"
            ));
            assert!(!at("none.toml", "[runs]\nmax = 2\n"));
            assert!(!at("broken.toml", "[daemon\nmanaged = true\n"));
            assert!(!at("word.toml", "[daemon]\nmanaged = \"yes\"\n"));
            assert!(!managed(Some(&dir.join("absent.toml"))));
            assert!(!managed(None));
            let env = |pairs: &'static [(&'static str, &'static str)]| {
                move |k: &str| {
                    pairs
                        .iter()
                        .find(|(n, _)| *n == k)
                        .map(|(_, v)| std::ffi::OsString::from(v))
                }
            };
            assert_eq!(
                config_path_in(env(&[("XDG_CONFIG_HOME", "/c"), ("HOME", "/h")])),
                Some(PathBuf::from("/c/sluice/config.toml"))
            );
            assert_eq!(
                config_path_in(env(&[("XDG_CONFIG_HOME", ""), ("HOME", "/h")])),
                Some(PathBuf::from("/h/.config/sluice/config.toml"))
            );
            assert_eq!(config_path_in(env(&[])), None);
        })
    }

    /// Flume's accounts folder is under `XDG_CONFIG_HOME` where it names an
    /// absolute folder, else under the home's `.config`.
    #[test]
    fn flumes_accounts_folder_follows_xdg_config_home() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| std::ffi::OsString::from(v))
            }
        };
        assert_eq!(
            flume_accounts_in(env(&[("XDG_CONFIG_HOME", "/c"), ("HOME", "/h")])),
            Some(PathBuf::from("/c/flume/accounts"))
        );
        for given in ["", "c"] {
            let pairs: &'static [(&str, &str)] = match given {
                "" => &[("XDG_CONFIG_HOME", ""), ("HOME", "/h")],
                _ => &[("XDG_CONFIG_HOME", "c"), ("HOME", "/h")],
            };
            assert_eq!(
                flume_accounts_in(env(pairs)),
                Some(PathBuf::from("/h/.config/flume/accounts")),
                "{given:?}"
            );
        }
        assert_eq!(flume_accounts_in(env(&[])), None);
    }

    /// The bound is the host's, a quarter of its cores unless its
    /// configuration says otherwise; each run gets an equal share
    /// (`each-run-gets-the-cores-sluice-may-use-divided-by-the-bound`).
    #[test]
    fn the_bound_and_each_runs_share() {
        crate::in_kit(|kit, _| {
            let none = Instance::from_file(None, 16).unwrap();
            assert_eq!((none.bound, none.jobs()), (4, 4));
            assert_eq!(Instance::from_file(None, 2).unwrap().bound, 1);
            let two = with(kit.state(), "[runs]\nmax = 2\n", 16).unwrap();
            assert_eq!((two.bound, two.jobs()), (2, 8));
            // Eighteen cores and a bound of three, six cores each.
            let s60 = with(kit.state(), "[runs]\nmax = 3\n", 18).unwrap();
            assert_eq!((s60.bound, s60.jobs()), (3, 6));
            assert_eq!(
                with(kit.state(), "[runs]\nmax = 32\n", 16).unwrap().jobs(),
                1
            );
            assert!(with(kit.state(), "[runs]\nmax = 0\n", 16).is_err());
            assert!(with(kit.state(), "[runs]\nmin = 1\n", 16).is_err());
            assert_eq!(
                Instance::from_file(Some(Path::new("/nonexistent/sluice.toml")), 8)
                    .unwrap()
                    .bound,
                2
            );
        })
    }

    /// What sluice may use is the host's limit where it gives one, the
    /// keeper's `cores` where it gives none, and all its cores otherwise;
    /// each run's share and the default bound follow from it
    /// (`each-run-gets-the-cores-sluice-may-use-divided-by-the-bound`).
    #[test]
    fn the_cores_sluice_may_use() {
        crate::in_kit(|kit, _| {
            // A Mac keeps six cores for its agents.
            let mac = on(kit.state(), "[runs]\nmax = 3\ncores = 12\n", 18, 18).unwrap();
            assert_eq!((mac.processors, mac.bound, mac.jobs()), (12, 3, 4));
            // Stated cores and no bound: a quarter of them.
            let eight = on(kit.state(), "[runs]\ncores = 8\n", 18, 18).unwrap();
            assert_eq!((eight.bound, eight.jobs()), (2, 4));
            // A quota of six of sixteen cores, and nothing stated.
            let quota = on(kit.state(), "[runs]\nmax = 2\n", 6, 16).unwrap();
            assert_eq!((quota.processors, quota.jobs()), (6, 3));
            assert_eq!(on(kit.state(), "", 6, 16).unwrap().bound, 1);
            // A Mac with nothing stated, as before.
            let s60 = on(kit.state(), "[runs]\nmax = 3\n", 18, 18).unwrap();
            assert_eq!((s60.processors, s60.jobs()), (18, 6));
        })
    }

    /// A `cores` sluice cannot honour is refused, naming the setting
    /// and the host's cores.
    #[test]
    fn stated_cores_sluice_cannot_honour() {
        crate::in_kit(|kit, _| {
            let err =
                |text: &str, given, all| on(kit.state(), text, given, all).unwrap_err().to_string();
            assert_eq!(
                err("[runs]\ncores = 0\n", 18, 18),
                "[runs] cores must be at least 1, not 0"
            );
            assert_eq!(
                err("[runs]\ncores = 24\n", 18, 18),
                "[runs] cores = 24 is more than this host's 18 cores"
            );
            assert_eq!(
                err("[runs]\ncores = 4\n", 6, 16),
                "[runs] cores = 4, but this host already gives sluice 6 of its 16 cores by its \
                 affinity or quota, and that is what sluice may use: leave cores out"
            );
        })
    }

    /// The two counts `read` takes: the host never gives sluice more cores
    /// than it has, and a Mac gives it all of them.
    #[test]
    fn the_hosts_cores() {
        let (given, all) = host_cores();
        assert!(1 <= given && given <= all, "{given} of {all}");
        if cfg!(target_os = "macos") {
            assert_eq!(given, all);
        }
    }

    /// The host's memory is some, and a cgroup limit it reads is no more
    /// than it.
    #[test]
    fn the_hosts_memory() {
        let memory = host_memory();
        assert!(memory.all > 0, "{memory:?}");
        if let Some(given) = memory.given {
            assert!(0 < given && given <= memory.all, "{memory:?}");
        }
        if cfg!(target_os = "macos") {
            assert_eq!(memory.given, None);
        }
    }

    /// The settings `text` gives on a host of `memory`, with all of its
    /// eighteen cores.
    fn of_memory(text: &str, memory: HostMemory) -> Result<Instance> {
        Instance::from_text(text, None, 18, 18, memory, None)
    }

    const GIB: u64 = 1 << 30;

    /// The memory sluice may use is the host's limit where it gives one,
    /// the keeper's `memory` where it gives none, and all its memory
    /// otherwise; and a change of it is a change of `[runs]`.
    #[test]
    fn the_memory_sluice_may_use() {
        // A Mac keeps memory for its agents.
        let mac = of_memory("[runs]\nmemory = \"48G\"\n", HostMemory::all(64 * GIB)).unwrap();
        assert_eq!(mac.memory, 48 * GIB);
        // Nothing stated.
        let all = of_memory("", HostMemory::all(64 * GIB)).unwrap();
        assert_eq!(all.memory, 64 * GIB);
        // A Linux host whose cgroup limits sluice.
        let limited = HostMemory {
            all: 128 * GIB,
            given: Some(32 * GIB),
        };
        assert_eq!(of_memory("", limited).unwrap().memory, 32 * GIB);
        assert_eq!(mac.changed_tables(&all), ["[runs]"]);
    }

    /// A `memory` sluice cannot honour is refused, naming the setting and
    /// the host's memory, and on a host that limits sluice, the limit.
    #[test]
    fn stated_memory_sluice_cannot_honour() {
        let err = |text: &str, memory| of_memory(text, memory).unwrap_err().to_string();
        let mac = HostMemory::all(64 * GIB);
        assert_eq!(
            err("[runs]\nmemory = \"96G\"\n", mac),
            "[runs] memory = \"96G\" is more than this host's 64G"
        );
        assert_eq!(
            err("[runs]\nmemory = \"lots\"\n", mac),
            "[runs] memory is not a size such as \"48G\"; this host has 64G"
        );
        assert_eq!(
            err("[runs]\nmemory = 48\n", mac),
            "[runs] memory is not a size such as \"48G\"; this host has 64G"
        );
        assert_eq!(
            err("[runs]\nmemory = \"0G\"\n", mac),
            "[runs] memory = \"0G\" gives sluice no memory; this host has 64G"
        );
        let limited = HostMemory {
            all: 128 * GIB,
            given: Some(32 * GIB),
        };
        assert_eq!(
            err("[runs]\nmemory = \"16G\"\n", limited),
            "[runs] memory = \"16G\", but this host already gives sluice 32G of its 128G by its \
             cgroup's limit, and that is what sluice may use: memory is for a host that gives \
             none, so leave it out"
        );
    }

    /// The `[forge]` table: absent, present, and a key others may read
    /// refused with the file and the mode it needs.
    #[test]
    fn the_forge_table_and_its_key() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("forge");
            std::fs::create_dir_all(&dir).unwrap();
            let key = dir.join("app.pem");
            std::fs::write(&key, "key").unwrap();
            let set = |mode: u32| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(mode)).unwrap();
            };
            let table = format!(
                "[forge]\napp_id = 42\nkey = {:?}\n",
                key.display().to_string()
            );

            assert_eq!(
                with(kit.state(), "[runs]\nmax = 1\n", 4).unwrap().forge,
                None
            );

            set(0o600);
            assert_eq!(
                with(kit.state(), &table, 4).unwrap().forge,
                Some(Forge {
                    app_id: 42,
                    source: Source::Key(key.clone()),
                    discovery: DISCOVERY,
                })
            );

            set(0o644);
            let err = format!("{:#}", with(kit.state(), &table, 4).unwrap_err());
            assert!(err.contains(&key.display().to_string()), "{err}");
            assert!(err.contains("0600"), "{err}");

            set(0o640);
            assert!(with(kit.state(), &table, 4).is_err());

            set(0o400);
            let home = forge(
                ForgeForm {
                    app_id: 1,
                    key: Some("~/app.pem".into()),
                    credential: None,
                    discovery: None,
                },
                Some(&dir),
            )
            .unwrap();
            assert_eq!(home.source, Source::Key(key.clone()));
            assert!(with(kit.state(), "[forge]\napp_id = 1\n", 4).is_err());
        })
    }

    /// `[forge] discovery` sets how often a branch's open pull requests are
    /// asked for, a minute where it is unset; one shorter than ten seconds
    /// is refused, naming it and the least it takes
    /// (`what-is-the-hosts-is-set-in-the-hosts-own-settings`).
    #[test]
    fn the_host_sets_the_discovery_interval_ten_seconds_at_least() {
        crate::in_kit(|kit, _| {
            let home = kit.state().join("discovery");
            let read = |line: &str| {
                Instance::from_text(
                    &format!("[forge]\napp_id = 42\ncredential = [\"/bin/token\"]\n{line}"),
                    None,
                    4,
                    4,
                    HostMemory::all(16 << 30),
                    Some(&home),
                )
            };
            let every = |line: &str| read(line).unwrap().forge.unwrap().discovery;
            assert_eq!(every(""), DISCOVERY);
            assert_eq!(DISCOVERY, std::time::Duration::from_secs(60));
            assert_eq!(
                every("discovery = \"2m\"\n"),
                std::time::Duration::from_secs(120)
            );
            let err = format!("{:#}", read("discovery = \"5s\"\n").unwrap_err());
            assert!(
                err.contains("[forge] discovery = \"5s\" is shorter than ten seconds"),
                "{err}"
            );
        })
    }

    /// `[forge]` names a key or a command, never both or neither, and a
    /// command is a list of its program, absolute, under `~/` or a name,
    /// and arguments, never a shell line.
    #[test]
    fn the_forge_table_names_a_key_or_a_command() {
        crate::in_kit(|kit, _| {
            let home = kit.state().join("credential");
            let read = |table: &str| {
                Instance::from_text(
                    &format!("[forge]\napp_id = 42\n{table}"),
                    None,
                    4,
                    4,
                    HostMemory::all(16 << 30),
                    Some(&home),
                )
            };
            let forge =
                read("credential = [\"/opt/forge/bin/token-helper\", \"--app\", \"sluice\"]\n")
                    .unwrap()
                    .forge
                    .unwrap();
            assert_eq!(
                forge,
                Forge {
                    app_id: 42,
                    source: Source::Credential(Command {
                        program: PathBuf::from("/opt/forge/bin/token-helper"),
                        args: vec!["--app".into(), "sluice".into()],
                    }),
                    discovery: DISCOVERY,
                }
            );
            let Source::Credential(c) = &forge.source else {
                panic!("no command");
            };
            assert_eq!(c.to_string(), "/opt/forge/bin/token-helper --app sluice");
            let homed = read("credential = [\"~/bin/token-helper\"]\n")
                .unwrap()
                .forge
                .unwrap();
            assert_eq!(
                homed.source,
                Source::Credential(Command {
                    program: home.join("bin/token-helper"),
                    args: vec![],
                })
            );
            let named = read("credential = [\"token-helper\"]\n")
                .unwrap()
                .forge
                .unwrap();
            assert_eq!(
                named.source,
                Source::Credential(Command {
                    program: PathBuf::from("token-helper"),
                    args: vec![],
                })
            );

            let refused = |table: &str| format!("{:#}", read(table).unwrap_err());
            assert_eq!(
                refused("key = \"~/app.pem\"\ncredential = [\"/opt/forge/bin/token-helper\"]\n"),
                "[forge] names both key and credential: name one, the app's private key or the \
                 command that gives its token"
            );
            assert_eq!(
                refused(""),
                "[forge] names neither key, the app's private key, nor credential, a command that \
                 gives its token: name one"
            );
            let shell = refused("credential = \"token-helper --app sluice\"\n");
            assert!(
                shell.starts_with("[forge] credential is a string: name the command as a list")
                    && shell.contains("no shell"),
                "{shell}"
            );
            assert_eq!(
                refused("credential = []\n"),
                "[forge] credential names no program"
            );
            assert_eq!(
                refused("credential = [\"bin/token-helper\"]\n"),
                "[forge] credential's program is a relative path: name it \
                 absolutely, under ~/, or by a name the PATH finds"
            );
            assert_eq!(
                refused("credential = [\"/opt/forge/bin/token-helper\", 1]\n"),
                "[forge] credential is no list of strings"
            );
        })
    }

    /// Branch protection's guarding reads a credential command in place of
    /// a key as every other command does, and refuses a table that names
    /// both a key and a command as they do.
    #[test]
    fn guarding_reads_a_forge_credential() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("guarding");
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("config.toml");
            std::fs::write(
                &path,
                "[forge]\napp_id = 42\ncredential = [\"/opt/forge/bin/token-helper\", \"--app\", \"sluice\"]\n",
            )
            .unwrap();
            let guarding = Instance::guarding_from(Some(&path)).unwrap().forge;
            let full = Instance::from_host(Some(&path), 4, 4).unwrap().forge;
            assert!(guarding.is_some());
            assert_eq!(guarding, full);
            std::fs::write(
                &path,
                "[forge]\napp_id = 42\nkey = \"/nowhere/app.pem\"\ncredential = [\"/opt/forge/bin/token-helper\"]\n",
            )
            .unwrap();
            let by_guarding = format!("{:#}", Instance::guarding_from(Some(&path)).unwrap_err());
            let by_host = format!("{:#}", Instance::from_host(Some(&path), 4, 4).unwrap_err());
            for e in [by_guarding, by_host] {
                assert!(e.contains("names both key and credential"), "{e}");
            }
        })
    }

    /// An outcome is owed a week where the host sets no `[deliveries]
    /// expire_after`, and the span it sets where it does
    /// (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
    #[test]
    fn deliveries_expire_after_168h_where_unset() {
        crate::in_kit(|kit, _| {
            let none = Instance::from_file(None, 4).unwrap();
            assert_eq!(none.expire_after, Duration::from_secs(168 * 3600));
            let empty = with(kit.state(), "[deliveries]\n", 4).unwrap();
            assert_eq!(empty.expire_after, Duration::from_secs(168 * 3600));
            let day = with(kit.state(), "[deliveries]\nexpire_after = \"24h\"\n", 4).unwrap();
            assert_eq!(day.expire_after, Duration::from_secs(24 * 3600));
            let short = with(kit.state(), "[deliveries]\nexpire_after = \"90m\"\n", 4).unwrap();
            assert_eq!(short.expire_after, Duration::from_secs(90 * 60));
        })
    }

    /// A span that does not read, or under a second, is refused naming
    /// `[deliveries] expire_after`, and so is a field `[deliveries]` does
    /// not name.
    #[test]
    fn deliveries_expire_after_that_does_not_read_is_refused() {
        crate::in_kit(|kit, _| {
            for text in ["\"a week\"", "\"0s\"", "\"\"", "168"] {
                let why = format!(
                    "{:#}",
                    with(
                        kit.state(),
                        &format!("[deliveries]\nexpire_after = {text}\n"),
                        4
                    )
                    .unwrap_err()
                );
                assert!(why.contains("expire_after"), "{text}: {why}");
                if text.starts_with('"') {
                    assert!(why.contains("[deliveries] expire_after"), "{text}: {why}");
                }
            }
            assert!(with(kit.state(), "[deliveries]\nexpires = \"24h\"\n", 4).is_err());
        })
    }

    /// `[signing]`, `[peers]` and `[runs] systems`, the host's own
    /// (`what-is-the-hosts-is-set-in-the-hosts-own-settings`).
    #[test]
    fn signing_peers_and_systems() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("signing");
            std::fs::create_dir_all(&dir).unwrap();
            let key = dir.join("signing");
            std::fs::write(&key, "key").unwrap();
            let set = |mode: u32| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(mode)).unwrap();
            };
            let table = format!(
                "[signing]\nsigner = \"box\"\nkey = {:?}\n",
                key.display().to_string()
            );
            set(0o600);
            let i = with(kit.state(), &table, 4).unwrap();
            assert_eq!(
                i.signing,
                Some(Signing {
                    signer: "box".into(),
                    key: key.clone()
                })
            );
            set(0o644);
            let err = format!("{:#}", with(kit.state(), &table, 4).unwrap_err());
            assert!(
                err.contains("[signing] key") && err.contains("0600"),
                "{err}"
            );

            let none = Instance::from_file(None, 4).unwrap();
            assert_eq!(none.signing, None);
            assert_eq!(none.peers, Peers::default());
            assert_eq!(none.peers.lease, Duration::from_secs(300));
            assert_eq!(none.peers.alive, Duration::from_secs(120));
            assert_eq!(none.systems, None);
            let p = with(
                kit.state(),
                "[peers]\nlease = \"10m\"\nalive = \"30s\"\n",
                4,
            )
            .unwrap();
            assert_eq!(
                (p.peers.lease, p.peers.alive),
                (Duration::from_secs(600), Duration::from_secs(30))
            );
            assert!(with(kit.state(), "[peers]\nlease = \"1m\"\nalive = \"2m\"\n", 4).is_err());
            assert!(with(kit.state(), "[peers]\nlease = \"soon\"\n", 4).is_err());
            let s = with(kit.state(), "[runs]\nsystems = [\"linux-x64\"]\n", 4).unwrap();
            assert_eq!(s.systems, Some(vec!["linux-x64".to_string()]));
            assert!(with(kit.state(), "[runs]\nsystems = []\n", 4).is_err());
            let (os, arch) = this_system();
            assert!(["macos", "linux"].contains(&os), "{os}");
            assert!(["aarch64", "x86_64"].contains(&arch), "{arch}");
        })
    }

    /// The host's `[[caches]]`, `~` expanded in `dir` and `socket` and each
    /// `env` value taken as written; none declared, none given
    /// (`shared-caches-are-the-hosts-and-change-no-outcome`).
    #[test]
    fn the_hosts_caches_are_read_from_its_config() {
        crate::in_kit(|kit, _| {
            let home = home().expect("a home directory");
            let i = with(
                kit.state(),
                r#"
    [runs]
    max = 2

    [[caches]]
    dir = "~/.cache/sccache"
    socket = "~/.cache/sccache/server.sock"
    env = { RUSTC_WRAPPER = "sccache", SCCACHE_DIR = "~/not expanded $HOME" }

    [[caches]]
    dir = "/caches/moon"
    "#,
                4,
            )
            .unwrap();
            assert_eq!(
                i.caches,
                vec![
                    HostCache {
                        dir: home.join(".cache/sccache"),
                        socket: Some(home.join(".cache/sccache/server.sock")),
                        env: BTreeMap::from([
                            ("RUSTC_WRAPPER".to_string(), "sccache".to_string()),
                            (
                                "SCCACHE_DIR".to_string(),
                                "~/not expanded $HOME".to_string()
                            ),
                        ]),
                    },
                    HostCache {
                        dir: PathBuf::from("/caches/moon"),
                        socket: None,
                        env: BTreeMap::new(),
                    },
                ]
            );
            assert_eq!(
                with(kit.state(), "[runs]\nmax = 2\n", 4).unwrap().caches,
                Vec::new()
            );
            assert_eq!(Instance::from_file(None, 4).unwrap().caches, Vec::new());
        })
    }

    /// No key of the host's settings chooses how a queue runs or which host
    /// leads it: `[peers] lead` and a `[queue]` table are each refused
    /// naming the key, as any key sluice does not know is.
    #[test]
    fn no_host_setting_chooses_how_a_queue_runs() {
        crate::in_kit(|kit, _| {
            let err = |text: &str| format!("{:#}", with(kit.state(), text, 4).unwrap_err());
            let lead = err("[peers]\nname = \"box-1\"\nlead = true\n");
            assert!(lead.contains("lead"), "{lead}");
            let queue = err("[queue]\nruns = \"daemon\"\n");
            assert!(queue.contains("queue"), "{queue}");
        })
    }

    /// A host's sign of life comes within its lease, so a host that runs a
    /// branch's queue and is alive is never taken from: an `alive` as long
    /// as the lease, or longer, is refused saying so.
    #[test]
    fn an_alive_as_long_as_the_lease_is_refused() {
        crate::in_kit(|kit, _| {
            let said = "[peers] alive must be shorter than lease, so a host that runs a branch's \
                        queue and is alive keeps running it";
            for text in [
                "[peers]\nlease = \"2m\"\nalive = \"2m\"\n",
                "[peers]\nlease = \"2m\"\nalive = \"3m\"\n",
            ] {
                assert_eq!(
                    format!("{:#}", with(kit.state(), text, 4).unwrap_err()),
                    said
                );
            }
            assert!(with(kit.state(), "[peers]\nlease = \"2m\"\nalive = \"1m\"\n", 4).is_ok());
        })
    }

    /// An entry sluice cannot honour is refused, naming the entry by
    /// its place and the key or the variable.
    #[test]
    fn a_cache_entry_sluice_cannot_honour_is_refused() {
        crate::in_kit(|kit, _| {
            let err = |text: &str| format!("{:#}", with(kit.state(), text, 4).unwrap_err());
            let ok = "[[caches]]\ndir = \"/caches/a\"\n";
            assert_eq!(
                err(&format!("{ok}[[caches]]\nsocket = \"/caches/b.sock\"\n")),
                "the second [[caches]] has no dir: the directory the cache keeps, outside every checkout"
            );
            let unknown = err("[[caches]]\ndir = \"/caches/a\"\npath = \"/caches/b\"\n");
            assert!(
                unknown
                    .contains("line 3, column 1: the first [[caches]] path: unknown field `path`"),
                "{unknown}"
            );
            assert_eq!(
                err("[[caches]]\ndir = \"cache\"\n"),
                "the first [[caches]] dir must be an absolute path, or one under ~/"
            );
            assert_eq!(
                err(&format!(
                    "{ok}[[caches]]\ndir = \"/caches/b\"\nsocket = \"b.sock\"\n"
                )),
                "the second [[caches]] socket must be an absolute path, or one under ~/"
            );
            assert_eq!(
                err("[[caches]]\ndir = \"/caches/a\"\nenv = { SCCACHE_CACHE_SIZE = 10 }\n"),
                "the first [[caches]] env SCCACHE_CACHE_SIZE must be a string, not integer"
            );
            for name in [
                "TMPDIR",
                "SLUICE_JOBS",
                "PATH",
                "HOME",
                "LC_ALL",
                "PROTO_HOME",
                "MOON_BUILTIN_REGISTRY_NAMESPACE",
                "PROTO_BUILTIN_REGISTRY_NAMESPACE",
                "NIX_CONFIG",
                "DEVENV_CORES",
                "DEVENV_MAX_JOBS",
            ] {
                assert_eq!(
                    err(&format!(
                        "[[caches]]\ndir = \"/caches/a\"\nenv = {{ {name} = \"x\" }}\n"
                    )),
                    format!(
                        "the first [[caches]] env sets {name}, which sluice sets for every run itself"
                    )
                );
            }
            assert_eq!(
                err(
                    "[[caches]]\ndir = \"/caches/a\"\nenv = { RUSTC_WRAPPER = \"a\" }\n\
                     [[caches]]\ndir = \"/caches/b\"\nenv = { RUSTC_WRAPPER = \"b\" }\n"
                ),
                "RUSTC_WRAPPER is set by both the first and the second [[caches]]: \
                 a variable has one value for every run"
            );
        })
    }

    /// Settings that are refused, by the parser, by the form or by sluice's
    /// own words, are refused by the key, and by the line where the parser
    /// or the form refused them, with nothing of the value written there;
    /// so in a command's words, in what the host process logs of a changed
    /// file, and in what guarding says
    /// (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).
    #[test]
    fn a_refused_setting_is_named_and_its_value_is_not_said() {
        crate::in_kit(|kit, _| {
            let made = "made-up-by-this-test";
            let dir = "[[caches]]\ndir = \"/c\"\n";
            for (text, words) in [
                (
                    format!("{dir}[caches.env]\nCACHE_TOKEN = \"{made}\n"),
                    "line 4, column 36: the first [[caches]] env CACHE_TOKEN: ",
                ),
                (
                    format!("{dir}env = {{ CACHE_TOKEN = {made} }}\n"),
                    "line 3, column 23: ",
                ),
                (
                    format!("{dir}env = \"CACHE_TOKEN={made}\"\n"),
                    "line 3, column 7: the first [[caches]] env: invalid type: string",
                ),
                (
                    format!("{dir}token = \"{made}\"\n"),
                    "line 3, column 1: the first [[caches]] token: unknown field `token`",
                ),
                (
                    format!("[telemetry]\nsend = \"{made}\"\n"),
                    "line 2, column 8: [telemetry] send: invalid type: string",
                ),
                (
                    format!("[telemetry]\ncollector = \"https://u:{made}@h\"\n"),
                    "[telemetry] collector",
                ),
                (
                    format!("[telemetry]\nlogs = \"{made}\"\n"),
                    "[telemetry] logs",
                ),
                (
                    format!("[[caches]]\ndir = \"{made}\"\n"),
                    "the first [[caches]] dir",
                ),
                (
                    format!("{dir}socket = \"{made}\"\n"),
                    "the first [[caches]] socket",
                ),
                (format!("[runs]\nmemory = \"{made}\"\n"), "[runs] memory"),
                (format!("[peers]\nlease = \"{made}\"\n"), "[peers] lease"),
                (format!("[peers]\nname = \"/{made}\"\n"), "[peers] name"),
                (format!("[clones]\nroot = \"{made}\"\n"), "[clones] root"),
                (
                    format!("[conflicts]\nearly_check_interval = \"{made}\"\n"),
                    "[conflicts] early_check_interval",
                ),
                (
                    format!("[deliveries]\nexpire_after = \"{made}\"\n"),
                    "[deliveries] expire_after",
                ),
                (
                    format!("[forge]\napp_id = 1\nkey = \"/{made}\"\n"),
                    "[forge] key",
                ),
                (
                    format!("[forge]\napp_id = 1\ncredential = [\"a/{made}\"]\n"),
                    "[forge] credential",
                ),
                (
                    format!("[signing]\nsigner = \"a\"\nkey = \"/{made}\"\n"),
                    "[signing] key",
                ),
            ] {
                let refused = with(kit.state(), &text, 4).unwrap_err();
                for said in [format!("{refused:#}"), format!("{refused:?}")] {
                    assert!(said.contains(words), "{text}: {said}");
                    assert!(!said.contains(made), "{text}: {said}");
                }
            }

            let broken = format!("[forge]\nkey = \"{made}\n");
            let path = settings(kit.state(), "unquoted", "[runs]\nmax = 2\n");
            let mut held = crate::host_settings::HostSettings::at(Some(&path), 4, 4).unwrap();
            std::fs::write(&path, broken).unwrap();
            let look = match held.look() {
                crate::host_settings::Look::Refused(why) => why,
                other => panic!("not refused: {other:?}"),
            };
            let guarding = Instance::guarding_from(Some(&path)).unwrap_err();
            for said in [look, format!("{guarding:#}")] {
                assert!(
                    said.contains(&path.display().to_string())
                        && said.contains("line 2, column 28: [forge] key: "),
                    "{said}"
                );
                assert!(!said.contains(made), "{said}");
            }
        })
    }

    /// The tables a change moves are named in the reference's order, and
    /// none for two equal readings.
    #[test]
    fn the_tables_a_change_moves_are_named() {
        crate::in_kit(|kit, _| {
            use std::os::unix::fs::PermissionsExt;
            let dir = kit.state().join("tables");
            std::fs::create_dir_all(&dir).unwrap();
            let key = dir.join("app.pem");
            std::fs::write(&key, "key").unwrap();
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
            let forge = |discovery: &str| {
                format!(
                    "[forge]\napp_id = 42\nkey = {:?}\ndiscovery = {discovery:?}\n",
                    key.display().to_string()
                )
            };
            let read = |text: &str| with(kit.state(), text, 16).unwrap();
            let before = read(&format!("[runs]\nmax = 2\n\n{}", forge("60s")));
            let after = read(&format!("[runs]\nmax = 3\n\n{}", forge("90s")));
            let cached = read(&format!(
                "[runs]\nmax = 2\n\n{}\n[[caches]]\ndir = \"/caches/a\"\n",
                forge("60s")
            ));
            let again = read(&format!("[runs]\nmax = 2\n\n{}", forge("60s")));
            assert_eq!(before.changed_tables(&after), ["[runs]", "[forge]"]);
            assert_eq!(before.changed_tables(&cached), ["[[caches]]"]);
            assert_eq!(before.changed_tables(&again), Vec::<&str>::new());
        })
    }

    /// A changed `[telemetry]` is named between `[deliveries]` and
    /// `[[caches]]`, and it alone of the tables starts a run afresh.
    #[test]
    fn a_changed_telemetry_table_is_named_and_taken_up_afresh() {
        crate::in_kit(|kit, _| {
            use std::os::unix::fs::PermissionsExt;
            let dir = kit.state().join("afresh");
            std::fs::create_dir_all(&dir).unwrap();
            let key = dir.join("app.pem");
            std::fs::write(&key, "key").unwrap();
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
            let forge = format!(
                "[forge]\napp_id = 42\nkey = {:?}\n",
                key.display().to_string()
            );
            let read = |text: &str| with(kit.state(), text, 16).unwrap();
            let telemetry = |collector: &str, logs: &str| {
                format!("[telemetry]\nsend = true\ncollector = {collector:?}\nlogs = {logs:?}\n")
            };
            let before = read(&format!(
                "{forge}\n{}",
                telemetry("http://localhost:4318", "summary")
            ));
            let moved = read(&format!(
                "{forge}\n{}\n[[caches]]\ndir = \"/caches/a\"\n",
                telemetry("http://localhost:4319", "summary")
            ));
            let logs = read(&format!(
                "{forge}\n{}",
                telemetry("http://localhost:4318", "tail")
            ));
            assert_eq!(before.changed_tables(&moved), ["[telemetry]", "[[caches]]"]);
            assert_eq!(before.changed_tables(&logs), ["[telemetry]"]);
            assert!(AFRESH.contains(&"[telemetry]"));
            assert!(!AFRESH.contains(&"[runs]"));
            assert!(!AFRESH.contains(&"[forge]"));
        })
    }

    /// No host setting names the machine a run is on: settings that name
    /// every table, settings with none, and branch protection's reading of
    /// them each read as the shared machine, and a key naming the machine
    /// is refused as any key sluice does not know is. Only a pool's job
    /// states the run's own machine
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@03356528fbc2`).
    #[test]
    fn a_hosts_settings_never_name_the_runs_own_machine() {
        crate::in_kit(|kit, _| {
            use std::os::unix::fs::PermissionsExt;
            let home = kit.state().join("machine");
            let folder = home.join(".config/sluice");
            std::fs::create_dir_all(&folder).unwrap();
            for key in ["app.pem", "signing"] {
                let key = folder.join(key);
                std::fs::write(&key, "key").unwrap();
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
            let every = include_str!("../../../nix/tests/files/every.toml");
            let read =
                Instance::from_text(every, None, 16, 16, HostMemory::all(16 << 30), Some(&home))
                    .unwrap();
            assert_eq!(read.machine, Machine::Shared);
            let none = Instance::from_text("", None, 4, 4, HostMemory::all(16 << 30), Some(&home))
                .unwrap();
            assert_eq!(none.machine, Machine::Shared);
            // Protection expands `~/` in the home of this process, which is the
            // home of the person who runs the test.
            let here = every.replace("~/", &format!("{}/", home.display()));
            let path = settings(kit.state(), "guarding", &here);
            assert_eq!(
                Instance::guarding_from(Some(&path)).unwrap().machine,
                Machine::Shared
            );
            let err = |text: &str| format!("{:#}", with(kit.state(), text, 4).unwrap_err());
            let field = err("[runs]\nmachine = \"own\"\n");
            assert!(field.contains("machine"), "{field}");
            let table = err("[machine]\nown = true\n");
            assert!(table.contains("machine"), "{table}");
        })
    }

    /// A `[credentials]` that sluice cannot honour is refused, naming the
    /// key: a relative path, a `deny` of the whole home, and a `give` of a
    /// file that the list, `deny` or sluice's own keys hold, or of a variable
    /// that is set already. So nothing takes a place from the list.
    #[test]
    fn a_credential_the_settings_cannot_give_is_refused() {
        let read = |text: &str| {
            Instance::from_text(
                text,
                None,
                4,
                4,
                HostMemory::all(16 << 30),
                Some(Path::new("/no-such-folder/me")),
            )
        };
        let give = |file: &str, variable: &str| {
            format!(
                "[[caches]]\ndir = \"/c\"\nenv = {{ CACHE = \"x\" }}\n\n\
                 [credentials]\ndeny = [\"~/.acme/deploy\"]\n\n[[credentials.give]]\n\
                 repository = \"~/code/acme\"\nfile = {file:?}\nvariable = {variable:?}\n"
            )
        };
        assert_eq!(
            read(&give("~/.acme/reads", "ACME_FILE"))
                .unwrap()
                .credentials
                .give
                .len(),
            1
        );
        for (text, says) in [
            (
                "[credentials]\ndeny = [\"key\"]\n".into(),
                "must be an absolute path",
            ),
            (
                "[credentials]\ndeny = [\"~/\"]\n".into(),
                "holds the whole home",
            ),
            ("[credentials]\nopen = [\"~/.ssh\"]\n".into(), "open"),
            (give("~/.ssh/id_ed25519", "A"), "the keys of ssh"),
            (give("~/.config", "A"), "which no check reaches"),
            (give("/etc/nix/netrc", "A"), "git's sign-ins"),
            (give("~/.acme/deploy/key", "A"), "[credentials] deny"),
            (give("reads", "A"), "must be an absolute path"),
            (give("~/.acme/reads", "PATH"), "PATH"),
            (give("~/.acme/reads", "SSH_AUTH_SOCK"), "SSH_AUTH_SOCK"),
            (give("~/.acme/reads", "CACHE"), "[[caches]]"),
            (give("~/.acme/reads", "A B"), "no name of a variable"),
        ] {
            let refused = format!("{:#}", read(&text).unwrap_err());
            assert!(refused.contains(says), "{text}: {refused}");
        }
    }

    /// A `deny` that is given by `~` is kept in each home, and a whole path
    /// where it is. A `deny` that in the account's home holds the home that
    /// sluice was started with is refused, naming the key, and so is a `give`
    /// of a file that the list or `deny` holds there. A `deny` inside a home
    /// that lies in the account's holds.
    #[test]
    fn a_deny_under_the_home_is_read_in_the_accounts_too() {
        let homes = Homes {
            account: Some(Ok("/no-such-folder/account".into())),
            ..Homes::one(Some(Path::new("/no-such-folder/account/drives/one")))
        };
        let read = |deny: &str, file: &str| {
            let text = format!(
                "[credentials]\ndeny = [{deny:?}, \"/keys/deploy\"]\n\n[[credentials.give]]\n\
                 repository = \"~/code/acme\"\nfile = {file:?}\nvariable = \"A\"\n"
            );
            Instance::read_in(&text, None, 4, 4, HostMemory::all(16 << 30), &homes)
        };
        let credentials = read("~/.acme/deploy", "~/.acme/reads").unwrap().credentials;
        let mut paths = credentials.deny[0].paths(&homes);
        paths.dedup();
        assert_eq!(
            paths,
            [
                PathBuf::from("/no-such-folder/account/drives/one/.acme/deploy"),
                PathBuf::from("/no-such-folder/account/.acme/deploy"),
            ]
        );
        assert_eq!(
            credentials.deny[1].paths(&homes),
            [PathBuf::from("/keys/deploy")]
        );
        let given = Path::new("/no-such-folder/account/drives/one/.acme/reads");
        assert_eq!(credentials.give[0].file, given);
        for (deny, file, says) in [
            (
                "~/drives",
                "~/.acme/reads",
                "[credentials] deny \"~/drives\" holds the whole home",
            ),
            (
                "~/.acme/deploy",
                "/no-such-folder/account/.ssh/made",
                "the keys of ssh",
            ),
            (
                "~/.acme/deploy",
                "/no-such-folder/account/.acme/deploy/made",
                "[credentials] deny",
            ),
        ] {
            let refused = format!("{:#}", read(deny, file).unwrap_err());
            assert!(refused.contains(says), "{deny}, {file}: {refused}");
        }
    }

    /// A record of users gives a home by a whole path alone. None at all, an
    /// empty one, a relative one and one that does not read each give a
    /// reason.
    #[test]
    fn a_record_of_users_gives_a_home_or_says_why_it_gives_none() {
        let given = |home: &str| home_of(Ok(Some(home.into())));
        assert_eq!(given("/no-such-folder/a"), Ok("/no-such-folder/a".into()));
        for (found, says) in [
            (given(""), "gives no whole path of a home"),
            (given("a"), "gives no whole path of a home"),
            (home_of(Ok(None)), "has no record of the account"),
            (home_of(Err("EIO".into())), "could not be read (EIO)"),
        ] {
            let why = found.unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    /// The file the module renders with `forge.credential` set reads as the
    /// app, the command and its arguments in their order, no key, and
    /// the discovery.
    #[test]
    fn the_modules_credential_file_is_read_as_written() {
        let read = Instance::from_text(
            include_str!("../../../nix/tests/files/credential.toml"),
            None,
            16,
            16,
            HostMemory::all(16 << 30),
            None,
        )
        .unwrap();
        assert_eq!(
            read.forge,
            Some(Forge {
                app_id: 123456,
                source: Source::Credential(Command {
                    program: PathBuf::from("/opt/forge/bin/token-helper"),
                    args: vec!["--app".into(), "sluice".into()],
                }),
                discovery: Duration::from_secs(60),
            })
        );
    }

    /// The file sluice's flake module renders with every key it declares
    /// set, read by the reader that refuses a field it does not know, as its
    /// settings name it, the span an outcome is owed and the telemetry
    /// table, the clone root at the test's home, the refresh every ten
    /// minutes and the early check every fifteen among them
    /// (`sluices-flake-module-writes-the-hosts-own-settings-alone`).
    #[test]
    fn the_modules_file_is_read_as_written() {
        crate::in_kit(|kit, _| {
            use std::os::unix::fs::PermissionsExt;
            let home = kit.state().join("module");
            let folder = home.join(".config/sluice");
            std::fs::create_dir_all(&folder).unwrap();
            for key in ["app.pem", "signing"] {
                let key = folder.join(key);
                std::fs::write(&key, "key").unwrap();
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
            let read = Instance::from_text(
                include_str!("../../../nix/tests/files/every.toml"),
                None,
                16,
                16,
                HostMemory::all(16 << 30),
                Some(&home),
            );
            let variables = |pairs: &[(&str, &str)]| {
                pairs
                    .iter()
                    .map(|(name, value)| (name.to_string(), value.to_string()))
                    .collect::<BTreeMap<_, _>>()
            };
            assert_eq!(
                read.unwrap(),
                Instance {
                    bound: 3,
                    reserved: 1,
                    processors: 12,
                    memory: 16 << 30,
                    forge: Some(Forge {
                        app_id: 123456,
                        source: Source::Key(folder.join("app.pem")),
                        discovery: Duration::from_secs(60),
                    }),
                    signing: Some(Signing {
                        signer: "host-a".into(),
                        key: folder.join("signing"),
                    }),
                    peers: Peers {
                        lease: Duration::from_secs(300),
                        alive: Duration::from_secs(120),
                        name: Some("host-a".into()),
                    },
                    systems: Some(vec!["aarch64-darwin".into(), "x86_64-linux".into()]),
                    caches: vec![
                        HostCache {
                            dir: home.join(".cache/sccache"),
                            socket: Some(home.join(".cache/sccache/server.sock")),
                            env: variables(&[
                                ("RUSTC_WRAPPER", "sccache"),
                                ("SCCACHE_DIR", "~/.cache/sccache"),
                            ]),
                        },
                        HostCache {
                            dir: home.join(".moon/cache/shared"),
                            socket: None,
                            env: variables(&[("MOON_CACHE_SHARED_WORKTREE_CACHE", "true")]),
                        },
                    ],
                    expire_after: Duration::from_secs(72 * 3600),
                    telemetry: Some(HostTelemetry {
                        send: Some(true),
                        collector: Some("http://localhost:4318".into()),
                        service: Some("sluice".into()),
                        traces: Some(false),
                        metrics: Some(true),
                        logs: Some(Logs::Tail),
                        logs_tail_bytes: Some(4096),
                        attributes: variables(&[("deployment.environment", "prod")]),
                    }),
                    managed: true,
                    clones: Clones {
                        root: Some(home.join(".local/share/boomdrive/repositories")),
                        refresh: Some(Duration::from_secs(600)),
                    },
                    early_check: Some(Duration::from_secs(900)),
                    credentials: Credentials {
                        deny: vec![Denied {
                            at: home.join(".config/acme/deploy-key"),
                            under_home: Some(".config/acme/deploy-key".into()),
                        }],
                        give: vec![Given {
                            repository: home.join("code/acme"),
                            file: home.join(".config/acme/registry-reads"),
                            variable: "ACME_REGISTRY_FILE".into(),
                        }],
                    },
                    aws: Some(Aws {
                        profile: Some("acme-builds".into()),
                    }),
                    machine: Machine::Shared,
                }
            );
        })
    }

    /// A host with no `[aws]` starts no build; one with it is the profile that
    /// it names, or the machine itself. Another key, and a profile with no
    /// name, are refused.
    #[test]
    fn a_host_reaches_aws_as_its_settings_say() {
        crate::in_kit(|kit, _| {
            let read = |text: &str| with(kit.state(), text, 16);
            let aws = |text: &str| read(text).unwrap().aws;
            let as_profile = |name: Option<&str>| {
                Some(Aws {
                    profile: name.map(String::from),
                })
            };
            assert_eq!(aws(""), None);
            assert_eq!(aws("[aws]\n"), as_profile(None));
            let named = "[aws]\nprofile = \"acme-builds\"\n";
            assert_eq!(aws(named), as_profile(Some("acme-builds")));
            let moved = read(named).unwrap();
            assert_eq!(read("").unwrap().changed_tables(&moved), ["[aws]"]);
            for (text, says) in [
                ("[aws]\nregion = \"us-west-2\"\n", "region"),
                ("[aws]\nprofile = \"\"\n", "[aws] profile"),
                ("[aws]\nprofile = 7\n", "profile"),
            ] {
                let e = format!("{:#}", read(text).unwrap_err());
                assert!(e.contains(says), "{text}: {e}");
            }
        })
    }

    /// `[telemetry]` read as written, the collector's final `/` taken off,
    /// and settings with no table giving none
    /// (`sluices-telemetry-is-the-hosts-own-setting`).
    #[test]
    fn the_telemetry_table_is_read_as_written() {
        crate::in_kit(|kit, _| {
            let read = with(
                kit.state(),
                r#"
    [telemetry]
    send = true
    collector = "http://localhost:4318/"
    service = "sluice-a"
    traces = false
    metrics = true
    logs = "tail"
    logs_tail_bytes = 4096

    [telemetry.attributes]
    "deployment.environment" = "prod"
    "#,
                4,
            )
            .unwrap();
            assert_eq!(
                read.telemetry,
                Some(HostTelemetry {
                    send: Some(true),
                    collector: Some("http://localhost:4318".into()),
                    service: Some("sluice-a".into()),
                    traces: Some(false),
                    metrics: Some(true),
                    logs: Some(Logs::Tail),
                    logs_tail_bytes: Some(4096),
                    attributes: BTreeMap::from([(
                        "deployment.environment".to_string(),
                        "prod".to_string()
                    )]),
                })
            );
            assert_eq!(
                with(kit.state(), "[telemetry]\n", 4).unwrap().telemetry,
                Some(HostTelemetry::default())
            );
            assert_eq!(
                with(kit.state(), "[runs]\nmax = 1\n", 4).unwrap().telemetry,
                None
            );
            assert_eq!(Instance::from_file(None, 4).unwrap().telemetry, None);
        })
    }

    /// A `[telemetry]` key that does not read is refused, naming the table
    /// and the key.
    #[test]
    fn a_telemetry_setting_that_does_not_read_is_refused() {
        crate::in_kit(|kit, _| {
            let err = |table: &str| {
                format!(
                    "{:#}",
                    with(kit.state(), &format!("[telemetry]\n{table}\n"), 4).unwrap_err()
                )
            };
            for (table, key, words) in [
                (
                    "collector = \"https://otel.example:4318\"",
                    "[telemetry] collector",
                    &["plain HTTP to a receiver on the host", "TLS"][..],
                ),
                (
                    "collector = \"localhost:4318\"",
                    "[telemetry] collector",
                    &[],
                ),
                (
                    "collector = \"http://:4318\"",
                    "[telemetry] collector",
                    &["no host"],
                ),
                (
                    "collector = \"http:///v1\"",
                    "[telemetry] collector",
                    &["no host"],
                ),
                (
                    "logs = \"all\"",
                    "[telemetry] logs",
                    &["off", "summary", "tail"],
                ),
                (
                    "logs_tail_bytes = 0",
                    "[telemetry] logs_tail_bytes",
                    &["1", "65536"],
                ),
                (
                    "logs_tail_bytes = 65537",
                    "[telemetry] logs_tail_bytes",
                    &["1", "65536"],
                ),
                ("service = \"\"", "[telemetry] service", &[]),
                (
                    "attributes = { \"service.name\" = \"x\" }",
                    "[telemetry] attributes",
                    &["service.name", "[telemetry] service"],
                ),
                (
                    "attributes = { \"service.version\" = \"1\" }",
                    "[telemetry] attributes",
                    &["service.version", "[telemetry] service"],
                ),
                (
                    "attributes = { \"\" = \"x\" }",
                    "[telemetry] attributes",
                    &["no name"],
                ),
                (
                    "headers = \"x-api=1\"",
                    "[telemetry] headers",
                    &["unknown field"],
                ),
                ("send = \"yes\"", "[telemetry] send", &["boolean"]),
            ] {
                let why = err(table);
                assert!(why.contains(key), "{table}: {why}");
                for w in words {
                    assert!(why.contains(w), "{table}: no {w} in {why}");
                }
            }
            let edge = |table: &str| {
                with(kit.state(), &format!("[telemetry]\n{table}\n"), 4)
                    .unwrap()
                    .telemetry
                    .unwrap()
            };
            assert_eq!(edge("logs_tail_bytes = 1").logs_tail_bytes, Some(1));
            assert_eq!(edge("logs_tail_bytes = 65536").logs_tail_bytes, Some(65536));
            assert_eq!(
                edge("collector = \"http://[::1]:4318/otlp/\"")
                    .collector
                    .as_deref(),
                Some("http://[::1]:4318/otlp")
            );
        })
    }

    /// A `[telemetry]` whose `send` is `true` names its collector, or is
    /// refused naming `[telemetry] collector`, so the table never sends
    /// where the caller's `OTEL_EXPORTER_OTLP_*` say; a table that does not
    /// send needs none (`sluices-telemetry-is-the-hosts-own-setting`).
    #[test]
    fn a_telemetry_table_that_sends_names_its_collector() {
        crate::in_kit(|kit, _| {
            for table in [
                "send = true",
                "send = true\nservice = \"sluice-a\"\nlogs = \"tail\"",
            ] {
                let why = format!(
                    "{:#}",
                    with(kit.state(), &format!("[telemetry]\n{table}\n"), 4).unwrap_err()
                );
                for w in ["[telemetry] collector", "send = true", "http://"] {
                    assert!(why.contains(w), "{table}: no {w} in {why}");
                }
            }
            for (table, send) in [
                ("send = false", Some(false)),
                ("service = \"sluice-a\"", None),
            ] {
                let read = with(kit.state(), &format!("[telemetry]\n{table}\n"), 4)
                    .unwrap()
                    .telemetry
                    .unwrap();
                assert_eq!((read.send, read.collector), (send, None), "{table}");
            }
        })
    }

    /// The settings `text` gives with `home` as the home `~/` is read at.
    fn at_home(text: &str, home: &str) -> Result<Instance> {
        Instance::from_text(
            text,
            None,
            4,
            4,
            crate::instance::HostMemory::all(16 << 30),
            Some(Path::new(home)),
        )
    }

    /// `[clones] root` read at the home, as flume host reads its `[host]
    /// clones`: a path under `~/`, `~` alone, or an absolute path; none
    /// where unset (copy-refresh: "The host's settings name the clone
    /// root").
    #[test]
    fn the_clone_root_is_read_at_the_home() {
        let root = |text: &str| at_home(text, "/Users/alice").unwrap().clones.root;
        assert_eq!(
            root("[clones]\nroot = \"~/.local/share/boomdrive/repositories\"\n"),
            Some(PathBuf::from(
                "/Users/alice/.local/share/boomdrive/repositories"
            ))
        );
        assert_eq!(
            root("[clones]\nroot = \"~\"\n"),
            Some(PathBuf::from("/Users/alice"))
        );
        assert_eq!(
            root("[clones]\nroot = \"/srv/repositories\"\n"),
            Some(PathBuf::from("/srv/repositories"))
        );
        assert_eq!(root(""), None);
        assert_eq!(root("[clones]\n"), None);
        assert_eq!(
            at_home("", "/Users/alice").unwrap().clones,
            Clones::default()
        );
    }

    /// A root that is neither absolute nor `~` nor under `~/`, a home of
    /// another user and a value that is no string are each refused naming
    /// `[clones] root` and the forms it takes; and a root under `~/` on a
    /// host with no home is refused naming the root.
    #[test]
    fn a_clone_root_that_is_no_absolute_path_is_refused() {
        for written in ["\"repositories\"", "\"~other/repositories\"", "\"\"", "3"] {
            let e = format!(
                "{:#}",
                at_home(&format!("[clones]\nroot = {written}\n"), "/Users/alice").unwrap_err()
            );
            for w in ["[clones] root", "absolute path", "~/"] {
                assert!(e.contains(w), "{written}: no {w} in {e}");
            }
        }
        let e = format!(
            "{:#}",
            Instance::from_text(
                "[clones]\nroot = \"~/r\"\n",
                None,
                4,
                4,
                HostMemory::all(16 << 30),
                None
            )
            .unwrap_err()
        );
        assert!(e.contains("[clones] root") && e.contains("home"), "{e}");
    }

    /// `[clones] refresh = true` with no root is refused naming both keys;
    /// the refresh gives its interval only where it is on, five minutes
    /// where unset; a change of `[clones]` is named as its own; and a
    /// field either table does not know is refused.
    #[test]
    fn a_refresh_with_no_root_is_refused() {
        let read = |text: &str| at_home(text, "/h");
        let e = format!("{:#}", read("[clones]\nrefresh = true\n").unwrap_err());
        assert!(
            e.contains("[clones] refresh") && e.contains("[clones] root"),
            "{e}"
        );
        let off = read("[clones]\nroot = \"/r\"\nrefresh_interval = \"10m\"\n").unwrap();
        assert_eq!(
            off.clones,
            Clones {
                root: Some(PathBuf::from("/r")),
                refresh: None,
            }
        );
        let on = read("[clones]\nroot = \"/r\"\nrefresh = true\n").unwrap();
        assert_eq!(on.clones.refresh, Some(INTERVAL));
        assert_eq!(INTERVAL, Duration::from_secs(300));
        assert_eq!(
            read("[clones]\nrefresh = false\n").unwrap().clones,
            Clones::default()
        );
        let none = read("").unwrap();
        assert_eq!(none.changed_tables(&on), ["[clones]"]);
        for unknown in ["[clones]\nlater = 1\n", "[conflicts]\nlater = 1\n"] {
            let e = format!("{:#}", read(unknown).unwrap_err());
            assert!(e.contains("later"), "{unknown}: {e}");
        }
    }

    /// The early check is on where `[conflicts] early_check` is unset, at
    /// five minutes or at the interval the host gives, and off only where
    /// it is `false`, whatever the interval; so a file with no `[conflicts]`
    /// and one with `early_check = true` read alike, and one with `false`
    /// differs in `[conflicts]`
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
    /// item 5).
    #[test]
    fn the_early_check_is_on_where_unset() {
        let read = |text: &str| at_home(text, "/h").unwrap();
        let none = read("");
        assert_eq!(none.early_check, Some(INTERVAL));
        assert_eq!(read("[conflicts]\n").early_check, Some(INTERVAL));
        assert_eq!(
            read("[conflicts]\nearly_check_interval = \"15m\"\n").early_check,
            Some(Duration::from_secs(900))
        );
        let on = read("[conflicts]\nearly_check = true\n");
        assert_eq!(on.early_check, Some(INTERVAL));
        let off = read("[conflicts]\nearly_check = false\n");
        assert_eq!(off.early_check, None);
        for interval in ["1m", "5m", "2h"] {
            let text =
                format!("[conflicts]\nearly_check = false\nearly_check_interval = {interval:?}\n");
            assert_eq!(read(&text).early_check, None, "{text}");
        }
        assert_eq!(none.changed_tables(&off), ["[conflicts]"]);
        assert!(none.changed_tables(&on).is_empty());
    }

    /// An interval under a minute, or one that is no duration, is refused
    /// naming its key and `1m`, for the refresh and the early check alike,
    /// with its switch unset, on or off; a minute is taken
    /// (`the-refresh-and-the-early-checks-intervals-are-a-minute-at-least`).
    #[test]
    fn an_interval_under_a_minute_is_refused() {
        let read = |text: &str| at_home(text, "/h");
        for (table, key, on, switches) in [
            (
                "clones",
                "refresh_interval",
                "root = \"/r\"\nrefresh = true\n",
                ["", "root = \"/r\"\nrefresh = true\n", "refresh = false\n"],
            ),
            (
                "conflicts",
                "early_check_interval",
                "",
                ["", "early_check = true\n", "early_check = false\n"],
            ),
        ] {
            for switch in switches {
                for written in ["30s", "59s", "soon", "0s"] {
                    let text = format!("[{table}]\n{switch}{key} = {written:?}\n");
                    let e = format!("{:#}", read(&text).unwrap_err());
                    assert!(
                        e.contains(&format!("[{table}] {key}")) && e.contains("1m"),
                        "{text}: {e}"
                    );
                }
            }
            let text = format!("[{table}]\n{on}{key} = \"1m\"\n");
            let read = read(&text).unwrap();
            let interval = match table {
                "clones" => read.clones.refresh,
                _ => read.early_check,
            };
            assert_eq!(interval, Some(LEAST_INTERVAL), "{text}");
        }
        assert_eq!(LEAST_INTERVAL, Duration::from_secs(60));
    }
}
