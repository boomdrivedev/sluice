//! The policy: `.config/sluice.toml`, read from the branch's current
//! revision (`a-branchs-policy-is-one-toml-file-read-at-the-branchs-revision`,
//! `a-branchs-gate-is-read-from-its-current-revision`).
//!
//! The core gives `[tests]` and `[checkout]` no meaning: they name the
//! profiles that bind the check and place seams and their settings, which
//! the core passes on (`each-seam-is-bound-by-naming-one-profile`). It
//! reads the `[branches]` tables, the gate of each branch, and
//! `[executor]`, the limits a run is held to, `[costs]`, what each
//! check costs a host (`crate::costs`), and `[runs_on]`, where each check may
//! run (`a-policy-lists-where-a-check-may-run@840893b4924b`). Two readers read only which
//! branches are guarded and where their records are,
//! [`Policy::guarding`]: branch protection, and the routing that decides
//! which remote a branch is on, so a revision refused elsewhere in its
//! policy still says where its branch is
//! (`the-protection-passes-what-it-cannot-read-said-once`,
//! `the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use sluice_seams::{Cost, Limits, Network, Setting, Settings, Spelling};

use crate::unread::from_toml;

/// Where the policy lives in a branch's tree.
pub const POLICY_PATH: &str = ".config/sluice.toml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    /// `[tests]`, for the check seam's profile.
    pub tests: Settings,
    /// `[checkout]`, for the place seam's profile.
    pub checkout: Settings,
    /// `[executor]`: what every run of the repository may use and reach.
    pub limits: Limits,
    /// Patterns of branch names and their gates, in the order written.
    pub branches: Vec<(String, Rules)>,
    /// `[landing] subject`: a landing commit's first line, with `{id}`,
    /// `{from}`, `{agent}` and `{to}` filled in. `{from}` is what lands:
    /// the submit's subject, or the branch submitted where it gave none.
    /// The default written out reads as the default, [`LANDING_SUBJECT`];
    /// any other form holds for every subject, a Conventional one too.
    pub landing_subject: String,
    /// `[preview]`: how a preview of this revision is brought up; `None`
    /// when the table is absent.
    pub preview: Option<Preview>,
    /// `[systems]`: what a run may execute on, by name
    /// (`a-pass-on-one-system-never-stands-for-another`).
    pub systems: BTreeMap<String, System>,
    /// `[signers]`: who may sign runs, and the most each may claim
    /// (`a-claim-counts-only-when-its-signer-may-make-it`). A policy with
    /// signers keeps every branch with a `remote` on its remote.
    pub signers: BTreeMap<String, Signer>,
    /// `[pools]`, in the order written: where the lead starts the runs no
    /// standing executor can take
    /// (`a-pool-gets-a-run-only-when-no-live-host-has-room`).
    pub pools: Vec<Pool>,
    /// `[quarantine]`: the gate of the repository's list of quarantined
    /// tests, read from the default branch's policy, and on any branch
    /// whether its gate reads the list; `None` where the table is absent
    /// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
    pub quarantine: Option<QuarantineGate>,
    /// `[costs]`: what each check costs a host, in cores and memory, by a
    /// key that names a task, a pattern of tasks or a `#tag`, each read by
    /// [`names`] (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).
    pub costs: BTreeMap<String, Cost>,
    /// `[runs_on]`: where each check may run, the branch's hosts or a pool
    /// of the policy, by a key read as a `[costs]` key is, by [`names`],
    /// each list as written, less each pool that is not there, which is a
    /// fault ([`Fault::absent`])
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`). The table's
    /// old name `[place]` is read as it, with a warning.
    pub runs_on: BTreeMap<String, Vec<CheckPlace>>,
    /// `[cache]`: the push of a run's files, for every branch; `None` where
    /// the table is absent. It is on no branch's [`Rules`], since no gate
    /// reads it, and nothing runs it yet
    /// (`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`).
    pub cache: Option<Cache>,
    /// What the policy says that sluice reads differently than it is
    /// written, for `sluice status` to show.
    pub warnings: Vec<String>,
    /// Each key it is read past ([`Policy::read`]).
    pub faults: Vec<Fault>,
}

/// The runs in a row on the default branch that a quarantined test passes
/// before its entry closes, where `[quarantine]` writes no
/// `passes_to_release`.
pub const PASSES_TO_RELEASE: u64 = 20;

/// `[quarantine]`: the gate of the repository's list, spelled with the one
/// gate shape's `policy` and `approvers`
/// (`every-tools-policy-spells-a-gate-with-require-policy-and-approvers@cbc088199b9d`),
/// and the passes that release a test. It takes no `require`: what a
/// quarantine requires is a counted run that marked the test flaky.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuarantineGate {
    /// `policy`: under auto a flaky test is quarantined at once; under
    /// manual, once an approval the gate counts names its entry.
    pub policy: Promotion,
    /// `approvers`: the member ids whose approval the gate counts; empty
    /// for any member of the drive.
    pub approvers: Vec<String>,
    /// `passes_to_release`: the runs of the default branch in a row that a
    /// quarantined test passes before its entry closes, 1 or more.
    pub passes_to_release: u64,
}

/// `[cache]`: how a run's files reach the cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cache {
    /// `push`: the command that pushes a run's files, as written, with
    /// `{folder}` where it takes the folder of those files.
    pub push: String,
}

/// `[cache]` as written: refused, naming the table and the key, with no
/// `push`, a `push` that is no command or takes no folder, or another key.
fn cache(mut table: BTreeMap<String, toml::Value>) -> Result<Cache> {
    let push = match table.remove("push") {
        Some(toml::Value::String(push)) if push.contains("{folder}") => push,
        Some(toml::Value::String(push)) => bail!(
            "[cache] push is {push:?}, which holds no {{folder}}; write {{folder}} where the \
             command takes the folder of a run's files"
        ),
        Some(v) => bail!("[cache] push is {v}; it is one command, written as a string"),
        None => bail!("[cache] has no push; push is the command that pushes a run's files"),
    };
    if let Some(key) = table.keys().next() {
        bail!("[cache] takes no {key}; its one key is push");
    }
    Ok(Cache { push })
}

/// The keys `[quarantine]` takes.
const QUARANTINE_KEYS: &str = "policy, approvers and passes_to_release";

/// `[quarantine]` as written, read into its gate: each key it does not
/// take, and each value it does not, refused naming it in the table.
fn quarantine_gate(table: BTreeMap<String, toml::Value>) -> Result<QuarantineGate> {
    let mut gate = QuarantineGate {
        policy: Promotion::Auto,
        approvers: Vec::new(),
        passes_to_release: PASSES_TO_RELEASE,
    };
    for (key, value) in table {
        match key.as_str() {
            "policy" => {
                gate.policy = match value.as_str() {
                    Some("auto") => Promotion::Auto,
                    Some("manual") => Promotion::Manual,
                    _ => bail!("[quarantine] policy is {value}; it may be \"auto\" or \"manual\""),
                }
            }
            "approvers" => {
                let approvers: Option<Vec<String>> = value.as_array().and_then(|a| {
                    a.iter()
                        .map(|v| v.as_str().filter(|s| !s.is_empty()).map(str::to_string))
                        .collect()
                });
                gate.approvers = approvers.ok_or_else(|| {
                    anyhow!(
                        "[quarantine] approvers is {value}; name each approver by their member id"
                    )
                })?;
            }
            "passes_to_release" => {
                gate.passes_to_release = value
                    .as_integer()
                    .and_then(|n| u64::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| {
                        anyhow!(
                            "[quarantine] passes_to_release is {value}; it is the number of runs \
                             of the default branch in a row, 1 or more"
                        )
                    })?;
            }
            "require" => bail!(
                "[quarantine] takes no require: what a quarantine requires is a counted run \
                 that marked the test flaky; its keys are {QUARANTINE_KEYS}"
            ),
            other => bail!("[quarantine] takes no {other}; its keys are {QUARANTINE_KEYS}"),
        }
    }
    Ok(gate)
}

/// A place a `[runs_on]` list names: the branch's hosts, `"hosts"`, or a pool
/// of the policy, of any kind, by its name
/// (`a-policy-lists-where-a-check-may-run@840893b4924b`). Not `Place`,
/// which is a run's checkout.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckPlace {
    Hosts,
    Pool(String),
}

/// The word a `[runs_on]` list names the branch's hosts by, and the kind of
/// a pool of hosts.
pub const HOSTS: &str = "hosts";

impl std::fmt::Display for CheckPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CheckPlace::Hosts => f.write_str(HOSTS),
            CheckPlace::Pool(name) => f.write_str(name),
        }
    }
}

/// `[systems.<name>]`: a processor architecture and operating system, as
/// the toolchain names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct System {
    pub os: String,
    pub arch: String,
}

/// `[signers.<name>]`: one identity, which the records seam's profile
/// reads and the core does not, and the claims it may make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    /// The identity's kind, the one key of the table that is not a claim,
    /// and its value.
    pub identity: (String, Setting),
    /// Whether its runs may be read as confined.
    pub confined: bool,
    /// The systems its runs may claim; `None` for every system.
    pub systems: Option<Vec<String>>,
}

impl Signer {
    /// Whether hosts sign as it, with a key that each keeps, and no pool's job.
    pub fn is_hosts(&self) -> bool {
        self.identity.0 == "ssh"
    }

    /// Whether a run it signed may claim `system`.
    pub fn may_claim(&self, system: &str) -> bool {
        self.systems
            .as_ref()
            .is_none_or(|s| s.iter().any(|x| x == system))
    }
}

/// `[pools.<name>]`: a job service the check seam's launched profile
/// drives, the signer its jobs sign as, and its runner for each system; or,
/// of the kind `hosts`, a pool of hosts, whose machines are the hosts that
/// sign as its signer and claim runs themselves (`pool@421ba7729b30`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pool {
    pub name: String,
    /// The pool's kind, the one key of the table that is not `signer` or
    /// `runners`, and its value, for the profile.
    pub kind: (String, Setting),
    pub signer: String,
    /// Empty for a pool of hosts, whose machines' systems are those its
    /// signer may claim.
    pub runners: BTreeMap<String, String>,
    /// `setup`: the setups of the machines of a pool that starts jobs, in the order of
    /// their install, as sluice's setup crate holds them, none where it
    /// names none. A run's machine takes the setup of the tree under test,
    /// which [`setup_in`] reads
    /// (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`).
    pub setup: Vec<&'static sluice_setup::Setup>,
}

impl Pool {
    /// Whether sluice starts a job for a run on this pool: for every kind
    /// but a pool of hosts, whose machines claim runs themselves.
    pub fn starts_jobs(&self) -> bool {
        self.kind.0 != HOSTS
    }
}

/// A key of a policy that sluice cannot read, and that its gates hold
/// without: a tree that brings one fails the settings check, and the
/// branch's own revision is read past it, so work that mends it can land
/// (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The table and the key: `[pools.github] setup`.
    pub key: String,
    pub why: String,
    /// The pool that is not there, where the key is a `[runs_on]` list that
    /// names one.
    pub absent: Option<AbsentPool>,
}

/// A pool that a `[runs_on]` list names and the policy does not have. The
/// list is read without it, never with a place that it does not name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbsentPool {
    /// The list's key: a check, a task, a pattern of tasks or a `#tag`.
    pub check: String,
    pub pool: String,
}

/// `[pools.<name>] setup`: one setup's name, or a list of names in the
/// order of their install, each a setup sluice knows and named once.
fn setups(value: toml::Value, at: &str) -> Result<Vec<&'static sluice_setup::Setup>> {
    let at = format!("{at} setup");
    let names = match value {
        toml::Value::String(s) => vec![s],
        toml::Value::Array(items) => items
            .into_iter()
            .map(|v| match v {
                toml::Value::String(s) => Ok(s),
                v => bail!(
                    "{at} must name setups by their names, of {}, not {v}",
                    sluice_setup::known()
                ),
            })
            .collect::<Result<_>>()?,
        other => bail!(
            "{at} must be a setup's name or a list of them, of {}, not {other}",
            sluice_setup::known()
        ),
    };
    let mut setup = Vec::new();
    for name in names {
        let Some(s) = sluice_setup::named(&name) else {
            bail!(
                "{at} names {name}, which sluice does not know; the setups sluice knows are {}",
                sluice_setup::known()
            );
        };
        if setup.contains(&s) {
            bail!(
                "{at} names {name} twice; it names each setup once, of {}",
                sluice_setup::known()
            );
        }
        setup.push(s);
    }
    Ok(setup)
}

/// `[pools.<pool>] setup` of the policy `text`, and nothing else of it: the
/// setups of the machine that runs the checks of the tree holding `text`,
/// none where the table names none
/// (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12). No
/// other key is judged, so one this sluice does not know, elsewhere in the
/// file, stops no run: whether a tree gives a readable gate is its settings
/// check's question. An error's words follow the policy's name: it "names
/// no pool github".
pub fn setup_in(text: &str, pool: &str) -> Result<Vec<&'static sluice_setup::Setup>> {
    let mut file: toml::Table = from_toml(text).context("is no TOML")?;
    let table = match file.remove("pools") {
        Some(toml::Value::Table(mut pools)) => pools.remove(pool),
        _ => None,
    };
    let Some(toml::Value::Table(mut table)) = table else {
        bail!("names no pool {pool}");
    };
    match table.remove("setup") {
        None => Ok(Vec::new()),
        Some(v) => setups(v, &format!("[pools.{pool}]")).context("is refused"),
    }
}

/// `[preview]`: what brings a preview of the revision up, and the
/// addresses a person opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// The command, first word first: a list, or a string run by `sh -c`.
    pub command: Vec<String>,
    /// Each address by its label, a template over `{name.<port>}` and
    /// `{port.<port>}`; the place seam fills them in and refuses a port
    /// `[checkout] ports` does not list.
    pub addresses: BTreeMap<String, String>,
    /// How long the command may run; the branch's time limit when unset.
    pub timeout: Option<Duration>,
}

/// The landing subject by default, a conventional commit's. A submit's own
/// Conventional subject is the first line whole in its place, whether the
/// policy writes this form out or leaves it unsaid; a policy's own form
/// holds for every subject.
pub const LANDING_SUBJECT: &str = "chore(land): #{id} {from}";

/// How a flaky key reads
/// (`a-flaky-key-reads-as-the-policy-says-whatever-came-first`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaky {
    Pass,
    Fail,
}

/// A branch's promotion policy, `policy`: whether work lands once its
/// required checks pass, or only once an approval names its head as well
/// (`promotion-policy@f4be8621a512`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Promotion {
    /// `"auto"`, what a table that writes no `policy` reads: work lands
    /// once its required checks pass.
    #[default]
    Auto,
    /// `"manual"`: a submission waits, untested, until an approval that the
    /// gate counts names its head.
    Manual,
}

/// One branch's gate (`a-branchs-gate-is-its-policys`), spelled with
/// `require`, `policy` and `approvers`
/// (`every-tools-policy-spells-a-gate-with-require-policy-and-approvers@cbc088199b9d`),
/// and the number of approvals a manual gate asks for, one unless set
/// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    /// `require`: the checks that must pass before work lands, as the task
    /// runner names them.
    pub require: Vec<String>,
    /// The line of `.config/sluice.toml` each of `require` is written on,
    /// in the same order, so a refusal can name it.
    pub require_lines: Vec<usize>,
    /// `after_merge`: the checks that run after each merge, at the merged
    /// commit, named as `require` names them, each once and in the order
    /// written. No gate and no landing reads it
    /// (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).
    pub after_merge: Vec<String>,
    /// `policy`: auto, or manual, where a submission waits for an approval
    /// of its head.
    pub policy: Promotion,
    /// The line of `.config/sluice.toml` that `policy` is written on; `None`
    /// where the table writes none.
    pub policy_line: Option<usize>,
    /// `approvers`: the member ids whose approval the gate counts; empty
    /// for any member of the drive (`approver@1740f16fe7e9`). Read under
    /// an auto policy too, where they approve a bolt whose own policy is
    /// manual, and change nothing of the branch's own landings.
    pub approvers: Vec<String>,
    /// `approvals`: how many approvals of a head, each by a different
    /// approver, a manual gate counts before the submission is tested and
    /// lands; 1 where the table writes none.
    pub approvals: usize,
    /// The window's upper bound; its lower bound is one.
    pub parallel: usize,
    /// Deepest first, or every candidate.
    pub batch: bool,
    /// `follow_base`: whether a branch sluice made from another follows
    /// it, each landing there taken into it; `true` where the table gives
    /// none
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    pub follow_base: bool,
    pub flaky: Flaky,
    /// How long one candidate's checks may run.
    pub timeout: Option<Duration>,
    /// How long a passed candidate may wait to land while a deeper one
    /// holding it is under test. `None` holds nothing.
    pub hold: Option<Duration>,
    /// How many more times a checkout's release that failed is tried, one
    /// a round, before it is held.
    pub release_retries: u32,
    /// Which results satisfy the gate: on a branch whose records are on
    /// its remote, signer names; otherwise `confined` and executor kinds.
    pub trust: Vec<String>,
    /// Whether the branch's records are on its remote: it names a
    /// `remote`, and the policy names signers.
    pub signed: bool,
    /// Whether the branch pushes its runs' files: the policy names a push in
    /// `[cache]`, and the branch's gate counts signed results. A branch with
    /// no signed result has none to push, so it pushes nothing.
    pub pushes: bool,
    /// Whether the policy has a `[quarantine]` table, so the branch's gate
    /// reads the repository's list of quarantined tests and its rounds put
    /// flaky tests on it.
    pub quarantine: bool,
    /// Whether only confined runs count, on a branch whose records are
    /// on its remote.
    pub confined: bool,
    /// The systems every required check must pass on; empty for any one
    /// system (`a-pass-on-one-system-never-stands-for-another`).
    pub systems: Vec<String>,
    /// The systems one check must pass on, in place of `systems`.
    pub systems_for: BTreeMap<String, Vec<String>>,
    /// On a branch whose records are on its remote, what each signer it
    /// trusts may claim: whether confined, and its systems.
    pub claims: BTreeMap<String, (bool, Option<Vec<String>>)>,
    /// The git remote the branch lives on: read by fetch and landed by a
    /// leased push. `None` for a local branch.
    pub remote: Option<String>,
    /// `pull_requests`: the branch takes its work as pull requests on its
    /// remote, submitted once these conditions hold. `None` for a branch
    /// whose work is submitted straight from a session's place.
    pub pull_requests: Option<PullRequests>,
    /// The branch takes pull requests and the policy names no `[signers]`,
    /// so its records are each host's own and no host keeps it on its
    /// remote to take them in: [`Policy::rules_for`] refuses this branch
    /// alone (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
    pub unkept: bool,
    /// The policy's `[costs]`, by which every run of the branch is costed
    /// ([`Rules::cost_of`]).
    pub costs: BTreeMap<String, Cost>,
    /// The policy's `[runs_on]`, by which every run of the branch is held to
    /// the places its checks may run in ([`Rules::places_of`]).
    pub runs_on: BTreeMap<String, Vec<CheckPlace>>,
    /// The places each signer of the policy stands for, whether or not the
    /// branch trusts it, which `claims` says: an `ssh` signer the branch's
    /// hosts and each pool of hosts that names it, any other signer the
    /// pools that name it.
    pub stands: BTreeMap<String, BTreeSet<CheckPlace>>,
}

/// A branch that takes pull requests on records each host keeps, refused
/// alone, naming the branch and its remote
/// (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoIntake {
    pub branch: String,
    pub remote: String,
}

impl std::fmt::Display for NoIntake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (branch, remote) = (&self.branch, &self.remote);
        write!(
            f,
            "{branch} takes pull requests, which only the host that keeps it on {remote} takes \
             in, and its state is each host's own: name [signers] in .config/sluice.toml so its \
             state is kept on {remote}, as `sluice init actions` names a pool's signer (137)"
        )
    }
}

impl std::error::Error for NoIntake {}

/// `pull_requests`: what a pull request into the branch meets before its
/// driver submits it. Read from the branch's revision, so a pull request
/// cannot loosen its own
/// (`a-branchs-gate-is-read-from-its-current-revision`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PullRequests {
    /// Approving reviews on the pull request's current head.
    pub reviews: u32,
    /// Checks other systems post on its head, by name, each to have passed.
    pub checks: Vec<String>,
    /// How many of the last lines of a failed check's output a pull
    /// request's report posts, scrubbed; `None` posts none, only where the
    /// output is kept.
    pub log_lines: Option<usize>,
}

/// The name of the check sluice posts on a request's head, and the prefix
/// of its checks of a task, `sluice / <task>`, which the pull request
/// driver posts under.
pub const OWN_CHECK: &str = "sluice";

/// What `trust` may list on a branch whose records are this host's.
const TRUSTS: [&str; 4] = ["confined", "open", "sandbox", "container"];

impl Rules {
    /// What a run of `checks`, as the run holds them, declares: the
    /// largest cores and memory the policy's `[costs]` give them, and
    /// whether a check of them takes none (`crate::costs::declared`).
    pub fn cost_of(&self, checks: &[String]) -> sluice_seams::DeclaredCost {
        crate::costs::declared(&self.costs, checks.iter().map(String::as_str))
    }

    /// Whether a ran result's executor satisfies the gate.
    pub fn trusts_run(&self, kind: &str, confined: bool) -> bool {
        self.trust.iter().any(|t| t == kind) || (confined && self.trusts("confined"))
    }

    /// Whether a result signed by `signer`, claiming `confined` on
    /// `system`, counts for a branch whose records are on its remote: the
    /// branch trusts the signer, and every claim it relies on is one the
    /// signer may make (`a-run-counts-only-through-a-signer-the-gate-trusts`,
    /// `a-claim-counts-only-when-its-signer-may-make-it`).
    pub fn trusts_signed(&self, signer: &str, confined: bool, system: Option<&str>) -> bool {
        let Some((may_confine, _)) = self.claims.get(signer) else {
            return false;
        };
        if self.confined && !(confined && *may_confine) {
            return false;
        }
        self.may_claim(signer, system)
    }

    /// Whether `signer`, one the gate trusts, may claim a run of `system`,
    /// `None` for a run naming none: every system where it names none,
    /// those it names otherwise, and none at all where it names an empty
    /// list, whatever the run's system
    /// (`a-signer-with-no-systems-claims-no-run`). Such a signer's hosts
    /// lead a branch held on its remote and claim, and count for, nothing
    /// of it.
    pub fn may_claim(&self, signer: &str, system: Option<&str>) -> bool {
        match (self.claims.get(signer), system) {
            (None, _) => false,
            (Some((_, None)), _) => true,
            (Some((_, Some(list))), Some(s)) => list.iter().any(|x| x == s),
            (Some((_, Some(list))), None) => !list.is_empty(),
        }
    }

    /// Whether `trust` lists `what`.
    pub fn trusts(&self, what: &str) -> bool {
        self.trust.iter().any(|t| t == what)
    }

    /// Whether a run of the executor `kind` can ever satisfy the gate: only
    /// a container is confined today. On a branch whose records are on its
    /// remote, what satisfies the gate is a signer's, so no executor kind
    /// rules a run out.
    pub fn satisfiable_by(&self, kind: &str) -> bool {
        self.signed || self.trusts(kind) || (kind == "container" && self.trusts("confined"))
    }

    /// The systems a pass of `check` must come from; empty for any one
    /// system (`a-pass-on-one-system-never-stands-for-another`).
    pub fn systems_of(&self, check: &str) -> &[String] {
        self.systems_for.get(check).unwrap_or(&self.systems)
    }

    /// Whether the gate asks `check` of a run on `system`: it names no
    /// system for it, or names `system` among them. A run on no named
    /// system is asked only the checks that need none
    /// (`a-pass-on-one-system-never-stands-for-another@d3e870c68add`).
    pub fn asks_of(&self, check: &str, system: Option<&str>) -> bool {
        let systems = self.systems_of(check);
        systems.is_empty() || system.is_some_and(|on| systems.iter().any(|s| s == on))
    }

