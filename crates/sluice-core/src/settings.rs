//! What sluice reads of its own settings in a tree before that tree lands:
//! its policy and the workflows a round relies on, by the code a round
//! reads them with
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_seams::{
    Listing, PoolRead, SettingsRefusal, SettingsRefused, Tests, Tree, TreeRead, WorkflowsOf,
};

use crate::policy::{CheckPlace, Fault, Policy, Pool, Rules, Signer, POLICY_PATH};

/// The rule a gate breaks that does not trust who gives its checks, by its
/// claim's name.
pub const TRUST_RULE: &str = "a-run-counts-only-through-a-signer-the-gate-trusts";

/// The rule a workflow breaks whose run job asks to write, by its claim's
/// name.
pub const RUN_JOB_RULE: &str = "a-launched-run-runs-in-one-job-and-is-signed-in-another";

/// The permissions that a run job may not ask to write: the registry's, and
/// that of the identity it could sign with.
const RUN_JOB_NEVER_WRITES: [&str; 2] = ["packages", "id-token"];

/// What reading a tree's settings came to.
#[derive(Clone, Debug)]
pub enum SettingsRead {
    /// Everything of them sluice cannot read, one at least.
    Refused(Vec<SettingsRefusal>),
    /// The policy, whose every gate is read.
    Read(TreeSettings),
}

/// A tree's settings, each of which sluice reads.
#[derive(Clone, Debug)]
pub struct TreeSettings {
    pub policy: Policy,
    /// The version of the sluice that reads it, for what it refuses.
    sluice: Option<String>,
}

impl SettingsRead {
    /// This reading, as made by the sluice whose version is `version`.
    pub(crate) fn by(mut self, version: Option<&str>) -> SettingsRead {
        let version = version.map(str::to_string);
        match &mut self {
            SettingsRead::Refused(why) => {
                for refusal in why {
                    refusal.sluice = version.clone();
                }
            }
            SettingsRead::Read(settings) => settings.sluice = version,
        }
        self
    }

    /// This reading of a tree whose policy is `policy`, as a pool's job
    /// takes it: past each refusal of a release rule. The hosts judged
    /// those before the job started, and the job's sluice, which its action
    /// installs, may be of another version and write the workflows
    /// otherwise.
    pub(crate) fn past_rules(self, policy: Option<Policy>) -> SettingsRead {
        let SettingsRead::Refused(mut why) = self else {
            return self;
        };
        let sluice = why.first().and_then(|r| r.sluice.clone());
        let all = why.clone();
        why.retain(|r| r.rule.is_none());
        match (why.is_empty(), policy) {
            (true, Some(policy)) => SettingsRead::Read(TreeSettings { policy, sluice }),
            (true, None) => SettingsRead::Refused(all),
            (false, _) => SettingsRead::Refused(why),
        }
    }
}

/// One check a gate of a policy requires, and where; or one key of the
/// policy that sluice cannot read ([`crate::policy::Fault`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateEntry {
    /// The `[branches]` pattern whose gate requires it; empty for a key.
    pub gate: String,
    pub entry: String,
    /// Its line in `.config/sluice.toml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// Why sluice cannot read it, for a key; none for a check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl TreeSettings {
    /// Each check each gate of the policy requires, in the order written.
    pub fn entries(&self) -> Vec<GateEntry> {
        gate_entries(&self.policy)
    }

    /// What the settings check asks of the tree's own list of tasks: every
    /// check any gate of its policy requires, once each; `None` where none
    /// requires any.
    pub fn listing(&self) -> Option<Listing> {
        let mut entries: Vec<String> = Vec::new();
        for e in self.entries() {
            if !entries.contains(&e.entry) {
                entries.push(e.entry);
            }
        }
        (!entries.is_empty()).then(|| Listing {
            entries,
            tests: self.policy.tests.clone(),
        })
    }

    /// Why the tree fails the settings check by its list of tasks, each
    /// entry nothing gives named in every gate that requires it.
    pub fn refusals(&self, refused: &SettingsRefused) -> Vec<SettingsRefusal> {
        match refused {
            SettingsRefused::Refused(words) => vec![SettingsRefusal {
                why: format!("the task runner could not list the tree's tasks: {words}"),
                sluice: self.sluice.clone(),
                ..SettingsRefusal::default()
            }],
            SettingsRefused::Missing(missing) => self
                .entries()
                .into_iter()
                .filter(|e| missing.contains(&e.entry))
                .map(|e| SettingsRefusal {
                    file: POLICY_PATH.into(),
                    line: e.line,
                    why: no_task_gives(&e.entry, "the tree"),
                    sluice: self.sluice.clone(),
                    gate: Some(e.gate),
                    entry: Some(e.entry),
                    rule: None,
                })
                .collect(),
        }
    }
}

/// Each check each gate of `policy` requires, in the order written.
pub fn gate_entries(policy: &Policy) -> Vec<GateEntry> {
    policy
        .branches
        .iter()
        .flat_map(|(gate, rules)| {
            rules.require.iter().enumerate().map(|(n, e)| GateEntry {
                gate: gate.clone(),
                entry: e.clone(),
                line: rules.require_lines.get(n).copied(),
                why: None,
            })
        })
        .collect()
}

/// Each key of `policy` that sluice cannot read, and reads its gates past.
pub fn unread_keys(policy: &Policy) -> Vec<GateEntry> {
    let key = |f: &crate::policy::Fault| GateEntry {
        gate: String::new(),
        entry: f.key.clone(),
        line: None,
        why: Some(f.why.clone()),
    };
    policy.faults.iter().map(key).collect()
}

/// What work does to `entry` of the branch's own policy to land: a setup
/// comes from the tree under test, so work that names a known one always
/// can. A list that names a pool that is not there stops only the checks
/// that it leaves no place ([`left_no_place`]).
pub fn mended_by(entry: &GateEntry) -> &'static str {
    match entry.why {
        None => "adds the task or stops requiring it",
        Some(_) if entry.entry.starts_with("[pools.") => "names a setup that sluice knows",
        Some(_) => "mends that list",
    }
}

/// Where a branch is kept, which decides who may push past its queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept<'a> {
    /// On this remote.
    On(&'a str),
    /// In this host's own files.
    Here,
    /// Its policy cannot say which.
    Unknown,
}

