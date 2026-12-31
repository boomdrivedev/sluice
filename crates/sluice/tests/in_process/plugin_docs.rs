//! The Claude Code plugin's skills keep up with the command and the policy:
//! every command a person runs is named in the skills, and every policy key
//! is named in the setup skill's references. A command or a key added
//! without a word in the plugin fails here.

use std::path::{Path, PathBuf};

use clap::CommandFactory;
use sluice::Cli;
use sluice_core::policy::Policy;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file under `dir` with one of `exts`, read and joined.
fn text_under(dir: &Path, exts: &[&str]) -> String {
    let mut out = String::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("{}: {e}", d.display())) {
            let p = entry.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| exts.iter().any(|e| x == *e)) {
                out.push_str(&std::fs::read_to_string(&p).unwrap());
                out.push('\n');
            }
        }
    }
    out
}

#[test]
fn every_command_is_named_in_the_skills() {
    let skills = text_under(&root().join("plugins/sluice/skills"), &["md"]);
    let missing: Vec<String> = Cli::command()
        .get_subcommands()
        .filter(|c| !c.is_hide_set())
        .map(|c| c.get_name().to_string())
        .filter(|name| !skills.contains(&format!("sluice {name}")))
        .collect();
    assert!(
        missing.is_empty(),
        "commands no skill names (as `sluice <command>`): {missing:?}"
    );
}

/// The keys the policy parser takes in `table`: it refuses an unknown key
/// and names every key it knows.
fn keys_of(table: &str) -> Vec<String> {
    let probe = format!("{table}\nnot_a_key = 1\n");
    let err = format!(
        "{:#}",
        Policy::parse(&probe).expect_err("an unknown key is refused")
    );
    // serde names the keys after `expected one of `, or `expected ` for one.
    let found = err
        .split_once("expected one of ")
        .or_else(|| err.split_once("expected "));
    let Some((_, expected)) = found else {
        panic!("{table}: the refusal names no keys: {err}");
    };
    expected
        .split(',')
        .map(|k| k.trim().trim_start_matches('`'))
        .map(|k| k.split('`').next().unwrap_or("").to_string())
        .filter(|k| !k.is_empty())
        .collect()
}

#[test]
fn every_policy_key_is_named_in_the_setup_references() {
    // The references and their example policies.
    let refs = text_under(
        &root().join("plugins/sluice/skills/setting-up-sluice"),
        &["md", "toml"],
    );
    let mut keys = Vec::new();
    for table in [
        "[executor]",
        "[landing]",
        "[preview]",
        "[branches.main]",
        "[branches.main]\nremote = \"origin\"\n[branches.main.pull_requests]",
    ] {
        keys.extend(keys_of(table));
    }
    // The [tests] and [checkout] tables are the runner's and the
    // place's own settings, which the core passes on unread: their keys
    // are the profiles'.
    for k in [
        "runner",
        "command",
        "release",
        "toolchain",
        "cold",
        "ports",
        "ports_from",
    ] {
        keys.push(k.to_string());
    }
    assert!(keys.len() > 20, "too few keys read: {keys:?}");
    // The tables a policy writes beside its branches', each named as the
    // policy writes it.
    let tables: Vec<&str> = ["[pools]", "[costs]", "[runs_on]"]
        .into_iter()
        .filter(|t| !refs.contains(t))
        .collect();
    assert!(
        tables.is_empty(),
        "policy tables the setup references never name: {tables:?}"
    );
    let missing: Vec<&String> = keys
        .iter()
        .filter(|k| {
            !refs.contains(&format!("{k} ="))
                && !refs.contains(&format!("`{k}`"))
                && !refs.contains(&format!(".{k}]"))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "policy keys the setup references never name: {missing:?}"
    );
}

/// The part of `text`, a Markdown page, under its heading `## <heading>`.
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let from = text
        .split_once(&format!("\n## {heading}\n"))
        .unwrap_or_else(|| panic!("a section {heading}"))
        .1;
    from.split_once("\n## ").map_or(from, |(own, _)| own)
}