    /// The keys of `[runs_on]` that name `check` as a run holds it, each with
    /// its list as written, by [`names`], as a `[costs]` key names it.
    pub fn place_keys_of(&self, check: &str) -> Vec<(&str, &[CheckPlace])> {
        self.runs_on
            .iter()
            .filter(|(key, _)| names(key, check))
            .map(|(key, list)| (key.as_str(), list.as_slice()))
            .collect()
    }

    /// Where `check` may run: `None` where no `[runs_on]` key names it, so it
    /// may run on the branch's hosts and in every pool, else the places
    /// common to every key that names it, a list with `"hosts"` read as
    /// holding every pool of hosts too, whose machines are hosts
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`).
    pub fn places_of(&self, check: &str) -> Option<BTreeSet<CheckPlace>> {
        self.place_keys_of(check)
            .into_iter()
            .map(|(_, list)| {
                let mut places: BTreeSet<CheckPlace> = list.iter().cloned().collect();
                if places.contains(&CheckPlace::Hosts) {
                    let of_hosts = self
                        .stands
                        .values()
                        .filter(|s| s.contains(&CheckPlace::Hosts));
                    places.extend(of_hosts.flatten().cloned());
                }
                places
            })
            .reduce(|a, b| a.intersection(&b).cloned().collect())
    }

    /// Where a run of `checks`, as the run holds them, may run: where each
    /// of them may, `None` where no key names any of them.
    pub fn run_places(&self, checks: &[String]) -> Option<BTreeSet<CheckPlace>> {
        checks
            .iter()
            .filter_map(|c| self.places_of(c))
            .reduce(|a, b| a.intersection(&b).cloned().collect())
    }

    /// Where `task`, reported by a run that holds `held`, may run: its own
    /// places where it is one of them, else, a task the run reached through
    /// a tag or a dependency, the places common to all of them.
    pub fn places_of_task(&self, task: &str, held: &[String]) -> Option<BTreeSet<CheckPlace>> {
        match held.iter().any(|c| c == task) {
            true => self.places_of(task),
            false => self.run_places(held),
        }
    }

    /// Whether `places`, a check's, admit a result that `signer` signed:
    /// where it stands for one of them, and every signer where there are
    /// none to keep to. It says nothing of whether the branch trusts the
    /// signer, which [`Rules::trusts_signed`] does
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).
    pub fn admits(&self, places: Option<&BTreeSet<CheckPlace>>, signer: &str) -> bool {
        places.is_none_or(|p| self.stands.get(signer).is_some_and(|s| !s.is_disjoint(p)))
    }

    /// Whether every one of `checks` may run on a host that signs as
    /// `signer`. A host whose signer the policy does not name, or that
    /// signs as none, is one of the branch's hosts and of no pool, and so
    /// is every host on a branch whose records are its own.
    pub fn may_run_on(&self, checks: &[String], signer: Option<&str>) -> bool {
        let places = self.run_places(checks);
        match signer.filter(|s| self.signed && self.stands.contains_key(*s)) {
            Some(signer) => self.admits(places.as_ref(), signer),
            None => places.is_none_or(|p| p.contains(&CheckPlace::Hosts)),
        }
    }

    /// Whether every one of `checks` may run in the pool `pool`.
    pub fn may_run_in_pool(&self, checks: &[String], pool: &str) -> bool {
        self.run_places(checks)
            .is_none_or(|p| p.contains(&CheckPlace::Pool(pool.to_owned())))
    }
}

impl Default for Rules {
    /// What a table leaves out: every candidate, a window of one to four,
    /// a flaky key read as failed, an hour per candidate, and every run
    /// sluice starts trusted, no replay
    /// (`a-policy-with-no-trust-trusts-its-hosts-runs-or-no-signer`).
    fn default() -> Self {
        Rules {
            require: Vec::new(),
            require_lines: Vec::new(),
            after_merge: Vec::new(),
            policy: Promotion::Auto,
            policy_line: None,
            approvers: Vec::new(),
            approvals: 1,
            parallel: 4,
            batch: false,
            follow_base: true,
            flaky: Flaky::Fail,
            timeout: Some(Duration::from_secs(3600)),
            hold: None,
            release_retries: crate::step::RELEASE_RETRIES,
            trust: vec!["open".into(), "sandbox".into(), "container".into()],
            signed: false,
            pushes: false,
            quarantine: false,
            confined: false,
            systems: Vec::new(),
            systems_for: BTreeMap::new(),
            claims: BTreeMap::new(),
            remote: None,
            pull_requests: None,
            unkept: false,
            costs: BTreeMap::new(),
            runs_on: BTreeMap::new(),
            stands: BTreeMap::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileForm {
    #[serde(default)]
    tests: BTreeMap<String, toml::Value>,
    #[serde(default)]
    checkout: BTreeMap<String, toml::Value>,
    #[serde(default)]
    executor: ExecutorForm,
    /// Each key with where it is written, so the tables keep the order
    /// the file gives them.
    #[serde(default)]
    branches: BTreeMap<toml::Spanned<String>, RulesForm>,
    #[serde(default)]
    landing: LandingForm,
    preview: Option<PreviewForm>,
    #[serde(default)]
    systems: BTreeMap<String, SystemForm>,
    #[serde(default)]
    signers: BTreeMap<String, BTreeMap<String, toml::Value>>,
    #[serde(default)]
    pools: BTreeMap<String, toml::Spanned<BTreeMap<String, toml::Value>>>,
    /// Read by hand, so a key or value it does not take is refused naming
    /// it in `[quarantine]`.
    quarantine: Option<BTreeMap<String, toml::Value>>,
    /// Read by hand, so a cost it does not take is refused naming
    /// `[costs]` and the check.
    #[serde(default)]
    costs: BTreeMap<String, toml::Value>,
    /// Read by hand, after `[pools]`, so a list that names no place sluice
    /// knows is refused naming the table and the check.
    runs_on: Option<BTreeMap<String, toml::Value>>,
    /// The table's old name, read as `[runs_on]` with a warning.
    place: Option<BTreeMap<String, toml::Value>>,
    /// Read by hand, so a key or value it does not take is refused naming
    /// it in `[cache]`.
    cache: Option<BTreeMap<String, toml::Value>>,
}

/// What [`Policy::guarding`] reads, every other table passed over.
#[derive(Deserialize)]
struct GuardingForm {
    /// Each key with where it is written, as `FileForm` keeps them.
    #[serde(default)]
    branches: BTreeMap<toml::Spanned<String>, toml::Value>,
    signers: Option<toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemForm {
    os: String,
    arch: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewForm {
    command: Option<toml::Value>,
    #[serde(default)]
    addresses: BTreeMap<String, String>,
    timeout: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct LandingForm {
    subject: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ExecutorForm {
    kind: Option<String>,
    memory: Option<String>,
    network: Option<Network>,
    docker: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesForm {
    /// Each entry with where it is written, so a refusal can name its line.
    require: Option<Vec<toml::Spanned<String>>>,
    /// The gate's old word for `require`, read as it with a warning.
    required: Option<Vec<toml::Spanned<String>>>,
    after_merge: Option<Vec<String>>,
    /// With where it is written, so what is said of it can name its line.
    policy: Option<toml::Spanned<String>>,
    approvers: Option<Vec<String>>,
    approvals: Option<i64>,
    parallel: Option<i64>,
    batch: Option<bool>,
    follow_base: Option<bool>,
    flaky: Option<String>,
    timeout: Option<String>,
    hold: Option<String>,
    release_retries: Option<i64>,
    trust: Option<Vec<String>>,
    remote: Option<String>,
    pull_requests: Option<PullRequestsForm>,
    confined: Option<bool>,
    systems: Option<Vec<String>>,
    systems_for: Option<BTreeMap<String, Vec<String>>>,
    // The host's, never a branch's: read only to refuse them by name
    // (`what-is-the-hosts-is-set-in-the-hosts-own-settings`).
    lease: Option<toml::Value>,
    alive: Option<toml::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PullRequestsForm {
    reviews: Option<i64>,
    #[serde(default)]
    checks: Vec<String>,
    log_lines: Option<i64>,
}

impl Policy {
    /// Whether more than one host may sign as `signer`, hosts' own: it names
    /// a file of keys, or it signs for a pool of hosts, which a machine joins
    /// with no change here.
    pub fn may_be_several(&self, signer: &str) -> bool {
        let one_key = self.signers.get(signer).is_some_and(|s| {
            matches!(&s.identity.1, Setting::Text(key)
                if key.trim().lines().count() == 1 && key.split_whitespace().count() >= 2)
        });
        !one_key || self.pools.iter().any(|p| p.signer == signer)
    }

    /// Each pool that is not there of a `[runs_on]` list that names `check`,
    /// with why.
    pub fn absent_pools(&self, check: &str) -> Vec<&Fault> {
        let of = |f: &&Fault| f.absent.as_ref().is_some_and(|a| names(&a.check, check));
        self.faults.iter().filter(of).collect()
    }

    /// Whether sluice cannot read the setup this policy names for the pool
    /// `pool`.
    pub fn setup_unread(&self, pool: &str) -> bool {
        let key = format!("[pools.{pool}] setup");
        self.faults.iter().any(|f| f.key == key)
    }

    /// The policy its file's `bytes` hold: what a round reads of a revision
    /// and what the settings check reads of a tree, each fault that stops
    /// neither kept in `faults`.
    pub fn read(bytes: &[u8]) -> Result<Policy> {
        Policy::parse_whole(std::str::from_utf8(bytes)?)
    }

    /// The policy `text` writes, refused for any fault of it.
    pub fn parse(text: &str) -> Result<Policy> {
        let read = Policy::parse_whole(text).and_then(|p| match p.faults.first() {
            Some(fault) => bail!("{}", fault.why),
            None => Ok(p),
        });
        #[cfg(test)]
        if read.is_err() {
            tests::REFUSED.with(|r| r.borrow_mut().push(text.to_string()));
        }
        read
    }

    fn parse_whole(text: &str) -> Result<Policy> {
        let form: FileForm = from_toml(text).context("reading .config/sluice.toml")?;
        let tests = settings(form.tests, "[tests]")?;
        // The suite's command, which `require` may name as its check.
        let suite = match (tests.get("runner"), tests.get("command")) {
            (Some(Setting::Text(runner)), Some(Setting::Text(command))) if runner == "command" => {
                Some(command)
            }
            _ => None,
        };
        // The checkout cache was once sluice's own, not a profile's, and
        // the host's shared caches replaced it
        // (`shared-caches-are-the-hosts-and-change-no-outcome`), so the
        // core reads this one word of `[checkout]`: a policy that still
        // declares it is refused, saying what replaced it, so no
        // repository's checks start cold with no word to anyone.
        if form.checkout.contains_key("cache") {
            bail!(
                "[checkout] declares a cache, which sluice no longer keeps: a checkout starts \
                 with nothing but its revision, and the caches its tests share are the host's \
                 [[caches]], which the host's keeper declares in ~/.config/sluice/config.toml \
                 (ADR 0049). Remove [[checkout.cache]] from .config/sluice.toml"
            );
        }
        let checkout = settings(form.checkout, "[checkout]")?;
        let limits = Limits {
            executor: form.executor.kind,
            memory: match form.executor.memory.as_deref() {
                None => None,
                Some(m) => Some(parse_size(m).context("[executor] memory")?),
            },
            network: form.executor.network,
            docker: form.executor.docker.unwrap_or(false),
        };
        let systems: BTreeMap<String, System> = form
            .systems
            .into_iter()
            .map(|(n, s)| {
                (
                    n,
                    System {
                        os: s.os,
                        arch: s.arch,
                    },
                )
            })
            .collect();
        let known = |what: &str, names: &[String]| -> Result<()> {
            match names.iter().find(|n| !systems.contains_key(*n)) {
                Some(n) => bail!(
                    "{what} names the system {n:?}, which [systems] does not name{}",
                    listed(systems.keys())
                ),
                None => Ok(()),
            }
        };
        let mut signers = BTreeMap::new();
        for (name, mut table) in form.signers {
            let at = format!("[signers.{name}]");
            let confined = match table.remove("confined") {
                None => false,
                Some(toml::Value::Boolean(b)) => b,
                Some(v) => bail!("{at} confined must be true or false, not {v}"),
            };
            let systems = match table.remove("systems") {
                None => None,
                Some(v) => Some(strings(v, &format!("{at} systems"))?),
            };
            if let Some(s) = &systems {
                known(&at, s)?;
            }
            let public = table.remove("public");
            let identity = one(table, &at, "identity")?;
            if !POOL_SIGNERS.iter().any(|(_, s)| *s == identity.0) {
                bail!(
                    "{at} is a {} signer, a kind that sluice does not know; it knows {}",
                    identity.0,
                    kinds(|(_, signer)| signer)
                );
            }
            let identity = match (identity.0 == KMS, public) {
                (true, public) => (KMS.into(), kms_identity(identity.1, public, &at)?),
                (false, Some(_)) => bail!(
                    "{at} public is the public half of a {KMS} key, and the signer is a {} signer",
                    identity.0
                ),
                (false, None) => identity,
            };
            signers.insert(
                name,
                Signer {
                    identity,
                    confined,
                    systems,
                },
            );
        }
        let mut faults = Vec::new();
        let mut pools: Vec<(usize, Pool)> = Vec::new();
        for (name, spanned) in form.pools {
            let at = format!("[pools.{name}]");
            let start = spanned.span().start;
            let mut table = spanned.into_inner();
            let of_hosts = table.contains_key(HOSTS);
            let signer = match table.remove("signer") {
                Some(toml::Value::String(s)) => s,
                Some(v) => bail!("{at} signer must name a signer, not {v}"),
                None if of_hosts => {
                    bail!("{at} names no signer; its machines sign as one of [signers]")
                }
                None => bail!("{at} names no signer; its jobs sign as one of [signers]"),
            };
            if of_hosts {
                pool_of_hosts(&table, &at)?;
            }
            let runners = match table.remove("runners") {
                None if of_hosts => BTreeMap::new(),
                Some(toml::Value::Table(t)) if !t.is_empty() => t
                    .into_iter()
                    .map(|(s, v)| match v {
                        toml::Value::String(l) => Ok((s, l)),
                        v => bail!("{at} runners.{s} must be a string, not {v}"),
                    })
                    .collect::<Result<BTreeMap<_, _>>>()?,
                _ => bail!(
                    "{at} names no runners: a table of each system it runs and the runner for it"
                ),
            };
            let setup = table.remove("setup");
            let mut kind = one(table, &at, "kind")?;
            if !POOL_SIGNERS.iter().any(|(p, _)| *p == kind.0) {
                bail!(
                    "{at} is a {} pool, a kind that sluice does not know; it knows {}",
                    kind.0,
                    kinds(|(pool, _)| pool)
                );
            }
            let in_aws = match kind.0 == CODEBUILD {
                true => Some(codebuild_pool(&kind.1, &runners, &at)?),
                false => None,
            };
            let setup = match setup {
                None => Vec::new(),
                // Read of the tree under test for each run, so the gate of
                // the branch's own revision holds without it.
                Some(v) => setups(v, &at).unwrap_or_else(|e| {
                    faults.push(Fault {
                        key: format!("{at} setup"),
                        why: format!("{e:#}"),
                        absent: None,
                    });
                    Vec::new()
                }),
            };
            let Some(s) = signers.get(&signer) else {
                bail!("{at} signs as {signer:?}, which [signers] does not name");
            };
            // A pool's kind decides the kind of signer it signs as
            // (`a-pools-type-decides-its-signers-type@86d32ddbc38a`).
            if !POOL_SIGNERS.contains(&(kind.0.as_str(), s.identity.0.as_str())) {
                bail!(
                    "{at} is a {} pool and its signer {signer} is a {} signer; {}",
                    kind.0,
                    s.identity.0,
                    joined(POOL_SIGNERS.iter().map(|(p, s)| match *p {
                        HOSTS => format!("a {p} pool's machines sign as an {s} signer"),
                        p => format!("a {p} pool's jobs sign as a {s} signer"),
                    }))
                );
            }
            if let Some(region) = in_aws {
                let key = KmsKey::of(&s.identity)?;
                if key.arn.region != region {
                    bail!(
                        "{at} {CODEBUILD} is in the region {region}, and the key of its signer \
                         {signer} is in {}; a pool and its key are in one region",
                        key.arn.region
                    );
                }
                // The key's ARN names the account that the pool stands in, so
                // whoever holds the pool's kind finds it.
                if let Setting::Tables(tables) = &mut kind.1 {
                    tables[0].insert(POOL_KEY.into(), Setting::Text(key.text.clone()));
                }
            }
            let names: Vec<String> = runners.keys().cloned().collect();
            known(&format!("{at} runners"), &names)?;
            if let Some(n) = names.iter().find(|n| !s.may_claim(n)) {
                bail!("{at} has a runner for {n}, which its signer {signer} may not claim (79)");
            }
            pools.push((
                start,
                Pool {
                    name,
                    kind,
                    signer,
                    runners,
                    setup,
                },
            ));
        }
        pools.sort_by_key(|(start, _)| *start);
        let pools: Vec<Pool> = pools.into_iter().map(|(_, p)| p).collect();
        let mut written: Vec<_> = form.branches.into_iter().collect();
        written.sort_by_key(|(p, _)| p.span().start);
        let mut branches = Vec::new();
        let mut warnings = Vec::new();
        for (pattern, r) in written {
            let pattern = pattern.into_inner();
            let d = Rules::default();
            let at = format!("[branches.\"{pattern}\"]");
            for (key, v) in [("lease", &r.lease), ("alive", &r.alive)] {
                if v.is_some() {
                    bail!(
                        "{at} sets {key}, which is the host's, never a branch's (74): \
                         set it under [peers] in the host's config"
                    );
                }
            }
            let signed = r.remote.is_some() && !signers.is_empty();
            let parallel = match r.parallel {
                None => d.parallel,
                Some(n) if n >= 1 => n as usize,
                Some(n) => bail!("[branches.\"{pattern}\"] parallel must be at least 1, not {n}"),
            };
            let flaky = match r.flaky.as_deref() {
                None => d.flaky,
                Some("pass") => Flaky::Pass,
                Some("fail") => Flaky::Fail,
                Some(other) => {
                    bail!("[branches.\"{pattern}\"] flaky must be \"pass\" or \"fail\", not {other:?}")
                }
            };
            let timeout = match r.timeout.as_deref() {
                None => d.timeout,
                Some(t) => Some(
                    parse_duration(t)
                        .with_context(|| format!("[branches.\"{pattern}\"] timeout"))?,
                ),
            };
            let hold = match r.hold.as_deref() {
                None => d.hold,
                Some(t) => Some(parse_duration(t).with_context(|| format!("{at} hold"))?)
                    .filter(|h| !h.is_zero()),
            };
            let release_retries = match r.release_retries {
                None => d.release_retries,
                Some(n) if (0..=u32::MAX as i64).contains(&n) => n as u32,
                Some(n) => bail!("{at} release_retries must be at least 0, not {n}"),
            };
            let mut trust = match r.trust {
                Some(t) => t,
                None if signed => Vec::new(),
                None => d.trust,
            };
            // The cache supplies outputs and decides nothing
            // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`);
            // refusing the word would refuse the policy a branch already
            // holds, so it is read as absent.
            if trust.iter().any(|t| t == "cache") {
                trust.retain(|t| t != "cache");
                warnings.push(format!(
                    "{at} trust lists \"cache\", which no longer counts: a replay counts \
                     only through a pass recorded for its key (108)"
                ));
            }
            if signed {
                if let Some(t) = trust.iter().find(|t| !signers.contains_key(*t)) {
                    let what = if TRUSTS.contains(&t.as_str()) {
                        "an executor kind"
                    } else {
                        "no signer"
                    };
                    bail!(
                        "{at} trust lists {t:?}, {what}; on a branch whose state is on its \
                         remote, trust lists signers{}",
                        listed(signers.keys())
                    );
                }
            } else if let Some(t) = trust.iter().find(|t| !TRUSTS.contains(&t.as_str())) {
                bail!("{at} trust lists {t:?}; it may list {}", TRUSTS.join(", "));
            }
            let confined = match r.confined {
                Some(true) if !signed => bail!(
                    "{at} sets confined, which asks a branch whose state is on its remote for \
                     confined runs; this branch keeps its state on this host, so list \
                     \"confined\" in trust"
                ),
                c => c.unwrap_or(false),
            };
            let systems_all = r.systems.unwrap_or_default();
            known(&format!("{at} systems"), &systems_all)?;
            let systems_for = r.systems_for.unwrap_or_default();
            for (check, s) in &systems_for {
                known(&format!("{at} systems_for.{check:?}"), s)?;
            }
            let pull_requests = match r.pull_requests {
                None => None,
                Some(_) if r.remote.is_none() => bail!(
                    "[branches.\"{pattern}\".pull_requests] needs remote: pull requests \
                     are on the remote the branch lives on, and {pattern} names none"
                ),
                Some(p) => Some(PullRequests {
                    reviews: match p.reviews {
                        None => 0,
                        Some(n) if n >= 0 => n as u32,
                        Some(n) => bail!(
                            "[branches.\"{pattern}\".pull_requests] reviews must be at least 0, not {n}"
                        ),
                    },
                    checks: {
                        // A head's run counts for no merge
                        // (`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`),
                        // and its own check is no other system's.
                        let own = format!("{OWN_CHECK} / ");
                        if let Some(c) = p
                            .checks
                            .iter()
                            .find(|c| *c == OWN_CHECK || c.starts_with(&own))
                        {
                            bail!(
                                "[branches.\"{pattern}\".pull_requests] checks names {c:?}, a \
                                 check sluice posts on a request's head itself: its runs count for \
                                 no merge, so name only checks other systems post"
                            );
                        }
                        p.checks
                    },
                    log_lines: match p.log_lines {
                        None => None,
                        Some(n) if n >= 1 => Some(n as usize),
                        Some(n) => bail!(
                            "[branches.\"{pattern}\".pull_requests] log_lines must be at least 1, not {n}: \
                             leave it out to post no output"
                        ),
                    },
                }),
            };
            let claims = if signed {
                trust
                    .iter()
                    .map(|n| {
                        let s = &signers[n];
                        (n.clone(), (s.confined, s.systems.clone()))
                    })
                    .collect()
            } else {
                BTreeMap::new()
            };
            // Every repository's file writes the old word, and a gate is
            // read from its branch's own revision, so refusing it would stop
            // every landing before any file could change: it is read as
            // `require`, with a warning, and a table that writes both is
            // refused
            // (`a-branchs-required-is-read-as-require-with-a-warning@70477907e66f`).
            let require = match (r.require, r.required) {
                (Some(_), Some(_)) => bail!(
                    "{at} writes both require and required, two words for its required checks; \
                     the gate's word is require, so remove required"
                ),
                (Some(require), None) => require,
                (None, Some(required)) => {
                    warnings.push(format!(
                        "{at} spells its required checks required; the gate's word is require"
                    ));
                    required
                }
                (None, None) => Vec::new(),
            };
            let policy_line = r.policy.as_ref().map(|p| line_at(text, p.span().start));
            let policy = match r.policy.as_ref().map(|p| p.get_ref().as_str()) {
                None | Some("auto") => Promotion::Auto,
                Some("manual") => Promotion::Manual,
                Some(other) => {
                    bail!("{at} policy is {other:?}; it may be \"auto\" or \"manual\"")
                }
            };
            // A member id is compared exactly with an approval's approver,
            // so an empty one could never be matched.
            let approvers = r.approvers.unwrap_or_default();
            if approvers.iter().any(|a| a.is_empty()) {
                bail!("{at} approvers names an empty member id; name each approver by their member id");
            }
            // An auto gate asks for no approval, so a number there is
            // refused before its value is read; the bound counts each
            // member id once, since a file that names an approver twice
            // reads today and a gate is read from its branch's own revision
            // (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`,
            // `a-branchs-gate-is-read-from-its-current-revision@69972742d595`).
            let approvals = match r.approvals {
                None => d.approvals,
                Some(n) if policy == Promotion::Auto => bail!(
                    "{at} approvals is {n}, but its policy is \"auto\", which asks for no \
                     approval; set policy = \"manual\" or remove approvals"
                ),
                Some(n) if n < 1 => bail!("{at} approvals is {n}; it must be at least 1"),
                Some(n) => {
                    let named = approvers.iter().collect::<BTreeSet<_>>().len();
                    if named > 0 && n as usize > named {
                        let noun = if named == 1 { "approver" } else { "approvers" };
                        bail!("{at} approvals is {n}, more than the {named} {noun} it names");
                    }
                    n as usize
                }
            };
            let require_lines = require
                .iter()
                .map(|e| line_at(text, e.span().start))
                .collect();
            // The suite's command is named by its check.
            let check = |name: String| match suite == Some(&name) {
                true => command_check(&name),
                false => name,
            };
            let mut after_merge: Vec<String> = Vec::new();
            for name in r.after_merge.unwrap_or_default().into_iter().map(check) {
                if !after_merge.contains(&name) {
                    after_merge.push(name);
                }
            }
            branches.push((
                pattern,
                Rules {
                    require: require.into_iter().map(|e| check(e.into_inner())).collect(),
                    require_lines,
                    after_merge,
                    policy,
                    policy_line,
                    approvers,
                    approvals,
                    parallel,
                    batch: r.batch.unwrap_or(d.batch),
                    follow_base: r.follow_base.unwrap_or(d.follow_base),
                    flaky,
                    timeout,
                    hold,
                    release_retries,
                    trust,
                    signed,
                    pushes: signed && form.cache.is_some(),
                    // Set once `[quarantine]` is read, below.
                    quarantine: false,
                    confined,
                    systems: systems_all,
                    systems_for,
                    claims,
                    remote: r.remote,
                    unkept: pull_requests.is_some() && signers.is_empty(),
                    pull_requests,
                    // Set once `[costs]` is read, below.
                    costs: BTreeMap::new(),
                    // Set once `[runs_on]` is read, below.
                    runs_on: BTreeMap::new(),
                    stands: BTreeMap::new(),
                },
            ));
        }
        let landing_subject = form
            .landing
            .subject
            .unwrap_or_else(|| LANDING_SUBJECT.into());
        let mut rest = landing_subject.as_str();
        while let Some(i) = rest.find('{') {
            let close = rest[i..]
                .find('}')
                .ok_or_else(|| anyhow!("[landing] subject {landing_subject:?} leaves a {{ open"))?;
            let name = &rest[i + 1..i + close];
            if !["id", "from", "agent", "to"].contains(&name) {
                bail!("[landing] subject names {{{name}}}; it may name {{id}}, {{from}}, {{agent}} and {{to}}");
            }
            rest = &rest[i + close + 1..];
        }
        if landing_subject.trim().is_empty() || landing_subject.contains('\n') {
            bail!("[landing] subject must be one line");
        }
        let preview = form.preview.map(preview).transpose()?;
        let quarantine = form.quarantine.map(quarantine_gate).transpose()?;
        for (_, rules) in &mut branches {
            rules.quarantine = quarantine.is_some();
        }
        let cache = form.cache.map(cache).transpose()?;
        let costs = costs(form.costs)?;
        for (_, rules) in &mut branches {
            rules.costs = costs.clone();
        }
        // Eleven repositories' files write the old name, and a gate is read
        // from its branch's own revision, so refusing it would stop every
        // landing before any file could change: it is read as `[runs_on]`,
        // with a warning, and a policy that writes both is refused.
        let (table, written) = match (form.runs_on, form.place) {
            (Some(_), Some(_)) => bail!(
                "the policy writes both [runs_on] and [place], two names of one table; the \
                 table's name is [runs_on], so move each entry there and remove [place]"
            ),
            (None, Some(t)) => {
                warnings.push("[place] is named [runs_on]; rename the table".to_string());
                ("[place]", t)
            }
            (t, None) => ("[runs_on]", t.unwrap_or_default()),
        };
        let (runs_on, absent) = runs_on(table, written, &pools)?;
        let stands: BTreeMap<String, BTreeSet<CheckPlace>> = signers
            .iter()
            .map(|(name, s)| {
                let pools = pools
                    .iter()
                    .filter(|p| p.signer == *name)
                    .map(|p| CheckPlace::Pool(p.name.clone()));
                let hosts = s.is_hosts().then_some(CheckPlace::Hosts);
                (name.clone(), pools.chain(hosts).collect())
            })
            .collect();
        for (pattern, rules) in &mut branches {
            rules.runs_on = runs_on.clone();
            rules.stands = stands.clone();
            no_check_left_no_place(table, pattern, rules, &absent)?;
        }
        faults.extend(absent);
        held_by_the_store(&branches, &pools, &systems)?;
        Ok(Policy {
            tests,
            checkout,
            limits,
            branches,
            landing_subject,
            preview,
            systems,
            signers,
            pools,
            quarantine,
            costs,
            runs_on,
            cache,
            warnings,
            faults,
        })
    }

    /// The policy only as far as guarding needs, which is as far as
    /// deciding which remote a branch is on needs: each `[branches]`
    /// pattern in the order written, with the default gate and its
    /// `remote`, and the names `[signers]` gives, so that
    /// `signers.is_empty()` says what it says in [`Policy::parse`]. Every
    /// other table and field, known or not, is passed over, and the rest
    /// of the policy is its defaults. It has two callers, branch protection
    /// (`the-protection-passes-what-it-cannot-read-said-once`) and the
    /// routing of a branch to its remote
    /// (`the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`);
    /// the policy is read whole, with [`Policy::parse`], at the revision a
    /// branch's gate is read from.
    pub fn guarding(text: &str) -> Result<Policy> {
        let form: GuardingForm = from_toml(text).context("reading .config/sluice.toml")?;
        let mut written: Vec<_> = form.branches.into_iter().collect();
        written.sort_by_key(|(p, _)| p.span().start);
        let mut branches = Vec::new();
        for (pattern, table) in written {
            let pattern = pattern.into_inner();
            let at = format!("[branches.\"{pattern}\"]");
            let toml::Value::Table(mut table) = table else {
                bail!("{at} must be a table, not {}", table.type_str());
            };
            let remote = match table.remove("remote") {
                None => None,
                Some(toml::Value::String(r)) => Some(r),
                Some(v) => bail!("{at} remote must be the name of a git remote, not {v}"),
            };
            branches.push((
                pattern,
                Rules {
                    remote,
                    ..Rules::default()
                },
            ));
        }
        let signers = match form.signers {
            None => BTreeMap::new(),
            // Its identity and claims passed over: guarding verifies no run.
            Some(toml::Value::Table(t)) => t
                .into_iter()
                .map(|(name, _)| {
                    let signer = Signer {
                        identity: (String::new(), Setting::List(Vec::new())),
                        confined: false,
                        systems: None,
                    };
                    (name, signer)
                })
                .collect(),
            Some(v) => bail!("[signers] must be a table of signers, not {}", v.type_str()),
        };
        Ok(Policy {
            tests: Settings::new(),
            checkout: Settings::new(),
            limits: Limits::default(),
            branches,
            landing_subject: LANDING_SUBJECT.into(),
            preview: None,
            systems: BTreeMap::new(),
            signers,
            pools: Vec::new(),
            quarantine: None,
            costs: BTreeMap::new(),
            runs_on: BTreeMap::new(),
            cache: None,
            warnings: Vec::new(),
            faults: Vec::new(),
        })
    }

    /// The gate for `branch`: an exact name before any pattern, then the
    /// pattern with the most literal characters. `None` when no table
    /// names the branch, which is then not sluice's to land on.
    /// A branch that takes pull requests on records each host keeps is
    /// refused alone, with [`NoIntake`]'s words
    /// (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
    pub fn rules_for(&self, branch: &str) -> Result<Option<&Rules>> {
        let Some(i) = self.table_for(branch)? else {
            return Ok(None);
        };
        let rules = &self.branches[i].1;
        if rules.unkept {
            return Err(NoIntake {
                branch: branch.to_string(),
                remote: rules.remote.clone().unwrap_or_default(),
            }
            .into());
        }
        Ok(Some(rules))
    }

    /// The remote the table that gives `branch` its gate names, whatever
    /// [`Policy::rules_for`] refuses of the table: what routing reads
    /// (`the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`).
    pub fn remote_of(&self, branch: &str) -> Result<Option<String>> {
        Ok(self
            .table_for(branch)?
            .and_then(|i| self.branches[i].1.remote.clone()))
    }

    /// Which of the `[branches]` tables, in the order written, gives
    /// `branch` its gate, as `rules_for` chooses it.
    pub fn table_for(&self, branch: &str) -> Result<Option<usize>> {
        let closest = self.tables_for(branch);
        if closest.len() > 1 {
            let patterns: Vec<String> = closest
                .iter()
                .map(|i| format!("{:?}", self.branches[*i].0))
                .collect();
            bail!(
                "{branch} matches more than one [branches] pattern equally closely: {}",
                patterns.join(", ")
            );
        }
        Ok(closest.first().copied())
    }

    /// The tables whose patterns match `branch` most closely: none, the one
    /// that gives it its gate, or more than one where they tie.
    pub(crate) fn tables_for(&self, branch: &str) -> Vec<usize> {
        if let Some(i) = self.branches.iter().position(|(p, _)| p == branch) {
            return vec![i];
        }
        self.closest((0..self.branches.len()).filter(|i| {
            let p = &self.branches[*i].0;
            p.contains('*') && glob(p, branch)
        }))
    }

    /// The branch that a table names and that `branch` is where names are
    /// joined as `spelling` joins them: a table's whole name before any
    /// pattern, then the pattern with the most literal characters, its own
    /// letters in place of `branch`'s. `None` where no table names one.
    pub fn spelled(&self, branch: &str, spelling: Spelling) -> Option<String> {
        let patterns = || self.branches.iter().map(|(p, _)| p);
        if let Some(name) = patterns().find(|p| !p.contains('*') && spelling.same(p, branch)) {
            return Some(name.clone());
        }
        let literal = |p: &str| p.chars().filter(|c| *c != '*').count();
        patterns()
            .filter(|p| p.contains('*'))
            .filter_map(|p| Some((literal(p), aligned(p, branch, spelling)?)))
            .reduce(|best, next| if next.0 > best.0 { next } else { best })
            .map(|(_, name)| name)
    }

    /// Of `matching`, the tables whose patterns match one branch, those with
    /// the most literal characters: one, or more than one where they tie.
    fn closest(&self, matching: impl Iterator<Item = usize>) -> Vec<usize> {
        let mut best: Vec<usize> = Vec::new();
        let mut most = 0;
        for i in matching {
            let weight = self.branches[i].0.chars().filter(|c| *c != '*').count();
            if best.is_empty() || weight > most {
                best = vec![i];
                most = weight;
            } else if weight == most {
                best.push(i);
            }
        }
        best
    }

    /// A shortest branch for each `[branches]` table that gives one its
    /// gate, and each two patterns that tie as the closest of some branch,
    /// with a shortest such branch: what [`Policy::table_for`] answers over
    /// every branch there could be, found by one walk of every pattern at
    /// once. A policy whose patterns take more than [`WALK_STATES`] states to
    /// compare is refused, so none can hang a host.
    pub fn governed(&self) -> Result<Governed> {
        let walk = Walk::of(self.branches.iter().map(|(p, _)| p.as_str()));
        let mut found = Governed::default();
        // Each state reached, with the one it was reached from and by which
        // character. The walk is breadth first, so the first name that
        // reaches a state is a shortest one.
        let mut names: Vec<(usize, char)> = vec![(0, '/')];
        let mut seen: BTreeSet<(Vec<u64>, bool)> = BTreeSet::new();
        // No branch starts or ends with a `/`, or holds two in a row.
        let start = (walk.start(), true);
        seen.insert(start.clone());
        let mut queue = std::collections::VecDeque::from([(0, start)]);
        while let Some((at, (places, after_slash))) = queue.pop_front() {
            if !after_slash {
                let matching = walk.matching(&places);
                let exact = matching
                    .iter()
                    .copied()
                    .find(|i| !self.branches[*i].0.contains('*'));
                let closest = match exact {
                    Some(i) => vec![i],
                    None => self.closest(matching.into_iter()),
                };
                let name = || {
                    let mut name = Vec::new();
                    let mut n = at;
                    while n != 0 {
                        name.push(names[n].1);
                        n = names[n].0;
                    }
                    name.iter().rev().collect::<String>()
                };
                if let [i] = closest[..] {
                    found.tables.entry(i).or_insert_with(&name);
                }
                for (n, a) in closest.iter().enumerate() {
                    for b in &closest[n + 1..] {
                        found.ties.entry((*a, *b)).or_insert_with(&name);
                    }
                }
            }
            for c in walk.letters.iter().copied() {
                if c == '/' && after_slash {
                    continue;
                }
                let next = walk.step(&places, c);
                // No pattern matches a name that begins so.
                if next.iter().all(|w| *w == 0) {
                    continue;
                }
                let next = (next, c == '/');
                if !seen.insert(next.clone()) {
                    continue;
                }
                if seen.len() > WALK_STATES {
                    bail!(
                        "its {} [branches] patterns are too many to compare: whether two of \
                         them match one branch as closely could not be read",
                        self.branches.len()
                    );
                }
                names.push((at, c));
                queue.push_back((names.len() - 1, next));
            }
        }
        Ok(found)
    }
}