/// The way out where no queue can land the mend of `branch`: that none can,
/// who may push the mend past it, and the command for that.
pub fn past_the_queue(branch: &str, kept: Kept<'_>) -> String {
    let on = |remote: &str| {
        format!(
            "whoever the rules of {remote} let push to {branch} pushes the mend past the queue: \
             git push {remote} <commit>:{branch}"
        )
    };
    let here = format!(
        "whoever keeps this repository moves {branch} to the mend past the queue: \
         sluice protect --remove && git update-ref refs/heads/{branch} <commit> && sluice protect"
    );
    let who = match kept {
        Kept::On(remote) => on(remote),
        Kept::Here => here,
        Kept::Unknown => format!(
            "where {branch} is on a remote, {}; where it is not, {here}",
            on("<remote>")
        ),
    };
    format!("no queue can land the mend; {who}")
}

/// The way out of `branch`'s own policy, `bytes`, where it does not parse
/// ([`past_the_queue`]); `None` where it does. The remote is read past
/// every other fault, as the branch is routed ([`Policy::guarding`]).
pub fn way_out(branch: &str, bytes: &[u8]) -> Option<String> {
    Policy::read(bytes).err()?;
    let remote = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| Policy::guarding(text).ok())
        .and_then(|policy| policy.remote_of(branch).ok());
    let kept = match &remote {
        Some(Some(remote)) => Kept::On(remote),
        Some(None) => Kept::Here,
        None => Kept::Unknown,
    };
    Some(past_the_queue(branch, kept))
}

/// What is said of each of `checks`, of which `branch` needs a result, that
/// its own `policy` leaves nowhere to run, since a list there names a pool
/// that is not there: the check, each such list, and the way out
/// ([`past_the_queue`]). A gate is read from the branch's current revision
/// alone, so no work that mends the list can have the check run
/// (`a-branchs-gate-is-read-from-its-current-revision`).
pub fn left_no_place(branch: &str, policy: &Policy, checks: &[String]) -> Vec<String> {
    let Ok(Some(rules)) = policy.rules_for(branch) else {
        return Vec::new();
    };
    let kept = match &rules.remote {
        Some(remote) => Kept::On(remote),
        None => Kept::Here,
    };
    let mut said: Vec<String> = Vec::new();
    for check in checks {
        let absent = policy.absent_pools(check);
        if absent.is_empty() || !nowhere(rules, check) {
            continue;
        }
        let lists: Vec<&str> = absent.iter().map(|f| f.why.as_str()).collect();
        let words = format!(
            "{check} needs a result and runs nowhere: {branch}'s own {POLICY_PATH}: {}; {}",
            lists.join("; "),
            past_the_queue(branch, kept)
        );
        if !said.contains(&words) {
            said.push(words);
        }
    }
    said
}

/// Whether the `[runs_on]` lists of `rules` leave `check` no place at all.
fn nowhere(rules: &Rules, check: &str) -> bool {
    rules.places_of(check).is_some_and(|p| p.is_empty())
}

/// That no task of `branch` itself gives `entry`, a check one of its own
/// gates requires, and where that is written; or why sluice cannot read
/// `entry`, a key of its own policy.
pub fn branch_lacks(branch: &str, entry: &GateEntry) -> String {
    if let Some(why) = &entry.why {
        return format!("{branch}'s own {POLICY_PATH}: {why}");
    }
    let at = match entry.line {
        Some(line) => format!(" ({POLICY_PATH} line {line})"),
        None => String::new(),
    };
    format!(
        "{}, which the gate of {} requires{at}",
        no_task_gives(&entry.entry, branch),
        entry.gate
    )
}

/// Why `entry`, a check a gate requires, is refused where no task of `of`
/// gives it.
pub fn no_task_gives(entry: &str, of: &str) -> String {
    match entry.strip_prefix('#') {
        Some(tag) => format!("no task of {of} has the tag {tag}"),
        None => format!("{of} has no task {entry}"),
    }
}

/// What has landed where a tree is to land, which it is compared with: the
/// current revision of its branch, where that has one, at a submit the
/// branch's revision that the head was cut from, and the current one of the
/// branch that one follows, where the host can read it.
#[derive(Clone, Copy, Default)]
pub struct Landed<'a> {
    pub own: Option<&'a dyn Tree>,
    pub cut_from: Option<&'a dyn Tree>,
    pub followed: Option<&'a dyn Tree>,
}

/// A landed tree, and its policy where it holds one that sluice can read.
struct LandedTree<'a> {
    tree: &'a dyn Tree,
    policy: Option<Policy>,
}

impl<'a> LandedTree<'a> {
    fn of(tree: Option<&'a dyn Tree>) -> Result<Option<LandedTree<'a>>> {
        let Some(tree) = tree else {
            return Ok(None);
        };
        let bytes = tree.file(POLICY_PATH)?;
        let policy = bytes.and_then(|bytes| Policy::read(&bytes).ok());
        Ok(Some(LandedTree { tree, policy }))
    }

    fn read(&self) -> TreeRead<'a> {
        TreeRead {
            pools: self.policy.as_ref().map(pools_of).unwrap_or_default(),
            tree: self.tree,
        }
    }
}

/// The pools of `policy`, as the check seam is given them.
fn pools_of(policy: &Policy) -> Vec<PoolRead> {
    let read = |p: &Pool| PoolRead {
        name: p.name.clone(),
        kind: p.kind.clone(),
        runners: p.runners.clone(),
    };
    policy.pools.iter().map(read).collect()
}

