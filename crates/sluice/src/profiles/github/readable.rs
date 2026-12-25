//! What the settings check reads of a tree's workflows: whether a pool's
//! can take a run and hand its result back, and whether each that sluice
//! writes can be read. Every name comes from the code that dispatches a run
//! and reads it back, so a change to one changes both. It needs the tree's
//! files alone: no key, no network, and no app.

use std::collections::BTreeSet;

use anyhow::Result;
use sluice_core::policy::POLICY_PATH;
use sluice_seams::{PoolRead, SettingsRefusal};
use yaml_rust2::{Yaml, YamlLoader};

use super::actions;
use super::workflows::{self, DIR, SLUICE, SLUICE_PR};

/// A file of the tree by its path, or `None` where the tree lacks it.
type Files<'f> = &'f dyn Fn(&str) -> Result<Option<Vec<u8>>>;

/// What sluice cannot read of the workflows of the tree `file` reads: the
/// one each GitHub pool of `pools` names, for what a round needs of it to
/// start a run there and find its result; and each other one sluice writes
/// that names its action, for a step that runs it. No other workflow is
/// read.
pub fn refusals(pools: &[PoolRead], file: Files<'_>) -> Result<Vec<SettingsRefusal>> {
    let mut refused = Vec::new();
    let mut read = BTreeSet::new();
    for pool in pools.iter().filter(|p| p.kind.0 == "github") {
        let table = format!("[pools.{}]", pool.name);
        let named = match actions::workflow(&pool.kind) {
            Ok(w) => w,
            Err(e) => {
                refused.push(SettingsRefusal {
                    file: POLICY_PATH.into(),
                    entry: Some("workflow".into()),
                    why: format!("{table}: {e:#}"),
                    ..SettingsRefusal::default()
                });
                continue;
            }
        };
        let path = format!("{DIR}/{named}");
        let whys = match file(&path)? {
            None => vec![Why::of(format!(
                "{table} names this workflow, which the tree does not hold"
            ))],
            Some(bytes) => match parsed(&bytes) {
                Err(why) => vec![why],
                Ok(doc) => of_a_pool(&doc, &table),
            },
        };
        refused.extend(whys.into_iter().map(|w| w.in_file(&path)));
        read.insert(path);
    }
    for name in [SLUICE, SLUICE_PR] {
        let path = format!("{DIR}/{name}");
        if read.contains(&path) {
            continue;
        }
        let Some(bytes) = file(&path)? else {
            continue;
        };
        if !String::from_utf8_lossy(&bytes).contains(workflows::ACTION) {
            continue;
        }
        let why = match parsed(&bytes) {
            Err(why) => Some(why),
            Ok(doc) => (!runs_the_action(&doc)).then(no_step),
        };
        refused.extend(why.map(|w| w.in_file(&path)));
    }
    Ok(refused)
}

/// Why one workflow is refused, where in it, and the key it is of.
struct Why {
    line: Option<usize>,
    entry: Option<String>,
    why: String,
}

impl Why {
    fn of(why: String) -> Why {
        Why {
            line: None,
            entry: None,
            why,
        }
    }

    fn at(entry: &str, why: String) -> Why {
        Why {
            line: None,
            entry: Some(entry.into()),
            why,
        }
    }

    fn in_file(self, path: &str) -> SettingsRefusal {
        SettingsRefusal {
            file: path.into(),
            line: self.line,
            entry: self.entry,
            why: self.why,
            ..SettingsRefusal::default()
        }
    }
}

/// The workflow `bytes` holds, or the line its YAML breaks at.
fn parsed(bytes: &[u8]) -> std::result::Result<Yaml, Why> {
    let text = std::str::from_utf8(bytes).map_err(|e| Why::of(format!("it is no text: {e}")))?;
    match YamlLoader::load_from_str(text) {
        Ok(docs) => docs
            .into_iter()
            .next()
            .ok_or_else(|| Why::of("it is empty".into())),
        Err(e) => Err(Why {
            line: Some(e.marker().line()),
            entry: None,
            why: format!("it is not YAML: {e}"),
        }),
    }
}