/// How many states [`Policy::governed`] walks before it refuses the policy.
const WALK_STATES: usize = 100_000;

/// What [`Policy::governed`] found, each table by its place in
/// [`Policy::branches`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Governed {
    /// Each table that gives some branch its gate, with a shortest such
    /// branch.
    pub tables: BTreeMap<usize, String>,
    /// Each two tables whose patterns match some branch equally closely, and
    /// none more closely, with a shortest such branch.
    pub ties: BTreeMap<(usize, usize), String>,
}

/// Every pattern walked at once, one character of a name at a time: each
/// place of each pattern is a bit, the places of the patterns one after
/// another, the last of each the pattern matched whole.
struct Walk {
    /// The characters a name is walked by: one that no pattern writes,
    /// standing for every such character, `/`, and each a pattern writes.
    letters: Vec<char>,
    /// For each literal character, the places it is written at.
    literals: BTreeMap<char, Vec<u64>>,
    /// The places of each `*`.
    stars: Vec<u64>,
    /// Each pattern's first and last place.
    ends: Vec<(usize, usize)>,
}

impl Walk {
    fn of<'p>(patterns: impl Iterator<Item = &'p str>) -> Walk {
        let patterns: Vec<Vec<char>> = patterns.map(|p| p.chars().collect()).collect();
        let places: usize = patterns.iter().map(|p| p.len() + 1).sum();
        let none = vec![0u64; places.div_ceil(64)];
        let mut walk = Walk {
            letters: Vec::new(),
            literals: BTreeMap::new(),
            stars: none.clone(),
            ends: Vec::new(),
        };
        let mut at = 0;
        for p in &patterns {
            for (n, c) in p.iter().enumerate() {
                let on = match c {
                    '*' => &mut walk.stars,
                    c => walk.literals.entry(*c).or_insert_with(|| none.clone()),
                };
                on[(at + n) / 64] |= 1 << ((at + n) % 64);
            }
            walk.ends.push((at, at + p.len()));
            at += p.len() + 1;
        }
        let other = ('a'..='z')
            .rev()
            .chain('0'..='9')
            .chain('\u{e000}'..)
            .find(|c| !walk.literals.contains_key(c))
            .expect("a character no pattern writes");
        walk.letters = [other, '/']
            .into_iter()
            .chain(walk.literals.keys().copied().filter(|c| *c != '/'))
            .collect();
        walk
    }

    /// Where every pattern stands before a name's first character.
    fn start(&self) -> Vec<u64> {
        let mut places = vec![0; self.stars.len()];
        for (first, _) in &self.ends {
            places[first / 64] |= 1 << (first % 64);
        }
        self.past_stars(places)
    }

    /// Where the patterns stand after `c`, from `places`: past each literal
    /// `c`, and still at each `*`, which never takes a `/`.
    fn step(&self, places: &[u64], c: char) -> Vec<u64> {
        let mut next = match self.literals.get(&c) {
            Some(on) => up(places, on),
            None => vec![0; places.len()],
        };
        if c != '/' {
            for (n, w) in next.iter_mut().enumerate() {
                *w |= places[n] & self.stars[n];
            }
        }
        self.past_stars(next)
    }

    /// `places`, with those past each `*` they stand at, which may take
    /// nothing.
    fn past_stars(&self, mut places: Vec<u64>) -> Vec<u64> {
        loop {
            let past = up(&places, &self.stars);
            let mut more = false;
            for (w, p) in places.iter_mut().zip(past) {
                more |= p & !*w != 0;
                *w |= p;
            }
            if !more {
                return places;
            }
        }
    }

    /// The patterns that `places` matches whole.
    fn matching(&self, places: &[u64]) -> Vec<usize> {
        (0..self.ends.len())
            .filter(|i| {
                let last = self.ends[*i].1;
                places[last / 64] & (1 << (last % 64)) != 0
            })
            .collect()
    }
}

/// The places after each of `places` that is `on`.
fn up(places: &[u64], on: &[u64]) -> Vec<u64> {
    let mut carry = 0;
    places
        .iter()
        .zip(on)
        .map(|(p, o)| {
            let at = p & o;
            let next = at << 1 | carry;
            carry = at >> 63;
            next
        })
        .collect()
}

/// `[preview]`, its command and the shape of its addresses checked.
fn preview(form: PreviewForm) -> Result<Preview> {
    let command = match form.command {
        None => bail!("[preview] names no command"),
        Some(toml::Value::String(s)) if !s.trim().is_empty() => {
            vec!["/bin/sh".into(), "-c".into(), s]
        }
        Some(toml::Value::Array(xs)) if !xs.is_empty() => xs
            .into_iter()
            .map(|x| match x {
                toml::Value::String(s) => Ok(s),
                other => bail!("[preview] command must list strings, not {other}"),
            })
            .collect::<Result<_>>()?,
        Some(_) => bail!("[preview] command must be a string or a list, the command first"),
    };
    for (label, template) in &form.addresses {
        let mut rest = template.as_str();
        while let Some(i) = rest.find('{') {
            let close = rest[i..].find('}').ok_or_else(|| {
                anyhow!("[preview] addresses {label} = {template:?} leaves a {{ open")
            })?;
            let inner = &rest[i + 1..i + close];
            match inner.split_once('.') {
                Some(("name" | "port", port)) if !port.is_empty() => {}
                _ => bail!(
                    "[preview] addresses {label} names {{{inner}}}; it may name {{name.<port>}} and {{port.<port>}}"
                ),
            }
            rest = &rest[i + close + 1..];
        }
    }
    let timeout = match form.timeout.as_deref() {
        None => None,
        Some(t) => Some(parse_duration(t).context("[preview] timeout")?),
    };
    Ok(Preview {
        command,
        addresses: form.addresses,
        timeout,
    })
}

/// A profile's table: each value a string, a number, a list of strings,
/// or an array of tables whose values are strings or lists of strings.
fn settings(table: BTreeMap<String, toml::Value>, section: &str) -> Result<Settings> {
    let mut out = Settings::new();
    for (k, v) in table {
        let setting = match v {
            toml::Value::String(s) => Setting::Text(s),
            // A number is its digits; the profile that reads it parses them.
            toml::Value::Integer(n) => Setting::Text(n.to_string()),
            toml::Value::Array(xs) if !xs.is_empty() && xs.iter().all(|x| x.is_table()) => {
                Setting::Tables(
                    xs.into_iter()
                        .map(|x| {
                            let toml::Value::Table(t) = x else {
                                unreachable!("every entry is a table")
                            };
                            let t: BTreeMap<String, toml::Value> = t.into_iter().collect();
                            if let Some((n, v)) = t.iter().find(|(_, v)| v.is_integer()) {
                                bail!("{section} [[{k}]] {n} must be a string or a list of strings, not {v}");
                            }
                            let inner = settings(t, &format!("{section} [[{k}]]"))?;
                            if inner.values().any(|s| matches!(s, Setting::Tables(_))) {
                                bail!("{section} [[{k}]] holds strings and lists of strings only");
                            }
                            Ok(inner)
                        })
                        .collect::<Result<_>>()?,
                )
            }
            toml::Value::Array(xs) => Setting::List(
                xs.into_iter()
                    .map(|x| match x {
                        toml::Value::String(s) => Ok(s),
                        // A number is its digits, as on its own.
                        toml::Value::Integer(n) => Ok(n.to_string()),
                        other => bail!("{section} {k} must list strings, not {other}"),
                    })
                    .collect::<Result<_>>()?,
            ),
            other => bail!(
                "{section} {k} must be a string, a number, a list of strings or an array of tables, not {other}"
            ),
        };
        out.insert(k, setting);
    }
    Ok(out)
}

/// A list of strings.
fn strings(v: toml::Value, at: &str) -> Result<Vec<String>> {
    match v {
        toml::Value::Array(xs) => xs
            .into_iter()
            .map(|x| match x {
                toml::Value::String(s) => Ok(s),
                other => bail!("{at} must list strings, not {other}"),
            })
            .collect(),
        other => bail!("{at} must be a list of strings, not {other}"),
    }
}

/// Each kind of pool and the kind of signer it signs as: a forge's job
/// keylessly as its workflow, and a pool of hosts by its machines' own keys,
/// which the signer lists, and a pool on CodeBuild by a key of AWS's key
/// service, which its sign project alone can use
/// (`a-pools-type-decides-its-signers-type@37b660681d7e`).
pub const POOL_SIGNERS: &[(&str, &str)] = &[("github", "github"), (CODEBUILD, KMS), (HOSTS, "ssh")];

/// The kind of a pool on AWS CodeBuild.
pub const CODEBUILD: &str = "codebuild";

/// The key of a CodeBuild pool's kind, as a policy that was read holds it, that
/// has the ARN of its signer's key.
pub const POOL_KEY: &str = "key";

/// The kind of a signer whose identity is a key of AWS's key service.
pub const KMS: &str = "kms";

/// The bytes of a P-256 key's public half, as AWS gives it.
const PUBLIC_BYTES: usize = 91;

/// The most characters of a CodeBuild pool's name: it leaves room for the
/// account and the longest region in a bucket's 63.
const POOL_NAME_MOST: usize = 30;

/// `all`, as a sentence lists them.
fn joined(all: impl Iterator<Item = String>) -> String {
    let mut all: Vec<String> = all.collect();
    match all.pop() {
        Some(last) if !all.is_empty() => format!("{} and {last}", all.join(", ")),
        last => last.unwrap_or_default(),
    }
}

/// The ARN of a key of AWS's key service, in its parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyArn {
    pub partition: String,
    pub region: String,
    pub account: String,
    /// The key's id.
    pub key: String,
}

impl KeyArn {
    /// The parts of `text`, `None` where it is no key's ARN: an alias, which
    /// can be pointed at another key, is none
    /// (`a-signers-name-names-one-key-and-never-moves@5a406da09a24`).
    pub fn read(text: &str) -> Option<KeyArn> {
        let parts: Vec<&str> = text.split(':').collect();
        let ["arn", partition, "kms", region, account, key] = parts[..] else {
            return None;
        };
        let key = key.strip_prefix("key/")?;
        let account_is = account.len() == 12 && account.bytes().all(|b| b.is_ascii_digit());
        let id = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
        let known = (partition == "aws" || partition.starts_with("aws-"))
            && aws_name(partition)
            && aws_name(region)
            && account_is
            && !key.is_empty()
            && key.bytes().all(id);
        known.then(|| KeyArn {
            partition: partition.into(),
            region: region.into(),
            account: account.into(),
            key: key.into(),
        })
    }
}

/// The identity of a `kms` signer: its key, with the key's public half.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KmsKey {
    /// The key's ARN, as the policy writes it.
    pub text: String,
    pub arn: KeyArn,
    /// The key's public half, in base64.
    pub public: String,
}

