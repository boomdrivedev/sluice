//! What the settings check reads of a tree's workflows: whether each can be
//! read, and runs no check by a step of its own ([`steps`]); whether the
//! workflow a pool names can take a run and hand its result back; and
//! whether the two that sluice writes are what `sluice init actions` writes
//! ([`workflows::pool_of`]). Every name comes from the code that dispatches
//! a run and reads it back, so a change to one changes both. It needs the
//! tree's files alone: no key, no network, and no app.

use std::collections::BTreeMap;

use anyhow::Result;
use sluice_core::policy::POLICY_PATH;
use sluice_seams::{SettingsRefusal, WorkflowsOf};
use yaml_rust2::{Yaml, YamlLoader};

use super::actions;
use super::steps::{self, Start};
use super::workflows::{self, DIR, SLUICE, SLUICE_PR};
use crate::own_steps::Reading;

/// The rule a workflow of sluice's breaks where it is not what
/// `sluice init actions` writes, by its claim's name.
pub const FORM: &str = "sluice-runs-in-a-workflow-by-its-own-action";

/// What sluice refuses of the workflows of the tree `of.tree`, each `.yml`
/// and `.yaml` directly in [`DIR`]: one that is not YAML; one a GitHub pool
/// names that lacks what a round needs of it to start a run there and find
/// its result; `sluice.yml` or `sluice-pr.yml` where it is not what
/// `sluice init actions` writes from the tree's policy; and each step that
/// runs a check, those of the policy's runner started by `starts`.
pub fn refusals(of: &WorkflowsOf, starts: &[Start]) -> Result<Vec<SettingsRefusal>> {
    let mut refused = Vec::new();
    // Each workflow the tree holds, by its path: its text, and its parse,
    // none where it is not YAML.
    let mut held: BTreeMap<String, (String, Option<Yaml>)> = BTreeMap::new();
    for name in of.tree.names(DIR)? {
        if !(name.ends_with(".yml") || name.ends_with(".yaml")) {
            continue;
        }
        let path = format!("{DIR}/{name}");
        let Some(bytes) = of.tree.file(&path)? else {
            continue;
        };
        let doc = match parsed(&bytes) {
            Ok(doc) => Some(doc),
            Err(why) => {
                refused.push(why.in_file(&path));
                None
            }
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        held.insert(path, (text, doc));
    }

    let paths = [SLUICE, SLUICE_PR].map(|name| format!("{DIR}/{name}"));
    let mut pooled = false;
    for pool in of.pools.iter().filter(|p| p.kind.0 == "github") {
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
        pooled |= path == paths[0];
        let whys = match held.get(&path) {
            None => vec![Why::of(format!(
                "{table} names this workflow, which the tree does not hold"
            ))],
            // Told above.
            Some((_, None)) => Vec::new(),
            Some((_, Some(doc))) => of_a_pool(doc, &table),
        };
        refused.extend(whys.into_iter().map(|w| w.in_file(&path)));
    }

    // sluice's own two, where a pool runs in them; else each that names its
    // action, since a file of its name alone may be another tool's.
    let own = |path: &&String| {
        pooled
            || held
                .get(*path)
                .is_some_and(|(text, _)| text.contains(workflows::ACTION))
    };
    if paths.iter().any(|path| own(&path)) {
        let policy = of.tree.file(POLICY_PATH)?.unwrap_or_default();
        let written = workflows::pool_of(&String::from_utf8_lossy(&policy));
        for (n, path) in paths.iter().enumerate().filter(|(_, path)| own(path)) {
            let why = match (held.get(path), &written) {
                (Some((_, None)), _) => None,
                (_, Err(e)) => Some(Why::of(format!("{e:#}"))),
                (None, Ok(_)) => Some(Why::of(
                    "the tree does not hold it; sluice init actions writes it".into(),
                )),
                (Some((text, _)), Ok(pool)) => off_form(text, &pool.files()[n].1),
            };
            refused.extend(why.map(|why| SettingsRefusal {
                rule: Some(FORM.into()),
                ..why.in_file(path)
            }));
        }
    }

    for (path, (_, doc)) in &held {
        for step in doc.iter().flat_map(|doc| steps::of(doc, starts)) {
            refused.push(SettingsRefusal {
                file: path.clone(),
                why: format!(
                    "it runs {}, a check by a step of its own; a check runs in the gate, on the \
                     hosts or in a pool",
                    step.runs.join(" and ")
                ),
                entry: Some(step.at),
                rule: Some(steps::RULE.into()),
                ..SettingsRefusal::default()
            });
        }
    }
    Ok(refused)
}

/// Why `had`, a workflow of sluice's, is not `wants`, what sluice writes it
/// as, the repository's own steps and its checks job's `packages: write`
/// aside; `None` where it is.
fn off_form(had: &str, wants: &str) -> Option<Why> {
    let shown = |line: &Option<String>| match line {
        Some(line) => format!("{:?}", line.trim()),
        None => "nothing".into(),
    };
    match workflows::read(had, wants) {
        Ok(Reading::AsWritten { .. }) => None,
        Ok(Reading::Differs(d)) => Some(Why {
            line: Some(d.line),
            entry: None,
            why: format!(
                "it holds {}, where sluice writes {}; sluice init actions --force writes it \
                 again and keeps your own steps",
                shown(&d.had),
                shown(&d.wants)
            ),
        }),
        Ok(Reading::Leaves(l)) => Some(Why {
            line: Some(l.line),
            entry: None,
            why: format!(
                "{:?} leaves the {} job's steps, where your own steps go; move it between that \
                 job's `# sluice:` lines",
                l.text.trim(),
                l.key
            ),
        }),
        // The policy names what no workflow can hold.
        Err(e) => Some(Why::of(format!("{e:#}"))),
    }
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
            gate: None,
            entry: self.entry,
            why: self.why,
            rule: None,
        }
    }
}