/// The settings of `tree`, for work that lands on `branch`:
/// its policy, the gate it gives `branch`, a gate for each branch any other
/// of its tables could match, the signers each gate trusts, and the
/// workflows as `tests` reads them, beside what has `landed`. A pool that a
/// `[runs_on]` list names and that is not there is refused where the
/// branch's own revision does not hold the same fault. A policy that
/// does not parse is told alone, since nothing after it can be read;
/// every other refusal is told at once. An error is a file that could not
/// be read, which says nothing of the tree.
pub fn read(
    branch: &str,
    tree: &dyn Tree,
    landed: Landed<'_>,
    tests: &dyn Tests,
) -> Result<SettingsRead> {
    let of_policy = |gate: Option<String>, why: String| SettingsRefusal {
        file: POLICY_PATH.into(),
        gate,
        why,
        ..SettingsRefusal::default()
    };
    let Some(bytes) = tree.file(POLICY_PATH)? else {
        let why = format!("the tree has no {POLICY_PATH}");
        return Ok(SettingsRead::Refused(vec![of_policy(None, why)]));
    };
    let policy = match Policy::read(&bytes) {
        Ok(p) => p,
        Err(e) => return Ok(SettingsRead::Refused(vec![unparsed(&bytes, &e)])),
    };
    let own_landed = LandedTree::of(landed.own)?;
    // A list of the branch's own revision that names a pool that is not
    // there is read without it, so work that leaves it so is blamed for
    // nothing and waits for nothing.
    let held = |fault: &Fault| {
        let own = own_landed.as_ref().and_then(|own| own.policy.as_ref());
        fault.absent.is_some()
            && own.is_some_and(|own| own.faults.iter().any(|f| f.absent == fault.absent))
    };
    let mut refused: Vec<SettingsRefusal> = policy
        .faults
        .iter()
        .filter(|f| !held(f))
        .map(|f| SettingsRefusal {
            entry: Some(f.key.clone()),
            ..of_policy(None, f.why.clone())
        })
        .collect();
    let pattern = |i: usize| policy.branches[i].0.clone();
    let own = policy.tables_for(branch);
    match policy.rules_for(branch) {
        Ok(Some(_)) => {}
        Ok(None) => refused.push(of_policy(
            None,
            format!("no [branches] table names {branch}"),
        )),
        Err(e) => {
            let gate = (own.len() == 1).then(|| pattern(own[0]));
            refused.push(of_policy(gate, format!("{e:#}")));
        }
    }
    match policy.governed() {
        Err(e) => refused.push(of_policy(None, format!("{e:#}"))),
        Ok(governed) => {
            let tables = governed
                .tables
                .iter()
                .filter(|(i, _)| own != [**i])
                .map(|(i, b)| (Some(pattern(*i)), b));
            let ties = governed
                .ties
                .iter()
                .filter(|((a, b), _)| !(own.contains(a) && own.contains(b)))
                .map(|(_, b)| (None, b));
            // Read as a round of such a branch reads its gate.
            for (gate, other) in tables.chain(ties) {
                if let Err(e) = policy.rules_for(other) {
                    refused.push(of_policy(gate, format!("{e:#}")));
                }
            }
        }
    }
    let cut_from_landed = LandedTree::of(landed.cut_from)?;
    let followed_landed = LandedTree::of(landed.followed)?;
    let policies = own_landed
        .iter()
        .chain(&cut_from_landed)
        .chain(&followed_landed);
    refused.extend(untrusted(
        &policy,
        policies.filter_map(|landed| landed.policy.as_ref()),
    ));
    refused.extend(tests.workflows(&WorkflowsOf {
        tree: TreeRead {
            pools: pools_of(&policy),
            tree,
        },
        own: own_landed.as_ref().map(LandedTree::read),
        cut_from: cut_from_landed.as_ref().map(LandedTree::read),
        followed: followed_landed.as_ref().map(LandedTree::read),
    })?);
    Ok(match refused.is_empty() {
        true => SettingsRead::Read(TreeSettings {
            policy,
            sluice: None,
        }),
        false => SettingsRead::Refused(refused),
    })
}

/// A check a gate requires that no signer the gate trusts can give on a
/// system it must pass on.
struct Gap {
    /// The gate's `[branches]` pattern.
    gate: String,
    /// The check, as `require` names it.
    check: String,
    /// The system, where the check names one.
    system: Option<String>,
    /// The policy's signers that could give it, were they trusted.
    could: Vec<String>,
}

impl Gap {
    /// Whether this is the gap `other`, whichever signers could close it.
    fn is(&self, other: &Gap) -> bool {
        self.gate == other.gate && self.check == other.check && self.system == other.system
    }
}

/// Each gap of each gate of `policy` on a branch whose records are on its
/// remote, in the order written. A tag is read by its own name, as a round
/// reads it for a run that holds it. A pool that `[runs_on]` names and the
/// gate does not trust is no gap where a signer it trusts can give the
/// check: `[runs_on]` speaks for every branch, and a round starts no run of
/// this one there. A check that runs nowhere is no gap: its list names a
/// pool that is not there, which is that list's fault and no signer's.
fn gaps(policy: &Policy) -> Vec<Gap> {
    let mut gaps = Vec::new();
    for (gate, rules) in policy.branches.iter().filter(|(_, r)| r.signed) {
        for check in &rules.require {
            let systems: Vec<Option<&str>> = match rules.systems_of(check) {
                [] => vec![None],
                named => named.iter().map(|s| Some(s.as_str())).collect(),
            };
            if nowhere(rules, check) {
                continue;
            }
            for system in systems {
                let could = could_give(policy, rules, check, system);
                if !could.iter().any(|s| rules.trusts_signed(s, true, system)) {
                    gaps.push(Gap {
                        gate: gate.clone(),
                        check: check.clone(),
                        system: system.map(str::to_string),
                        could: could.into_iter().map(str::to_string).collect(),
                    });
                }
            }
        }
    }
    gaps
}

/// The refusal of each gap of `policy` that no policy `landed` has: those of
/// one gate, on one system and with the same signers that could close them,
/// are told together.
fn untrusted<'p>(
    policy: &Policy,
    landed: impl Iterator<Item = &'p Policy>,
) -> Vec<SettingsRefusal> {
    let landed: Vec<Gap> = landed.flat_map(gaps).collect();
    let mut brought = gaps(policy);
    brought.retain(|gap| !landed.iter().any(|l| l.is(gap)));
    let mut refused = Vec::new();
    for (gate, _) in &policy.branches {
        let mut ungiven: BTreeMap<(&Option<String>, &[String]), Vec<&str>> = BTreeMap::new();
        for gap in brought.iter().filter(|gap| gap.gate == *gate) {
            let alike = ungiven.entry((&gap.system, &gap.could)).or_default();
            alike.push(&gap.check);
        }
        for ((system, could), checks) in ungiven {
            let on = system.as_ref().map(|s| format!(" on {s}"));
            let who = match could {
                [] => "nor can any other signer the policy names".into(),
                could => format!("the policy's signers that can: {}", could.join(", ")),
            };
            refused.push(SettingsRefusal {
                file: POLICY_PATH.into(),
                gate: Some(gate.clone()),
                entry: Some("trust".into()),
                why: format!(
                    "no signer it lists can give {}{}; {who}",
                    checks.join(", "),
                    on.unwrap_or_default()
                ),
                rule: Some(TRUST_RULE.into()),
                ..SettingsRefusal::default()
            });
        }
    }
    refused
}