impl KmsKey {
    /// The key that `identity`, a `kms` signer's as a policy holds it, names.
    pub fn of(identity: &(String, Setting)) -> Result<KmsKey> {
        let table = match &identity.1 {
            Setting::Tables(t) if identity.0 == KMS => t.first(),
            _ => None,
        };
        let text = |key: &str| match table.and_then(|t| t.get(key)) {
            Some(Setting::Text(v)) => Ok(v.clone()),
            _ => bail!(
                "a {} signer's identity is no key of a {KMS} signer",
                identity.0
            ),
        };
        let arn = text("arn")?;
        Ok(KmsKey {
            arn: KeyArn::read(&arn).with_context(|| format!("{arn} is no key's ARN"))?,
            text: arn,
            public: text("public")?,
        })
    }
}

/// Whether `text` is one of AWS's names: lower-case letters, digits and
/// dashes, a letter first.
fn aws_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

/// The one identity that a `kms` signer's `kms` and `public` are.
fn kms_identity(kms: Setting, public: Option<toml::Value>, at: &str) -> Result<Setting> {
    use base64::Engine as _;
    let arn = match kms {
        Setting::Text(arn) if KeyArn::read(&arn).is_some() => arn,
        Setting::Text(other) => bail!(
            "{at} {KMS} is {other:?}, which is no key's ARN; give the ARN of the key, \
             arn:aws:kms:<region>:<account>:key/<id>, and no alias, which can be pointed at \
             another key"
        ),
        _ => bail!("{at} {KMS} must be the ARN of a key"),
    };
    let public = match public {
        Some(toml::Value::String(p)) => p,
        Some(v) => bail!("{at} public must be the key's public half in base64, not {v}"),
        None => bail!("{at} names a {KMS} key and no public, the key's public half in base64"),
    };
    let decoded = base64::engine::general_purpose::STANDARD.decode(&public);
    if decoded.map_or(0, |b| b.len()) != PUBLIC_BYTES {
        bail!("{at} public is not the public half of a P-256 key in base64");
    }
    Ok(Setting::Tables(vec![Settings::from([
        ("arn".into(), Setting::Text(arn)),
        ("public".into(), Setting::Text(public)),
    ])]))
}

/// The region of the pool on CodeBuild that `kind` names, once its keys, its
/// name and its `runners` are each in their form.
fn codebuild_pool(kind: &Setting, runners: &BTreeMap<String, String>, at: &str) -> Result<String> {
    let table = match kind {
        Setting::Tables(t) if t.len() == 1 => &t[0],
        _ => bail!("{at} {CODEBUILD} must be a table with region and pool"),
    };
    if let Some(key) = table.keys().find(|k| !matches!(&k[..], "region" | "pool")) {
        bail!("{at} {CODEBUILD} takes region and pool, and names {key}");
    }
    let text = |key: &str| match table.get(key) {
        Some(Setting::Text(v)) => Ok(v.as_str()),
        Some(_) => bail!("{at} {CODEBUILD} {key} must be a string"),
        None => bail!("{at} {CODEBUILD} names no {key}"),
    };
    let (region, pool) = (text("region")?, text("pool")?);
    if !aws_name(region) {
        bail!("{at} {CODEBUILD} region is {region:?}, which is no region of AWS");
    }
    if !aws_name(pool) || pool.len() > POOL_NAME_MOST {
        bail!(
            "{at} {CODEBUILD} pool is {pool:?}; a pool's name is up to {POOL_NAME_MOST} \
             lower-case letters, digits and dashes, a letter first"
        );
    }
    let form = |r: &str| {
        r.starts_with(|c: char| c.is_ascii_alphanumeric())
            && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if let Some((system, runner)) = runners.iter().find(|(_, r)| !form(r)) {
        bail!(
            "{at} runners.{system} is {runner:?}; a run machine's name is letters, digits and \
             dashes"
        );
    }
    Ok(region.into())
}

/// The kinds that sluice knows, `of` each pair of [`POOL_SIGNERS`].
fn kinds(of: impl Fn(&(&'static str, &'static str)) -> &'static str) -> String {
    joined(POOL_SIGNERS.iter().map(|pair| of(pair).to_string()))
}

/// `[pools.<name>] hosts = {}`, in the pool's `table`: a pool of hosts takes
/// no key in `hosts`, and no `runners` and no `setup` beside it, each
/// refused naming the pool and the key.
fn pool_of_hosts(table: &BTreeMap<String, toml::Value>, at: &str) -> Result<()> {
    match table.get(HOSTS) {
        Some(toml::Value::Table(t)) => {
            if let Some(key) = t.keys().next() {
                bail!("{at} {HOSTS} takes no key, and names {key}; write {HOSTS} = {{}}");
            }
        }
        Some(v) => bail!("{at} {HOSTS} must be an empty table, {HOSTS} = {{}}, not {v}"),
        None => {}
    }
    for (key, why) in [
        (
            "runners",
            "a machine's systems are those the pool's signer may claim",
        ),
        ("setup", "a machine's tools are its own"),
    ] {
        if table.contains_key(key) {
            bail!("{at} is a pool of hosts, which takes no {key}: {why}");
        }
    }
    Ok(())
}

/// The one key left in a signer's or a pool's table, for its profile: a
/// string, a list of strings or a table of them.
fn one(table: BTreeMap<String, toml::Value>, at: &str, what: &str) -> Result<(String, Setting)> {
    let mut keys = table.into_iter();
    let Some((k, v)) = keys.next() else {
        bail!("{at} names no {what}");
    };
    if let Some((other, _)) = keys.next() {
        bail!("{at} names more than one {what}: {k} and {other}; it names one");
    }
    let setting = match v {
        toml::Value::String(s) => Setting::Text(s),
        toml::Value::Table(t) => Setting::Tables(vec![settings(
            t.into_iter().collect(),
            &format!("{at} {k}"),
        )?]),
        v @ toml::Value::Array(_) => Setting::List(strings(v, &format!("{at} {k}"))?),
        other => bail!("{at} {k} must be a string, a list of strings or a table, not {other}"),
    };
    Ok((k, setting))
}

/// `; [systems] names a, b`, or nothing when there are none.
fn listed<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let names: Vec<&str> = names.map(String::as_str).collect();
    if names.is_empty() {
        String::new()
    } else {
        format!(": {}", names.join(", "))
    }
}

/// The line, counted from one, that byte `at` of `text` is on.
pub(crate) fn line_at(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count() + 1
}

/// `[costs]` as written: each key a check, a task, a pattern of tasks or a
/// `#tag`, and each value its `cores`, a whole number of at least 1, and
/// optionally its `memory`, a size. A cost with no `cores`, cores below 1,
/// a size that does not read or a key it does not know is refused, naming
/// `[costs]` and the check.
fn costs(table: BTreeMap<String, toml::Value>) -> Result<BTreeMap<String, Cost>> {
    let mut costs = BTreeMap::new();
    for (check, value) in table {
        let at = format!("[costs] {check:?}");
        if check.trim().is_empty() {
            bail!("[costs] has a key that names no check; name a task, a pattern or a #tag");
        }
        let toml::Value::Table(mut cost) = value else {
            bail!(
                "{at} must be a table such as {{ cores = 2, memory = \"4G\" }}, not {}",
                value.type_str()
            );
        };
        let cores = match cost.remove("cores") {
            None => bail!(
                "{at} gives no cores: a cost gives cores, a whole number of at least 1, and may \
                 give memory"
            ),
            Some(toml::Value::Integer(n)) if n >= 1 => n as usize,
            Some(v) => bail!("[costs] cores for {check} must be at least 1, not {v}"),
        };
        let memory = match cost.remove("memory") {
            None => 0,
            Some(toml::Value::String(m)) => {
                parse_size(&m).with_context(|| format!("[costs] memory for {check}"))?
            }
            Some(v) => bail!("[costs] memory for {check} is {v}, not a size such as \"12G\""),
        };
        if let Some(key) = cost.keys().next() {
            bail!("{at} takes no {key}; a cost gives cores and memory");
        }
        costs.insert(check, Cost { cores, memory });
    }
    Ok(costs)
}

/// `[runs_on]` as written, under the name `name` that the file gives the
/// table, `[place]` its old one: each key a check, a task, a pattern of tasks or a
/// `#tag`, and each value the list of places it may run in, `"hosts"` for
/// the branch's hosts or the name of one of `pools`. A value that is not a
/// list of names, an empty list, a name that is neither, a name twice, an
/// empty key, and `"hosts"` where a pool is named `hosts` are refused,
/// naming the table and the check
/// (`a-policy-lists-where-a-check-may-run@840893b4924b`). A pool that is not
/// there is a [`Fault`] beside the lists: its list is read without it, and
/// one that names no other place is empty, so its check runs nowhere.
#[allow(clippy::type_complexity)]
fn runs_on(
    name: &str,
    table: BTreeMap<String, toml::Value>,
    pools: &[Pool],
) -> Result<(BTreeMap<String, Vec<CheckPlace>>, Vec<Fault>)> {
    let mut runs_on = BTreeMap::new();
    let mut absent: Vec<Fault> = Vec::new();
    for (check, value) in table {
        let at = format!("{name} {check:?}");
        if check.trim().is_empty() {
            bail!("{name} has a key that names no check; name a task, a pattern or a #tag");
        }
        let toml::Value::Array(names) = value else {
            bail!(
                "{at} must be a list of places such as [\"{HOSTS}\", \"<pool>\"], not {}",
                value.type_str()
            );
        };
        if names.is_empty() {
            bail!(
                "{at} lists no place, so the check could run nowhere; list \"{HOSTS}\" or a \
                 pool of the policy"
            );
        }
        let mut list: Vec<CheckPlace> = Vec::new();
        let mut lacks: Vec<String> = Vec::new();
        for name in names {
            let toml::Value::String(name) = name else {
                bail!("{at} must list the names of places, not {name}");
            };
            let p = if name == HOSTS {
                if pools.iter().any(|p| p.name == HOSTS) {
                    bail!(
                        "{at} names \"{HOSTS}\", which could mean the branch's hosts or the pool \
                         [pools.{HOSTS}]; rename the pool hosts"
                    );
                }
                CheckPlace::Hosts
            } else if pools.iter().any(|p| p.name == name) {
                CheckPlace::Pool(name)
            } else {
                if lacks.contains(&name) {
                    bail!("{at} names {name} twice");
                }
                let pool_names: Vec<String> = pools.iter().map(|p| p.name.clone()).collect();
                absent.push(Fault {
                    key: at.clone(),
                    why: format!(
                        "{at} names {name:?}, which is neither \"{HOSTS}\" nor a pool of the \
                         policy; {}",
                        if pool_names.is_empty() {
                            "the policy names no pool".to_owned()
                        } else {
                            format!("its pools are{}", listed(pool_names.iter()))
                        }
                    ),
                    absent: Some(AbsentPool {
                        check: check.clone(),
                        pool: name.clone(),
                    }),
                });
                lacks.push(name);
                continue;
            };
            if list.contains(&p) {
                bail!("{at} names {p} twice");
            }
            list.push(p);
        }
        runs_on.insert(check, list);
    }
    Ok((runs_on, absent))
}

/// Refuses `rules`, the gate of the branches `pattern` names, where it
/// requires a check that the keys naming it, of the table the file names
/// `table`, leave no place in common: the check could never run, and every combination of the branch
/// would end with no outcome. The refusal names the branch, the check and
/// each of those keys. A check that a list of `absent` names is passed by:
/// it lacks a pool that is not there, which is its list's own fault.
fn no_check_left_no_place(
    table: &str,
    pattern: &str,
    rules: &Rules,
    absent: &[Fault],
) -> Result<()> {
    let lacks = |check: &str| {
        let mut lists = absent.iter().filter_map(|f| f.absent.as_ref());
        lists.any(|a| names(&a.check, check))
    };
    for check in rules.require.iter().filter(|c| !lacks(c)) {
        if rules.places_of(check).is_some_and(|p| p.is_empty()) {
            let keys: Vec<String> = rules
                .place_keys_of(check)
                .into_iter()
                .map(|(key, list)| {
                    let list: Vec<String> = list
                        .iter()
                        .map(|p| format!("{:?}", p.to_string()))
                        .collect();
                    format!("{key:?} = [{}]", list.join(", "))
                })
                .collect();
            bail!(
                "[branches.\"{pattern}\"] requires {check}, which {table} leaves no place in \
                 common, so it could run nowhere: {}",
                keys.join(" and ")
            );
        }
    }
    Ok(())
}

/// Whether the key `key`, of `[costs]` or of any table that names checks
/// by task, pattern or tag, names the check `check` as a run holds it: the
/// same task or tag, a pattern that matches it, or the command that the
/// check is named by ([`command_check`]). The one matcher of a key to a
/// check.
pub fn names(key: &str, check: &str) -> bool {
    key == check || (key.contains('*') && glob(key, check)) || command_check(key) == check
}

/// Refuses a name of the policy that no event of sluice's can hold: it is
/// never changed, so nothing of the branch could be written.
fn held_by_the_store(
    branches: &[(String, Rules)],
    pools: &[Pool],
    systems: &BTreeMap<String, System>,
) -> Result<()> {
    let asked =
        |field: String, name: &str| crate::told::asked(&field, name).map_err(|e| anyhow!(e));
    for (pattern, rules) in branches {
        asked("a pattern of [branches]".into(), pattern)?;
        let at = format!("[branches.\"{pattern}\"]");
        for check in &rules.require {
            asked(format!("{at} require: a check"), check)?;
        }
        for check in &rules.after_merge {
            asked(format!("{at} after_merge: a check"), check)?;
        }
        for approver in &rules.approvers {
            asked(format!("{at} approvers: a member id"), approver)?;
        }
    }
    for pool in pools {
        asked("the name of a pool of [pools]".into(), &pool.name)?;
        asked("the name of a signer of [signers]".into(), &pool.signer)?;
    }
    for system in systems.keys() {
        asked("the name of a system of [systems]".into(), system)?;
    }
    Ok(())
}

/// The most characters of a check's name in the store.
const CHECK_NAME: usize = 128;

/// The name of the one check that the suite `command` is, under `[tests]
/// runner = "command"`: the command, where the store takes it as a name. The
/// store takes one line of [`CHECK_NAME`] characters at most, with no path of
/// the computer and no secret. Any other command is named by its words with a
/// stand-in for each of those, on one line, cut where they are too long, and
/// by the start of their digest, so two long commands have two names.
pub fn command_check(command: &str) -> String {
    use sha2::{Digest as _, Sha256};
    let words = weir_words::clean(command, &weir_words::Known::default()).words;
    let fits = !words.is_empty() && !words.contains(['\n', '\r']);
    if fits && words.chars().count() <= CHECK_NAME {
        return words;
    }
    let digest = Sha256::digest(words.as_bytes());
    let digest: String = digest[..6].iter().map(|b| format!("{b:02x}")).collect();
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let room = CHECK_NAME - digest.len() - "… ()".chars().count();
    let kept: String = line.chars().take(room).collect();
    format!("{kept}… ({digest})")
}

/// `"512M"`, `"8G"`: bytes, in powers of 1024.
pub fn parse_size(text: &str) -> Result<u64> {
    let t = text.trim();
    let (digits, unit) = t.split_at(t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len()));
    let n: u64 = digits
        .parse()
        .map_err(|_| anyhow!("{text:?} is not a size such as \"8G\""))?;
    let scale: u64 = match unit {
        "K" => 1 << 10,
        "M" => 1 << 20,
        "G" => 1 << 30,
        "T" => 1 << 40,
        _ => bail!("{text:?} is not a size such as \"8G\""),
    };
    n.checked_mul(scale)
        .ok_or_else(|| anyhow!("{text:?} is too large"))
}

/// A size in bytes as [`parse_size`] reads it: `"64G"` or `"512M"` where it
/// is a whole number of its largest unit, else that unit with one decimal,
/// `"62.8G"`; `"0"` for none.
pub fn show_size(bytes: u64) -> String {
    let units = [
        ("T", 1u64 << 40),
        ("G", 1 << 30),
        ("M", 1 << 20),
        ("K", 1 << 10),
    ];
    match units.iter().find(|(_, scale)| bytes >= *scale) {
        None => bytes.to_string(),
        Some((unit, scale)) if bytes.is_multiple_of(*scale) => format!("{}{unit}", bytes / scale),
        Some((unit, scale)) => format!("{:.1}{unit}", bytes as f64 / *scale as f64),
    }
}

