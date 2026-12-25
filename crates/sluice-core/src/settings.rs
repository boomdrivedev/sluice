//! What sluice reads of its own settings in a tree before that tree lands:
//! its policy and the workflows a round relies on, by the code a round
//! reads them with
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_seams::{Listing, PoolRead, SettingsRefusal, SettingsRefused, Tests};

use crate::policy::{Policy, POLICY_PATH};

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

/// The settings of the tree `file` reads, for work that lands on `branch`:
/// its policy, the gate it gives `branch`, a gate for each branch any other
/// of its tables could match, and the workflows `tests` relies on. A policy
/// that does not parse is told alone, since nothing after it can be read;
/// every other refusal is told at once. An error is a file that could not
/// be read, which says nothing of the tree.
pub fn read(
    branch: &str,
    file: &dyn Fn(&str) -> Result<Option<Vec<u8>>>,
    tests: &dyn Tests,
) -> Result<SettingsRead> {
    let of_policy = |gate: Option<String>, why: String| SettingsRefusal {
        file: POLICY_PATH.into(),
        gate,
        why,
        ..SettingsRefusal::default()
    };
    let Some(bytes) = file(POLICY_PATH)? else {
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
    let pools: Vec<PoolRead> = policy
        .pools
        .iter()
        .map(|p| PoolRead {
            name: p.name.clone(),
            kind: p.kind.clone(),
        })
        .collect();
    refused.extend(tests.workflows(&pools, file)?);
    Ok(match refused.is_empty() {
        true => SettingsRead::Read(TreeSettings {
            policy,
            sluice: None,
        }),
        false => SettingsRead::Refused(refused),
    })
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
    use sluice_fakes::Fakes;

    use super::*;

    /// The refusals of a tree whose policy is `policy`, for `branch`.
    fn refused(branch: &str, policy: Option<&str>) -> Vec<SettingsRefusal> {
        let f = Fakes::new();
        let file = |path: &str| {
            assert_eq!(path, POLICY_PATH);
            Ok(policy.map(|p| p.as_bytes().to_vec()))
        };
        match read(branch, &file, &f.tests).unwrap() {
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