/// Why the workflow at `file` is refused for `job`, its run job, the one that
/// runs the checks and the repository's own steps, by the `permissions` that
/// it asks for, each with its access: one refusal for each that it asks to
/// write and may not, since it runs the branch's code and holds no
/// credential that writes
/// (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`). A
/// workflow that asks to write everything is given as asking for each.
pub fn run_job_refusals(
    file: &str,
    job: &str,
    permissions: &[(&str, &str)],
) -> Vec<SettingsRefusal> {
    permissions
        .iter()
        .filter(|(name, access)| RUN_JOB_NEVER_WRITES.contains(name) && *access == "write")
        .map(|(name, _)| SettingsRefusal {
            file: file.into(),
            entry: Some(format!("{name}: write")),
            why: format!(
                "its run job {job} asks for {name}: write, and a job that runs the branch's \
                 code holds nothing that writes; take the line out, since the sign job pushes \
                 the run's files and signs"
            ),
            rule: Some(RUN_JOB_RULE.into()),
            ..SettingsRefusal::default()
        })
        .collect()
}

/// The signers of `policy` that could give `check` on `system`, or on any
/// where it names none, were they trusted by the gate of `rules`: each that
/// may make the claims the gate relies on, and stands where the check may
/// run, as the signer of a pool sluice starts jobs in, with a runner of the
/// system, or as one of hosts, those of a pool among them, whose machines
/// claim runs themselves.
fn could_give<'p>(
    policy: &'p Policy,
    rules: &Rules,
    check: &str,
    system: Option<&str>,
) -> Vec<&'p str> {
    let places = rules.places_of(check);
    let check = [check.to_string()];
    let stands = |name: &str| {
        let started = |p: &&Pool| p.signer == name && p.starts_jobs();
        let mut pools = policy.pools.iter().filter(started).peekable();
        match pools.peek() {
            // A signer of jobs that no pool names signs nothing.
            None => {
                let stands = rules.stands.get(name);
                stands.is_some_and(|s| s.contains(&CheckPlace::Hosts))
                    && rules.admits(places.as_ref(), name)
            }
            Some(_) => pools.any(|p| {
                rules.may_run_in_pool(&check, &p.name)
                    && match system {
                        Some(system) => p.runners.contains_key(system),
                        None => !p.runners.is_empty(),
                    }
            }),
        }
    };
    let claims = |signer: &Signer| {
        let system = match system {
            Some(system) => signer.may_claim(system),
            None => signer.systems.as_ref().is_none_or(|s| !s.is_empty()),
        };
        system && (signer.confined || !rules.confined)
    };
    policy
        .signers
        .iter()
        .filter(|(name, signer)| claims(signer) && stands(name))
        .map(|(name, _)| name.as_str())
        .collect()
}

/// The refusal of a policy that does not parse, `bytes`, for `e`: `e`'s
/// words, as a round says them, with the line and the gate they are of
/// where they say.
fn unparsed(bytes: &[u8], e: &anyhow::Error) -> SettingsRefusal {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let why = format!("{e:#}");
    let line = e
        .chain()
        .find_map(|c| c.downcast_ref::<toml::de::Error>())
        .and_then(|e| e.span())
        .map(|s| crate::policy::line_at(text, s.start));
    // The table the line is in, or the one sluice's own words begin with.
    let gate = match line {
        Some(n) => text
            .lines()
            .take(n)
            .filter(|l| l.trim_start().starts_with('['))
            .last()
            .and_then(gate_of),
        None => gate_of(&why),
    };
    SettingsRefusal {
        file: POLICY_PATH.into(),
        line,
        gate,
        why,
        ..SettingsRefusal::default()
    }
}

/// The `[branches]` pattern of the TOML table header `text` begins with.
fn gate_of(text: &str) -> Option<String> {
    let text = text.trim_start();
    let header = &text[..=text.find(']')?];
    let table: toml::Table = toml::from_str(header).ok()?;
    let branches = table.get("branches")?.as_table()?;
    branches.keys().next().cloned()
}

#[cfg(test)]
mod tests {
    use sluice_fakes::{Fakes, Files};

    use super::*;

    /// The refusals of a tree whose policy is `policy`, for `branch`.
    fn refused(branch: &str, policy: Option<&str>) -> Vec<SettingsRefusal> {
        refused_beside(branch, policy, [None; 3])
    }

    /// The refusals of a tree whose policy is `policy`, for `branch`, beside
    /// the `landed` policies: of the branch's own revision, of the one the
    /// head was cut from and of the followed branch's.
    fn refused_beside(
        branch: &str,
        policy: Option<&str>,
        landed: [Option<&str>; 3],
    ) -> Vec<SettingsRefusal> {
        let f = Fakes::new();
        let tree_of = |policy: &str| Files::from([(POLICY_PATH, policy)]);
        let tree: Files = policy.map(|p| (POLICY_PATH, p)).into_iter().collect();
        let [own, cut_from, followed] = landed.map(|p| p.map(tree_of));
        let landed = Landed {
            own: own.as_ref().map(|t| t as &dyn Tree),
            cut_from: cut_from.as_ref().map(|t| t as &dyn Tree),
            followed: followed.as_ref().map(|t| t as &dyn Tree),
        };
        match read(branch, &tree, landed, &f.tests).unwrap() {
            SettingsRead::Refused(r) => {
                assert!(r.iter().all(|r| r.file == POLICY_PATH), "{r:?}");
                r
            }
            SettingsRead::Read(_) => Vec::new(),
        }
    }

