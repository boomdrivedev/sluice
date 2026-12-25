//! What sluice reads of its own settings in a tree before that tree lands:
//! its policy and the workflows a round relies on, by the code a round
//! reads them with
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_seams::{Listing, PoolRead, SettingsRefusal, SettingsRefused, Tests, Tree, WorkflowsOf};

use crate::policy::{CheckPlace, Policy, Pool, Rules, Signer, POLICY_PATH};

/// The rule a gate breaks that does not trust who gives its checks, by its
/// claim's name.
pub const TRUST_RULE: &str = "a-run-counts-only-through-a-signer-the-gate-trusts";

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
/// can.
pub fn mended_by(entry: &GateEntry) -> &'static str {
    match entry.why {
        None => "adds the task or stops requiring it",
        Some(_) => "names a setup that sluice knows",
    }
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

/// The settings of `tree`, for work that lands on `branch`:
/// its policy, the gate it gives `branch`, a gate for each branch any other
/// of its tables could match, the signers each gate trusts, and the
/// workflows as `tests` reads them. A policy
/// that does not parse is told alone, since nothing after it can be read;
/// every other refusal is told at once. An error is a file that could not
/// be read, which says nothing of the tree.
pub fn read(branch: &str, tree: &dyn Tree, tests: &dyn Tests) -> Result<SettingsRead> {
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
    let mut refused: Vec<SettingsRefusal> = policy
        .faults
        .iter()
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
    refused.extend(untrusted(&policy));
    let pools: Vec<PoolRead> = policy
        .pools
        .iter()
        .map(|p| PoolRead {
            name: p.name.clone(),
            kind: p.kind.clone(),
            runners: p.runners.clone(),
        })
        .collect();
    refused.extend(tests.workflows(&WorkflowsOf {
        pools: &pools,
        tests: &policy.tests,
        tree,
    })?);
    Ok(match refused.is_empty() {
        true => SettingsRead::Read(TreeSettings {
            policy,
            sluice: None,
        }),
        false => SettingsRead::Refused(refused),
    })
}

/// Each gate of `policy`, on a branch whose records are on its remote, that
/// requires a check none it trusts may give: one `[runs_on]` sends to a pool
/// whose signer `trust` does not list, since a round starts no run of the
/// branch there; and one that no signer it trusts can give on a system the
/// check must pass on. Checks refused for one pool, or for one system and
/// the same signers, are told together. A tag is read by its own name, as a
/// round reads it for a run that holds it.
fn untrusted(policy: &Policy) -> Vec<SettingsRefusal> {
    let mut refused = Vec::new();
    for (gate, rules) in policy.branches.iter().filter(|(_, r)| r.signed) {
        let refusal = |why: String| SettingsRefusal {
            file: POLICY_PATH.into(),
            gate: Some(gate.clone()),
            entry: Some("trust".into()),
            why,
            rule: Some(TRUST_RULE.into()),
            ..SettingsRefusal::default()
        };
        let mut told: Vec<&str> = Vec::new();
        for pool in &policy.pools {
            let here = CheckPlace::Pool(pool.name.clone());
            let sent = |check: &&String| {
                // Named by a key, since "hosts" admits each pool of hosts
                // without sending a check to one.
                let mut keys = rules.place_keys_of(check).into_iter();
                keys.any(|(_, list)| list.contains(&here))
                    && rules.may_run_in_pool(&[check.to_string()], &pool.name)
            };
            let sent: Vec<&str> = rules.require.iter().filter(sent).map(|c| &**c).collect();
            if sent.is_empty() || rules.trusts(&pool.signer) {
                continue;
            }
            told.push(&pool.signer);
            refused.push(refusal(format!(
                "it lists no {}, the signer of the pool {}, where [runs_on] sends {}",
                pool.signer,
                pool.name,
                sent.join(", ")
            )));
        }
        // The checks no signer the gate trusts can give, by the system and
        // the signers that could, one the refusals above name among them.
        let mut ungiven: BTreeMap<(Option<&str>, Vec<&str>), Vec<&str>> = BTreeMap::new();
        for check in &rules.require {
            let systems = rules.systems_of(check);
            let systems: Vec<Option<&str>> = match systems {
                [] => vec![None],
                named => named.iter().map(|s| Some(s.as_str())).collect(),
            };
            for system in systems {
                let could = could_give(policy, rules, check, system);
                let given = |s: &&str| told.contains(s) || rules.trusts_signed(s, true, system);
                if !could.iter().any(given) {
                    ungiven.entry((system, could)).or_default().push(check);
                }
            }
        }
        for ((system, could), checks) in ungiven {
            let on = system.map(|s| format!(" on {s}")).unwrap_or_default();
            let who = match could.as_slice() {
                [] => "nor can any other signer the policy names".into(),
                could => format!("the policy's signers that can: {}", could.join(", ")),
            };
            refused.push(refusal(format!(
                "no signer it lists can give {}{on}; {who}",
                checks.join(", ")
            )));
        }
    }
    refused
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
        let f = Fakes::new();
        let tree: Files = policy.map(|p| (POLICY_PATH, p)).into_iter().collect();
        match read(branch, &tree, &f.tests).unwrap() {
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

    /// A gate that lets a check run by `[runs_on]` in a pool whose signer it
    /// does not trust is refused, naming the pool, its signer and each such
    /// check; one that sends its checks to no pool by name is not.
    #[test]
    fn a_gate_trusts_the_signer_of_each_pool_its_checks_are_sent_to() {
        let place = "[runs_on]\n\"cli:dist-*\" = [\"forge\"]\n";
        let bolt = "[branches.\"bolt/*\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n\
                    require = [\"cli:dist-x86_64-linux\", \"cli:dist-arm\", \"#fast\"]\n\
                    systems_for = { \"cli:dist-x86_64-linux\" = [\"linux-x64\"], \
                    \"cli:dist-arm\" = [\"linux-x64\"] }\n";
        let main = format!("{MAIN}trust = [\"sessions\"]\n");
        let sent = format!("{main}{bolt}trust = [\"sessions\"]\n{place}");
        assert_eq!(
            untrusted_by("bolt/*", &sent),
            [
                "it lists no ci, the signer of the pool forge, where [runs_on] sends \
                 cli:dist-x86_64-linux, cli:dist-arm"
            ]
        );
        let both = format!("{main}{bolt}trust = [\"sessions\", \"ci\"]\n{place}");
        assert_eq!(untrusted_by("", &both), Vec::<String>::new());
        // One of its places is enough, whatever else could give the check.
        let either = "[runs_on]\n\"#fast\" = [\"hosts\", \"forge\"]\n";
        let fast = "require = [\"#fast\"]\nsystems = [\"macos-arm64\"]\n";
        let r = untrusted_by("main", &format!("{main}{fast}{either}"));
        assert!(r.len() == 1 && r[0].contains("sends #fast"), "{r:?}");

        // Nothing sent there: its checks run on the hosts' system.
        let none = format!("{main}{fast}{place}");
        assert_eq!(untrusted_by("", &none), Vec::<String>::new());
        assert_eq!(
            untrusted_by("", &format!("{main}{fast}")),
            Vec::<String>::new()
        );
    }

    /// A pool of hosts names no runner: its signer gives a check on each
    /// system it may claim, where the check may run on hosts or in that
    /// pool. A list of `"hosts"` sends a check to no such pool, so its gate
    /// need not trust one's signer; a list that names the pool does.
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
            ["it lists no farm, the signer of the pool farm, where [runs_on] sends a:t"]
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
                format!("main's policy: {POLICY_PATH} at {at}: {}", refused[0].why),
            );
        }
    }
}