/// The workflow `bytes` holds, or the line its YAML breaks at.
fn parsed(bytes: &[u8]) -> std::result::Result<Yaml, Why> {
    let text = std::str::from_utf8(bytes).map_err(|e| Why::of(format!("it is no text: {e}")))?;
    match YamlLoader::load_from_str(text) {
        // One of no document holds nothing to run.
        Ok(docs) => Ok(docs.into_iter().next().unwrap_or(Yaml::Null)),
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
        whys.push(Why::at(
            workflows::ACTION,
            format!("no step of it runs sluice's action, {}", workflows::ACTION),
        ));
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
pub(super) fn jobs(doc: &Yaml) -> impl Iterator<Item = (&str, &Yaml)> {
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
    use sluice_fakes::Files;
    use sluice_seams::{PoolRead, Setting, Settings};

    use super::*;

    /// A policy that names the pool `forge` on GitHub, its workflow at
    /// `AT`, its action where `action` gives one, and one runner.
    fn policy(action: &str) -> String {
        format!(
            "[tests]\nrunner = \"moon\"\n[pools.forge]\ngithub = {{ workflow = \"{AT}\"{action} }}\n\
             signer = \"forge\"\nrunners = {{ linux-x64 = \"ubuntu-24.04\" }}\n"
        )
    }

    /// The pools of a policy that names one on GitHub, its workflow
    /// `workflow`.
    fn pool(workflow: &str) -> PoolRead {
        let table = Settings::from([("workflow".into(), Setting::Text(workflow.into()))]);
        PoolRead {
            name: "forge".into(),
            kind: ("github".into(), Setting::Tables(vec![table])),
            runners: BTreeMap::from([("linux-x64".into(), "ubuntu-24.04".into())]),
        }
    }

    /// What a tree of `files`, its policy among them, is refused for, its
    /// policy's `pools` read.
    fn refused(pools: &[PoolRead], files: &[(&str, &str)]) -> Vec<SettingsRefusal> {
        let tree: Files = files.iter().copied().collect();
        let of = WorkflowsOf {
            pools,
            tests: &Settings::new(),
            tree: &tree,
        };
        refusals(&of, &crate::profiles::moon::Moon.starts()).unwrap()
    }

    /// `sluice-pr.yml` as sluice writes it for `pool`.
    fn pr() -> String {
        workflows::sluice_pr(&pool(AT).runners)
    }

    const AT: &str = ".github/workflows/sluice.yml";
    const PR: &str = ".github/workflows/sluice-pr.yml";

    /// The workflow `sluice init actions` writes is read whole, and each one
    /// thing a round needs of it that is gone is refused, naming the file,
    /// the pool, what is gone and why, beside the line that differs from what
    /// sluice writes.
    #[test]
    fn a_pools_workflow_is_refused_for_each_thing_a_round_needs() {
        let written = workflows::sluice();
        let pools = [pool(AT)];
        let (policy, pr) = (policy(""), pr());
        let of = |text: &str| {
            let files = [(POLICY_PATH, policy.as_str()), (PR, &pr), (AT, text)];
            refused(&pools, &files)
        };
        assert_eq!(of(&written), []);

        // What a round misses, and the one refusal of the form beside it.
        let missed = |text: &str| {
            let (form, missed): (Vec<_>, Vec<_>) =
                of(text).into_iter().partition(|r| r.rule.is_some());
            assert_eq!(form.len(), 1, "{form:?}");
            assert_eq!(form[0].rule.as_deref(), Some(FORM));
            assert!(missed.iter().all(|r| r.file == AT && r.gate.is_none()));
            missed
        };
        let missing = refused(&pools, &[(POLICY_PATH, &policy), (PR, &pr)]);
        assert_eq!(missing.len(), 2, "{missing:?}");
        assert!(missing.iter().all(|r| r.file == AT), "{missing:?}");
        assert!(missing[0].why.contains("[pools.forge]"), "{missing:?}");

        let broken = of(&written.replace("jobs:\n", "jobs: [\n"));
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert!(broken[0].line.is_some() && broken[0].entry.is_none());
        assert!(broken[0].why.contains("not YAML"), "{broken:?}");

        // `written` changed once, in the one place `from` stands.
        let changed = |from: &str, to: &str| {
            assert_eq!(written.matches(from).count(), 1, "{from}");
            written.replace(from, to)
        };
        let refused_for = |text: &str, entry: &str| {
            let r = missed(text);
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!(r[0].entry.as_deref(), Some(entry), "{r:?}");
            assert!(r[0].why.contains(entry), "{r:?}");
            r[0].why.clone()
        };
        for input in ["claim", "branch", "combination", "system", "runner"] {
            let gone = changed(
                &format!("      {input}:\n"),
                &format!("      not-{input}:\n"),
            );
            // Renamed, a required one is one sluice does not send as well.
            let all = missed(&gone);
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
        assert_eq!(missed(&optional), []);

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
        refused_for(&changed("  sign:\n", "  signs:\n"), "sign");
        let named = changed("  sign:\n", "  signs:\n    name: sign\n");
        assert_eq!(missed(&named), []);
        refused_for(
            &changed("  workflow_dispatch:\n", "  workflow_call:\n"),
            "workflow_dispatch",
        );

        // A full hash passes only where the pool names it as `action`.
        const HASH: &str = "1d8f0b597d684172bf3a7cf15592889d1210b481";
        let at_hash = workflows::sluice_at(Some(HASH));
        assert_eq!(missed(&at_hash), []);
        let named = super::tests::policy(&format!(", action = \"{HASH}\""));
        let pr = workflows::sluice_pr_at(&pools[0].runners, Some(HASH));
        let files = [(POLICY_PATH, named.as_str()), (AT, &at_hash), (PR, &pr)];
        assert_eq!(refused(&pools, &files), []);
    }

    /// Where a pool on GitHub names `sluice.yml`, both files are held to what
    /// `sluice init actions` writes from the policy, the repository's own
    /// steps and the checks job's `packages: write` aside, and each is
    /// refused at the line that differs, with the rule; with no such pool,
    /// each that names sluice's action is held to the same.
    #[test]
    fn the_two_workflows_are_what_init_actions_writes() {
        let written = workflows::sluice();
        let (policy, pr) = (policy(""), pr());
        let pools = [pool(AT)];
        let of = |policy: &str, sluice: &str, pr: &str| {
            refused(&pools, &[(POLICY_PATH, policy), (AT, sluice), (PR, pr)])
        };
        let line_of = |text: &str, held: &str| {
            1 + text
                .lines()
                .position(|l| l.contains(held))
                .unwrap_or_else(|| panic!("no {held}"))
        };
        let one = |r: Vec<SettingsRefusal>, file: &str, line: Option<usize>, words: &[&str]| {
            assert_eq!(r.len(), 1, "{r:?}");
            assert_eq!((r[0].file.as_str(), r[0].line), (file, line), "{r:?}");
            assert_eq!(r[0].rule.as_deref(), Some(FORM));
            for word in words {
                assert!(r[0].why.contains(word), "{word}: {}", r[0].why);
            }
        };
        const FORCE: &str = "sluice init actions --force";

        // A line changed by hand.
        let runs_on = written.replace("runs-on: ubuntu-latest", "runs-on: ours");
        let line = line_of(&runs_on, "runs-on: ours");
        let words = ["runs-on: ours", "runs-on: ubuntu-latest", FORCE];
        one(of(&policy, &runs_on, &pr), AT, Some(line), &words);

        // A step outside the room: at the sign job's end, and above the
        // room's first line.
        let own = "      - run: echo mine\n";
        let signed = format!("{written}{own}");
        let line = line_of(&signed, "echo mine");
        one(
            of(&policy, &signed, &pr),
            AT,
            Some(line),
            &["nothing", FORCE],
        );
        let open = format!("      {}\n", workflows::ROOM_OPEN);
        let above = written.replacen(&open, &format!("{own}{open}"), 1);
        let line = line_of(&above, "echo mine");
        one(of(&policy, &above, &pr), AT, Some(line), &["echo mine"]);

        // A line that leaves the room.
        let left = format!("{open}{own}    environment: production\n");
        let left = written.replacen(&open, &left, 1);
        let line = line_of(&left, "environment: production");
        let words = ["environment: production", "leaves the checks job's steps"];
        one(of(&policy, &left, &pr), AT, Some(line), &words);

        // Runners that no longer match.
        let more = policy.replace(
            "linux-x64 =",
            "linux-arm64 = \"ubuntu-24.04-arm\", linux-x64 =",
        );
        let line = line_of(&pr, "include:");
        let words = ["linux-arm64", FORCE];
        one(of(&more, &written, &pr), PR, Some(line), &words);

        // The action at another commit.
        const HASH: &str = "1d8f0b597d684172bf3a7cf15592889d1210b481";
        let at_hash = workflows::sluice_at(Some(HASH));
        let line = line_of(&at_hash, HASH);
        let words = [HASH, "boomdrivedev/sluice-action@v1"];
        one(of(&policy, &at_hash, &pr), AT, Some(line), &words);
        // A commit the command refuses, in the command's words, of each file.
        let short = super::tests::policy(", action = \"1d8f0b5\"");
        let r = of(&short, &written, &pr);
        assert_eq!(r.len(), 2, "{r:?}");
        assert!(r.iter().all(|r| r.why.contains("full hash")), "{r:?}");

        // The repository's own steps, and `packages: write`.
        let steps = format!("{open}      - uses: ours/push@v1\n        with: {{ to: here }}\n");
        let with = written.replacen(&open, &steps, 1).replacen(
            "      contents: read\n",
            "      contents: read\n      packages: write\n",
            1,
        );
        let pr_with = pr.replacen(&open, &steps, 1);
        assert_eq!(of(&policy, &with, &pr_with), []);

        // The pull requests' workflow missing.
        let r = refused(&pools, &[(POLICY_PATH, &policy), (AT, &written)]);
        one(r, PR, None, &["sluice init actions"]);

        // A pool removed and its workflow left, held to what the command
        // would write for the pool it appends.
        let none = "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
        let of = |files: &[(&str, &str)]| {
            let files = [&[(POLICY_PATH, none)], files].concat();
            refused(&[], &files)
        };
        assert_eq!(of(&[(AT, &written), (PR, &pr)]), []);
        assert_eq!(of(&[(PR, &pr)]), []);
        let changed = pr.replace("fail-fast: false", "fail-fast: true");
        let line = line_of(&changed, "fail-fast");
        one(of(&[(PR, &changed)]), PR, Some(line), &["fail-fast: true"]);
        // Another tool's file of the name.
        let other = "on: push\njobs:\n  a:\n    steps:\n      - run: echo a\n";
        assert_eq!(of(&[(AT, other)]), []);
    }

    /// Each `.yml` and `.yaml` directly in the folder is read, and refused
    /// at the line its YAML breaks at; each step of any that runs a check is
    /// refused with its job, its place, the command and the rule, the
    /// repository's own steps in sluice's workflow among them; and nothing
    /// else of the tree is read.
    #[test]
    fn each_workflow_is_read_for_a_check_of_its_own() {
        const DOCS: &str = ".github/workflows/docs.yml";
        const CI: &str = ".github/workflows/ci.yaml";
        let (policy, pr) = (policy(""), pr());
        let broken = refused(&[], &[(DOCS, "on: push\njobs: [\n")]);
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert_eq!((broken[0].file.as_str(), &broken[0].rule), (DOCS, &None));
        assert!(broken[0].line.is_some_and(|l| l > 1), "{broken:?}");
        assert!(broken[0].why.contains("not YAML"), "{broken:?}");
        let broken = pr.replace("jobs:\n", "jobs: [\n");
        let files = [(POLICY_PATH, policy.as_str()), (PR, broken.as_str())];
        let r = refused(&[], &files);
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].file == PR && r[0].line.is_some(), "{r:?}");

        let passed = [
            (".github/workflows/README.md", "jobs: ["),
            (".github/workflows/old/ci.yml", "jobs: ["),
            (".github/workflows/empty.yml", "# nothing yet\n"),
            (".github/workflows/none.yml", "on: push\n"),
        ];
        assert_eq!(refused(&[], &passed), []);

        // The refusals of a workflow whose job `test` has the steps `steps`,
        // each by its place and what it runs.
        let of = |starts: &[Start], steps: &str| -> Vec<(String, String)> {
            let text = format!("on: push\njobs:\n  test:\n    steps:\n{steps}");
            let tree = Files::from([(CI, text.as_str())]);
            let of = WorkflowsOf {
                pools: &[],
                tests: &Settings::new(),
                tree: &tree,
            };
            let refused = refusals(&of, starts).unwrap();
            refused
                .into_iter()
                .map(|r| {
                    assert_eq!((r.file.as_str(), r.gate, r.line), (CI, None, None));
                    assert_eq!(r.rule.as_deref(), Some(steps::RULE));
                    let runs = r.why.split(", a check by a step").next().unwrap();
                    (r.entry.unwrap(), runs.replace("it runs ", ""))
                })
                .collect()
        };
        let moon = crate::profiles::moon::Moon.starts();
        let found = |at: usize, runs: &str| vec![(format!("jobs.test.steps[{at}]"), runs.into())];
        assert_eq!(
            of(&moon, "      - run: moon run app:test\n"),
            found(0, "moon run")
        );
        let lines = "      - uses: a/b@v1\n      - run: |\n          set -eu\n          \
                     cargo test --workspace\n";
        assert_eq!(of(&moon, lines), found(1, "cargo test"));
        assert_eq!(
            of(&moon, "      - run: devenv shell -- moon ci\n"),
            found(0, "moon ci")
        );
        let command = [Start::of_command("sh run-tests.sh")];
        assert_eq!(
            of(&command, "      - run: sh run-tests.sh\n"),
            found(0, "sh run-tests.sh")
        );
        assert_eq!(
            of(&moon, "      - uses: pre-commit/action@v3.0.1\n"),
            found(0, "pre-commit/action")
        );
        let nothing = "      - run: |\n          # cargo test\n          \
                       echo \"moon run app:test\"\n      - run: npm install eslint\n      \
                       - run: nix build .#app\n";
        assert_eq!(of(&moon, nothing), []);

        // Among the repository's own steps of sluice's workflow.
        let open = format!("      {}\n", workflows::ROOM_OPEN);
        let own = format!("{open}      - run: moon run app:lint\n");
        let own = workflows::sluice().replacen(&open, &own, 1);
        let files = [(POLICY_PATH, policy.as_str()), (AT, &own), (PR, &pr)];
        let r = refused(&[pool(AT)], &files);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!(r[0].entry.as_deref(), Some("jobs.checks.steps[1]"));
        assert!(r[0].why.contains("moon run"), "{r:?}");
    }

    /// This repository's own policy and each of its workflows are read as the
    /// check reads any tree's, and nothing of them is refused.
    #[test]
    fn this_repositorys_own_workflows_are_read() {
        crate::in_kit(|_kit, programs| {
            let checks = crate::profiles::checks::Checks::new(
                std::path::Path::new("/nonexistent/repo.git"),
                "sluice".into(),
                crate::instance::Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let own = Files::from([
                (
                    POLICY_PATH,
                    include_str!("../../../../../.config/sluice.toml"),
                ),
                (
                    AT,
                    include_str!("../../../../../.github/workflows/sluice.yml"),
                ),
                (
                    PR,
                    include_str!("../../../../../.github/workflows/sluice-pr.yml"),
                ),
                (
                    ".github/workflows/timber.yml",
                    include_str!("../../../../../.github/workflows/timber.yml"),
                ),
            ]);
            for branch in ["main", "bolt/x"] {
                let read = sluice_core::settings::read(branch, &own, &checks).unwrap();
                assert!(
                    matches!(read, sluice_core::settings::SettingsRead::Read(_)),
                    "{read:?}"
                );
            }
            assert_eq!(own.asked().len(), 4);
        })
    }

    /// The settings check judges sluice's own rules alone: it opens the
    /// policy and the workflows and no other file, a policy of timber's that
    /// does not parse among them, and refuses no gate for the layers of
    /// tests it leaves out.
    #[test]
    fn the_settings_check_opens_sluices_files_alone() {
        const CI: &str = ".github/workflows/timber.yml";
        crate::in_kit(|_kit, programs| {
            let checks = crate::profiles::checks::Checks::new(
                std::path::Path::new("/nonexistent/repo.git"),
                "sluice".into(),
                crate::instance::Instance::from_file(None, 4).unwrap(),
                programs.clone(),
            );
            let tree = Files::from([
                (
                    POLICY_PATH,
                    "[tests]\nrunner = \"moon\"\n[branches.main]\nrequire = [\"#check-static\"]\n",
                ),
                (".config/timber.toml", "[components\n"),
                (".github/workflows/README.md", "jobs: ["),
                (CI, "jobs: { publish: { steps: [{ uses: a/publish@v1 }] } }"),
                ("app/moon.yml", "tasks: { test: { tags: [check-fast] } }"),
            ]);
            let read = sluice_core::settings::read("main", &tree, &checks).unwrap();
            assert!(
                matches!(read, sluice_core::settings::SettingsRead::Read(_)),
                "{read:?}"
            );
            assert_eq!(tree.asked(), [POLICY_PATH, CI]);
        })
    }
}