/// What the workflow `doc` lacks of what a round needs of the workflow a
/// pool, its table `table`, starts its runs in.
fn of_a_pool(doc: &Yaml, table: &str) -> Vec<Why> {
    let mut whys = Vec::new();
    match dispatched(doc) {
        None => whys.push(Why::at(
            "workflow_dispatch",
            format!("{table} starts its runs by workflow_dispatch, which it is not run on"),
        )),
        Some(declared) => {
            let sent = actions::run_input_names();
            for input in sent.iter().filter(|i| !declared.contains_key(*i)) {
                whys.push(Why::at(
                    input,
                    format!("{table} sends the input {input}, which it does not declare"),
                ));
            }
            for (input, _) in declared
                .iter()
                .filter(|(i, required)| **required && !sent.contains(*i))
            {
                whys.push(Why::at(
                    input,
                    format!("it requires the input {input}, which {table} does not send"),
                ));
            }
        }
    }
    if !titled(doc) {
        whys.push(Why::at(
            "run-name",
            format!(
                "{table} finds a run by its title, `{}`, which its run-name does not give",
                actions::run_title("${{ inputs.claim }}")
            ),
        ));
    }
    if !runs_the_action(doc) {
        whys.push(no_step());
    }
    let sign = workflows::sign_job();
    if !jobs(doc).any(|(key, job)| job["name"].as_str().unwrap_or(key) == sign) {
        whys.push(Why::at(
            sign,
            format!("{table} reads a run as recorded by its job {sign}, which it does not hold"),
        ));
    }
    whys
}

fn no_step() -> Why {
    Why::at(
        workflows::ACTION,
        format!("no step of it runs sluice's action, {}", workflows::ACTION),
    )
}

/// The inputs `doc`'s `workflow_dispatch` declares, each with whether it is
/// required; `None` where the workflow is not run on one.
fn dispatched(doc: &Yaml) -> Option<std::collections::BTreeMap<String, bool>> {
    const EVENT: &str = "workflow_dispatch";
    let on = &doc["on"];
    let named = on.as_str() == Some(EVENT)
        || on
            .as_vec()
            .is_some_and(|v| v.iter().any(|e| e.as_str() == Some(EVENT)))
        || on
            .as_hash()
            .is_some_and(|h| h.contains_key(&Yaml::String(EVENT.into())));
    named.then(|| {
        on[EVENT]["inputs"]
            .as_hash()
            .into_iter()
            .flatten()
            .filter_map(|(name, input)| {
                let required = input["required"].as_bool().unwrap_or(false);
                Some((name.as_str()?.to_string(), required))
            })
            .collect()
    })
}

/// Whether `doc`'s runs bear the title a round finds one by: the claim
/// after sluice's word, and nothing after it.
fn titled(doc: &Yaml) -> bool {
    doc["run-name"]
        .as_str()
        .and_then(|name| name.trim().strip_prefix(actions::run_title("").as_str()))
        .and_then(|rest| rest.trim().strip_prefix("${{")?.strip_suffix("}}"))
        .is_some_and(|expression| expression.contains("inputs.claim") && !expression.contains("}}"))
}

/// Each job of `doc`, by its key.
fn jobs(doc: &Yaml) -> impl Iterator<Item = (&str, &Yaml)> {
    doc["jobs"]
        .as_hash()
        .into_iter()
        .flatten()
        .filter_map(|(key, job)| Some((key.as_str()?, job)))
}