    /// Each way a tree gives its branch, or another its tables match, no
    /// gate is refused, naming the file, the gate where one is meant, and
    /// why; and a tree refused for more than one is told each.
    #[test]
    fn a_tree_with_no_readable_gate_is_refused_with_why() {
        let one = |branch: &str, policy: Option<&str>| {
            let mut r = refused(branch, policy);
            assert_eq!(r.len(), 1, "{r:?}");
            r.remove(0)
        };
        let none = one("main", None);
        assert_eq!(none.why, "the tree has no .config/sluice.toml");
        assert_eq!((none.gate, none.line), (None, None));

        let text = "[tests]\nrunner = \"moon\"\n\n[branches.main]\nrequires = [\"a:test\"]\n";
        let unparsed = one("main", Some(text));
        assert_eq!(unparsed.gate.as_deref(), Some("main"));
        assert_eq!(unparsed.line, Some(5));
        assert!(unparsed.why.contains("requires"), "{}", unparsed.why);
        let own_words = one("main", Some("[branches.\"bolt/*\"]\nparallel = 0\n"));
        assert_eq!(own_words.gate.as_deref(), Some("bolt/*"));

        let renamed = one("main", Some("[branches.trunk]\n"));
        assert_eq!(renamed.why, "no [branches] table names main");

        let two = "[branches.\"bolt/a*\"]\n[branches.\"bolt/*x\"]\n";
        let tied = one("bolt/a-x", Some(two));
        assert!(
            ["bolt/a-x ", "\"bolt/a*\"", "\"bolt/*x\""]
                .iter()
                .all(|w| tied.why.contains(w)),
            "{}",
            tied.why
        );
        assert_eq!(tied.gate, None);

        let other = "[branches.main]\n[branches.\"release/a*\"]\n[branches.\"release/*b\"]\n";
        let tied = one("main", Some(other));
        assert!(
            ["release/ab ", "\"release/a*\"", "\"release/*b\""]
                .iter()
                .all(|w| tied.why.contains(w)),
            "{}",
            tied.why
        );
        assert_eq!(
            refused(
                "main",
                Some(&format!("{other}[branches.\"release/a*b\"]\n"))
            ),
            []
        );

        let pulls = "[branches.main]\nremote = \"origin\"\n[branches.main.pull_requests]\n";
        let unkept = one("main", Some(pulls));
        assert_eq!(unkept.gate.as_deref(), Some("main"));
        assert!(
            unkept.why.starts_with("main takes pull requests"),
            "{}",
            unkept.why
        );
        // The same of another branch, and both faults told at once.
        let both = refused("fix/1", Some(&format!("{pulls}{two}")));
        assert_eq!(both.len(), 3, "{both:?}");
        assert_eq!(both[0].why, "no [branches] table names fix/1");
        assert_eq!(both[1].gate.as_deref(), Some("main"));
    }

    /// The policy of a repository with hosts that sign as `sessions`, on
    /// macOS alone, and a pool `forge` for `linux-x64` that signs as `ci`,
    /// with `gates` as its `[branches]` and the rest.
    fn signed(gates: &str) -> String {
        format!(
            "[systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\
             macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\
             [signers.sessions]\nssh = \"mac ssh-ed25519 AAAA mac\"\nsystems = [\"macos-arm64\"]\n\
             [signers.ci]\ngithub = {{ workflow = \"w.yml\", ref = \"refs/heads/main\" }}\n\
             [pools.forge]\ngithub = {{ workflow = \"w.yml\" }}\nsigner = \"ci\"\n\
             runners = {{ linux-x64 = \"ubuntu-24.04\" }}\n{gates}"
        )
    }

    /// The refusals of `signed(gates)`, each of the gate `gate`, its `trust`
    /// and the rule: their words.
    fn untrusted_by(gate: &str, gates: &str) -> Vec<String> {
        let of = |r: SettingsRefusal| {
            assert_eq!(r.gate.as_deref(), Some(gate), "{r:?}");
            assert_eq!(r.entry.as_deref(), Some("trust"), "{r:?}");
            assert_eq!(r.rule.as_deref(), Some(TRUST_RULE), "{r:?}");
            assert_eq!(r.line, None);
            r.why
        };
        let refused = refused("main", Some(&signed(gates)));
        refused.into_iter().map(of).collect()
    }

    const MAIN: &str = "[branches.main]\nremote = \"origin\"\n";

    /// satisfies: settings-check, "A check may name a pool that only some
    /// branches trust": a gate that does not trust a pool `[runs_on]` names
    /// for its check is refused for nothing where a signer it trusts can give
    /// the check; and where only that pool could run it, the refusal names
    /// the check and the pool's signer.
    #[test]
    fn a_check_may_name_a_pool_only_some_branches_trust() {
        let gates = |systems: &str, require: &str| {
            format!(
                "{MAIN}trust = [\"sessions\", \"ci\"]\nrequire = [\"{require}\"]\n\
                 systems = [\"linux-x64\"]\n\
                 [branches.\"bolt/*\"]\nremote = \"origin\"\ntrust = [\"sessions\"]\n\
                 require = [\"{require}\"]\nsystems = [\"{systems}\"]\n"
            )
        };
        // Hosts and a pool, the hosts with the check's system.
        let either = "[runs_on]\n\"#check-fast\" = [\"hosts\", \"forge\"]\n";
        let fast = gates("macos-arm64", "#check-fast") + either;
        assert_eq!(untrusted_by("", &fast), Vec::<String>::new());

        // The pool alone.
        let alone = "[runs_on]\n\"cli:dist-*\" = [\"forge\"]\n";
        let dist = gates("linux-x64", "cli:dist-x86_64-linux") + alone;
        assert_eq!(
            untrusted_by("bolt/*", &dist),
            [
                "no signer it lists can give cli:dist-x86_64-linux on linux-x64; the policy's \
                 signers that can: ci"
            ]
        );
        // Where each branch trusts the pool, neither is refused.
        let both = dist.replace("trust = [\"sessions\"]", "trust = [\"ci\"]");
        assert_eq!(untrusted_by("", &both), Vec::<String>::new());
    }