/// Every key of `doc`, at any depth.
fn keys_in(doc: &serde_json::Value, into: &mut std::collections::BTreeSet<String>) {
    match doc {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                into.insert(key.clone());
                keys_in(value, into);
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|i| keys_in(i, into)),
        _ => {}
    }
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// the site's `sluice check` gives every key that the answer's examples
/// hold in its tables, every flag and exit, and each example as it is.
#[test]
fn the_site_gives_each_key_of_a_checks_answer() {
    let page = root().join("site/src/content/docs/reference/commands.md");
    let page = std::fs::read_to_string(page).unwrap();
    let own = section(&page, "`sluice check`");
    let mut shown: Vec<serde_json::Value> = own
        .split("```json\n")
        .skip(1)
        .map(|b| serde_json::from_str(b.split("```").next().unwrap()).expect("JSON"))
        .collect();
    let mut keys = std::collections::BTreeSet::new();
    let dir = root().join("crates/sluice/tests/docs/check");
    for state in [
        "passed",
        "failed",
        "running",
        "waiting",
        "not_asked",
        "passed_over",
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{state}.json"))).unwrap();
        let example: serde_json::Value = serde_json::from_str(&text).unwrap();
        keys_in(&example, &mut keys);
        let at = shown.iter().position(|s| *s == example);
        shown.remove(at.unwrap_or_else(|| panic!("the page shows the example {state}")));
    }
    assert!(shown.is_empty(), "examples of no fixture: {shown:?}");

    // `task` and a task's `log` are told in the row of `failed`.
    let rows: Vec<&str> = own.lines().filter(|l| l.starts_with("| `")).collect();
    let first = |r: &&str| r.split(" | ").next().unwrap().to_string();
    let named: Vec<String> = rows.iter().map(first).collect();
    let missing: Vec<&String> = keys
        .iter()
        .filter(|k| {
            let key = format!("`{k}`");
            !named.iter().any(|n| n.contains(&key))
                && !(*k == "task" && rows.iter().any(|r| r.contains(&key)))
        })
        .collect();
    assert!(missing.is_empty(), "keys no table gives: {missing:?}");

    let check = Cli::command();
    let check = check.find_subcommand("check").expect("the command").clone();
    for flag in check.get_arguments().filter_map(|a| a.get_long()) {
        let told = named.iter().any(|n| n.contains(&format!("`--{flag}")));
        assert!(told || flag == "help", "no row for --{flag}");
    }
    for exit in ["0", "1", "2", "3", "5", "64", "130"] {
        assert!(named.contains(&format!("| `{exit}`")), "no row for {exit}");
    }
    assert!(own.contains("Nothing takes an ask back"));
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// the skill for landing work gives the command for a slow check at a
/// landed revision, and the one for setting up says where a heavy check
/// is placed.
#[test]
fn both_skills_give_sluice_check() {
    let skill = |name: &str| {
        let path = root().join(format!("plugins/sluice/skills/{name}/SKILL.md"));
        std::fs::read_to_string(path).unwrap()
    };
    let using = skill("using-sluice");
    let own = section(&using, "A slow check at a landed revision: `sluice check`");
    for told in [
        "--check '#check-e2e'",
        "--wait",
        "--timeout",
        "--check '#check-e2e' --status",
        "sluice exec",
    ] {
        assert!(own.contains(told), "using-sluice tells of {told}");
    }
    let setting = skill("setting-up-sluice");
    let (_, own) = setting.split_once("### Where a check may run").expect("it");
    let own = own.split_once("\n## ").map_or(own, |(own, _)| own);
    for told in [
        "sluice check",
        "[runs_on]",
        "systems_for]",
        "`require`",
        "after_merge",
    ] {
        assert!(own.contains(told), "setting-up-sluice tells of {told}");
    }
    // The new sluice comes everywhere before the key, and the key goes first.
    let words = own.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut from = 0;
    for step in [
        "Install the new sluice on every computer",
        "Start `sluice host` again",
        "Land the change that adds `after_merge`",
        "land the removal of the key first",
    ] {
        let at = words[from..].find(step);
        from += at.unwrap_or_else(|| panic!("in its order: {step}"));
    }
}

/// satisfies: after-merge-checks, "The status shows where the list stands":
/// the site gives every key of `after_merge` in its tables, and its example as
/// it is.
#[test]
fn the_site_gives_each_key_of_the_checks_after_a_merge() {
    let page = root().join("site/src/content/docs/reference/commands.md");
    let page = std::fs::read_to_string(page).unwrap();
    let own = section(&page, "The checks after each merge");
    let shown: Vec<serde_json::Value> = own
        .split("```json\n")
        .skip(1)
        .map(|b| serde_json::from_str(b.split("```").next().unwrap()).expect("JSON"))
        .collect();
    let example = root().join("crates/sluice/tests/docs/status/after_merge.json");
    let example = std::fs::read_to_string(example).unwrap();
    let example: serde_json::Value = serde_json::from_str(&example).unwrap();
    assert_eq!(shown, [serde_json::json!({ "after_merge": example })]);

    let rows: Vec<&str> = own.lines().filter(|l| l.starts_with("| `")).collect();
    let keys = example.as_object().unwrap().keys();
    for key in keys {
        let row = format!("| `{key}` |");
        assert!(rows.iter().any(|r| r.starts_with(&row)), "no row for {key}");
    }
    // Its checks have the keys that `sluice check` gives, and a failure one more.
    let asked = section(&page, "`sluice check`");
    let mut of_checks = std::collections::BTreeSet::new();
    keys_in(&example["checks"], &mut of_checks);
    keys_in(&example["failed"], &mut of_checks);
    of_checks.remove("revision");
    let missing: Vec<&String> = of_checks
        .iter()
        .filter(|k| !asked.contains(&format!("`{k}`")))
        .collect();
    assert!(missing.is_empty(), "keys no table gives: {missing:?}");
    let failed = rows.iter().find(|r| r.starts_with("| `failed` |"));
    assert!(failed.unwrap().contains("`revision`"));
}

/// satisfies: following-branches, "The refusal for a take under test lists
/// the take in a field": the site shows the refusal's example as it is, with
/// a row for each key of a take, and the skill for landing work tells of the
/// field.
#[test]
fn the_site_gives_the_refusal_for_a_take_under_test() {
    let page = root().join("site/src/content/docs/reference/commands.md");
    let page = std::fs::read_to_string(page).unwrap();
    let own = section(&page, "`sluice branch`");
    let example = root().join("crates/sluice/tests/docs/submit/take_open.json");
    let example = std::fs::read_to_string(example).unwrap();
    let example: serde_json::Value = serde_json::from_str(&example).unwrap();
    let mut shown = own
        .split("```json\n")
        .skip(1)
        .filter_map(|b| serde_json::from_str::<serde_json::Value>(b.split("```").next()?).ok());
    assert!(shown.any(|s| s == example), "the page shows the example");
    for key in example["error"]["takes"][0].as_object().unwrap().keys() {
        let row = format!("| `{key}` |");
        assert!(own.lines().any(|l| l.starts_with(&row)), "no row for {key}");
    }
    let skill = root().join("plugins/sluice/skills/using-sluice/references/submit.md");
    let skill = std::fs::read_to_string(skill).unwrap();
    let own = section(&skill, "Refused: a take of the base is under test");
    assert!(own.contains("`error.takes`"));
}