/// `*` matches any run of characters but `/`.
fn glob(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match p.split_first() {
            None => n.is_empty(),
            Some((b'*', rest)) => {
                let mut i = 0;
                loop {
                    if go(rest, &n[i..]) {
                        return true;
                    }
                    if i == n.len() || n[i] == b'/' {
                        return false;
                    }
                    i += 1;
                }
            }
            Some((c, rest)) => n.first() == Some(c) && go(rest, &n[1..]),
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

/// `name` with the letters of `pattern` where the pattern has any, where it
/// matches it as `spelling` joins names; `None` where it does not. `*` matches
/// as [`glob`] has it.
fn aligned(pattern: &str, name: &str, spelling: Spelling) -> Option<String> {
    if pattern.split('/').count() != name.split('/').count() {
        return None;
    }
    let parts = pattern.split('/').zip(name.split('/'));
    let parts: Option<Vec<String>> = parts.map(|(p, n)| aligned_part(p, n, spelling)).collect();
    Some(parts?.join("/"))
}

/// [`aligned`], of one part of a name between two `/`.
fn aligned_part(pattern: &str, name: &str, spelling: Spelling) -> Option<String> {
    let literals: Vec<&str> = pattern.split('*').collect();
    let [first, middle @ .., last] = &literals[..] else {
        return spelling.same(pattern, name).then(|| pattern.to_string());
    };
    let mut rest = &name[starts(name, first, spelling)?..];
    let ends = |i: &usize| spelling.same(&rest[*i..], last);
    let at = (0..=rest.len())
        .rev()
        .filter(|i| rest.is_char_boundary(*i))
        .find(ends)?;
    rest = &rest[..at];
    let mut out = first.to_string();
    for literal in middle {
        let found = (0..=rest.len())
            .filter(|i| rest.is_char_boundary(*i))
            .find_map(|i| Some((i, starts(&rest[i..], literal, spelling)?)));
        let (from, length) = found?;
        out.push_str(&rest[..from]);
        out.push_str(literal);
        rest = &rest[from + length..];
    }
    out.push_str(rest);
    out.push_str(last);
    Some(out)
}

/// How many bytes of `text`'s start are `literal`, as `spelling` joins names.
fn starts(text: &str, literal: &str, spelling: Spelling) -> Option<usize> {
    let literal = spelling.key(literal);
    (0..=text.len())
        .filter(|i| text.is_char_boundary(*i))
        .map(|i| (i, spelling.key(&text[..i])))
        .take_while(|(_, key)| key.len() <= literal.len())
        .find(|(_, key)| *key == literal)
        .map(|(i, _)| i)
}

/// `"20m"`, `"90s"`, `"1h30m"`.
pub fn parse_duration(text: &str) -> Result<Duration> {
    let mut total = 0u64;
    let mut digits = String::new();
    let mut any = false;
    for c in text.trim().chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        let n: u64 = digits
            .parse()
            .map_err(|_| anyhow!("{text:?} is not a duration such as \"20m\""))?;
        digits.clear();
        total += n * match c {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            _ => bail!("{text:?} is not a duration such as \"20m\""),
        };
        any = true;
    }
    if !digits.is_empty() || !any {
        bail!("{text:?} is not a duration such as \"20m\"");
    }
    Ok(Duration::from_secs(total))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    thread_local! {
        /// Each policy a test on this thread parsed and was refused.
        pub(super) static REFUSED: std::cell::RefCell<Vec<String>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Every policy text a test below refuses, taken as the tests run.
    pub(crate) fn refused_texts() -> Vec<String> {
        let refusing: &[fn()] = &[
            no_policy_key_chooses_how_a_queue_runs,
            reads_and_refuses_the_costs_table,
            reads_and_refuses_the_cache_table,
            reads_and_refuses_the_runs_on_table,
            the_old_table_place_reads_as_runs_on_with_a_warning,
            a_required_check_left_no_place_is_refused,
            a_pool_of_hosts_is_named_by_its_signer,
            a_follow_base_that_is_no_boolean_is_refused,
            a_trees_setup_is_read_alone,
            a_branchs_gate_reads_its_policy_and_approvers,
            a_quarantine_table_refuses_require,
            a_quarantine_table_refuses_a_policy_it_does_not_take,
            a_quarantine_table_refuses_no_passes_to_release,
            a_branchs_gate_reads_its_number_of_approvals,
            the_old_word_required_reads_as_require_with_a_warning,
            a_pull_request_table_naming_sluices_own_check_is_refused,
            a_pull_request_table_on_records_each_host_keeps_refuses_its_branch_alone,
            reads_the_landing_subject,
            reads_what_a_gate_trusts,
            reads_an_array_of_tables_for_a_profile,
            reads_a_branchs_remote,
            reads_a_branchs_pull_requests,
            refuses_what_it_does_not_know,
            reads_and_refuses_release_retries,
            reads_the_executor_and_the_shell,
            refuses_a_checkout_cache,
            reads_the_preview_table,
            sizes,
            durations,
            a_signer_has_exactly_one_identity,
            an_unknown_system_is_refused_by_name,
            a_pool_runner_its_signer_may_not_claim_is_refused,
            a_signer_of_an_unknown_kind_is_refused,
            a_pool_of_an_unknown_kind_is_refused,
            a_kms_signer_names_its_key_and_its_public_half,
            a_codebuild_pool_names_its_region_and_its_pool,
            a_pool_signs_as_its_kinds_signer,
            a_setup_sluice_does_not_know_is_refused,
            a_remote_branch_with_signers_trusts_signers_by_name,
            without_signers_a_remote_branch_keeps_its_kinds,
            the_lease_is_never_a_branchs,
            guarding_passes_over_what_it_does_not_need,
            guarding_refuses_what_it_needs_of_the_wrong_kind,
        ];
        for test in refusing {
            test();
        }
        REFUSED.with(|r| r.take())
    }

    const POLICY: &str = r##"
[tests]
runner = "script"
command = "tests/run"

[checkout]
method = "scratch"

[branches."bolt/*"]
require = ["#gate"]
parallel = 4
batch = false
flaky = "fail"
timeout = "20m"

[branches.main]
require = ["#gate", "#live"]
parallel = 2
batch = true
hold = "5m"
"##;

    /// No key of a branch's policy chooses how its queue runs or which host
    /// leads it: a branch's `runs` and `lead` are each refused naming the
    /// key, as any key sluice does not know is.
    #[test]
    fn no_policy_key_chooses_how_a_queue_runs() {
        for (key, value) in [("runs", "\"daemon\""), ("lead", "\"box\"")] {
            let text = format!("[branches.main]\nrequire = [\"#gate\"]\n{key} = {value}\n");
            let refused = match Policy::parse(&text) {
                Ok(p) => format!("{:#}", p.rules_for("main").unwrap_err()),
                Err(e) => format!("{e:#}"),
            };
            assert!(refused.contains(key), "{key}: {refused}");
        }
    }

    /// `[costs]` reads each check's cores and memory, and refuses a cost
    /// with no cores, cores below 1, a size that does not read and a key
    /// it does not know, naming `[costs]` and the check; a key names a
    /// check by the same name or by a pattern that matches it.
    #[test]
    fn reads_and_refuses_the_costs_table() {
        let p = Policy::parse(
            "[branches.main]\n\n[costs]\n\"#check-static\" = { cores = 1 }\n\
             \"cli:dist-*\" = { cores = 8, memory = \"12G\" }\n",
        )
        .unwrap();
        assert_eq!(
            p.costs.get("#check-static"),
            Some(&Cost {
                cores: 1,
                memory: 0
            })
        );
        assert_eq!(
            p.costs.get("cli:dist-*"),
            Some(&Cost {
                cores: 8,
                memory: 12 << 30
            })
        );
        assert!(Policy::parse("[branches.main]\n").unwrap().costs.is_empty());
        let refused = |costs: &str| {
            let text = format!("[branches.main]\n\n[costs]\n{costs}\n");
            match Policy::parse(&text) {
                Ok(_) => panic!("{costs} was read"),
                Err(e) => format!("{e:#}"),
            }
        };
        let none = refused("\"cli:build\" = { memory = \"4G\" }");
        for w in ["[costs]", "cli:build", "cores"] {
            assert!(none.contains(w), "{none}");
        }
        assert_eq!(
            refused("\"cli:build\" = { cores = 0 }"),
            "[costs] cores for cli:build must be at least 1, not 0"
        );
        let size = refused("\"cli:build\" = { cores = 2, memory = \"lots\" }");
        assert!(
            size.contains("[costs] memory for cli:build") && size.contains("not a size"),
            "{size}"
        );
        assert_eq!(
            refused("\"cli:build\" = { cores = 2, disk = \"4G\" }"),
            "[costs] \"cli:build\" takes no disk; a cost gives cores and memory"
        );
        let shape = refused("\"cli:build\" = 2");
        assert!(shape.contains("[costs] \"cli:build\""), "{shape}");
        assert!(names("cli:dist-*", "cli:dist-aarch64-linux"));
        assert!(names("#check-static", "#check-static"));
        assert!(names("cli:build", "cli:build"));
        assert!(!names("cli:dist-*", "#check-static"));
        assert!(!names("cli:build", "cli:build-docs"));
        let long = format!("cargo test {}", "--exclude a ".repeat(20));
        assert!(names(&long, &command_check(&long)));
    }

    /// A policy with a pool on GitHub of each name in `pools`, `main`
    /// requiring `require`, and `place` as its `[runs_on]` table.
    fn placed(pools: &[&str], require: &[&str], place: &str) -> String {
        let mut text = String::from(
            "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\n\
             [signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", \
             ref = \"refs/heads/main\" }\n\n",
        );
        for pool in pools {
            text.push_str(&format!(
                "[pools.{pool}]\ngithub = {{ workflow = \".github/workflows/sluice.yml\" }}\n\
                 signer = \"forge\"\nrunners = {{ linux-x64 = \"ubuntu-24.04\" }}\n\n"
            ));
        }
        let require: Vec<String> = require.iter().map(|c| format!("{c:?}")).collect();
        text.push_str(&format!(
            "[branches.main]\nrequire = [{}]\n\n[runs_on]\n{place}\n",
            require.join(", ")
        ));
        text
    }

    fn places(names: &[&str]) -> Option<BTreeSet<CheckPlace>> {
        Some(
            names
                .iter()
                .map(|n| match *n {
                    HOSTS => CheckPlace::Hosts,
                    pool => CheckPlace::Pool(pool.into()),
                })
                .collect(),
        )
    }

    /// cache-push's "The policy names the push to the cache in [cache]"
    /// (`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`): the
    /// table's one key is read as written, and a table with no push, a push
    /// that is no string or takes no folder, and any other key are refused,
    /// naming `[cache]` and the key.
    #[test]
    fn reads_and_refuses_the_cache_table() {
        let p =
            Policy::parse("[branches.main]\n\n[cache]\npush = \"scripts/push-cache {folder}\"\n")
                .unwrap();
        assert_eq!(
            p.cache,
            Some(Cache {
                push: "scripts/push-cache {folder}".into()
            })
        );
        assert_eq!(Policy::parse("[branches.main]\n").unwrap().cache, None);
        for (table, words) in [
            ("", &["[cache]", "push"][..]),
            (
                "push = \"scripts/push-cache\"",
                &["[cache] push", "{folder}"],
            ),
            ("push = true", &["[cache] push", "string"]),
            (
                "push = [\"scripts/push-cache\", \"{folder}\"]",
                &["[cache] push", "string"],
            ),
            (
                "push = \"scripts/push-cache {folder}\"\npull = \"x\"",
                &["[cache] takes no pull"],
            ),
        ] {
            let said = match Policy::parse(&format!("[branches.main]\n\n[cache]\n{table}\n")) {
                Ok(_) => panic!("{table:?} was read"),
                Err(e) => format!("{e:#}"),
            };
            for w in words {
                assert!(said.contains(w), "{table:?}: {said}");
            }
        }
    }

    /// cache-push's "A policy that names a push gates as one that names
    /// none": but for the push itself, and that the branches do, the policy
    /// reads the same, its branches' gates, systems, signers, pools and warnings.
    #[test]
    fn a_policy_that_names_a_push_gates_as_one_that_names_none() {
        let without = "[branches.main]\nrequired = [\"#gate\", \"cli:dist\"]\n\
             trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n\
             \n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"box\"]\n\
             remote = \"origin\"\nparallel = 2\n\
             \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
             \n[signers.forge]\n\
             github = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
             \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
             signer = \"forge\"\nrunners = { macos-arm64 = \"macos-15\" }\n\
             \n[runs_on]\n\"cli:dist\" = [\"forge\"]\n\
             \n[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
        let with = format!("{without}\n[cache]\npush = \"scripts/push-cache {{folder}}\"\n");
        let without = Policy::parse(without).unwrap();
        let mut with = Policy::parse(&with).unwrap();
        assert!(with.cache.is_some());
        assert_eq!(with.branches.len(), 2);
        assert!(!with.warnings.is_empty(), "a warning to compare");
        assert!(with.branches.iter().all(|(_, r)| r.pushes));
        for (_, rules) in &mut with.branches {
            rules.pushes = false;
        }
        assert_eq!(with.branches, without.branches);
        assert_eq!(with.systems, without.systems);
        assert_eq!(with.signers, without.signers);
        assert_eq!(with.pools, without.pools);
        assert_eq!(with.warnings, without.warnings);
        with.cache = None;
        assert_eq!(with, without, "nothing else of the policy differs");
    }

    /// check-places' "The policy lists where a check may run in [runs_on]"
    /// and "A [runs_on] list that names no place sluice knows is refused"
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`): each key a
    /// check as a `[costs]` key is, each value the branch's hosts or pools
    /// of the policy, carried on each branch's gate; a value that is not a
    /// list of names, an empty list, a name sluice does not know, a name
    /// twice, an empty key, and `"hosts"` beside a pool named `hosts` are
    /// refused, naming `[runs_on]` and the check.
    #[test]
    fn reads_and_refuses_the_runs_on_table() {
        // The archives in a pool.
        let p = Policy::parse(&placed(
            &["github"],
            &["#check-static", "cli:dist-x86_64-linux", "cli:build"],
            "\"cli:dist-*\" = [\"github\"]\n\"#check-static\" = [\"hosts\"]",
        ))
        .unwrap();
        assert_eq!(
            p.runs_on,
            BTreeMap::from([
                ("#check-static".to_string(), vec![CheckPlace::Hosts]),
                (
                    "cli:dist-*".to_string(),
                    vec![CheckPlace::Pool("github".into())]
                ),
            ])
        );
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.runs_on, p.runs_on);
        assert_eq!(main.places_of("cli:dist-x86_64-linux"), places(&["github"]));
        assert_eq!(main.places_of("#check-static"), places(&[HOSTS]));
        assert_eq!(main.places_of("cli:build"), None);
        let build = ["cli:build".to_string()];
        assert!(main.may_run_on(&build, None) && main.may_run_in_pool(&build, "github"));
        let dist = ["cli:dist-x86_64-linux".to_string()];
        assert!(!main.may_run_on(&dist, None) && main.may_run_in_pool(&dist, "github"));
        let ours = ["#check-static".to_string()];
        assert!(main.may_run_on(&ours, None) && !main.may_run_in_pool(&ours, "github"));
        // The order of a list decides nothing.
        let both = Policy::parse(&placed(
            &["forge", "github"],
            &["cli:build"],
            "\"cli:build\" = [\"github\", \"hosts\", \"forge\"]",
        ))
        .unwrap();
        assert_eq!(
            both.rules_for("main")
                .unwrap()
                .unwrap()
                .places_of("cli:build"),
            places(&[HOSTS, "forge", "github"])
        );
        // No [runs_on]: every check may run on the hosts and in each pool.
        let none = Policy::parse(&placed(&["forge"], &["cli:build"], "")).unwrap();
        assert!(none.runs_on.is_empty());
        let main = none.rules_for("main").unwrap().unwrap();
        assert_eq!(main.places_of("cli:build"), None);
        assert!(main.may_run_on(&build, None) && main.may_run_in_pool(&build, "forge"));

        let refused = |pools: &[&str], place: &str| match Policy::parse(&placed(
            pools,
            &["cli:build"],
            place,
        )) {
            Ok(_) => panic!("{place} was read"),
            Err(e) => format!("{e:#}"),
        };
        // A pool the policy lacks.
        let lacks = refused(&["github"], "\"cli:dist-*\" = [\"forge\"]");
        for w in ["[runs_on]", "cli:dist-*", "forge", "github"] {
            assert!(lacks.contains(w), "{w}: {lacks}");
        }
        let no_pool = refused(&[], "\"cli:dist-*\" = [\"forge\"]");
        assert!(no_pool.contains("names no pool"), "{no_pool}");
        // ...one that it names twice.
        let twice = refused(&["github"], "\"cli:build\" = [\"forge\", \"forge\"]");
        assert!(twice.contains("forge twice"), "{twice}");
        // An empty list.
        let empty = refused(&["github"], "\"cli:build\" = []");
        for w in ["[runs_on]", "cli:build", "no place"] {
            assert!(empty.contains(w), "{w}: {empty}");
        }
        // A pool named hosts.
        let hosts = refused(&["hosts"], "\"cli:build\" = [\"hosts\"]");
        for w in ["[runs_on]", "cli:build", "[pools.hosts]"] {
            assert!(hosts.contains(w), "{w}: {hosts}");
        }
        // ...which reads where no list names "hosts".
        assert!(Policy::parse(&placed(&["hosts"], &["cli:build"], "")).is_ok());
        // A name twice.
        let twice = refused(&["github"], "\"cli:build\" = [\"github\", \"github\"]");
        for w in ["[runs_on]", "cli:build", "github twice"] {
            assert!(twice.contains(w), "{w}: {twice}");
        }
        // Not a list of names.
        let shape = refused(&["github"], "\"cli:build\" = \"github\"");
        assert!(
            shape.contains("[runs_on] \"cli:build\"") && shape.contains("list"),
            "{shape}"
        );
        let shape = refused(&["github"], "\"cli:build\" = [1]");
        assert!(
            shape.contains("[runs_on] \"cli:build\"") && shape.contains("names"),
            "{shape}"
        );
        // An empty key.
        let key = refused(&["github"], "\"\" = [\"hosts\"]");
        assert!(
            key.contains("[runs_on]") && key.contains("names no check"),
            "{key}"
        );
    }

    /// gate-mend's "One of two places is there": a list is read without a
    /// pool that is not there, never with a place that it does not name, and
    /// the fault names the list, the pool and those there are.
    #[test]
    fn a_list_reads_without_a_pool_that_is_not_there() {
        let read = |place: &str| {
            let text = placed(&["studio"], &["cli:dist", "cli:build"], place);
            Policy::read(text.as_bytes()).unwrap()
        };
        let p = read("\"cli:dist\" = [\"forge\", \"studio\"]");
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.places_of("cli:dist"), places(&["studio"]));
        let dist = ["cli:dist".to_string()];
        assert!(main.may_run_in_pool(&dist, "studio"));
        assert!(!main.may_run_in_pool(&dist, "forge") && !main.may_run_on(&dist, None));
        // A check that no list names may run anywhere, as before.
        assert_eq!(main.places_of("cli:build"), None);
        let [fault] = &p.faults[..] else {
            panic!("one fault: {:?}", p.faults);
        };
        assert_eq!(fault.key, "[runs_on] \"cli:dist\"");
        let absent = AbsentPool {
            check: "cli:dist".into(),
            pool: "forge".into(),
        };
        assert_eq!(fault.absent, Some(absent));
        assert!(
            fault.why.contains("\"forge\"") && fault.why.contains("studio"),
            "{}",
            fault.why
        );
        assert_eq!(p.absent_pools("cli:dist"), [fault]);
        assert!(p.absent_pools("cli:build").is_empty());

        // Two pools that are not there are two faults.
        let p = read("\"cli:dist\" = [\"forge\", \"hosts\", \"mill\"]");
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.places_of("cli:dist"), places(&[HOSTS]));
        let pools: Vec<&str> = p
            .faults
            .iter()
            .filter_map(|f| f.absent.as_ref())
            .map(|a| a.pool.as_str())
            .collect();
        assert_eq!(pools, ["forge", "mill"]);

        // A list under the table's old name is told by that name.
        let text = placed(&["studio"], &["cli:dist"], "\"cli:dist\" = [\"forge\"]");
        let old = Policy::read(text.replace("[runs_on]", "[place]").as_bytes()).unwrap();
        assert_eq!(old.faults[0].key, "[place] \"cli:dist\"");

        // Lists that leave a check no place with every pool there are still
        // refused.
        let apart = placed(
            &["studio"],
            &["cli:dist"],
            "\"cli:*\" = [\"hosts\"]\n\"cli:dist\" = [\"studio\"]\n\"cli:x\" = [\"forge\"]",
        );
        let e = Policy::read(apart.as_bytes()).expect_err("no place in common");
        assert!(format!("{e:#}").contains("no place in common"), "{e:#}");
    }

    /// check-places' "Two keys" and "A task under a tag": a check may run
    /// only where every key that names it lets it, a key names no task the
    /// check reaches only through a tag, and a check no key names may run
    /// anywhere.
    #[test]
    fn a_check_may_run_only_where_every_key_lets_it() {
        let p = Policy::parse(&placed(
            &["github"],
            &["cli:dist-x86_64-linux", "cli:build"],
            "\"cli:*\" = [\"hosts\", \"github\"]\n\"cli:dist-*\" = [\"github\"]",
        ))
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.places_of("cli:dist-x86_64-linux"), places(&["github"]));
        assert_eq!(main.places_of("cli:build"), places(&[HOSTS, "github"]));
        // A run may run only where each of its checks may.
        let run = ["cli:dist-x86_64-linux".to_string(), "cli:build".to_string()];
        assert_eq!(main.run_places(&run), places(&["github"]));
        // A check no key names.
        assert_eq!(main.places_of("#check-fast"), None);
        let fast = ["#check-fast".to_string()];
        assert_eq!(main.run_places(&fast), None);
        assert!(main.may_run_on(&fast, None) && main.may_run_in_pool(&fast, "github"));
        // A run of a check no key names and one a key names may run where
        // the named one may.
        let mixed = ["#check-fast".to_string(), "cli:build".to_string()];
        assert_eq!(main.run_places(&mixed), places(&[HOSTS, "github"]));

        // A task under a tag.
        let p = Policy::parse(&placed(
            &["github"],
            &["#check-static"],
            "\"cli:lint\" = [\"github\"]",
        ))
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.places_of("#check-static"), None);
        let ours = ["#check-static".to_string()];
        assert!(main.may_run_on(&ours, None) && main.may_run_in_pool(&ours, "github"));
    }

    /// check-places' "No place in common": a branch that requires a check
    /// its keys leave no place in common is refused, naming the branch, the
    /// check and each key; the same keys read where no branch requires
    /// such a check.
    #[test]
    fn a_required_check_left_no_place_is_refused() {
        let place = "\"cli:*\" = [\"hosts\"]\n\"cli:dist-*\" = [\"github\"]";
        let e = match Policy::parse(&placed(&["github"], &["cli:dist-x86_64-linux"], place)) {
            Ok(_) => panic!("a check left no place was read"),
            Err(e) => format!("{e:#}"),
        };
        for w in [
            "main",
            "cli:dist-x86_64-linux",
            "\"cli:*\"",
            "\"cli:dist-*\"",
        ] {
            assert!(e.contains(w), "{w}: {e}");
        }
        assert!(Policy::parse(&placed(&["github"], &["cli:build"], place)).is_ok());
    }

    /// check-places' "A policy that writes [place] is read as [runs_on]":
    /// the table's old name reads the same with the one warning, a refusal
    /// of an entry names the table as the file writes it, and a policy that
    /// writes both is refused, naming both.
    #[test]
    fn the_old_table_place_reads_as_runs_on_with_a_warning() {
        let new = placed(
            &["github"],
            &["cli:dist-x86_64-linux"],
            "\"cli:dist-*\" = [\"github\"]",
        );
        let old = new.replace("[runs_on]", "[place]");
        let (new, old) = (Policy::parse(&new).unwrap(), Policy::parse(&old).unwrap());
        assert!(new.warnings.is_empty(), "{:?}", new.warnings);
        assert_eq!(
            old.warnings,
            ["[place] is named [runs_on]; rename the table"]
        );
        assert_eq!(old.runs_on.len(), 1);
        assert_eq!(
            Policy {
                warnings: Vec::new(),
                ..old
            },
            new
        );

        // An entry refused under the old name.
        let place = |place: &str, check: &str| {
            refused(&placed(&["github"], &[check], place).replace("[runs_on]", "[place]"))
        };
        let empty = place("\"cli:build\" = []", "cli:build");
        assert!(
            empty.contains("[place] \"cli:build\"") && !empty.contains("[runs_on]"),
            "{empty}"
        );
        let apart = place(
            "\"cli:*\" = [\"hosts\"]\n\"cli:b*\" = [\"github\"]",
            "cli:build",
        );
        assert!(
            apart.contains("which [place] leaves no place in common"),
            "{apart}"
        );

        // Both names.
        let both = refused(&format!(
            "{}\n[place]\n\"cli:build\" = [\"hosts\"]\n",
            placed(&["github"], &["cli:build"], "\"cli:build\" = [\"hosts\"]")
        ));
        assert!(
            both.contains("[place]") && both.contains("[runs_on]"),
            "{both}"
        );
    }

    /// The store takes a check's name of one line and 128 characters at most,
    /// with no path of the computer: a command that is none is named within
    /// that, as the check of its run and as a branch's `require` names it.
    #[test]
    fn a_command_the_store_takes_as_no_name_gets_one_it_takes() {
        assert_eq!(command_check("cargo test"), "cargo test");
        let long = |last: &str| format!("cargo test {} {last}", "--exclude a".repeat(20));
        for command in [
            long("b"),
            "set -e\ncargo test".to_string(),
            "sh /Users/someone/run.sh".to_string(),
            String::new(),
        ] {
            let name = command_check(&command);
            assert!((1..=128).contains(&name.chars().count()), "{name}");
            assert!(!name.contains(['\n', '\r']), "{name}");
            assert_eq!(weir_words::find(&name), None, "{name}");
        }
        assert_ne!(command_check(&long("b")), command_check(&long("c")));
        let text = format!(
            "[tests]\nrunner = \"command\"\ncommand = {0:?}\n\n[branches.main]\nrequire = [{0:?}]\n",
            long("b")
        );
        let policy = Policy::parse(&text).unwrap();
        let rules = policy.rules_for("main").unwrap().unwrap();
        assert_eq!(rules.require, [command_check(&long("b"))]);
    }

    /// A policy whose `main` keeps its records on its remote, requires
    /// `a:test`, and trusts the signers `sessions` and `studio`, each of
    /// one ssh key, and `forge`, a workflow's; with the pool `studio` of
    /// the hosts that sign as `studio`, the pool `github` that signs as
    /// `forge`, and `runs_on` as its `[runs_on]` table.
    fn studio(runs_on: &str) -> String {
        format!(
            "[systems]\nmacos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\n\
             [signers.sessions]\nssh = \"deneb ssh-ed25519 AAAA\"\n\n\
             [signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\nsystems = [\"macos-arm64\"]\n\n\
             [signers.forge]\ngithub = {{ workflow = \"w.yml\" }}\n\n\
             [pools.studio]\nhosts = {{}}\nsigner = \"studio\"\n\n\
             [pools.github]\ngithub = {{ workflow = \"w.yml\" }}\nsigner = \"forge\"\n\
             runners = {{ macos-arm64 = \"macos-15\" }}\n\n\
             [branches.main]\nremote = \"origin\"\nrequire = [\"a:test\"]\n\
             trust = [\"sessions\", \"studio\", \"forge\"]\n\n[runs_on]\n{runs_on}\n"
        )
    }

    /// run-claims' "A pool of hosts is the hosts that sign as its signer"
    /// (`pool@421ba7729b30`): `hosts = {}` names a pool sluice starts no
    /// job for; `runners`, `setup` and any key in `hosts` are refused,
    /// naming the pool and the key.
    #[test]
    fn a_pool_of_hosts_is_named_by_its_signer() {
        let text = studio("\"a:test\" = [\"studio\"]");
        let p = Policy::parse(&text).unwrap();
        let [pool, github] = &p.pools[..] else {
            panic!("{:?}", p.pools);
        };
        assert_eq!(
            (pool.name.as_str(), pool.kind.0.as_str()),
            ("studio", "hosts")
        );
        assert_eq!(pool.signer, "studio");
        assert!(pool.runners.is_empty() && pool.setup.is_empty());
        assert!(!pool.starts_jobs() && github.starts_jobs());

        let with = |old: &str, new: &str| refused(&text.replace(old, new));
        let runners = with(
            "hosts = {}",
            "hosts = {}\nrunners = { macos-arm64 = \"macos-15\" }",
        );
        assert!(
            runners.contains("[pools.studio]") && runners.contains("takes no runners"),
            "{runners}"
        );
        let setup = with("hosts = {}", "hosts = {}\nsetup = \"proto\"");
        assert!(
            setup.contains("[pools.studio]") && setup.contains("takes no setup"),
            "{setup}"
        );
        let key = with("hosts = {}", "hosts = { max = 4 }");
        for w in ["[pools.studio]", "hosts", "max"] {
            assert!(key.contains(w), "{w}: {key}");
        }
        let text = with("hosts = {}", "hosts = \"studio\"");
        assert!(
            text.contains("[pools.studio] hosts must be an empty table"),
            "{text}"
        );
    }

    /// Who a check's places admit, of the signers the policy names, and
    /// which hosts a run of it may run on: a check with no entry, one on
    /// every host, one kept to a pool of hosts, one kept to a pool on
    /// GitHub, and check-places' "Every host, and one pool of them".
    #[test]
    fn a_checks_places_admit_a_signer() {
        let signers = ["sessions", "studio", "forge"];
        let check = ["a:test".to_string()];
        let read = |text: &str| {
            let p = Policy::parse(text).unwrap();
            p.rules_for("main").unwrap().unwrap().clone()
        };
        let admitted = |runs_on: &str| {
            let rules = read(&studio(runs_on));
            let places = rules.places_of("a:test");
            let admitted: Vec<&str> = signers
                .into_iter()
                .filter(|s| rules.admits(places.as_ref(), s))
                .collect();
            for s in signers {
                assert_eq!(
                    rules.may_run_on(&check, Some(s)),
                    admitted.contains(&s),
                    "{runs_on}: {s}"
                );
            }
            // A host the policy does not name, or that signs as none, is a
            // host of the branch and of no pool.
            let of_none = rules.may_run_on(&check, None);
            assert_eq!(rules.may_run_on(&check, Some("other")), of_none);
            (admitted, of_none)
        };
        assert_eq!(admitted(""), (signers.to_vec(), true));
        assert_eq!(
            admitted("\"a:test\" = [\"hosts\"]"),
            (vec!["sessions", "studio"], true)
        );
        let kept = "\"a:test\" = [\"studio\"]";
        assert_eq!(admitted(kept), (vec!["studio"], false));
        assert_eq!(
            admitted("\"a:test\" = [\"github\"]"),
            (vec!["forge"], false)
        );
        // Every host, and one pool of them.
        let both = "\"a:*\" = [\"hosts\"]\n\"a:test\" = [\"studio\"]";
        assert_eq!(admitted(both), (vec!["studio"], false));
        assert_eq!(read(&studio(both)).places_of("a:test"), places(&["studio"]));

        // A task is read by its own places where the run holds it, else by
        // those common to every check the run holds.
        let rules = read(&studio(kept));
        let held = ["#gate".to_string(), "a:test".to_string()];
        assert_eq!(rules.places_of_task("a:test", &held), places(&["studio"]));
        assert_eq!(rules.places_of_task("#gate", &held), None);
        assert_eq!(rules.places_of_task("b:lint", &held), places(&["studio"]));
        assert_eq!(rules.places_of_task("a:test", &held[..1]), None);

        // On a branch whose records are a host's own, no host is one of a
        // pool: a check kept to it runs nowhere, and every other as before.
        let own = |runs_on: &str| {
            read(
                &studio(runs_on)
                    .replace("remote = \"origin\"\n", "")
                    .replace("trust = [\"sessions\", \"studio\", \"forge\"]\n", ""),
            )
        };
        assert!(!own(kept).may_run_on(&check, Some("studio")));
        assert!(own("\"a:test\" = [\"hosts\"]").may_run_on(&check, Some("studio")));
    }

    /// `sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`:
    /// a branch's table reads `follow_base`, and one that gives none
    /// follows its base.
    #[test]
    fn follow_base_is_read_and_is_true_by_default() {
        let p = Policy::parse(
            "[branches.main]\n\n[branches.\"bolt/*\"]\nfollow_base = false\n\n\
             [branches.\"unit/*\"]\n",
        )
        .unwrap();
        assert!(!p.rules_for("bolt/x").unwrap().unwrap().follow_base);
        assert!(p.rules_for("unit/x").unwrap().unwrap().follow_base);
        assert!(p.rules_for("main").unwrap().unwrap().follow_base);
    }

    /// A `follow_base` that is not a boolean is refused as any key of a
    /// wrong type is, naming the key and its line.
    #[test]
    fn a_follow_base_that_is_no_boolean_is_refused() {
        let text = "[branches.main]\n\n[branches.\"bolt/*\"]\nfollow_base = \"no\"\n";
        let refused = match Policy::parse(text) {
            Ok(_) => panic!("a follow_base of \"no\" was read"),
            Err(e) => format!("{e:#}"),
        };
        assert!(refused.contains("follow_base"), "{refused}");
        assert!(refused.contains("line 4"), "{refused}");
    }

    #[test]
    fn reads_the_walkthrough_shape() {
        let p = Policy::parse(POLICY).unwrap();
        assert_eq!(p.tests["runner"], Setting::Text("script".into()));
        assert_eq!(p.tests["command"], Setting::Text("tests/run".into()));
        assert_eq!(p.checkout["method"], Setting::Text("scratch".into()));
        assert_eq!(p.limits, Limits::default());
        let bolt = p.rules_for("bolt/concurrent-units").unwrap().unwrap();
        assert_eq!(bolt.require, vec!["#gate"]);
        assert_eq!(bolt.parallel, 4);
        assert!(!bolt.batch);
        assert_eq!(bolt.flaky, Flaky::Fail);
        assert_eq!(bolt.timeout, Some(Duration::from_secs(1200)));
        let main = p.rules_for("main").unwrap().unwrap();
        assert!(main.batch);
        assert_eq!(main.parallel, 2);
        assert_eq!(main.flaky, Flaky::Fail);
        assert_eq!(main.timeout, Some(Duration::from_secs(3600)));
        assert_eq!(main.hold, Some(Duration::from_secs(300)));
        assert_eq!(bolt.hold, None);
        assert_eq!(bolt.release_retries, 3);
        assert!(p.rules_for("unit/x").unwrap().is_none());
        assert!(p.rules_for("bolt/a/b").unwrap().is_none());
        assert_eq!(main.trust, ["open", "sandbox", "container"]);
    }

    /// Each required entry keeps the line it is written on.
    #[test]
    fn keeps_the_line_of_a_required_entry_on_one_line() {
        let p = Policy::parse(POLICY).unwrap();
        let bolt = p.rules_for("bolt/x").unwrap().unwrap();
        assert_eq!(bolt.require_lines, [10]);
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.require_lines, [17, 17]);
    }

    /// A `required` array written across lines keeps each entry's own line,
    /// as switchboard-kit writes it.
    #[test]
    fn keeps_the_line_of_each_entry_of_a_required_array_across_lines() {
        let p = Policy::parse(
            "[tests]\nrunner = \"moon\"\n\n\
             [branches.main]\n\
             require = [\n\
             \x20 \"#check-fast\",\n\
             \x20 \"root:integration\",\n\
             ]\n",
        )
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.require, ["#check-fast", "root:integration"]);
        assert_eq!(main.require_lines, [6, 7]);
    }

    /// A branch's table names its required checks with `require`, each
    /// with the line it is written on, and a table with no `require`
    /// requires nothing (`every-tools-policy-spells-a-gate-with-require-policy-and-approvers`).
    #[test]
    fn a_branchs_gate_names_its_required_checks_with_require() {
        let p = Policy::parse(
            "[branches.main]\n\
             require = [\n\
             \x20 \"#a\",\n\
             \x20 \"#b\",\n\
             ]\n\n\
             [branches.\"bolt/*\"]\n\
             parallel = 2\n",
        )
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.require, ["#a", "#b"]);
        assert_eq!(main.require_lines, [3, 4]);
        let bolt = p.rules_for("bolt/x").unwrap().unwrap();
        assert!(bolt.require.is_empty() && bolt.require_lines.is_empty());
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    /// A branch's table names the checks that run after each merge with
    /// `after_merge`, each once and in order, for a pattern of branches too.
    /// A table with none, or an empty one, runs none. A name that `require`
    /// could not hold is refused, naming the table and the key; the suite's
    /// command is named as `require` names it; and no gate tells of the list
    /// (after-merge-checks, "A branch's table names the checks that run after
    /// each merge").
    #[test]
    fn a_branchs_list_of_checks_after_a_merge_is_read() {
        let p = Policy::parse(
            "[branches.main]\n\
             require = [\"#unit\"]\n\
             after_merge = [\"#integration\", \"app:e2e\", \"#integration\"]\n\n\
             [branches.\"bolt/*\"]\n\
             after_merge = [\"#integration\"]\n\n\
             [branches.next]\n\
             after_merge = []\n\n\
             [branches.old]\n\
             require = [\"#unit\"]\n",
        )
        .unwrap();
        let list = |branch: &str| p.rules_for(branch).unwrap().unwrap().after_merge.clone();
        assert_eq!(list("main"), ["#integration", "app:e2e"]);
        assert_eq!(list("bolt/x"), ["#integration"]);
        assert!(list("next").is_empty() && list("old").is_empty());
        assert_eq!(p.rules_for("main").unwrap().unwrap().require, ["#unit"]);

        let gates = crate::machine::Gates::of(&p);
        let told: Vec<&String> = gates.patterns.iter().flat_map(|g| &g.checks).collect();
        assert_eq!(told, ["#unit", "#unit"]);

        let broken = "[branches.main]\nafter_merge = [\"a:test\\nb:test\"]\n";
        let said = format!("{:#}", Policy::parse(broken).unwrap_err());
        assert!(
            said.contains("[branches.\"main\"] after_merge") && said.contains("line break"),
            "{said}"
        );

        let command = format!("cargo test {}", "--exclude a".repeat(20));
        let suite = Policy::parse(&format!(
            "[tests]\nrunner = \"command\"\ncommand = {command:?}\n\n\
             [branches.main]\nafter_merge = [{command:?}]\n"
        ))
        .unwrap();
        let rules = suite.rules_for("main").unwrap().unwrap();
        assert_eq!(rules.after_merge, [command_check(&command)]);
    }

    /// The branch patterns that name no check under the moon runner: a
    /// branch with no `require` plans no task, so every submission to it
    /// lands untested.
    fn unchecked_under_moon(p: &Policy) -> Vec<&str> {
        if p.tests.get("runner") != Some(&Setting::Text("moon".into())) {
            return Vec::new();
        }
        p.branches
            .iter()
            .filter(|(_, rules)| rules.require.is_empty())
            .map(|(pattern, _)| pattern.as_str())
            .collect()
    }

    #[test]
    fn a_moon_branch_that_requires_nothing_is_unchecked() {
        let p = Policy::parse(
            "[tests]\nrunner = \"moon\"\n\n\
             [branches.\"dev/*\"]\nparallel = 2\n\n\
             [branches.main]\nrequire = [\"#test\"]\n",
        )
        .unwrap();
        assert_eq!(unchecked_under_moon(&p), ["dev/*"]);
    }

    const DIR: &str = "../../plugins/sluice/skills/setting-up-sluice/references/examples";

    /// The Claude Code plugin's example policies, each with a branch its
    /// comments say it gates.
    const EXAMPLES: [(&str, &str, &str); 4] = [
        (
            "moon-minimal.sluice.toml",
            include_str!(
                "../../../plugins/sluice/skills/setting-up-sluice/references/examples/moon-minimal.sluice.toml"
            ),
            "main",
        ),
        (
            "moon-worktrunk-github.sluice.toml",
            include_str!(
                "../../../plugins/sluice/skills/setting-up-sluice/references/examples/moon-worktrunk-github.sluice.toml"
            ),
            "main",
        ),
        (
            "command-only.sluice.toml",
            include_str!(
                "../../../plugins/sluice/skills/setting-up-sluice/references/examples/command-only.sluice.toml"
            ),
            "main",
        ),
        (
            "moon-peers-github.sluice.toml",
            include_str!(
                "../../../plugins/sluice/skills/setting-up-sluice/references/examples/moon-peers-github.sluice.toml"
            ),
            "main",
        ),
    ];

    /// Where a host joins large and small letters, a branch in other letters
    /// is the one that a table names: a whole name before a pattern, then the
    /// closest pattern, each part that `*` matches as it was written. Where it
    /// joins the forms of a letter alone, or none, a large letter is another.
    #[test]
    fn a_name_in_other_letters_is_the_one_that_a_table_names() {
        let p = Policy::guarding(
            "[branches.main]\n[branches.\"bolt/*\"]\n[branches.\"bolt/hot-*-fix\"]\n\
             [branches.\"caf\u{e9}\"]\n",
        )
        .unwrap();
        let letters = |name| p.spelled(name, Spelling::Letters);
        let forms = |name| p.spelled(name, Spelling::Forms);
        assert_eq!(letters("Main").as_deref(), Some("main"));
        assert_eq!(letters("BOLT/Xy").as_deref(), Some("bolt/Xy"));
        assert_eq!(letters("Bolt/HOT-A-Fix").as_deref(), Some("bolt/hot-A-fix"));
        assert_eq!(letters("CAFE\u{301}").as_deref(), Some("caf\u{e9}"));
        assert_eq!(letters("Bolt/a/b"), None);
        assert_eq!(letters("Unit/x"), None);
        assert_eq!(forms("cafe\u{301}").as_deref(), Some("caf\u{e9}"));
        assert_eq!(forms("Main"), None);
        assert_eq!(p.spelled("Main", Spelling::Exact), None);
        let part = |pattern, name| aligned(pattern, name, Spelling::Letters);
        assert_eq!(part("a*b*c", "AxxByC").as_deref(), Some("axxbyc"));
        assert_eq!(part("a*a", "A"), None);
        assert_eq!(part("*", "Any").as_deref(), Some("Any"));
    }

    /// The Claude Code plugin's example policies read with no warning, so
    /// none teaches the old word `required`, gate the branches their
    /// comments say, and hold every branch under moon to a check.
    #[test]
    fn the_plugins_example_policies_read() {
        let examples = EXAMPLES;
        for (name, text, branch) in examples {
            let p = Policy::parse(text).unwrap_or_else(|e| panic!("{DIR}/{name}: {e:#}"));
            assert!(
                p.warnings.is_empty(),
                "{DIR}/{name} reads with a warning: {}",
                p.warnings.join("; ")
            );
            assert!(
                p.rules_for(branch).unwrap().is_some(),
                "{DIR}/{name}: {branch}"
            );
            let unchecked = unchecked_under_moon(&p);
            assert!(
                unchecked.is_empty(),
                "{DIR}/{name}: {unchecked:?} name no check, so they land untested"
            );
        }
        let full = Policy::parse(examples[1].1).unwrap();
        assert!(full.rules_for("feature/x").unwrap().is_some());
        let main = full.rules_for("main").unwrap().unwrap();
        assert_eq!(main.remote.as_deref(), Some("origin"));
        assert!(main.pull_requests.is_some());
        // Kept on origin, so the host that keeps it takes its pull requests in.
        assert!(main.signed && !main.unkept);
        let peers = Policy::parse(examples[3].1).unwrap();
        let main = peers.rules_for("main").unwrap().unwrap();
        assert!(main.signed && main.confined);
        assert_eq!(main.systems_of("cli:build").len(), 3);
        // Its heavy task, required by name, costs eight cores and 12G,
        // and main's run costs that; the rest take the even share.
        assert_eq!(
            crate::costs::of_check(&peers.costs, "cli:build"),
            Some(Cost {
                cores: 8,
                memory: 12 << 30
            })
        );
        assert_eq!(crate::costs::of_check(&peers.costs, "#check-fast"), None);
        let run = crate::costs::declared(&peers.costs, main.require.iter().map(String::as_str));
        assert_eq!((run.cores, run.memory, run.undeclared), (8, 12 << 30, true));
    }

    /// sluice's own policy reads: its one signer deneb's key, signing as
    /// `sessions`, never confined; bolt branches and `main` on the tasks
    /// tagged `check-static` and `check-fast` (the person, 2026-12-03 and
    /// 2026-12-18) on deneb's system and its hosts alone, from runs that
    /// signer or the pool signed, both kept on `origin`; each task that builds
    /// an output, off since 28 December 2026, still placed on its own system in
    /// the pool, whose setup is proto; `main` deepest first, taking
    /// its work as pull requests that wait on nothing beyond the gate,
    /// which the host that keeps it takes in. It reads with no warning.
    #[test]
    fn sluices_own_policy_reads() {
        let p = Policy::parse(include_str!("../../../.config/sluice.toml")).unwrap();
        assert_eq!(p.limits.executor.as_deref(), Some("sandbox"));
        assert_eq!(p.limits.network, Some(Network::Localhost));
        assert!(p.checkout.is_empty(), "{:?}", p.checkout);
        // Two names of one operating system and one architecture: deneb
        // claims macos-arm64 alone, and pool-macos-arm64 names the pool's
        // macOS runner.
        let system = |os: &str, arch: &str| System {
            os: os.into(),
            arch: arch.into(),
        };
        assert_eq!(
            p.systems,
            BTreeMap::from([
                ("macos-arm64".to_string(), system("macos", "aarch64")),
                ("pool-macos-arm64".to_string(), system("macos", "aarch64")),
                ("linux-x64".to_string(), system("linux", "x86_64")),
                ("linux-arm64".to_string(), system("linux", "aarch64")),
            ])
        );
        assert_eq!(p.signers.keys().collect::<Vec<_>>(), ["forge", "sessions"]);
        let sessions = &p.signers["sessions"];
        assert_eq!(sessions.identity.0, "ssh");
        assert!(
            matches!(&sessions.identity.1, Setting::Text(line) if line.starts_with("deneb ssh-ed25519 ")),
            "{:?}",
            sessions.identity
        );
        assert!(!sessions.confined);
        assert_eq!(
            sessions.systems.as_deref(),
            Some(&["macos-arm64".to_string()][..])
        );
        let forge = &p.signers["forge"];
        assert_eq!(forge.identity.0, "github");
        let Setting::Tables(identity) = &forge.identity.1 else {
            panic!("{:?}", forge.identity);
        };
        assert_eq!(
            identity[0].get("workflow"),
            Some(&Setting::Text(".github/workflows/sluice.yml".into()))
        );
        assert_eq!(
            identity[0].get("ref"),
            Some(&Setting::Text("refs/heads/main".into()))
        );
        assert_eq!(p.pools.len(), 1);
        let pool = &p.pools[0];
        assert_eq!(
            (pool.name.as_str(), pool.kind.0.as_str()),
            ("forge", "github")
        );
        assert_eq!(pool.signer, "forge");
        assert_eq!(
            pool.runners,
            BTreeMap::from([
                ("pool-macos-arm64".to_string(), "macos-15".to_string()),
                ("linux-x64".to_string(), "ubuntu-24.04".to_string()),
                ("linux-arm64".to_string(), "ubuntu-24.04-arm".to_string()),
            ])
        );
        assert!(!pool.runners.contains_key("macos-arm64"), "deneb's system");
        // The pool's machines take their tools from .prototools, and no Nix.
        let setup: Vec<&str> = pool.setup.iter().map(|s| s.name).collect();
        assert_eq!(setup, ["proto"]);
        // Each archive on its own system, which only the pool has a runner
        // for and deneb's signer does not claim: the macOS one on the
        // pool's Mac, never on deneb.
        let archives = [
            ("cli:dist-x86_64-linux", "linux-x64"),
            ("cli:dist-aarch64-linux", "linux-arm64"),
            ("cli:dist-aarch64-darwin", "pool-macos-arm64"),
            ("site:archive", "linux-x64"),
        ];
        let hosts = places(&[HOSTS]);
        let forge_only = places(&["forge"]);
        // A bolt requires each task of main's that builds an output, as
        // main does, so its merge builds the same files.
        let bolt = p.rules_for("bolt/x").unwrap().unwrap();
        let required = ["#check-static", "#check-fast"];
        // Off since 28 December 2026, as the tasks are in .config/sluice.toml,
        // and back with them, where `required` is a `let mut` of a `vec!`.
        // required.extend(archives.iter().map(|(task, _)| *task));
        assert_eq!(bolt.require, required);
        assert!(bolt.signed && !bolt.confined);
        // A bolt trusts deneb's runs and the pool's, as main does.
        assert_eq!(bolt.trust, ["sessions", "forge"]);
        assert!(bolt.trusts_signed("sessions", false, None));
        assert!(bolt.trusts_signed("forge", false, None));
        assert_eq!(bolt.systems, ["macos-arm64"]);
        assert_eq!(bolt.systems_of("#check-static"), ["macos-arm64"]);
        assert_eq!(bolt.systems_of("#check-fast"), ["macos-arm64"]);
        assert_eq!(bolt.remote.as_deref(), Some("origin"));
        assert_eq!(bolt.pull_requests, None);
        // main requires the same.
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.require, required);
        assert_eq!(main.systems, ["macos-arm64"]);
        for rules in [&bolt, &main] {
            for tier in ["#check-static", "#check-fast", "#check-tools", "#check-e2e"] {
                assert_eq!(rules.systems_of(tier), ["macos-arm64"], "{tier}");
                assert_eq!(rules.places_of(tier), hosts, "{tier}");
            }
            for (task, on) in archives {
                assert_eq!(rules.systems_of(task), [on], "{task}");
                assert_eq!(rules.places_of(task), forge_only, "{task}");
                assert!(pool.runners.contains_key(on), "{task}: no runner of {on}");
                assert!(!sessions.may_claim(on), "{task}: deneb may claim {on}");
            }
        }
        assert!(main.batch && main.signed && !main.confined && !main.unkept);
        assert_eq!(main.trust, ["sessions", "forge"]);
        assert!(main.trusts_signed("sessions", false, None));
        assert!(main.trusts_signed("forge", false, None));
        assert!(!main.trusts_signed("box", true, None));
        assert_eq!(main.remote.as_deref(), Some("origin"));
        assert_eq!(main.pull_requests, Some(PullRequests::default()));
        assert_eq!(p.remote_of("main").unwrap().as_deref(), Some("origin"));
        assert!(p.rules_for("unit/x").unwrap().is_none());
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    }

    /// A branch's table reads its promotion policy, `"auto"` where it writes
    /// none, and its approvers, none where it writes none or an empty list;
    /// a policy other than `"auto"` or `"manual"` and an empty member id are
    /// each refused, naming the table; approvers under auto read with no
    /// warning.
    #[test]
    fn a_branchs_gate_reads_its_policy_and_approvers() {
        let read = |table: &str| Policy::parse(&format!("[branches.main]\n{table}"));
        let none = read("require = [\"#a\"]\n").unwrap();
        let main = none.rules_for("main").unwrap().unwrap();
        assert_eq!((main.policy, main.approvers.len()), (Promotion::Auto, 0));
        let manual =
            read("policy = \"manual\"\napprovers = [\"member-7f3a\", \"member-91c2\"]\n").unwrap();
        let main = manual.rules_for("main").unwrap().unwrap();
        assert_eq!(main.policy, Promotion::Manual);
        assert_eq!(main.approvers, ["member-7f3a", "member-91c2"]);
        let any = read("policy = \"manual\"\napprovers = []\n").unwrap();
        assert!(any.rules_for("main").unwrap().unwrap().approvers.is_empty());
        let auto = read("policy = \"auto\"\napprovers = [\"member-7f3a\"]\n").unwrap();
        let main = auto.rules_for("main").unwrap().unwrap();
        assert_eq!(main.policy, Promotion::Auto);
        assert_eq!(main.approvers, ["member-7f3a"]);
        assert!(auto.warnings.is_empty(), "{:?}", auto.warnings);
        let held = format!("{:#}", read("policy = \"held\"\n").unwrap_err());
        assert!(
            held.contains(
                "[branches.\"main\"] policy is \"held\"; it may be \"auto\" or \"manual\""
            ),
            "{held}"
        );
        let empty = format!("{:#}", read("approvers = [\"\"]\n").unwrap_err());
        assert!(
            empty.contains("[branches.\"main\"] approvers names an empty member id"),
            "{empty}"
        );
    }

    /// A `[quarantine]` table with no key is an auto gate that any member
    /// may approve, releasing a test after 20 passes; a policy with no table
    /// has no gate.
    #[test]
    fn a_quarantine_table_with_no_key_is_auto_with_its_default() {
        let p = Policy::parse("[quarantine]\n").unwrap();
        assert_eq!(
            p.quarantine,
            Some(QuarantineGate {
                policy: Promotion::Auto,
                approvers: Vec::new(),
                passes_to_release: 20,
            })
        );
        assert_eq!(Policy::parse("").unwrap().quarantine, None);
    }

    /// A manual table reads its approvers and its passes to release.
    #[test]
    fn a_quarantine_table_reads_its_manual_gate() {
        let p = Policy::parse(
            "[quarantine]\npolicy = \"manual\"\napprovers = [\"member-7f3a\", \"member-91c2\"]\n\
             passes_to_release = 3\n",
        )
        .unwrap();
        assert_eq!(
            p.quarantine,
            Some(QuarantineGate {
                policy: Promotion::Manual,
                approvers: vec!["member-7f3a".into(), "member-91c2".into()],
                passes_to_release: 3,
            })
        );
    }

    /// The table takes no `require`, refused naming it in `[quarantine]`, nor
    /// any other key it does not take.
    #[test]
    fn a_quarantine_table_refuses_require() {
        let said = format!(
            "{:#}",
            Policy::parse("[quarantine]\nrequire = [\"#check-unit\"]\n").unwrap_err()
        );
        assert!(said.contains("[quarantine] takes no require"), "{said}");
        let said = format!(
            "{:#}",
            Policy::parse("[quarantine]\nparallel = 2\n").unwrap_err()
        );
        assert!(said.contains("[quarantine] takes no parallel"), "{said}");
    }

    /// A policy other than `"auto"` or `"manual"`, and approvers that are no
    /// list of member ids, are refused naming the key.
    #[test]
    fn a_quarantine_table_refuses_a_policy_it_does_not_take() {
        let said = format!(
            "{:#}",
            Policy::parse("[quarantine]\npolicy = \"held\"\n").unwrap_err()
        );
        assert!(
            said.contains("[quarantine] policy is \"held\"; it may be \"auto\" or \"manual\""),
            "{said}"
        );
        let said = format!(
            "{:#}",
            Policy::parse("[quarantine]\napprovers = [\"\"]\n").unwrap_err()
        );
        assert!(said.contains("[quarantine] approvers is"), "{said}");
    }

    /// `passes_to_release` is 1 or more: 0, a negative number and a word
    /// are each refused naming it.
    #[test]
    fn a_quarantine_table_refuses_no_passes_to_release() {
        for value in ["0", "-3", "\"twenty\""] {
            let said = format!(
                "{:#}",
                Policy::parse(&format!("[quarantine]\npasses_to_release = {value}\n")).unwrap_err()
            );
            assert!(
                said.contains(&format!("[quarantine] passes_to_release is {value}")),
                "{said}"
            );
        }
    }

    /// A branch's table reads the number of approvals its manual gate asks
    /// for, 1 with no warning where it writes none, and any number where it
    /// names no approvers; a number less than one, one larger than the
    /// member ids it names, each counted once, and one under an auto
    /// policy, written or by default, are each refused, naming the table
    /// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
    #[test]
    fn a_branchs_gate_reads_its_number_of_approvals() {
        let read = |table: &str| Policy::parse(&format!("[branches.main]\n{table}"));
        let refused = |table: &str| format!("{:#}", read(table).unwrap_err());
        let three = "approvers = [\"member-7f3a\", \"member-91c2\", \"member-c044\"]\n";
        let two = read(&format!("policy = \"manual\"\n{three}approvals = 2\n")).unwrap();
        let main = two.rules_for("main").unwrap().unwrap();
        assert_eq!((main.policy, main.approvals), (Promotion::Manual, 2));
        assert_eq!(main.approvers.len(), 3);
        let unset = read("policy = \"manual\"\n").unwrap();
        assert_eq!(unset.rules_for("main").unwrap().unwrap().approvals, 1);
        assert!(unset.warnings.is_empty(), "{:?}", unset.warnings);
        let auto = read("require = [\"#a\"]\n").unwrap();
        assert_eq!(auto.rules_for("main").unwrap().unwrap().approvals, 1);
        let zero = refused("policy = \"manual\"\napprovals = 0\n");
        assert!(
            zero.contains("[branches.\"main\"] approvals is 0; it must be at least 1"),
            "{zero}"
        );
        let over = refused(
            "policy = \"manual\"\napprovers = [\"member-7f3a\", \"member-91c2\"]\napprovals = 3\n",
        );
        assert!(
            over.contains("[branches.\"main\"] approvals is 3, more than the 2 approvers it names"),
            "{over}"
        );
        let twice = refused(
            "policy = \"manual\"\napprovers = [\"member-7f3a\", \"member-7f3a\"]\napprovals = 2\n",
        );
        assert!(
            twice.contains("[branches.\"main\"] approvals is 2, more than the 1 approver it names"),
            "{twice}"
        );
        let any = read("policy = \"manual\"\napprovals = 3\n").unwrap();
        let main = any.rules_for("main").unwrap().unwrap();
        assert_eq!((main.approvers.len(), main.approvals), (0, 3));
        let under_auto = refused("policy = \"auto\"\napprovals = 2\n");
        assert!(
            under_auto.contains(
                "[branches.\"main\"] approvals is 2, but its policy is \"auto\", which asks for \
                 no approval; set policy = \"manual\" or remove approvals"
            ),
            "{under_auto}"
        );
        let unwritten = format!(
            "{:#}",
            Policy::parse("[branches.\"bolt/*\"]\napprovals = 1\n").unwrap_err()
        );
        assert!(
            unwritten.contains(
                "[branches.\"bolt/*\"] approvals is 1, but its policy is \"auto\", which asks \
                 for no approval"
            ),
            "{unwritten}"
        );
        let auto_zero = refused("approvals = 0\n");
        assert!(
            auto_zero.contains("but its policy is \"auto\""),
            "{auto_zero}"
        );
    }

    /// A table that writes the old word `required` and no `require` is read
    /// as if it wrote `require`, with the same checks and lines, and warns
    /// that the gate's word is `require`; a table that writes both is
    /// refused, naming it and both keys
    /// (`a-branchs-required-is-read-as-require-with-a-warning@70477907e66f`).
    #[test]
    fn the_old_word_required_reads_as_require_with_a_warning() {
        let old = Policy::parse(
            "[branches.main]\n\
             required = [\n\
             \x20 \"#check-static\",\n\
             \x20 \"headwater:check\",\n\
             ]\n\n\
             [branches.\"bolt/*\"]\n\
             require = [\"#check-static\"]\n",
        )
        .unwrap();
        let main = old.rules_for("main").unwrap().unwrap();
        assert_eq!(main.require, ["#check-static", "headwater:check"]);
        assert_eq!(main.require_lines, [3, 4]);
        assert_eq!(
            old.warnings,
            ["[branches.\"main\"] spells its required checks required; the gate's word is require"]
        );
        let both = Policy::parse("[branches.main]\nrequire = [\"#a\"]\nrequired = [\"#b\"]\n")
            .unwrap_err();
        let both = format!("{both:#}");
        for word in ["[branches.\"main\"]", "require ", "required"] {
            assert!(both.contains(word), "{word}: {both}");
        }
    }

    /// A `pull_requests.checks` entry naming sluice's own check, or one of its
    /// checks of a task, is refused, naming it; another system's check reads.
    #[test]
    fn a_pull_request_table_naming_sluices_own_check_is_refused() {
        let with = |checks: &str| {
            Policy::parse(&format!(
                "[signers.a]\nssh = \".config/sluice.signers\"\n\
                 [branches.main]\nremote = \"origin\"\ntrust = [\"a\"]\n\
                 [branches.main.pull_requests]\nchecks = {checks}\n"
            ))
        };
        for (checks, named) in [
            ("[\"ci/lint\", \"sluice\"]", "\"sluice\""),
            (
                "[\"sluice / root:test (linux-x64)\"]",
                "\"sluice / root:test (linux-x64)\"",
            ),
        ] {
            let e = format!("{:#}", with(checks).unwrap_err());
            assert!(
                e.contains(&format!(
                    "[branches.\"main\".pull_requests] checks names {named}, a check sluice \
                     posts on a request's head itself"
                )),
                "{e}"
            );
        }
        let p = with("[\"ci/lint\", \"sluicey\"]").unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(
            main.pull_requests.as_ref().unwrap().checks,
            vec!["ci/lint".to_string(), "sluicey".to_string()]
        );
    }

    /// A branch that takes pull requests on records each host keeps is
    /// refused alone, naming the branch, its remote and `[signers]`; every
    /// other branch reads, and the refused branch's remote still reads for
    /// routing (`a-branch-in-each-hosts-own-files-takes-no-pull-requests`).
    /// Once the policy names signers, it reads.
    #[test]
    fn a_pull_request_table_on_records_each_host_keeps_refuses_its_branch_alone() {
        let unkept = Policy::parse(
            "[branches.main]\nremote = \"origin\"\n[branches.main.pull_requests]\n\
             [branches.\"bolt/*\"]\nremote = \"origin\"\n",
        )
        .unwrap();
        let e = unkept.rules_for("main").unwrap_err();
        assert_eq!(
            e.downcast_ref::<NoIntake>(),
            Some(&NoIntake {
                branch: "main".into(),
                remote: "origin".into(),
            })
        );
        assert_eq!(
            format!("{e:#}"),
            "main takes pull requests, which only the host that keeps it on origin takes in, \
             and its state is each host's own: name [signers] in .config/sluice.toml so its \
             state is kept on origin, as `sluice init actions` names a pool's signer (137)"
        );
        assert!(unkept.rules_for("bolt/x").unwrap().is_some());
        assert_eq!(unkept.remote_of("main").unwrap().as_deref(), Some("origin"));
        assert_eq!(unkept.remote_of("unit/x").unwrap(), None);
        let kept = Policy::parse(
            "[signers.a]\nssh = \".config/sluice.signers\"\n\
             [branches.main]\nremote = \"origin\"\ntrust = [\"a\"]\n\
             [branches.main.pull_requests]\n",
        )
        .unwrap();
        let main = kept.rules_for("main").unwrap().unwrap();
        assert!(main.signed && !main.unkept && main.pull_requests.is_some());
    }

    /// A landing commit's subject is the policy's, conventional by default.
    #[test]
    fn reads_the_landing_subject() {
        assert_eq!(Policy::parse("").unwrap().landing_subject, LANDING_SUBJECT);
        let p = Policy::parse("[landing]\nsubject = \"land: #{id} from {agent}\"\n").unwrap();
        assert_eq!(p.landing_subject, "land: #{id} from {agent}");
        assert!(Policy::parse("[landing]\nsubject = \"#{nope}\"\n").is_err());
        assert!(Policy::parse("[landing]\nsubject = \"#{id\"\n").is_err());
    }

    /// The tables in the order the file writes them, which the overview
    /// lists branches by
    /// (`the-overview-orders-branches-by-the-default-branchs-policy`).
    #[test]
    fn keeps_the_branches_tables_in_the_order_written() {
        let p = Policy::parse(
            "[branches.zeta]\nrequire = []\n\
             [branches.\"bolt/*\"]\nrequire = []\n\
             [branches.alpha]\nrequire = []\n",
        )
        .unwrap();
        let order: Vec<&str> = p.branches.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(order, ["zeta", "bolt/*", "alpha"]);
    }

    /// A gate names the results it trusts.
    #[test]
    fn reads_what_a_gate_trusts() {
        let p = Policy::parse(
            "[branches.main]\ntrust = [\"confined\", \"sandbox\"]\n\
             [branches.\"bolt/*\"]\ntrust = [\"open\", \"cache\"]\n",
        )
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert!(main.trusts_run("sandbox", false));
        assert!(main.trusts_run("container", true));
        assert!(!main.trusts_run("open", false));
        assert!(!main.trusts("cache"));
        assert!(main.satisfiable_by("sandbox"));
        assert!(!main.satisfiable_by("open"));
        let bolt = p.rules_for("bolt/x").unwrap().unwrap();
        // `cache` is read as absent, with a warning.
        assert!(!bolt.trusts("cache") && bolt.trusts_run("open", false));
        assert!(!bolt.satisfiable_by("sandbox"));
        assert_eq!(p.warnings.len(), 1);
        assert!(p.warnings[0].contains("\"cache\"") && p.warnings[0].contains("bolt/*"));
        // A table without `trust` takes every run sluice starts, and no replay.
        let default = Policy::parse("[branches.main]\n").unwrap();
        let default = default.rules_for("main").unwrap().unwrap();
        assert!(["open", "sandbox", "container"]
            .iter()
            .all(|k| default.satisfiable_by(k) && default.trusts_run(k, false)));
        assert!(!default.trusts("cache"));
        assert!(Policy::parse("[branches.main]\ntrust = [\"anyone\"]\n").is_err());
    }

    /// An array of tables in a profile's table reaches the profile as it is
    /// written, given no meaning here.
    #[test]
    fn reads_an_array_of_tables_for_a_profile() {
        let p = Policy::parse("[[tests.service]]\nname = \"db\"\nports = [\"5432\"]\n").unwrap();
        assert_eq!(
            p.tests["service"],
            Setting::Tables(vec![Settings::from([
                ("name".into(), Setting::Text("db".into())),
                ("ports".into(), Setting::List(vec!["5432".into()])),
            ])])
        );
        assert!(Policy::parse("[[tests.service]]\nname = 1\n").is_err());
        assert!(Policy::parse("[[tests.service]]\n[[tests.service.inner]]\nx = \"y\"\n").is_err());
    }

    /// A branch may name the remote it lives on.
    #[test]
    fn reads_a_branchs_remote() {
        let p =
            Policy::parse("[branches.main]\nremote = \"origin\"\n[branches.\"bolt/*\"]\n").unwrap();
        assert_eq!(
            p.rules_for("main").unwrap().unwrap().remote.as_deref(),
            Some("origin")
        );
        assert_eq!(p.rules_for("bolt/x").unwrap().unwrap().remote, None);
        assert!(Policy::parse("[branches.main]\nremote = 1\n").is_err());
        assert!(Policy::parse("[branches.main]\nremote = [\"origin\"]\n").is_err());
    }

    /// A branch may turn pull requests on, with the conditions a pull
    /// request meets before it is submitted; only on a remote.
    #[test]
    fn reads_a_branchs_pull_requests() {
        let p = Policy::parse(
            "[signers.a]\nssh = \".config/sluice.signers\"\n\
             [branches.main]\nremote = \"origin\"\ntrust = [\"a\"]\n\
             [branches.main.pull_requests]\nreviews = 1\nchecks = [\"qa/approved\"]\n\
             [branches.\"bolt/*\"]\n",
        )
        .unwrap();
        assert_eq!(
            p.rules_for("main").unwrap().unwrap().pull_requests,
            Some(PullRequests {
                reviews: 1,
                checks: vec!["qa/approved".into()],
                log_lines: None,
            })
        );
        // A failed check's output posted only as asked.
        let asked = Policy::parse(
            "[signers.a]\nssh = \".config/sluice.signers\"\n\
             [branches.main]\nremote = \"origin\"\ntrust = [\"a\"]\n\
             [branches.main.pull_requests]\nlog_lines = 40\n",
        )
        .unwrap();
        assert_eq!(
            asked
                .rules_for("main")
                .unwrap()
                .unwrap()
                .pull_requests
                .as_ref()
                .unwrap()
                .log_lines,
            Some(40)
        );
        let err = Policy::parse(
            "[branches.main]\nremote = \"origin\"\n[branches.main.pull_requests]\nlog_lines = 0\n",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("log_lines"), "{err}");
        // Absent: work is submitted straight from a session's place.
        assert_eq!(p.rules_for("bolt/x").unwrap().unwrap().pull_requests, None);
        // An empty table takes every pull request out of draft.
        let p = Policy::parse(
            "[signers.a]\nssh = \".config/sluice.signers\"\n\
             [branches.main]\nremote = \"origin\"\ntrust = [\"a\"]\n\
             [branches.main.pull_requests]\n",
        )
        .unwrap();
        assert_eq!(
            p.rules_for("main").unwrap().unwrap().pull_requests,
            Some(PullRequests::default())
        );
        // Pull requests need the remote they are on.
        let err = Policy::parse("[branches.main]\n[branches.main.pull_requests]\nreviews = 1\n")
            .unwrap_err()
            .to_string();
        assert!(err.contains("main") && err.contains("remote"), "{err}");
        assert!(Policy::parse(
            "[branches.main]\nremote = \"origin\"\n[branches.main.pull_requests]\nreviews = -1\n"
        )
        .is_err());
        assert!(Policy::parse(
            "[branches.main]\nremote = \"origin\"\n[branches.main.pull_requests]\nlabels = [\"x\"]\n"
        )
        .is_err());
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        assert!(Policy::parse("[branches.main]\nwindow = 3\n").is_err());
        assert!(Policy::parse("[branches.main]\nparallel = 0\n").is_err());
        assert!(Policy::parse("[branches.main]\nflaky = \"retry\"\n").is_err());
        assert!(Policy::parse("[branches.main]\ntimeout = \"soon\"\n").is_err());
    }

    /// How many more times a failed release is tried, 3 where the table
    /// names none
    /// (`an-unset-hold-holds-nothing-and-an-unset-release-retries-tries-three-times`);
    /// a negative number is refused, naming the table.
    #[test]
    fn reads_and_refuses_release_retries() {
        let rules = |text: &str| Policy::parse(text).map(|p| p.rules_for("main").unwrap().cloned());
        let retries = |text: &str| rules(text).unwrap().unwrap().release_retries;
        assert_eq!(retries("[branches.main]\n"), 3);
        assert_eq!(retries("[branches.main]\nrelease_retries = 1\n"), 1);
        assert_eq!(retries("[branches.main]\nrelease_retries = 0\n"), 0);
        let e = rules("[branches.main]\nrelease_retries = -1\n").unwrap_err();
        assert_eq!(
            e.to_string(),
            "[branches.\"main\"] release_retries must be at least 0, not -1"
        );
        assert!(Policy::parse("[branches.main]\nrelease_retries = \"3\"\n").is_err());
    }

    /// The limits a run is held to, and the settings passed on.
    #[test]
    fn reads_the_executor_and_the_shell() {
        let p = Policy::parse(
            "[tests]\nrunner = \"tasks\"\nshell = [\"env-shell\", \"--\"]\n\
             [executor]\nkind = \"sandbox\"\nnetwork = false\nmemory = \"8G\"\n",
        )
        .unwrap();
        assert_eq!(
            p.tests["shell"],
            Setting::List(vec!["env-shell".into(), "--".into()])
        );
        assert_eq!(
            p.limits,
            Limits {
                executor: Some("sandbox".into()),
                memory: Some(8 << 30),
                network: Some(Network::Denied),
                docker: false,
            }
        );
        let network = |v: &str| {
            Policy::parse(&format!("[executor]\nnetwork = {v}\n")).map(|p| p.limits.network)
        };
        assert_eq!(network("true").unwrap(), Some(Network::Allowed));
        assert_eq!(network("\"localhost\"").unwrap(), Some(Network::Localhost));
        assert!(network("\"lan\"").is_err());
        assert!(network("1").is_err());
        assert!(
            Policy::parse("[executor]\ndocker = true\n")
                .unwrap()
                .limits
                .docker
        );
        assert!(Policy::parse("[executor]\ncpus = 2\n").is_err());
        assert!(Policy::parse("[executor]\nmemory = \"lots\"\n").is_err());
        assert!(Policy::parse("[executor]\nmemory = \"8\"\n").is_err());
        assert!(Policy::parse("[tests]\nshell = [1.5]\n").is_err());
        // A number in a list is its digits, as on its own: `not_run`'s
        // exits, by which a check says it could not run.
        assert_eq!(
            Policy::parse("[tests]\nnot_run = [77, 99]\n")
                .unwrap()
                .tests["not_run"],
            Setting::List(vec!["77".into(), "99".into()])
        );
        assert!(Policy::parse("[tests]\njobs = true\n").is_err());
        assert_eq!(
            Policy::parse("[checkout]\nports_from = 20000\n")
                .unwrap()
                .checkout["ports_from"],
            Setting::Text("20000".into())
        );
    }

    /// A `[checkout]` that still declares a cache, in any shape, is refused,
    /// saying what replaced it; one that declares none reads as before.
    /// A name that can stand in no event is refused with its field and why,
    /// and a secret in it is not repeated.
    #[test]
    fn refuses_a_name_that_the_store_can_not_hold() {
        let refusal = |pattern: &str, check: &str| {
            let text = format!(
                "[tests]\nrunner = \"moon\"\n[branches.{pattern:?}]\nrequire = [{check:?}]\n"
            );
            Policy::parse(&text).err().map(|e| format!("{e:#}"))
        };
        assert_eq!(refusal("main", "a:test"), None);
        let secret = format!("ghp_{}", "aB3".repeat(12));
        let long = "x".repeat(crate::told::NAME + 1);
        for (check, why) in [
            ("a:/Users/ann/x", "holds a path"),
            (long.as_str(), "more than 500 characters"),
            (secret.as_str(), "holds a secret"),
        ] {
            let said = refusal("main", check).unwrap();
            assert!(
                said.contains("[branches.\"main\"] require") && said.contains(why),
                "{said}"
            );
            assert!(!said.contains(&secret), "{said}");
        }
        assert!(refusal("/x", "a:test").unwrap().contains("a pattern of"));
    }

    #[test]
    fn refuses_a_checkout_cache() {
        let refused = |text: &str| format!("{:#}", Policy::parse(text).unwrap_err());
        for text in [
            "[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n",
            "[checkout]\ncache = \"target\"\n",
        ] {
            let e = refused(text);
            assert!(
                e.contains("ADR 0049")
                    && e.contains("[[caches]]")
                    && e.contains("~/.config/sluice/config.toml")
                    && e.contains("Remove [[checkout.cache]] from .config/sluice.toml"),
                "{e}"
            );
        }
        let p = Policy::parse("[checkout]\nports = [\"web\"]\nports_from = 20000\n").unwrap();
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        assert_eq!(
            p.checkout,
            Settings::from([
                ("ports".into(), Setting::List(vec!["web".into()])),
                ("ports_from".into(), Setting::Text("20000".into())),
            ])
        );
    }

    /// `[preview]`'s command, addresses and time limit.
    #[test]
    fn reads_the_preview_table() {
        assert_eq!(Policy::parse("").unwrap().preview, None);
        let p = Policy::parse(
            "[preview]\ncommand = [\"moon\", \"run\", \"app:preview\"]\n\
             addresses = { web = \"https://{name.web}.localhost\", api = \"http://localhost:{port.api}/docs\" }\n\
             timeout = \"10m\"\n",
        )
        .unwrap()
        .preview
        .unwrap();
        assert_eq!(p.command, ["moon", "run", "app:preview"]);
        assert_eq!(p.addresses["web"], "https://{name.web}.localhost");
        assert_eq!(p.timeout, Some(Duration::from_secs(600)));
        let shell = Policy::parse("[preview]\ncommand = \"make preview\"\n").unwrap();
        assert_eq!(
            shell.preview.unwrap().command,
            ["/bin/sh", "-c", "make preview"]
        );
        let refused = |text: &str| format!("{:#}", Policy::parse(text).unwrap_err());
        assert!(refused("[preview]\n").contains("[preview] names no command"));
        assert!(refused("[preview]\ncommand = []\n").contains("a string or a list"));
        assert!(
            refused("[preview]\ncommand = \"x\"\naddresses = { web = \"{host}\" }\n")
                .contains("[preview] addresses web names {host}")
        );
        assert!(
            refused("[preview]\ncommand = \"x\"\naddresses = { web = \"{name.web\" }\n")
                .contains("leaves a { open")
        );
        assert!(refused("[preview]\ncommand = \"x\"\ntimeout = \"soon\"\n")
            .contains("[preview] timeout"));
        assert!(refused("[preview]\ncommand = \"x\"\nurls = {}\n").contains("urls"));
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("512M").unwrap(), 512 << 20);
        assert_eq!(parse_size("1G").unwrap(), 1 << 30);
        assert!(parse_size("1GB").is_err());
        assert!(parse_size("G").is_err());
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("20m").unwrap(), Duration::from_secs(1200));
        assert_eq!(parse_duration("1h30m").unwrap(), Duration::from_secs(5400));
        assert_eq!(parse_duration("45s").unwrap(), Duration::from_secs(45));
        assert!(parse_duration("20").is_err());
    }

    #[test]
    fn an_exact_name_wins_over_a_pattern() {
        let p = Policy::parse(
            "[branches.\"bolt/*\"]\nparallel = 3\n[branches.\"bolt/x\"]\nparallel = 1\n",
        )
        .unwrap();
        assert_eq!(p.rules_for("bolt/x").unwrap().unwrap().parallel, 1);
        assert_eq!(p.rules_for("bolt/y").unwrap().unwrap().parallel, 3);
    }

    /// An example of one repository's whole policy.
    const PEERS: &str = r##"
[tests]
runner = "moon"

[checkout]
ports = ["api", "web"]

[systems]
linux-x64   = { os = "linux", arch = "x86_64" }
linux-arm64 = { os = "linux", arch = "aarch64" }
macos-arm64 = { os = "macos", arch = "aarch64" }

[signers.box]
ssh = "exec@build-1 ssh-ed25519 AAAAC3Nza..."
confined = true
systems = ["linux-x64"]

[signers.forge]
github = { workflow = ".github/workflows/sluice.yml", ref = "refs/heads/main" }
confined = true
systems = ["linux-x64", "linux-arm64", "macos-arm64"]

[signers.sessions]
ssh = ".config/sluice.sessions"
confined = false

[pools.forge]
github = { workflow = ".github/workflows/sluice.yml" }
signer = "forge"
runners = { linux-x64 = "ubuntu-24.04", linux-arm64 = "ubuntu-24.04-arm", macos-arm64 = "macos-15" }

[branches."bolt/*"]
remote = "origin"
require = ["#check-fast"]
trust = ["sessions", "box", "forge"]

[branches.main]
remote = "origin"
require = ["#check-fast", "#integration", "cli:build"]
trust = ["box", "forge"]
confined = true
systems = ["linux-x64"]
batch = true
timeout = "45m"

[branches.main.systems_for]
"cli:build" = ["linux-x64", "linux-arm64", "macos-arm64"]

[branches.main.pull_requests]
reviews = 1
checks = ["codeql"]
"##;

    #[test]
    fn reads_the_peers_example_whole() {
        let p = Policy::parse(PEERS).unwrap();
        assert_eq!(p.systems.len(), 3);
        assert_eq!(
            p.systems["macos-arm64"],
            System {
                os: "macos".into(),
                arch: "aarch64".into()
            }
        );
        let forge = &p.signers["forge"];
        assert_eq!(forge.identity.0, "github");
        assert!(forge.confined && forge.may_claim("macos-arm64"));
        assert!(!p.signers["box"].may_claim("macos-arm64"));
        let sessions = &p.signers["sessions"];
        assert_eq!(
            sessions.identity,
            (
                "ssh".into(),
                Setting::Text(".config/sluice.sessions".into())
            )
        );
        assert!(!sessions.confined && sessions.may_claim("linux-arm64"));
        assert_eq!(p.pools.len(), 1);
        assert_eq!(p.pools[0].signer, "forge");
        assert_eq!(p.pools[0].runners["macos-arm64"], "macos-15");
        let main = p.rules_for("main").unwrap().unwrap();
        assert!(main.signed && main.confined);
        assert_eq!(main.trust, ["box", "forge"]);
        assert_eq!(main.systems_of("#check-fast"), ["linux-x64"]);
        assert_eq!(main.systems_of("cli:build").len(), 3);
        let bolt = p.rules_for("bolt/x").unwrap().unwrap();
        assert!(bolt.signed && !bolt.confined);
        assert!(bolt.systems_of("#check-fast").is_empty());
        assert!(main.satisfiable_by("open"));
    }

    fn refused(policy: &str) -> String {
        format!("{:#}", Policy::parse(policy).unwrap_err())
    }

    #[test]
    fn pools_keep_the_order_written() {
        let p = Policy::parse(&format!(
            "{PEERS}\n[pools.alpha]\ngithub = {{ workflow = \"a.yml\" }}\nsigner = \"forge\"\nrunners = {{ linux-x64 = \"x\" }}\n"
        ))
        .unwrap();
        let names: Vec<&str> = p.pools.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["forge", "alpha"]);
    }

    #[test]
    fn a_signer_has_exactly_one_identity() {
        let two = refused("[signers.box]\nssh = \"k\"\ngithub = { workflow = \"w\" }\n");
        assert!(
            two.contains("[signers.box]") && two.contains("more than one"),
            "{two}"
        );
        let none = refused("[signers.box]\nconfined = true\n");
        assert!(none.contains("[signers.box] names no identity"), "{none}");
    }

    #[test]
    fn an_unknown_system_is_refused_by_name() {
        let e = refused(&PEERS.replace(
            "systems = [\"linux-x64\"]\nbatch",
            "systems = [\"linux-riscv\"]\nbatch",
        ));
        assert!(
            e.contains("linux-riscv") && e.contains("[branches.\"main\"] systems"),
            "{e}"
        );
        let e = refused(&PEERS.replace(
            "\"cli:build\" = [\"linux-x64\",",
            "\"cli:build\" = [\"win\",",
        ));
        assert!(e.contains("\"win\""), "{e}");
        let e = refused(&PEERS.replace(
            "systems = [\"linux-x64\"]\n\n[signers.forge]",
            "systems = [\"x\"]\n\n[signers.forge]",
        ));
        assert!(e.contains("[signers.box]") && e.contains("\"x\""), "{e}");
    }

    #[test]
    fn a_pool_runner_its_signer_may_not_claim_is_refused() {
        let e = refused(&PEERS.replace(
            "systems = [\"linux-x64\", \"linux-arm64\", \"macos-arm64\"]\n\n[signers.sessions]",
            "systems = [\"linux-x64\", \"linux-arm64\"]\n\n[signers.sessions]",
        ));
        assert!(
            e.contains("[pools.forge]") && e.contains("macos-arm64"),
            "{e}"
        );
    }

    #[test]
    fn a_signer_of_an_unknown_kind_is_refused() {
        let e = refused(&format!("{PEERS}\n[signers.build]\ngpg = \"k\"\n"));
        assert_eq!(
            e,
            "[signers.build] is a gpg signer, a kind that sluice does not know; it knows github, \
             kms and ssh"
        );
    }

    #[test]
    fn a_pool_of_an_unknown_kind_is_refused() {
        let e = refused(&format!(
            "{PEERS}\n[pools.build]\ngitlab = {{ pipeline = \"x\" }}\nsigner = \"forge\"\n\
             runners = {{ linux-x64 = \"run\" }}\n"
        ));
        assert_eq!(
            e,
            "[pools.build] is a gitlab pool, a kind that sluice does not know; it knows github, \
             codebuild and hosts"
        );
    }

    const KEY: &str = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab";

    /// Text of the form that a key's public half has: the core reads no more
    /// of it.
    fn half() -> String {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode([7; PUBLIC_BYTES])
    }

    /// [`PEERS`] with the signer and the pool `aws`, their lines `signer` and
    /// `pool`.
    fn with_aws(signer: &str, pool: &str) -> String {
        format!("{PEERS}\n[signers.aws]\n{signer}\n\n[pools.aws]\nsigner = \"aws\"\n{pool}\n")
    }

    fn kms_signer() -> String {
        format!("kms = \"{KEY}\"\npublic = \"{}\"", half())
    }

    const ON_CODEBUILD: &str = "codebuild = { region = \"us-west-2\", pool = \"acme-pool\" }\n\
         runners = { linux-x64 = \"linux-x64\" }";

    #[test]
    fn a_kms_signer_names_its_key_and_its_public_half() {
        let of = |lines: &str| format!("{PEERS}\n[signers.aws]\n{lines}\n");
        let half = half();
        for partition in ["aws", "aws-us-gov", "aws-cn"] {
            let arn = KEY.replace("arn:aws:", &format!("arn:{partition}:"));
            let p = Policy::parse(&of(&format!("kms = \"{arn}\"\npublic = \"{half}\""))).unwrap();
            let key = KmsKey::of(&p.signers["aws"].identity).unwrap();
            assert_eq!((&key.text, &key.public), (&arn, &half));
            assert_eq!(key.arn.partition, partition);
            assert_eq!(key.arn.region, "us-west-2");
            assert_eq!(key.arn.account, "111122223333");
            assert_eq!(key.arn.key, "1234abcd-12ab-34cd-56ef-1234567890ab");
        }
        for name in [
            "alias/checks",
            "1234abcd-12ab-34cd-56ef-1234567890ab",
            "arn:aws:kms:us-west-2:111122223333:alias/checks",
            "arn:aws:s3:us-west-2:111122223333:key/1234abcd",
            "arn:aws:kms:us-west-2:1111:key/1234abcd",
        ] {
            let e = refused(&of(&format!("kms = \"{name}\"\npublic = \"{half}\"")));
            assert!(
                e.contains("[signers.aws] kms") && e.contains("the ARN of the key"),
                "{e}"
            );
        }
        let e = refused(&of(&format!("kms = \"{KEY}\"")));
        assert!(
            e.contains("[signers.aws]") && e.contains("no public"),
            "{e}"
        );
        for public in ["\"not base64!\"", "\"c2hvcnQ=\"", "3"] {
            let e = refused(&of(&format!("kms = \"{KEY}\"\npublic = {public}")));
            assert!(e.contains("[signers.aws] public"), "{e}");
        }
        let e = refused(&of(&format!("ssh = \"k\"\npublic = \"{half}\"")));
        assert!(e.contains("[signers.aws] public"), "{e}");
    }

    #[test]
    fn a_codebuild_pool_names_its_region_and_its_pool() {
        let of = |pool: &str| with_aws(&kms_signer(), pool);
        let both = ON_CODEBUILD.replace(
            "\"linux-x64\" }",
            "\"linux-x64\", linux-arm64 = \"linux-arm64\" }",
        );
        let p = Policy::parse(&of(&both)).unwrap();
        let pool = p.pools.iter().find(|p| p.name == "aws").unwrap();
        assert!(pool.starts_jobs() && pool.kind.0 == CODEBUILD);
        assert_eq!(pool.runners["linux-arm64"], "linux-arm64");

        let e = refused(&of(
            &ON_CODEBUILD.replace("pool =", "project = \"x\", pool =")
        ));
        assert!(
            e.contains("[pools.aws] codebuild") && e.contains("project"),
            "{e}"
        );
        for (from, to, key) in [
            ("region = \"us-west-2\", ", "", "region"),
            (", pool = \"acme-pool\"", "", "pool"),
            ("us-west-2", "US West", "region"),
            ("\"acme-pool\"", "3", "pool"),
            ("acme-pool", "Acme", "pool"),
            ("acme-pool", "1acme", "pool"),
            ("acme-pool", "a234567890123456789012345678901", "pool"),
        ] {
            let e = refused(&of(&ON_CODEBUILD.replace(from, to)));
            assert!(
                e.contains("[pools.aws] codebuild") && e.contains(key),
                "{to}: {e}"
            );
        }
        let e = refused(&of(
            &ON_CODEBUILD.replace("= \"linux-x64\" }", "= \"a b\" }")
        ));
        assert!(e.contains("[pools.aws] runners.linux-x64"), "{e}");
        let e = refused(&of(&ON_CODEBUILD.replace("us-west-2", "eu-west-1")));
        assert!(
            e.contains("[pools.aws] codebuild")
                && e.contains("eu-west-1")
                && e.contains("us-west-2")
                && e.contains("signer aws"),
            "{e}"
        );
    }

    /// A signer the gate trusts with `systems = []` may claim no run and
    /// counts for no result, whatever the run's system, one naming none
    /// included (`a-signer-with-no-systems-claims-no-run`); one naming
    /// systems claims those, and one naming none every system.
    #[test]
    fn a_signer_that_may_claim_no_system_claims_nothing() {
        let p = Policy::parse(
            &format!(
                "{PEERS}\n[signers.lead]\nssh = \"lead ssh-ed25519 AAAA\"\nsystems = []\n\n\
                 [signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\nsystems = [\"linux-x64\"]\n"
            )
            .replace(
                "trust = [\"box\", \"forge\"]\nconfined = true\n",
                "trust = [\"lead\", \"studio\", \"sessions\"]\n",
            ),
        )
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert_eq!(main.claims["lead"].1, Some(Vec::new()));
        for system in [None, Some("linux-x64"), Some("macos-arm64")] {
            assert!(!main.may_claim("lead", system), "{system:?}");
            assert!(!main.trusts_signed("lead", false, system), "{system:?}");
        }
        assert!(main.may_claim("studio", Some("linux-x64")));
        assert!(main.may_claim("studio", None));
        assert!(!main.may_claim("studio", Some("macos-arm64")));
        assert!(
            main.may_claim("sessions", None) && main.may_claim("sessions", Some("macos-arm64"))
        );
        assert!(!main.may_claim("box", Some("linux-x64")), "untrusted");
    }

    #[test]
    fn a_pool_signs_as_its_kinds_signer() {
        // A github pool signing as an SSH signer.
        let e = refused(&PEERS.replace("signer = \"forge\"", "signer = \"box\""));
        assert!(
            e.contains("[pools.forge] is a github pool")
                && e.contains("its signer box is a ssh signer")
                && e.contains("a github pool's jobs sign as a github signer"),
            "{e}"
        );
        // A pool of hosts signing as a github signer.
        let e = refused(&format!(
            "{PEERS}\n[pools.studio]\nhosts = {{}}\nsigner = \"forge\"\n"
        ));
        assert!(
            e.contains("[pools.studio] is a hosts pool")
                && e.contains("its signer forge is a github signer")
                && e.contains("a hosts pool's machines sign as an ssh signer"),
            "{e}"
        );
        // A pool on CodeBuild and a kms signer are each the other's alone.
        for signer in ["box", "forge"] {
            let pool = with_aws(&kms_signer(), ON_CODEBUILD);
            let e = refused(&pool.replace("signer = \"aws\"", &format!("signer = \"{signer}\"")));
            assert!(
                e.contains("[pools.aws] is a codebuild pool")
                    && e.contains(&format!("its signer {signer} is a "))
                    && e.contains("a codebuild pool's jobs sign as a kms signer"),
                "{e}"
            );
        }
        for (pool, kind) in [
            ("hosts = {}", "hosts"),
            (
                "github = { workflow = \"w.yml\" }\nrunners = { linux-x64 = \"x\" }",
                "github",
            ),
        ] {
            let e = refused(&with_aws(&kms_signer(), pool));
            assert!(
                e.contains(&format!("[pools.aws] is a {kind} pool"))
                    && e.contains("its signer aws is a kms signer"),
                "{e}"
            );
        }
        // A kind sluice does not know.
        let e = refused(&PEERS.replace(
            "github = { workflow = \".github/workflows/sluice.yml\" }\nsigner",
            "gitlab = { pipeline = \"x\" }\nsigner",
        ));
        assert!(e.contains("[pools.forge] is a gitlab pool"), "{e}");
        let e = refused(&PEERS.replace("signer = \"forge\"", "signer = \"nobody\""));
        assert!(e.contains("nobody"), "{e}");
    }

    /// `PEERS` with its pool named `github` and `setup` set to `setup`,
    /// or no `setup` key for `None`.
    fn with_setup(setup: Option<&str>) -> String {
        let line = setup.map(|s| format!("setup = {s}\n")).unwrap_or_default();
        PEERS.replace("[pools.forge]", "[pools.github]").replace(
            "signer = \"forge\"\n",
            &format!("signer = \"forge\"\n{line}"),
        )
    }

    #[test]
    fn a_pool_on_github_names_its_setup() {
        for (setup, names, entering) in [
            (Some("\"proto\""), &["proto"][..], None),
            (None, &[][..], None),
            (Some("[]"), &[][..], None),
            (Some("[\"nix\", \"proto\"]"), &["nix", "proto"][..], None),
            (
                Some("\"devenv\""),
                &["devenv"][..],
                Some(vec!["devenv", "print-dev-env"]),
            ),
            (
                Some("[\"devenv\", \"proto\"]"),
                &["devenv", "proto"][..],
                Some(vec!["devenv", "print-dev-env"]),
            ),
            (
                Some("[\"proto\", \"devenv\"]"),
                &["proto", "devenv"][..],
                Some(vec!["devenv", "print-dev-env"]),
            ),
        ] {
            let p = Policy::parse(&with_setup(setup)).unwrap();
            let pool = &p.pools[0];
            assert_eq!(pool.name, "github");
            let read: Vec<&str> = pool.setup.iter().map(|s| s.name).collect();
            assert_eq!(read, names, "{setup:?}");
            // Each setup is the crate's own.
            for s in &pool.setup {
                assert!(std::ptr::eq(*s, sluice_setup::named(s.name).unwrap()));
            }
            let none = || -> Result<std::path::PathBuf, ()> { panic!("no bash is asked for") };
            assert_eq!(
                sluice_setup::entering(&pool.setup, none),
                Ok(entering.map(|c| c.into_iter().map(String::from).collect())),
                "{setup:?}"
            );
        }
    }

    /// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
    /// point 12: a tree's setup is read alone. A chain is read in its
    /// order, a pool that names none has none, and a key sluice does not
    /// know elsewhere in the file refuses nothing; a setup sluice does not
    /// know, a pool the file does not name and a file that is no TOML each
    /// say why.
    #[test]
    fn a_trees_setup_is_read_alone() {
        let read = |text: &str| -> std::result::Result<Vec<&str>, String> {
            setup_in(text, "github")
                .map(|setup| setup.iter().map(|s| s.name).collect())
                .map_err(|e| format!("{e:#}"))
        };
        for (setup, names) in [
            (None, vec![]),
            (Some("[]"), vec![]),
            (Some("\"proto\""), vec!["proto"]),
            (Some("[\"nix\", \"proto\"]"), vec!["nix", "proto"]),
            (Some("[\"proto\", \"nix\"]"), vec!["proto", "nix"]),
        ] {
            assert_eq!(read(&with_setup(setup)), Ok(names), "{setup:?}");
        }
        // Another part of the file that this sluice cannot read.
        let newer = with_setup(Some("\"proto\"")) + "\n[from_a_newer_sluice]\nkey = 1\n";
        assert!(Policy::parse(&newer).is_err());
        assert_eq!(read(&newer), Ok(vec!["proto"]));

        let e = read(&with_setup(Some("\"bun\""))).unwrap_err();
        assert_eq!(
            e,
            format!(
                "is refused: [pools.github] setup names bun, which sluice does not know; the \
                 setups sluice knows are {}",
                sluice_setup::known()
            )
        );
        for text in ["", "[pools.actions]\nsetup = \"proto\"\n", "pools = 1\n"] {
            assert_eq!(read(text).unwrap_err(), "names no pool github", "{text:?}");
        }
        let e = read("[pools.github\n").unwrap_err();
        assert!(e.starts_with("is no TOML: "), "{e}");
    }

    #[test]
    fn a_setup_sluice_does_not_know_is_refused() {
        let known = "proto, nix and devenv";
        // A name sluice does not know.
        let e = refused(&with_setup(Some("[\"proto\", \"bun\"]")));
        assert!(
            e.contains("[pools.github] setup") && e.contains("bun") && e.contains(known),
            "{e}"
        );
        // A name given twice.
        let e = refused(&with_setup(Some("[\"proto\", \"nix\", \"proto\"]")));
        assert!(
            e.contains("[pools.github] setup") && e.contains("proto twice") && e.contains(known),
            "{e}"
        );
        // Another form.
        for other in ["3", "{ proto = true }", "[\"proto\", 3]"] {
            let e = refused(&with_setup(Some(other)));
            assert!(
                e.contains("[pools.github] setup") && e.contains(known),
                "{other}: {e}"
            );
        }
    }

    #[test]
    fn a_remote_branch_with_signers_trusts_signers_by_name() {
        let e = refused(&PEERS.replace("trust = [\"box\", \"forge\"]", "trust = [\"sandbox\"]"));
        assert!(
            e.contains("\"sandbox\"") && e.contains("trust lists signers"),
            "{e}"
        );
        let e = refused(&PEERS.replace("trust = [\"box\", \"forge\"]", "trust = [\"ci\"]"));
        assert!(e.contains("\"ci\", no signer"), "{e}");
        let p = Policy::parse(&PEERS.replace("trust = [\"box\", \"forge\"]\n", "")).unwrap();
        assert!(p.rules_for("main").unwrap().unwrap().trust.is_empty());
    }

    #[test]
    fn without_signers_a_remote_branch_keeps_its_kinds() {
        let p = Policy::parse(
            "[branches.main]\nremote = \"origin\"\ntrust = [\"confined\", \"sandbox\"]\nsystems = []\n",
        )
        .unwrap();
        let main = p.rules_for("main").unwrap().unwrap();
        assert!(!main.signed);
        assert_eq!(main.trust, ["confined", "sandbox"]);
        let e = refused("[branches.main]\nconfined = true\n");
        assert!(e.contains("list \"confined\" in trust"), "{e}");
    }

    #[test]
    fn the_lease_is_never_a_branchs() {
        for key in ["lease", "alive"] {
            let e = refused(&format!("[branches.main]\n{key} = \"1m\"\n"));
            assert!(
                e.contains(&format!("sets {key}")) && e.contains("[peers]"),
                "{e}"
            );
        }
    }

    /// Guarding passes over a table, a branch's field and a signer's field
    /// no sluice yet reads, each of which the full reading refuses.
    #[test]
    fn guarding_passes_over_what_it_does_not_need() {
        let table = "[later]\nx = 1\n";
        let field = "[branches.\"bolt/*\"]\nremote = \"origin\"\nlater = true\n";
        let signer = "[signers.box]\nssh = \"k\"\nlater = 1\n";
        for text in [table, field, signer] {
            assert!(Policy::parse(text).is_err(), "{text}");
        }
        let p = Policy::guarding(&format!("{table}{field}{signer}")).unwrap();
        let bolt = p.rules_for("bolt/x").unwrap().unwrap();
        assert_eq!(bolt.remote.as_deref(), Some("origin"));
        assert!(p.rules_for("main").unwrap().is_none());
        assert_eq!(p.signers.keys().collect::<Vec<_>>(), ["box"]);
        assert!(Policy::guarding("").unwrap().branches.is_empty());
    }

    /// A value guarding needs, of the wrong kind, is an error naming it.
    #[test]
    fn guarding_refuses_what_it_needs_of_the_wrong_kind() {
        let e = format!(
            "{:#}",
            Policy::guarding("[branches.\"bolt/*\"]\nremote = 1\n").unwrap_err()
        );
        assert!(
            e.contains("[branches.\"bolt/*\"] remote") && e.contains('1'),
            "{e}"
        );
        let e = format!(
            "{:#}",
            Policy::guarding("[branches]\nmain = 1\n").unwrap_err()
        );
        assert!(e.contains("[branches.\"main\"] must be a table"), "{e}");
        let e = format!("{:#}", Policy::guarding("signers = 1\n").unwrap_err());
        assert!(e.contains("[signers] must be a table"), "{e}");
        assert!(Policy::guarding("[branches.\"bolt/*\"\nnot toml").is_err());
    }

    /// Guarding and the full reading agree on every example policy: the
    /// same patterns in the same order, each one's `remote`, and the same
    /// signers' names.
    #[test]
    fn guarding_reads_the_examples_as_parse_does() {
        let own = (
            "sluice's own",
            include_str!("../../../.config/sluice.toml"),
            "main",
        );
        let consts = [("POLICY", POLICY, "main"), ("PEERS", PEERS, "main")];
        for (name, text, _) in EXAMPLES.into_iter().chain([own]).chain(consts) {
            let full = Policy::parse(text).unwrap_or_else(|e| panic!("{DIR}/{name}: {e:#}"));
            let guarding = Policy::guarding(text).unwrap_or_else(|e| panic!("{DIR}/{name}: {e:#}"));
            let routes = |p: &Policy| -> Vec<(String, Option<String>)> {
                p.branches
                    .iter()
                    .map(|(n, r)| (n.clone(), r.remote.clone()))
                    .collect()
            };
            assert_eq!(routes(&guarding), routes(&full), "{name}");
            assert!(
                guarding.signers.keys().eq(full.signers.keys()),
                "{name}: {:?} and {:?}",
                guarding.signers.keys(),
                full.signers.keys()
            );
        }
    }

    /// One walk of every pattern gives each table a branch it governs and
    /// each tie a branch, both shortest, as `rules_for` reads them.
    #[test]
    fn governed_names_a_branch_for_each_table_and_each_tie() {
        let of = |patterns: &[&str]| {
            let text: String = patterns
                .iter()
                .map(|p| format!("[branches.\"{p}\"]\n"))
                .collect();
            let p = Policy::parse(&text).unwrap();
            let found = p.governed().unwrap();
            // Each branch is governed, or tied, as `table_for` reads it.
            for (i, branch) in &found.tables {
                assert_eq!(p.table_for(branch).unwrap(), Some(*i), "{branch}");
            }
            for branch in found.ties.values() {
                assert!(p.table_for(branch).is_err(), "{branch}");
            }
            found
        };
        let tie = |a, b, branch: &str| BTreeMap::from([((a, b), branch.to_string())]);

        let two = of(&["release/a*", "release/*b"]);
        assert_eq!(two.ties, tie(0, 1, "release/ab"));
        assert_eq!(two.tables.len(), 2);
        assert_eq!(two.tables[&0], "release/a");

        let settled = of(&["release/a*", "release/*b", "release/a*b"]);
        assert_eq!(settled.ties, BTreeMap::new());
        assert_eq!(settled.tables[&2], "release/ab");

        let apart = of(&["bolt/*", "fix/*"]);
        assert_eq!(apart.ties, BTreeMap::new());
        // A `*` may take nothing, but no branch ends with a `/`.
        assert_eq!(apart.tables[&0].len(), "bolt/x".len());
        assert!(apart.tables[&0].starts_with("bolt/"));

        // An exact name wins over the patterns that tie at it.
        let exact = of(&["a*", "*b", "ab"]);
        assert_eq!(exact.tables[&2], "ab");
        assert_eq!(exact.ties[&(0, 1)].len(), 3);

        // `*` never crosses `/`, so these share no branch.
        let slash = of(&["*", "*/*"]);
        assert_eq!(slash.ties, BTreeMap::new());
        assert_eq!(slash.tables[&0].len(), 1);
        assert_eq!(slash.tables[&1].len(), 3);
        assert_eq!(of(&["a*c", "a/c"]).tables[&1], "a/c");

        // A table whose every branch another names more closely has none.
        let hidden = of(&["a/*", "a//b"]);
        assert_eq!(hidden.tables.keys().collect::<Vec<_>>(), [&0]);

        let many: String = ('a'..='z')
            .map(|c| format!("[branches.\"*{c}*\"]\n"))
            .collect();
        let e = Policy::parse(&many).unwrap().governed().unwrap_err();
        assert!(e.to_string().contains("too many to compare"), "{e}");
    }
}