    /// satisfies: settings-check, "A gap in a gate's trust that has landed
    /// blames no one": a gap is its gate, check and system. One that the
    /// branch's own revision, the one the head was cut from or the followed
    /// branch's has is refused in no tree, whatever else its policy changes;
    /// each other is, naming none that has landed.
    #[test]
    fn a_landed_gap_blames_no_one() {
        // `main` trusts hosts on macOS alone, so nothing gives its checks
        // on Linux.
        let gate = |require: &str, more: &str| {
            signed(&format!(
                "{MAIN}trust = [\"sessions\"]\nsystems = [\"linux-x64\"]\n\
                 require = [{require}]\n{more}"
            ))
        };
        let had = gate("\"#suite\"", "");
        assert_eq!(refused("main", Some(&had)).len(), 1);
        // What is refused of `tree` where `landed` is the policy of the
        // branch's own revision, the same where it is that of the one the
        // head was cut from or the followed one's.
        let beside = |tree: &str, landed: &str| -> Vec<String> {
            let by = |landed| -> Vec<String> {
                let refused = refused_beside("main", Some(tree), landed);
                refused.iter().map(ToString::to_string).collect()
            };
            let landed = Some(landed);
            let own = by([landed, None, None]);
            for bare in [Some("[branches.main]\n"), None] {
                assert_eq!(by([bare, landed, None]), own);
                assert_eq!(by([bare, None, landed]), own);
            }
            own
        };
        let none = Vec::<String>::new();
        let one = |refused: Vec<String>, words: &[&str], not: &[&str]| {
            assert_eq!(refused.len(), 1, "{refused:?}");
            for word in words {
                assert!(refused[0].contains(word), "{word}: {refused:?}");
            }
            for word in not {
                assert!(!refused[0].contains(word), "{word}: {refused:?}");
            }
        };

        // Another line of the policy.
        assert_eq!(beside(&had, &had), none);
        assert_eq!(beside(&format!("# ours\n{had}"), &had), none);
        let costs = format!("{had}[costs]\n\"a:test\" = {{ cores = 2 }}\n");
        assert_eq!(beside(&costs, &had), none);
        // A signer more that could close it is no new gap.
        let could = format!("{had}[signers.left]\nssh = \"left ssh-ed25519 AAAA left\"\n");
        assert_eq!(beside(&could, &had), none);

        // A second gap, alike or on another system, and in another gate.
        let second = gate("\"#suite\", \"cli:dist\"", "");
        one(
            beside(&second, &had),
            &["the gate of main", "cli:dist on linux-x64"],
            &["#suite"],
        );
        let away = "[runs_on]\n\"#suite\" = [\"forge\"]\n";
        let two = gate("\"#suite\"", away).replace(
            "systems = [\"linux-x64\"]\nrequire",
            "systems = [\"linux-x64\", \"macos-arm64\"]\nrequire",
        );
        one(
            beside(&two, &gate("\"#suite\"", away)),
            &["#suite on macos-arm64"],
            &["linux-x64"],
        );
        let other = "[branches.\"bolt/*\"]\nremote = \"origin\"\ntrust = [\"sessions\"]\n\
                     systems = [\"linux-x64\"]\nrequire = [\"#suite\"]\n";
        one(
            beside(&gate("\"#suite\"", other), &had),
            &["the gate of bolt/*", "#suite on linux-x64"],
            &["main"],
        );

        // A signer that no pool names, landed and newly brought.
        let left = signed(&format!(
            "[signers.left]\ngithub = {{ workflow = \"v.yml\", ref = \"refs/heads/main\" }}\n\
             {MAIN}require = [\"#suite\"]\ntrust = [\"left\"]\n"
        ));
        assert_eq!(beside(&format!("# ours\n{left}"), &left), none);
        let trusted = left.replace("trust = [\"left\"]", "trust = [\"ci\"]");
        one(beside(&left, &trusted), &["#suite"], &[]);

        // A landed policy that does not parse has no gap.
        one(beside(&had, "[branches.main"), &["#suite"], &[]);
    }

    /// A pool of hosts names no runner: its signer gives a check on each
    /// system it may claim, where the check may run on hosts or in that
    /// pool.
    #[test]
    fn a_pool_of_hosts_is_read_by_what_its_signer_may_claim() {
        let farm = "[signers.farm]\nssh = \"box ssh-ed25519 AAAA box\"\n\
                    systems = [\"linux-x64\"]\n[pools.farm]\nhosts = {}\nsigner = \"farm\"\n";
        let gate = |system: &str, trust: &str, place: &str| {
            format!(
                "{farm}{MAIN}require = [\"a:t\"]\nsystems = [\"{system}\"]\n\
                 trust = [\"{trust}\"]\n[runs_on]\n\"a:t\" = [\"{place}\"]\n"
            )
        };
        let none = Vec::<String>::new();
        assert_eq!(
            untrusted_by("", &gate("macos-arm64", "sessions", "hosts")),
            none
        );
        assert_eq!(untrusted_by("", &gate("linux-x64", "farm", "hosts")), none);
        assert_eq!(untrusted_by("", &gate("linux-x64", "farm", "farm")), none);
        assert_eq!(
            untrusted_by("main", &gate("linux-x64", "sessions", "farm")),
            [
                "no signer it lists can give a:t on linux-x64; the policy's signers that can: \
                 farm"
            ]
        );
        assert_eq!(
            untrusted_by("main", &gate("linux-x64", "sessions", "hosts")),
            [
                "no signer it lists can give a:t on linux-x64; the policy's signers that can: \
                 farm"
            ]
        );
    }