/// Whether a step of a job of `doc` runs sluice's action, at any ref.
fn runs_the_action(doc: &Yaml) -> bool {
    jobs(doc)
        .flat_map(|(_, job)| job["steps"].as_vec().into_iter().flatten())
        .filter_map(|step| step["uses"].as_str()?.split_once('@'))
        .any(|(action, _)| action == workflows::ACTION)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sluice_seams::{Setting, Settings};

    use super::*;

    fn pool(workflow: &str) -> PoolRead {
        let table = Settings::from([("workflow".into(), Setting::Text(workflow.into()))]);
        PoolRead {
            name: "forge".into(),
            kind: ("github".into(), Setting::Tables(vec![table])),
        }
    }

    /// What a tree of `files` is refused for, its policy's `pools` read.
    fn refused(pools: &[PoolRead], files: &[(&str, &str)]) -> Vec<SettingsRefusal> {
        let files: BTreeMap<&str, &str> = files.iter().copied().collect();
        refusals(pools, &|path| {
            Ok(files.get(path).map(|t| t.as_bytes().to_vec()))
        })
        .unwrap()
    }

    const AT: &str = ".github/workflows/sluice.yml";

    /// The workflow `sluice init actions` writes is read whole, and each one
    /// thing a round needs of it that is gone is refused alone, naming the
    /// file, the pool, what is gone and why.
    #[test]
    fn a_pools_workflow_is_refused_for_each_thing_a_round_needs() {
        let written = workflows::sluice();
        let pools = [pool(AT)];
        assert_eq!(refused(&pools, &[(AT, &written)]), []);

        let one = |files: &[(&str, &str)]| {
            let mut r = refused(&pools, files);
            assert_eq!(r.len(), 1, "{r:?}");
            let r = r.remove(0);
            assert_eq!((r.file.as_str(), &r.gate), (AT, &None));
            r
        };
        let missing = one(&[]);
        assert!(missing.why.contains("[pools.forge]"), "{}", missing.why);

        let broken = written.replace("jobs:\n", "jobs: [\n");
        assert_eq!(refused(&pools, &[(AT, &broken)])[0].entry, None);
        let broken = one(&[(AT, &broken)]);
        assert!(broken.line.is_some(), "{broken:?}");
        assert!(broken.why.contains("not YAML"), "{}", broken.why);

        // `written` changed once, in the one place `from` stands.
        let changed = |from: &str, to: &str| {
            assert_eq!(written.matches(from).count(), 1, "{from}");
            written.replace(from, to)
        };
        let refused_for = |text: &str, entry: &str| {
            let r = one(&[(AT, text)]);
            assert_eq!(r.entry.as_deref(), Some(entry), "{r:?}");
            assert!(r.why.contains(entry), "{}", r.why);
            r.why
        };
        for input in ["claim", "branch", "combination", "system", "runner"] {
            let gone = changed(
                &format!("      {input}:\n"),
                &format!("      not-{input}:\n"),
            );
            // Renamed, a required one is one sluice does not send as well.
            let all = refused(&pools, &[(AT, &gone)]);
            let gone = all.iter().find(|r| r.entry.as_deref() == Some(input));
            let gone = gone.unwrap_or_else(|| panic!("{input}: {all:?}"));
            assert!(gone.why.contains("[pools.forge]"), "{}", gone.why);
        }
        assert_eq!(actions::run_input_names().len(), 5);
        let more = changed(
            "    inputs:\n",
            "    inputs:\n      reason:\n        required: true\n",
        );
        let why = refused_for(&more, "reason");
        assert!(why.contains("[pools.forge]"), "{why}");
        let optional = changed("    inputs:\n", "    inputs:\n      reason:\n");
        assert_eq!(refused(&pools, &[(AT, &optional)]), []);

        let title = "run-name: sluice ${{ inputs.claim ||";
        refused_for(
            &changed(title, "run-name: run ${{ inputs.claim ||"),
            "run-name",
        );
        refused_for(
            &changed(title, "run-name: sluice ${{ inputs.branch ||"),
            "run-name",
        );
        let step = "- uses: boomdrivedev/sluice-action@v1";
        refused_for(&changed(step, "- run: 'true'"), workflows::ACTION);
        let hash = "- uses: boomdrivedev/sluice-action@1d8f0b597d684172bf3a7cf15592889d1210b481";
        assert_eq!(refused(&pools, &[(AT, &changed(step, hash))]), []);
        refused_for(&changed("  sign:\n", "  signs:\n"), "sign");
        let named = changed("  sign:\n", "  signs:\n    name: sign\n");
        assert_eq!(refused(&pools, &[(AT, &named)]), []);
        refused_for(
            &changed("  workflow_dispatch:\n", "  workflow_call:\n"),
            "workflow_dispatch",
        );
    }

    /// This repository's own policy and workflows, one of them written by
    /// hand, give a round all it needs, read as the check reads any tree's.
    #[test]
    fn this_repositorys_own_workflows_are_read() {
        crate::in_kit(|_kit, programs| {
            let checks = crate::profiles::checks::Checks::new(
                std::path::Path::new("/nonexistent/repo.git"),
                "sluice".into(),
                crate::instance::Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let own = BTreeMap::from([
                (
                    POLICY_PATH,
                    include_str!("../../../../../.config/sluice.toml"),
                ),
                (
                    AT,
                    include_str!("../../../../../.github/workflows/sluice.yml"),
                ),
                (
                    ".github/workflows/sluice-pr.yml",
                    include_str!("../../../../../.github/workflows/sluice-pr.yml"),
                ),
            ]);
            let asked = std::cell::RefCell::new(BTreeSet::new());
            let file = |path: &str| {
                asked.borrow_mut().insert(path.to_string());
                Ok(own.get(path).map(|t| t.as_bytes().to_vec()))
            };
            for branch in ["main", "bolt/x"] {
                let read = sluice_core::settings::read(branch, &file, &checks).unwrap();
                assert!(
                    matches!(read, sluice_core::settings::SettingsRead::Read(_)),
                    "{read:?}"
                );
            }
            assert!(own.keys().all(|p| asked.borrow().contains(*p)));
        })
    }

    /// With no pool that names them, the two workflows sluice writes are
    /// read where the tree holds them and they name its action, for YAML and
    /// a step that runs it, and no other workflow is.
    #[test]
    fn only_the_workflows_sluice_writes_are_read() {
        const PR: &str = ".github/workflows/sluice-pr.yml";
        const DOCS: &str = ".github/workflows/docs.yml";
        let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
        let written = workflows::sluice_pr(&runners);
        let broken = written.replace("jobs:\n", "jobs: [\n");
        assert_eq!(
            refused(&[], &[(AT, &workflows::sluice()), (PR, &written)]),
            []
        );
        assert_eq!(refused(&[], &[]), []);

        let r = refused(&[], &[(PR, &broken)]);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!(r[0].file, PR);
        assert!(
            r[0].line.is_some() && r[0].why.contains("not YAML"),
            "{r:?}"
        );
        let idle = written.replace("- uses: boomdrivedev", "- name: boomdrivedev");
        let r = refused(&[], &[(PR, &idle)]);
        assert_eq!(r[0].entry.as_deref(), Some(workflows::ACTION), "{r:?}");

        // Another tool's, whatever it holds, is not asked for; nor is a file
        // of sluice's name that names no action of sluice's read.
        let asked = std::cell::RefCell::new(Vec::new());
        let r = refusals(&[], &|path| {
            asked.borrow_mut().push(path.to_string());
            Ok((path == DOCS).then(|| b"jobs: [".to_vec()))
        });
        assert_eq!(r.unwrap(), []);
        assert_eq!(*asked.borrow(), [AT, PR]);
        assert_eq!(refused(&[], &[(PR, "jobs: [")]), []);
        // The one a pool names is read once, as the pool's.
        let r = refused(
            &[pool(AT)],
            &[(AT, "# boomdrivedev/sluice-action\njobs: [")],
        );
        assert_eq!(r.len(), 1, "{r:?}");
    }
}
