//! Each task of `crates/sluice/moon.yml` that builds sluice's binary builds
//! it in a target folder of its own. cargo writes `target/debug/sluice`
//! again at each build, a build with nothing to do among them, and a gate
//! runs its tasks at once in one checkout. A test that runs the binary
//! while another task's cargo writes it finds no file there (#183 on main,
//! 2026-11-27: `protect`'s hook could not start `sluice host` from
//! `target/debug/sluice`, os error 2).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use yaml_rust2::YamlLoader;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The target folder that each task building sluice's binary builds in,
/// by task: its `CARGO_TARGET_DIR`, or cargo's `target`.
fn targets() -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(root().join("crates/sluice/moon.yml")).unwrap();
    let docs = YamlLoader::load_from_str(&text).unwrap();
    let tasks = docs[0]["tasks"].as_hash().expect("its tasks");
    let mut out = BTreeMap::new();
    for (name, task) in tasks {
        let name = name.as_str().unwrap().to_string();
        let command = task["command"]
            .as_str()
            .or(task["script"].as_str())
            .unwrap_or_default();
        let builds = command.contains("cargo nextest run -p sluice ")
            || command.contains("e2e/check.sh")
            || command.contains("crates/sluice/dist.sh");
        if !builds {
            continue;
        }
        let target = task["env"]["CARGO_TARGET_DIR"]
            .as_str()
            .unwrap_or("target")
            .to_string();
        out.insert(name, target);
    }
    out
}

#[test]
fn each_task_that_builds_sluice_has_a_target_folder_of_its_own() {
    let targets = targets();
    for task in ["test", "tools", "e2e"] {
        assert!(
            targets.contains_key(task),
            "{task} builds sluice: {targets:?}"
        );
    }
    // The archives' tasks share one, since each runs on its own system
    // alone, never two on one host.
    let mut by_target: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (task, target) in targets.iter().filter(|(t, _)| !t.starts_with("dist-")) {
        by_target.entry(target).or_default().push(task);
    }
    let shared: Vec<_> = by_target.iter().filter(|(_, t)| t.len() > 1).collect();
    assert!(
        shared.is_empty(),
        "tasks that share a target folder: {shared:?}"
    );
}

/// The e2e check runs the sluice it built, from the target folder its task
/// names.
#[test]
fn the_e2e_check_runs_the_sluice_of_its_own_target_folder() {
    let script = std::fs::read_to_string(root().join("e2e/check.sh")).unwrap();
    assert!(!script.contains("$PWD/target/"), "{script}");
    assert!(script.contains("${CARGO_TARGET_DIR:?"), "{script}");
}

/// The release's archives build, each on its own system, in their own
/// target folder, `target/dist`, which no other task builds in; each runs
/// crates/sluice/dist.sh for its system, and its one output is its archive.
#[test]
fn the_archives_build_in_their_own_target_folder() {
    let targets = targets();
    let text = std::fs::read_to_string(root().join("crates/sluice/moon.yml")).unwrap();
    let docs = YamlLoader::load_from_str(&text).unwrap();
    let tasks = &docs[0]["tasks"];
    for system in ["aarch64-darwin", "x86_64-linux", "aarch64-linux"] {
        let name = format!("dist-{system}");
        assert_eq!(
            targets.get(&name).map(String::as_str),
            Some("target/dist"),
            "{name}: {targets:?}"
        );
        let task = &tasks[name.as_str()];
        assert_eq!(
            task["command"].as_str(),
            Some(format!("sh crates/sluice/dist.sh {system}").as_str()),
            "{name}"
        );
        let outputs: Vec<_> = task["outputs"]
            .as_vec()
            .expect("its outputs")
            .iter()
            .filter_map(|o| o.as_str())
            .collect();
        assert_eq!(outputs, [format!("dist/sluice-{system}.tar.gz")], "{name}");
        let tags: Vec<_> = task["tags"]
            .as_vec()
            .expect("its tags")
            .iter()
            .filter_map(|t| t.as_str())
            .collect();
        assert_eq!(tags, ["check-binary"], "{name}");
    }
    let others: Vec<_> = targets
        .iter()
        .filter(|(t, f)| !t.starts_with("dist-") && f.as_str() == "target/dist")
        .collect();
    assert!(others.is_empty(), "{others:?}");
}