    /// A check that no signer the gate trusts can give on a system it must
    /// pass on is refused, naming the check, the system and the signers of
    /// the policy that could; a gate that requires nothing, and one whose
    /// state each host keeps, are read for none.
    #[test]
    fn a_signer_the_gate_trusts_can_give_each_required_check() {
        let one = |gates: &str| {
            let mut r = untrusted_by("main", &format!("{MAIN}{gates}"));
            assert_eq!(r.len(), 1, "{r:?}");
            r.remove(0)
        };
        let passes = |gates: &str| {
            let r = untrusted_by("", &format!("{MAIN}{gates}"));
            assert_eq!(r, Vec::<String>::new(), "{gates}");
        };
        // A signed branch that trusts no one.
        assert_eq!(
            one("require = [\"#suite\", \"a:lint\"]\n"),
            "no signer it lists can give #suite, a:lint; the policy's signers that can: ci, \
             sessions"
        );
        passes("require = [\"#suite\"]\ntrust = [\"ci\"]\n");
        passes("require = [\"#suite\"]\ntrust = [\"sessions\"]\n");

        // A system no trusted signer claims, or has a runner for.
        let dist = "require = [\"cli:dist\"]\nsystems = [\"linux-x64\"]\n";
        assert_eq!(
            one(&format!("{dist}trust = [\"sessions\"]\n")),
            "no signer it lists can give cli:dist on linux-x64; the policy's signers that can: ci"
        );
        passes(&format!("{dist}trust = [\"sessions\", \"ci\"]\n"));
        let mac = "require = [\"cli:dist\"]\nsystems = [\"macos-arm64\"]\ntrust = [\"ci\"]\n";
        assert_eq!(
            one(mac),
            "no signer it lists can give cli:dist on macos-arm64; the policy's signers that can: \
             sessions"
        );
        // Each system on its own.
        let two = "require = [\"a:t\"]\nsystems = [\"macos-arm64\", \"linux-x64\"]\n";
        assert_eq!(untrusted_by("main", &format!("{MAIN}{two}")).len(), 2);
        // The hosts' signer, of a check that may run in the pool alone.
        let away = "require = [\"a:t\"]\nsystems = [\"macos-arm64\"]\ntrust = [\"sessions\", \
                    \"ci\"]\n[runs_on]\n\"a:t\" = [\"forge\"]\n";
        assert_eq!(
            one(away),
            "no signer it lists can give a:t on macos-arm64; nor can any other signer the policy \
             names"
        );

        // A signer of jobs that no pool names, as one whose pool was removed.
        let poolless = signed(&format!(
            "[signers.left]\ngithub = {{ workflow = \"v.yml\", ref = \"refs/heads/main\" }}\n\
             {MAIN}require = [\"#suite\"]\ntrust = [\"left\"]\n"
        ));
        let r = refused("main", Some(&poolless));
        assert!(r.len() == 1 && r[0].why.ends_with("ci, sessions"), "{r:?}");

        // A signer that may claim no system gives nothing.
        let idle = signed(&format!(
            "[signers.lead]\nssh = \"lead ssh-ed25519 AAAA lead\"\nsystems = []\n{MAIN}\
             require = [\"#suite\"]\ntrust = [\"lead\"]\n"
        ));
        let r = refused("main", Some(&idle));
        assert!(r.len() == 1 && r[0].why.ends_with("ci, sessions"), "{r:?}");
        // Nor one that may not claim confined, where the gate asks for it.
        let why = one("require = [\"#suite\"]\ntrust = [\"sessions\"]\nconfined = true\n");
        assert!(
            why.ends_with("nor can any other signer the policy names"),
            "{why}"
        );

        passes("");
        let hosts = "[branches.main]\nrequire = [\"#suite\"]\ntrust = [\"sandbox\"]\n";
        assert_eq!(refused("main", Some(hosts)), []);
    }

    /// The check seam is given the tree and each landed tree with the pools
    /// of its own policy, none where that is missing or cannot be read, and
    /// passes over a refusal of a workflow whose content any landed tree
    /// holds.
    #[test]
    fn a_reading_is_given_what_has_landed() {
        const AT: &str = ".github/workflows/w.yml";
        let f = Fakes::new();
        let pool = |name: &str| {
            format!(
                "[branches.main]\n[pools.{name}]\ngithub = {{ workflow = \"w.yml\" }}\n\
                 signer = \"ci\"\nrunners = {{ linux-x64 = \"ubuntu-24.04\" }}\n\
                 [signers.ci]\n\
                 github = {{ workflow = \"w.yml\", ref = \"refs/heads/main\" }}\n\
                 [systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n"
            )
        };
        let tree_of = |policy: &str, workflow: &str| -> Files {
            Files::from([(POLICY_PATH, policy), (AT, workflow)])
        };
        let refusal = SettingsRefusal {
            file: AT.into(),
            why: "not YAML".into(),
            ..SettingsRefusal::default()
        };
        f.world.refuses_workflow(refusal, "jobs: [");
        let passes = |own: Option<&Files>, cut_from: Option<&Files>, followed: Option<&Files>| {
            let landed = Landed {
                own: own.map(|t| t as &dyn Tree),
                cut_from: cut_from.map(|t| t as &dyn Tree),
                followed: followed.map(|t| t as &dyn Tree),
            };
            let tree = tree_of(&pool("here"), "jobs: [");
            let read = read("main", &tree, landed, &f.tests).unwrap();
            let given = f.world.workflow_asks().pop().expect("an ask");
            (matches!(read, SettingsRead::Read(_)), given)
        };
        let given = |landed: [Option<&[&str]>; 3]| {
            let names = |pools: &[&str]| pools.iter().map(|p| p.to_string()).collect::<Vec<_>>();
            let [own, cut_from, followed] = landed.map(|pools| pools.map(names));
            [Some(names(&["here"])), own, cut_from, followed]
        };

        assert_eq!(passes(None, None, None), (false, given([None; 3])));
        let same = tree_of(&pool("own"), "jobs: [");
        let other = tree_of(&pool("base"), "jobs: {}");
        assert_eq!(
            passes(Some(&same), None, Some(&other)),
            (true, given([Some(&["own"]), None, Some(&["base"])]))
        );
        assert_eq!(
            passes(Some(&other), None, Some(&same)),
            (true, given([Some(&["base"]), None, Some(&["own"])]))
        );
        assert_eq!(
            passes(Some(&other), Some(&same), None),
            (true, given([Some(&["base"]), Some(&["own"]), None]))
        );
        assert_eq!(
            passes(Some(&other), None, None),
            (false, given([Some(&["base"]), None, None]))
        );
        // A policy that does not parse, and none, give no pools.
        let unparsed = tree_of("[branches.main", "jobs: {}");
        let none = Files::from([(AT, "jobs: [")]);
        assert_eq!(
            passes(Some(&unparsed), None, Some(&none)),
            (true, given([Some(&[]), None, Some(&[])]))
        );
    }

    /// Every policy a test of the policy refuses, the settings reading
    /// refuses in a round's own words, so a policy the check passes is one
    /// a round reads.
    #[test]
    fn the_settings_reading_refuses_what_a_round_refuses() {
        use crate::{policy, Seams, Sluice, SystemClock};
        let texts = policy::tests::refused_texts();
        assert!(texts.len() > 80, "{} texts", texts.len());
        for text in texts {
            let f = Fakes::new();
            let at = f.world.init("main", &[(POLICY_PATH, &text)]);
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
            let round = Sluice::new(seams, &SystemClock)
                .rules_at("main", &at)
                .expect_err(&text);
            let refused = refused("main", Some(&text));
            assert_eq!(refused.len(), 1, "{text}\n{refused:?}");
            assert_eq!(
                format!("{round:#}"),
                match way_out("main", text.as_bytes()) {
                    Some(way) => format!(
                        "main's policy: {POLICY_PATH} at {at}: {}\n{way}",
                        refused[0].why.trim_end()
                    ),
                    None => format!("main's policy: {POLICY_PATH} at {at}: {}", refused[0].why),
                },
            );
        }
    }

    /// pool-hand-over's "A permission that writes": a run job that asks to
    /// write the registry or an identity is refused for each, naming the
    /// file, the job and the permission; one that reads them, or asks for
    /// another, is not.
    #[test]
    fn a_run_job_that_asks_to_write_is_refused() {
        const FILE: &str = ".github/workflows/sluice.yml";
        let of = |permissions: &[(&str, &str)]| run_job_refusals(FILE, "checks", permissions);
        let reads = [
            ("contents", "read"),
            ("packages", "read"),
            ("id-token", "none"),
        ];
        assert_eq!(of(&reads), []);
        assert_eq!(of(&[]), []);
        for permission in ["packages", "id-token"] {
            let refused = of(&[("contents", "read"), (permission, "write")]);
            let [refusal] = &refused[..] else {
                panic!("one refusal: {refused:?}");
            };
            assert_eq!(refusal.file, FILE);
            assert_eq!(refusal.rule.as_deref(), Some(RUN_JOB_RULE));
            let asks = format!("run job checks asks for {permission}: write");
            assert!(refusal.to_string().contains(&asks), "{refusal}");
        }
        let both = of(&[("packages", "write"), ("id-token", "write")]);
        assert_eq!(both.len(), 2, "{both:?}");
    }

    /// gate-mend's "No place is left", "One of two places is there" and "The
    /// check needs a result": a check whose list names one pool, which is
    /// not there, runs in no place at all, and the branch's other checks run
    /// as before. Work that leaves the list so is blamed for nothing; work
    /// that brings it, or another such pool, is refused for that alone. What
    /// is said of the check names it, its list and the way out.
    #[test]
    fn a_check_with_no_place_left_runs_nowhere_and_blames_nobody() {
        let main = "[branches.main]\nrequire = [\"cli:dist\", \"a:test\"]\n\n";
        let sound = format!("{main}[runs_on]\n\"cli:dist\" = [\"hosts\"]\n");
        let gone = sound.replace("[\"hosts\"]", "[\"forge\"]");
        let policy = Policy::read(gone.as_bytes()).unwrap();
        let rules = policy.rules_for("main").unwrap().unwrap();
        let of = |check: &str| [check.to_string()];
        let (dist, test) = (of("cli:dist"), of("a:test"));
        for signer in [None, Some("box")] {
            assert!(!rules.may_run_on(&dist, signer));
            assert!(rules.may_run_on(&test, signer));
        }
        assert!(!rules.may_run_in_pool(&dist, "forge"));

        // The branch's own revision holds it, whatever else the work does.
        let landed = [Some(gone.as_str()), None, None];
        let costs = format!("{gone}\n[costs]\n\"a:test\" = {{ cores = 2 }}\n");
        for tree in [&gone, &costs, &sound] {
            let refused = refused_beside("main", Some(tree), landed);
            assert!(refused.is_empty(), "{tree}\n{refused:?}");
        }
        // The work brings it: to a branch without it, or a second one.
        let second = gone.replace("[\"forge\"]", "[\"forge\", \"mill\"]");
        for (tree, landed, pool) in [(&gone, &sound, "forge"), (&second, &gone, "mill")] {
            let refused = refused_beside("main", Some(tree), [Some(landed), None, None]);
            let [refusal] = &refused[..] else {
                panic!("one refusal: {refused:?}");
            };
            assert_eq!(refusal.entry.as_deref(), Some("[runs_on] \"cli:dist\""));
            assert!(refusal.why.contains(pool), "{refusal}");
        }
        // Held only where the work was cut, it is to take the branch in.
        let cut = [Some(sound.as_str()), Some(gone.as_str()), None];
        assert_eq!(refused_beside("main", Some(&gone), cut).len(), 1);

        // The branch says it, as a fault that work mends.
        let keys = unread_keys(&policy);
        let [key] = &keys[..] else {
            panic!("one key");
        };
        let says = branch_lacks("main", key);
        assert!(
            says.contains("\"cli:dist\"") && says.contains("\"forge\""),
            "{says}"
        );
        assert_eq!(mended_by(key), "mends that list");

        // And of a check that needs a result, the way out.
        let both = [dist.clone(), test.clone(), dist.clone()].concat();
        let said = left_no_place("main", &policy, &both);
        let [said] = &said[..] else {
            panic!("the check once: {said:?}");
        };
        for word in [
            "cli:dist needs a result and runs nowhere",
            "[runs_on] \"cli:dist\"",
            "no queue can land the mend",
            "refs/heads/main <commit>",
        ] {
            assert!(said.contains(word), "{word}: {said}");
        }
        // Nothing of one that has another place, or that may run.
        let other = Policy::read(
            gone.replace("[\"forge\"]", "[\"forge\", \"hosts\"]")
                .as_bytes(),
        );
        assert!(left_no_place("main", &other.unwrap(), &both).is_empty());
        assert!(left_no_place("main", &policy, &test).is_empty());
    }

    /// gate-mend's "A push past the queue broke it": the way out names who
    /// may push and the command, by the remote that the policy still names
    /// past its fault, by this host's own files where it names none, and by
    /// both where nothing of it can be read. A policy that reads needs none.
    #[test]
    fn the_way_out_names_who_may_push_and_the_command() {
        let on_origin = "[branches.main]\nremote = \"origin\"\nrequires = []\n";
        let here = "[branches.main]\nrequires = []\n";
        let push = "past the queue: git push origin <commit>:main";
        let moved = "git update-ref refs/heads/main <commit>";
        for (policy, says, not) in [
            (on_origin, vec![push], "update-ref"),
            (here, vec![moved, "sluice protect --remove"], "git push"),
            (
                "[branches",
                vec!["git push <remote> <commit>:main", moved],
                "origin",
            ),
        ] {
            let way = way_out("main", policy.as_bytes()).expect("a way out");
            assert!(way.starts_with("no queue can land the mend; "), "{way}");
            for word in says {
                assert!(way.contains(word), "{word}: {way}");
            }
            assert!(!way.contains(not), "{way}");
        }
        assert_eq!(way_out("main", b"[branches.main]\n"), None);
    }
}
