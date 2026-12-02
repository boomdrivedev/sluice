//! The check seam's `moon` runner on a scratch moon workspace: section 3's
//! acceptance tests in `docs/plans/phase-1-integrations.md`. Needs moon
//! 2.6 or later on the path (sluice's devenv), so it is in the
//! check-tools tier.

#![cfg(feature = "tools")]

#[path = "../support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sluice::instance::{HostCache, Instance};
use sluice::profiles::checks::Checks;
use sluice_seams::{
    Limits, Network, NotRun, Outcome, Place, Progress, Reading, Reads, Refused, Rev, RunHandle,
    RunReport, RunRequest, Setting, Settings, Source, Tests,
};
use support::Repo;

/// Two projects, `beta:test` depending on `alpha:test`, both tagged
/// `check-fast`; `gamma:test` tagged `check-tools`.
fn workspace(name: &str) -> Repo {
    let repo = Repo::new(name);
    repo.write(
        ".moon/workspace.yml",
        "projects:\n  alpha: 'alpha'\n  beta: 'beta'\n  gamma: 'gamma'\n\
         vcs:\n  client: 'git'\n  defaultBranch: 'main'\ntelemetry: false\n",
    );
    repo.write(
        "alpha/moon.yml",
        "tasks:\n  test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md']\n    tags: [check-fast]\n",
    );
    repo.write(
        "alpha/test.sh",
        "grep -qx ok value.txt || { echo \"alpha: $(cat value.txt)\"; exit 1; }\n",
    );
    repo.write(
        "beta/moon.yml",
        "dependsOn: ['alpha']\ntasks:\n  test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md', '/alpha/value.txt']\n    deps: ['alpha:test']\n    tags: [check-fast]\n",
    );
    repo.write("beta/test.sh", "grep -qx ok value.txt\n");
    repo.write(
        "gamma/moon.yml",
        "tasks:\n  test:\n    command: 'true'\n    inputs: ['value.txt']\n    tags: [check-tools]\n",
    );
    for p in ["alpha", "beta", "gamma"] {
        repo.write(&format!("{p}/value.txt"), "ok\n");
        repo.write(&format!("{p}/notes.md"), "notes\n");
    }
    repo.write(".gitignore", ".moon/cache/\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "workspace"]);
    repo
}

/// A commit on HEAD changing `changes`; the place moves to it.
fn change(repo: &Repo, changes: &[(&str, &str)]) -> String {
    for (p, c) in changes {
        repo.write(p, c);
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "change"]);
    repo.rev("HEAD")
}

fn checks(repo: &Repo) -> Checks {
    caching(repo, Vec::new())
}

/// The check profile of `repo` on a host that declares `caches`.
fn caching(repo: &Repo, caches: Vec<HostCache>) -> Checks {
    checks_in(&repo.dir().join(".git"), caches)
}

/// The check profile of the repository whose common directory is
/// `common`, on a host that declares `caches`.
fn checks_in(common: &Path, caches: Vec<HostCache>) -> Checks {
    Checks::new(
        common,
        PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
        Instance {
            bound: 2,
            reserved: 0,
            processors: 8,
            forge: None,
            signing: None,
            peers: Default::default(),
            systems: None,
            caches,
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            aws: Default::default(),
            managed: false,
        },
    )
    .with_running(common.join("host-running"))
}

fn moon() -> Settings {
    Settings::from([("runner".into(), Setting::Text("moon".into()))])
}

fn request(repo: &Repo, name: &str, required: &[&str], since: Option<&str>) -> RunRequest {
    let tmp = repo.dir().join(".git/sluice/.tmp").join(name);
    std::fs::create_dir_all(&tmp).unwrap();
    RunRequest {
        place: Place {
            name: name.into(),
            path: repo.dir().to_path_buf(),
            tmp,
            env: Default::default(),
        },
        revision: Rev::new(repo.rev("HEAD")),
        required: required.iter().map(|s| s.to_string()).collect(),
        since: since.map(Rev::new),
        beyond: Vec::new(),
        limit: Some(Duration::from_secs(120)),
        limits: Limits::default(),
        tests: moon(),
        command: None,
        replay: true,
        system: None,
    }
}

fn finish(c: &Checks, req: &RunRequest) -> RunReport {
    finish_run(c, req).1
}

fn finish_run(c: &Checks, req: &RunRequest) -> (RunHandle, RunReport) {
    let run = support::start(c, req).unwrap();
    let until = Instant::now() + Duration::from_secs(120);
    loop {
        match c.progress(&run).unwrap() {
            Progress::Finished(r) => return (run, r),
            Progress::Lost => panic!("lost"),
            Progress::Running => {}
        }
        assert!(Instant::now() < until, "the run never finished");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn tasks(r: &RunReport) -> Vec<(String, Outcome, bool)> {
    r.tasks
        .iter()
        .map(|t| {
            (
                t.task.clone(),
                t.outcome,
                matches!(t.source, Source::Replayed { .. }),
            )
        })
        .collect()
}

fn names(r: &RunReport) -> Vec<String> {
    r.tasks.iter().map(|t| t.task.clone()).collect()
}

/// 36, 70: the tasks run are the required ones the range affects,
/// dependents included; moon's own configuration affects every one.
fn the_tasks_a_range_affects() {
    let repo = workspace("moon-affected");
    let c = checks(&repo);
    let fast = ["#check-fast"];

    let base = repo.rev("HEAD");
    change(
        &repo,
        &[("alpha/value.txt", "ok\n"), ("alpha/notes.md", "more\n")],
    );
    let r = finish(&c, &request(&repo, "p1", &fast, Some(&base)));
    assert_eq!(names(&r), ["alpha:test", "beta:test"]);

    let base = repo.rev("HEAD");
    change(&repo, &[("beta/notes.md", "more\n")]);
    let r = finish(&c, &request(&repo, "p2", &fast, Some(&base)));
    assert_eq!(names(&r), ["beta:test"]);

    let base = repo.rev("HEAD");
    let ws = std::fs::read_to_string(repo.dir().join(".moon/workspace.yml")).unwrap();
    change(
        &repo,
        &[(".moon/workspace.yml", &format!("{ws}# changed\n"))],
    );
    let r = finish(&c, &request(&repo, "p3", &fast, Some(&base)));
    assert_eq!(names(&r), ["alpha:test", "beta:test"]);
}

/// Design D1 of `the-gate-runs-in-five-minutes`; moon-runner's "A
/// project's moon.yml": a project's own `moon.yml` affects every task of
/// that project and what depends on them, and no other task. `beta:test`
/// depends on `alpha:test`; `gamma:test` stands alone.
#[test]
fn a_projects_moon_yml_runs_its_project_and_its_dependents() {
    let repo = workspace("moon-project-settings");
    let c = checks(&repo);
    let every = ["#check-fast", "#check-tools"];
    let yml = |p: &str| std::fs::read_to_string(repo.dir().join(p)).unwrap();

    let base = repo.rev("HEAD");
    change(
        &repo,
        &[(
            "alpha/moon.yml",
            &format!("{}# changed\n", yml("alpha/moon.yml")),
        )],
    );
    let r = finish(&c, &request(&repo, "p1", &every, Some(&base)));
    assert_eq!(names(&r), ["alpha:test", "beta:test"]);

    let base = repo.rev("HEAD");
    change(
        &repo,
        &[(
            "gamma/moon.yml",
            &format!("{}# changed\n", yml("gamma/moon.yml")),
        )],
    );
    let r = finish(&c, &request(&repo, "p2", &every, Some(&base)));
    assert_eq!(names(&r), ["gamma:test"]);
}

/// Design D1 of `the-gate-runs-in-five-minutes`; moon-runner's "The
/// workspace's settings" and "The branch's policy": a setting every
/// check reads runs every required check.
#[test]
fn the_workspaces_settings_and_the_policy_run_every_check() {
    let repo = workspace("moon-every-setting");
    let c = checks(&repo);
    let every = ["#check-fast", "#check-tools"];
    let ws = std::fs::read_to_string(repo.dir().join(".moon/workspace.yml")).unwrap();
    let base = repo.rev("HEAD");
    change(
        &repo,
        &[(".moon/workspace.yml", &format!("{ws}# changed\n"))],
    );
    let r = finish(&c, &request(&repo, "p1", &every, Some(&base)));
    assert_eq!(names(&r), ["alpha:test", "beta:test", "gamma:test"]);

    let base = repo.rev("HEAD");
    change(
        &repo,
        &[(".config/sluice.toml", "[tests]\nrunner = \"moon\"\n")],
    );
    let r = finish(&c, &request(&repo, "p2", &every, Some(&base)));
    assert_eq!(names(&r), ["alpha:test", "beta:test", "gamma:test"]);
}

/// Design D1 of `the-gate-runs-in-five-minutes`; moon-runner's "Work
/// beside the chain" (140): a project's `moon.yml` reads only that
/// project's checks and what depends on them, so the `moon.yml` of a
/// project no required check names or depends on reads none.
#[test]
fn a_moon_yml_no_check_reads_lands_beside() {
    let repo = workspace("moon-reads-project-settings");
    let ws = std::fs::read_to_string(repo.dir().join(".moon/workspace.yml")).unwrap();
    change(
        &repo,
        &[
            (
                ".moon/workspace.yml",
                &ws.replace("gamma: 'gamma'\n", "gamma: 'gamma'\n  docs: 'docs'\n"),
            ),
            ("docs/moon.yml", "tasks:\n  build:\n    command: 'true'\n"),
        ],
    );
    let c = checks(&repo);
    let base = Rev::new(repo.rev("HEAD"));
    let docs = Rev::new(change(
        &repo,
        &[(
            "docs/moon.yml",
            "tasks:\n  build:\n    command: 'true' # moved\n",
        )],
    ));
    let alpha = Rev::new(change(
        &repo,
        &[(
            "alpha/moon.yml",
            &format!(
                "{}# changed\n",
                std::fs::read_to_string(repo.dir().join("alpha/moon.yml")).unwrap()
            ),
        )],
    ));
    let reads = c
        .reads(&Reading {
            required: vec!["#check-fast".into()],
            tests: moon(),
            pairs: vec![(base, docs.clone()), (docs, alpha)],
        })
        .unwrap();
    assert_eq!(
        reads,
        [
            Reads::Checks(Vec::new()),
            Reads::Checks(vec!["alpha:test".into(), "beta:test".into()]),
        ]
    );
}

/// 36; design D2: the paths a worktree holds beyond its revision count
/// among what it changed, so an unstaged edit affects what reads it.
#[test]
fn a_plan_reads_the_paths_a_worktree_holds_beyond_its_revision() {
    let repo = workspace("moon-beyond");
    let c = checks(&repo);
    let head = repo.rev("HEAD");
    repo.write("beta/value.txt", "ok\n\n");
    let mut req = request(&repo, "p1", &["#check-fast"], Some(&head));
    req.beyond = vec!["beta/value.txt".into()];
    let r = finish(&c, &req);
    assert_eq!(names(&r), ["beta:test"]);
}

/// 15, 37: a candidate that affects no required task runs nothing and
/// passes.
#[test]
fn an_unaffected_candidate_runs_nothing() {
    let repo = workspace("moon-unaffected");
    let c = checks(&repo);
    let base = repo.rev("HEAD");
    change(&repo, &[("README", "more\n")]);
    let r = finish(&c, &request(&repo, "p1", &["#check-fast"], Some(&base)));
    assert!(r.tasks.is_empty() && r.missing.is_empty() && !r.timed_out);
    assert!(!repo.dir().join(".moon/cache/runReport.json").exists());
}

/// 16, 38, rule core.9: a first run observes each task with its key; a
/// second in the same place replays them under the same keys.
fn a_second_run_replays_under_the_same_keys() {
    let repo = workspace("moon-replay");
    let c = checks(&repo);
    let first = finish(&c, &request(&repo, "p1", &["#check-fast"], None));
    assert_eq!(
        tasks(&first),
        [
            ("alpha:test".into(), Outcome::Pass, false),
            ("beta:test".into(), Outcome::Pass, false)
        ]
    );
    let second = finish(&c, &request(&repo, "p2", &["#check-fast"], None));
    assert_eq!(
        tasks(&second),
        [
            ("alpha:test".into(), Outcome::Pass, true),
            ("beta:test".into(), Outcome::Pass, true)
        ]
    );
    let keys = |r: &RunReport| r.tasks.iter().map(|t| t.hash.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&first), keys(&second));
    assert!(keys(&first).iter().all(|h| h.len() == 64));
    assert_eq!(first.executor.kind, "open");
    assert_eq!(first.executor.processors, Some(4));
}

/// 70: with no verified revision every required task runs; two tags run
/// the union of their tasks, and a tag with no tasks adds none.
#[test]
fn every_required_task_of_every_tag() {
    let repo = workspace("moon-tags");
    let c = checks(&repo);
    let r = finish(
        &c,
        &request(
            &repo,
            "p1",
            &["#check-fast", "#check-tools", "#check-none"],
            None,
        ),
    );
    assert_eq!(names(&r), ["alpha:test", "beta:test", "gamma:test"]);
    let r = finish(&c, &request(&repo, "p2", &["gamma:test"], None));
    assert_eq!(names(&r), ["gamma:test"]);
}

/// 140: the affected reading, asked outside any run: a file no task
/// reads reads no check, an input reads its task and its dependents, and
/// moon's own configuration every check; the worktree it read in is gone
/// once it has answered.
#[test]
fn the_reading_names_the_checks_a_change_reads() {
    let repo = workspace("moon-reads");
    let c = checks(&repo);
    let base = Rev::new(repo.rev("HEAD"));
    let docs = Rev::new(change(&repo, &[("README.md", "docs\n")]));
    let input = Rev::new(change(&repo, &[("alpha/notes.md", "read\n")]));
    let ws = std::fs::read_to_string(repo.dir().join(".moon/workspace.yml")).unwrap();
    let config = Rev::new(change(
        &repo,
        &[(".moon/workspace.yml", &format!("{ws}# changed\n"))],
    ));
    let reads = c
        .reads(&Reading {
            required: vec!["#check-fast".into()],
            tests: moon(),
            pairs: vec![(base, docs.clone()), (docs, input.clone()), (input, config)],
        })
        .unwrap();
    assert_eq!(
        reads,
        [
            Reads::Checks(Vec::new()),
            Reads::Checks(vec!["alpha:test".into(), "beta:test".into()]),
            Reads::Every,
        ]
    );
    let runs = repo.dir().join(".git/sluice/.runs");
    let left: Vec<_> = std::fs::read_dir(&runs)
        .map(|d| d.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
    let list = repo.git(&["worktree", "list", "--porcelain"]);
    assert_eq!(list.matches("worktree ").count(), 1, "{list}");
}

/// Run in a child of this test binary, with moon's options set in
/// sluice's own environment.
#[test]
fn moon_env_probe() {
    let Ok(out) = std::env::var("SLUICE_TEST_MOON_OUT") else {
        return;
    };
    let repo = workspace("moon-env");
    let c = checks(&repo);
    let first = finish(&c, &request(&repo, "p1", &["#check-fast"], None));
    let base = repo.rev("HEAD");
    change(&repo, &[("beta/notes.md", "more\n")]);
    let second = finish(&c, &request(&repo, "p2", &["#check-fast"], Some(&base)));
    std::fs::write(out, format!("{:?}\n{:?}\n", tasks(&first), tasks(&second))).unwrap();
}

/// 83, 84: moon's run under the sandbox, kept off the network: the tasks
/// run and replay as in the open, and the record says sandbox.
#[cfg(target_os = "macos")]
#[test]
fn a_sandboxed_run_reads_as_an_open_one() {
    let repo = workspace("moon-sandbox");
    let c = checks(&repo);
    let mut req = request(&repo, "p1", &["#check-fast"], None);
    req.limits = Limits {
        executor: Some("sandbox".into()),
        network: Some(Network::Denied),
        memory: None,
        docker: false,
    };
    let first = finish(&c, &req);
    assert_eq!(
        tasks(&first),
        [
            ("alpha:test".into(), Outcome::Pass, false),
            ("beta:test".into(), Outcome::Pass, false)
        ]
    );
    assert_eq!(first.executor.kind, "sandbox");
    assert_eq!(first.executor.network, Some(Network::Denied));
    req.place.name = "p2".into();
    let second = finish(&c, &req);
    assert!(tasks(&second).iter().all(|t| t.2), "{:?}", tasks(&second));
}

/// Design D9 of the change `peers` (C.6): a task's key is the sha256 of
/// its hash manifest, kept in moon's blob store under the key, and every
/// input the manifest names carries the sha256 of the file's content.
/// So a signer can check a reported key against the combination's tree
/// without running a task: the manifest hashes to the key, names the
/// task, and names inputs whose contents the tree holds; each dependency
/// is a key the same check holds for, or `ignored` when the dependency
/// has no outputs and so enters no key.
fn a_key_is_checked_against_the_tree_without_running() {
    use sha2::{Digest, Sha256};

    let repo = workspace("moon-key-manifest");
    let c = checks(&repo);
    let report = finish(&c, &request(&repo, "p1", &["#check-fast"], None));
    assert_eq!(report.tasks.len(), 2);
    let hex = |b: &[u8]| -> String {
        Sha256::digest(b)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect()
    };
    let manifest = |key: &str| -> serde_json::Value {
        let blob = repo
            .dir()
            .join(".moon/cache/blobs")
            .join(&key[..2])
            .join(&key[2..]);
        let bytes = std::fs::read(&blob).unwrap_or_else(|_| panic!("no manifest for {key}"));
        assert_eq!(hex(&bytes), key, "the manifest hashes to its key");
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()[0].clone()
    };
    fn check(
        key: &str,
        target: Option<&str>,
        manifest: &dyn Fn(&str) -> serde_json::Value,
        tree: &dyn Fn(&str) -> String,
    ) {
        let m = manifest(key);
        if let Some(target) = target {
            assert_eq!(m["target"], target);
        }
        let inputs = m["inputs"].as_object().unwrap();
        assert!(!inputs.is_empty());
        for (path, sum) in inputs {
            assert_eq!(&tree(path), sum, "{path} as the tree holds it");
        }
        for (dep, k) in m["deps"].as_object().unwrap() {
            match k.as_str().unwrap() {
                "ignored" => {}
                k => check(k, Some(dep), manifest, tree),
            }
        }
    }
    let tree = |path: &str| -> String {
        let out = repo.git_raw(&["cat-file", "blob", &format!("HEAD:{path}")]);
        assert!(out.status.success(), "{path} is in the tree");
        hex(&out.stdout)
    };
    for t in &report.tasks {
        check(&t.hash, Some(&t.task), &manifest, &tree);
    }
    let beta = report.tasks.iter().find(|t| t.task == "beta:test").unwrap();
    assert_eq!(manifest(&beta.hash)["deps"]["alpha:test"], "ignored");
}

/// Design D9 (C.2 moon row, C.6): moon hashes a task's input that the
/// tree tracks as a link by the file it names, so the profile's `proven`
/// reads the combination's tree through the link and keeps the key.
/// flume's `.claude/rules/core-details.md`, a link to
/// `docs/architecture/core-details.md`, read as the link's own text,
/// refused root:format's key on 2026-11-19.
fn a_key_whose_input_is_a_link_is_proven() {
    let repo = workspace("moon-link");
    std::fs::create_dir_all(repo.dir().join("docs")).unwrap();
    repo.write("docs/notes.md", "the notes\n");
    std::fs::remove_file(repo.dir().join("alpha/notes.md")).unwrap();
    std::os::unix::fs::symlink("../docs/notes.md", repo.dir().join("alpha/notes.md")).unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "a link"]);
    assert_eq!(
        repo.git(&["ls-tree", "HEAD", "alpha/notes.md"])
            .split_whitespace()
            .next(),
        Some("120000"),
        "the tree holds alpha/notes.md as a link"
    );

    let c = checks(&repo);
    let (run, report) = finish_run(&c, &request(&repo, "p1", &["#check-fast"], None));
    let alpha = report
        .tasks
        .iter()
        .find(|t| t.task == "alpha:test")
        .unwrap();
    let blob = repo
        .dir()
        .join(".moon/cache/blobs")
        .join(&alpha.hash[..2])
        .join(&alpha.hash[2..]);
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(blob).unwrap()).unwrap();
    use sha2::{Digest, Sha256};
    let target: String = Sha256::digest(b"the notes\n")
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect();
    assert_eq!(
        manifest[0]["inputs"]["alpha/notes.md"], target,
        "moon hashes the link by the file it names"
    );
    let proof = c.proven(&run, &report).unwrap();
    let mut proven = proof.proven;
    proven.sort();
    assert_eq!(proven, ["alpha:test", "beta:test"], "{:?}", proof.refused);
}

/// Design D9: the profile's `proven` keeps every task whose key the
/// candidate's tree bears out, and drops one whose manifest was changed
/// after the run, as a check that lies about its key would leave it.
/// Design D5 of `a-signed-run-without-a-sandbox-proves-its-passes`, the
/// pass-proof spec's "The check profile says why": the dropped task is
/// answered among the refused with its key and the words `check_key`
/// gave.
#[test]
fn proven_drops_a_key_the_tree_does_not_bear_out() {
    let repo = workspace("moon-proven");
    let c = checks(&repo);
    let (run, report) = finish_run(&c, &request(&repo, "p1", &["#check-fast"], None));
    let mut all = c.proven(&run, &report).unwrap().proven;
    all.sort();
    assert_eq!(all, ["alpha:test", "beta:test"]);
    let alpha = report
        .tasks
        .iter()
        .find(|t| t.task == "alpha:test")
        .unwrap();
    let blob = repo
        .dir()
        .join(".moon/cache/blobs")
        .join(&alpha.hash[..2])
        .join(&alpha.hash[2..]);
    let forged = std::fs::read_to_string(&blob)
        .unwrap()
        .replace("alpha/value.txt", "alpha/other.txt");
    std::fs::write(&blob, forged).unwrap();
    let proof = c.proven(&run, &report).unwrap();
    assert_eq!(proof.proven, ["beta:test"]);
    assert_eq!(proof.unkept, []);
    let words = sluice::profiles::moon::check_key(
        &alpha.hash,
        "alpha:test",
        &|k| sluice::profiles::moon::blob_in(&repo.dir().join(".moon/cache"), k),
        &|p| sluice::profiles::moon::file_at(repo.dir(), "HEAD", p),
    )
    .unwrap_err();
    assert_eq!(
        proof.refused,
        [Refused {
            task: "alpha:test".into(),
            key: alpha.hash.clone(),
            why: format!("{words:#}"),
            // A manifest changed after the run no longer hashes to its key:
            // it names no file the tree lacks, and is blamed.
            file: None,
        }]
    );
    assert!(
        proof.refused[0].why.starts_with("alpha:test: "),
        "{proof:?}"
    );
}

/// Record 0119 (design D11; 78, 109): what a pool's run job keeps of its
/// run proves its keys to the sign job, which runs nothing: `keep_proof`
/// keeps each manifest the keys' walk reads, and `proven_from` holds each
/// key to the combination's tree by those alone, refusing one whose kept
/// manifest was changed, and leaving unkept a pass whose manifest the job
/// did not keep.
#[test]
fn a_run_jobs_kept_proof_proves_its_keys_and_no_forged_one() {
    let repo = workspace("moon-kept-proof");
    let c = checks(&repo);
    let req = request(&repo, "p1", &["#check-fast"], None);
    let (run, report) = finish_run(&c, &req);
    let kept = repo.dir().join(".git/sluice/.tmp/kept");
    c.keep_proof(&run, &report, &kept).unwrap();
    let mut proven = c
        .proven_from(&kept, &req.revision, &moon(), &report)
        .unwrap()
        .proven;
    proven.sort();
    assert_eq!(proven, ["alpha:test", "beta:test"]);

    let alpha = report
        .tasks
        .iter()
        .find(|t| t.task == "alpha:test")
        .unwrap();
    let blob = kept
        .join("blobs")
        .join(&alpha.hash[..2])
        .join(&alpha.hash[2..]);
    let manifest = std::fs::read_to_string(&blob).unwrap();
    std::fs::write(
        &blob,
        manifest.replace("alpha/value.txt", "alpha/other.txt"),
    )
    .unwrap();
    let proof = c
        .proven_from(&kept, &req.revision, &moon(), &report)
        .unwrap();
    assert_eq!(proof.proven, ["beta:test"]);
    assert_eq!(proof.refused.len(), 1, "{proof:?}");
    assert_eq!(proof.refused[0].task, "alpha:test");
    assert!(
        proof.refused[0].why.starts_with("alpha:test: "),
        "{proof:?}"
    );

    std::fs::remove_file(&blob).unwrap();
    let proof = c
        .proven_from(&kept, &req.revision, &moon(), &report)
        .unwrap();
    assert!(!proof.proven.iter().any(|t| t == "alpha:test"), "{proof:?}");
    assert!(
        proof.unkept.iter().any(|u| u.task == "alpha:test"),
        "{proof:?}"
    );
}

/// Record 0105, design D2 to D4 of the change
/// `a-pass-nothing-proves-blames-no-one` (114): a pass whose manifest is
/// gone from the store the profile reads is neither proven nor dropped
/// as a key the tree does not bear out. It is unkept, saying why and
/// naming the store, read from the file's absence alone. Design D3 of
/// `a-signed-run-without-a-sandbox-proves-its-passes`, the pass-proof
/// spec's "A manifest gone from the store": it names the missing
/// manifest's key, and what the store says of itself, which kept
/// `beta:test`'s.
#[test]
fn a_pass_whose_manifest_is_gone_is_unkept_naming_the_store() {
    let repo = workspace("moon-unkept");
    let c = checks(&repo);
    let (run, report) = finish_run(&c, &request(&repo, "p1", &["#check-fast"], None));
    let alpha = report
        .tasks
        .iter()
        .find(|t| t.task == "alpha:test")
        .unwrap();
    assert_eq!(alpha.outcome, Outcome::Pass);
    let store = repo.dir().join(".moon/cache");
    std::fs::remove_file(
        store
            .join("blobs")
            .join(&alpha.hash[..2])
            .join(&alpha.hash[2..]),
    )
    .unwrap();
    let proof = c.proven(&run, &report).unwrap();
    assert_eq!(proof.proven, ["beta:test"]);
    assert_eq!(
        proof.unkept,
        [NotRun {
            task: "alpha:test".into(),
            reason: format!(
                "it passed, but nothing the run kept proves it ran: \
                 moon's manifest of it is not in {}, \
                 where moon kept others of the run's manifests",
                store.display()
            ),
            key: Some(alpha.hash.clone()),
        }]
    );
}

/// Design D3 of the change `a-pass-nothing-proves-blames-no-one` (114):
/// only a pass is unkept. A check that failed and whose manifest is gone
/// from the store is named neither proven nor unkept, read as before.
#[test]
fn a_failed_task_whose_manifest_is_gone_is_not_unkept() {
    let repo = workspace("moon-failed-unkept");
    change(
        &repo,
        &[(
            "gamma/moon.yml",
            "tasks:\n  test:\n    command: 'sh -c \"exit 1\"'\n    inputs: ['value.txt']\n    tags: [check-tools]\n",
        )],
    );
    let c = checks(&repo);
    let (run, report) = finish_run(
        &c,
        &request(&repo, "p1", &["#check-fast", "gamma:test"], None),
    );
    let gamma = report
        .tasks
        .iter()
        .find(|t| t.task == "gamma:test")
        .unwrap();
    assert_eq!(gamma.outcome, Outcome::Fail);
    assert!(matches!(gamma.source, Source::Ran { .. }));
    let blob = repo
        .dir()
        .join(".moon/cache/blobs")
        .join(&gamma.hash[..2])
        .join(&gamma.hash[2..]);
    if blob.exists() {
        std::fs::remove_file(&blob).unwrap();
    }
    let proof = c.proven(&run, &report).unwrap();
    assert!(!proof.proven.iter().any(|t| t == "gamma:test"), "{proof:?}");
    assert!(
        !proof.unkept.iter().any(|n| n.task == "gamma:test"),
        "{proof:?}"
    );
    let mut proven = proof.proven.clone();
    proven.sort();
    assert_eq!(proven, ["alpha:test", "beta:test"]);
}

/// ADR 0050: asking moon, with the repository's toolchain set up, leaves
/// the worktree as it was, so the next submit from it is not refused as
/// holding more than its commits (2); the toolchain's script is kept in
/// sluice's state, and gone once moon has answered.
#[test]
fn asking_moon_leaves_the_worktree_clean() {
    let repo = workspace("moon-kept-out-clean");
    let c = checks(&repo);
    let mut tests = moon();
    tests.insert(
        "toolchain".into(),
        Setting::List(vec!["echo".into(), "export SLUICE_TOOLCHAIN=1".into()]),
    );
    let kept = c
        .kept_out(repo.dir(), &tests, &["#check-fast".to_string()])
        .unwrap();
    assert!(kept.is_empty(), "{kept:?}");
    assert_eq!(
        repo.git(&["status", "--porcelain", "--untracked-files=all"]),
        ""
    );
    let runs = repo.dir().join(".git/sluice/.runs");
    let left: Vec<_> = std::fs::read_dir(&runs)
        .map(|d| d.map(|e| e.unwrap().file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "{left:?}");
}

/// Design D8 on the fleet's layout: a bare `<repo>.git` with its worktree
/// beside it. moon itself, with its shared worktree setting on and a
/// home of the test's own, keeps the task's manifest in `cache/shared`
/// under that home and not in the worktree, which is where `store` finds
/// it, and the key is proven reading it there.
fn a_key_run_in_a_bare_repositorys_worktree_is_proven() {
    use sluice::profiles::moon::{blob_in, check_key, file_at, store};

    let src = workspace("moon-bare-src");
    let scratch = support::Scratch::new("moon-bare");
    let bare = scratch.path().join("repo.git");
    let worktree = scratch.path().join("main");
    let home = scratch.path().join("moon-home");
    src.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
    src.git(&[
        "--git-dir",
        bare.to_str().unwrap(),
        "worktree",
        "add",
        "-q",
        worktree.to_str().unwrap(),
        "main",
    ]);

    // Everything moon is given, on its process alone: no `MOON_*` of the
    // test's own, nor its home. The path, `HOME` and `PROTO_HOME` are kept,
    // as a run keeps them, so proto's shim finds the moon installed.
    let mut env: std::collections::BTreeMap<String, String> = ["PATH", "HOME", "PROTO_HOME"]
        .into_iter()
        .filter_map(|k| Some((k.to_string(), std::env::var(k).ok()?)))
        .collect();
    env.extend(
        [
            ("MOON_HOME", home.display().to_string()),
            ("MOON_CACHE_SHARED_WORKTREE_CACHE", "true".into()),
            ("MOON_EXPERIMENT_CAS_OUTPUTS_CACHE", "true".into()),
        ]
        .map(|(k, v)| (k.to_string(), v)),
    );
    let out = support::isolated(std::process::Command::new("moon").env_clear())
        .current_dir(&worktree)
        .envs(&env)
        .args(["exec", "alpha:test", "--ci"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "moon: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let report: serde_json::Value = serde_json::from_slice(
        &std::fs::read(worktree.join(".moon/cache/runReport.json")).unwrap(),
    )
    .unwrap();
    let key = report["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["node"]["params"]["target"] == "alpha:test")
        .flat_map(|a| a["operations"].as_array().unwrap())
        .find(|o| o["meta"]["type"] == "hash-generation")
        .and_then(|o| o["meta"]["hash"].as_str())
        .expect("the task's key in the run report")
        .to_string();

    let at = store(&worktree, &env);
    assert_eq!(at, home.join("cache/shared"));
    let manifest = |root: &std::path::Path| root.join("blobs").join(&key[..2]).join(&key[2..]);
    assert!(manifest(&at).is_file(), "the manifest under moon's home");
    assert!(
        !manifest(&worktree.join(".moon/cache")).exists(),
        "no manifest in the worktree"
    );
    check_key(&key, "alpha:test", &|k| blob_in(&at, k), &|p| {
        file_at(&worktree, "HEAD", p)
    })
    .unwrap();

    // moon fetched nothing into its fresh home. Beside its cache it keeps
    // its id, an empty `temp`, and the system toolchain's plugin, which
    // moon carries in its own binary and writes out (moon 2.6.1,
    // `crates/config-loader/src/toolchains_config_ext.rs`).
    fn files(dir: &std::path::Path, under: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let name = format!("{under}{}", e.file_name().to_string_lossy());
            if e.file_type().unwrap().is_dir() {
                if name != "cache" {
                    files(&e.path(), &format!("{name}/"), out);
                }
            } else {
                out.push(name);
            }
        }
    }
    let mut held = Vec::new();
    files(&home, "", &mut held);
    held.sort();
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0], "id", "{held:?}");
    assert!(
        held[1].starts_with("plugins/toolchains/system-") && held[1].ends_with(".wasm"),
        "{held:?}"
    );
}

/// Design D8 (C.2 moon, 35): moon's home is read as the run's command
/// starts in it, the toolchain sourced. On the fleet's layout, a toolchain
/// that sets `MOON_HOME` and moon's shared worktree setting, as sluice's
/// own devenv sets its home, has moon keep the run's manifests under that
/// home, whatever home sluice's own process has; and the run's keys are
/// proven reading them there.
#[test]
fn a_key_is_read_under_the_home_the_toolchain_gives_moon() {
    let src = workspace("moon-toolchain-home-src");
    let scratch = support::Scratch::new("moon-toolchain-home");
    let bare = scratch.path().join("repo.git");
    let worktree = scratch.path().join("main");
    let home = scratch.path().join("moon-home");
    src.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
    src.git(&[
        "--git-dir",
        bare.to_str().unwrap(),
        "worktree",
        "add",
        "-q",
        worktree.to_str().unwrap(),
        "main",
    ]);
    let mut req = request(&src, "p1", &["alpha:test"], None);
    req.place.path = worktree.clone();
    req.tests.insert(
        "toolchain".into(),
        Setting::List(vec![
            "echo".into(),
            format!(
                "export MOON_HOME='{}' MOON_CACHE_SHARED_WORKTREE_CACHE=true \
                 MOON_EXPERIMENT_CAS_OUTPUTS_CACHE=true",
                home.display()
            ),
        ]),
    );
    let c = checks_in(&bare, Vec::new());
    let (run, report) = finish_run(&c, &req);
    assert_eq!(
        tasks(&report),
        [("alpha:test".into(), Outcome::Pass, false)]
    );

    let key = &report.tasks[0].hash;
    let manifest = |root: &Path| root.join("blobs").join(&key[..2]).join(&key[2..]);
    assert!(
        manifest(&home.join("cache/shared")).is_file(),
        "the manifest under the toolchain's home"
    );
    assert!(
        !manifest(&worktree.join(".moon/cache")).exists(),
        "no manifest in the worktree"
    );
    assert_eq!(c.proven(&run, &report).unwrap().proven, ["alpha:test"]);
}

/// C.2 moon row, the pass-proof spec's "An install and a check depending
/// on it" (design of `a-signed-run-without-a-sandbox-proves-its-passes`,
/// "What moon 2.6.1 does"): on the layout of
/// `a_key_is_read_under_the_home_the_toolchain_gives_moon`, a task moon
/// does not cache, with no outputs, and a check depending on it, run with
/// no replay, each have their manifest in `cache/shared` under the
/// toolchain's moon home; the check's names the uncached task `ignored`,
/// and both are proven.
fn a_task_moon_does_not_cache_and_its_dependent_are_proven() {
    let src = workspace("moon-uncached-src");
    change(
        &src,
        &[(
            "alpha/moon.yml",
            "tasks:\n  install:\n    command: 'true'\n    options:\n      cache: false\n  \
             test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md']\n    \
             deps: ['alpha:install']\n    tags: [check-fast]\n",
        )],
    );
    let scratch = support::Scratch::new("moon-uncached");
    let bare = scratch.path().join("repo.git");
    let worktree = scratch.path().join("main");
    let home = scratch.path().join("moon-home");
    src.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
    src.git(&[
        "--git-dir",
        bare.to_str().unwrap(),
        "worktree",
        "add",
        "-q",
        worktree.to_str().unwrap(),
        "main",
    ]);
    let mut req = request(&src, "p1", &["alpha:install", "alpha:test"], None);
    req.place.path = worktree.clone();
    req.replay = false;
    req.tests.insert(
        "toolchain".into(),
        Setting::List(vec![
            "echo".into(),
            format!(
                "export MOON_HOME='{}' MOON_CACHE_SHARED_WORKTREE_CACHE=true \
                 MOON_EXPERIMENT_CAS_OUTPUTS_CACHE=true",
                home.display()
            ),
        ]),
    );
    let c = checks_in(&bare, Vec::new());
    let (run, report) = finish_run(&c, &req);
    let mut ran = tasks(&report);
    ran.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        ran,
        [
            ("alpha:install".into(), Outcome::Pass, false),
            ("alpha:test".into(), Outcome::Pass, false),
        ]
    );

    let shared = home.join("cache/shared");
    let manifest = |key: &str| -> serde_json::Value {
        let at = shared.join("blobs").join(&key[..2]).join(&key[2..]);
        let bytes =
            std::fs::read(&at).unwrap_or_else(|_| panic!("no manifest at {}", at.display()));
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()[0].clone()
    };
    let key = |task: &str| {
        report
            .tasks
            .iter()
            .find(|t| t.task == task)
            .unwrap()
            .hash
            .clone()
    };
    assert_eq!(manifest(&key("alpha:install"))["target"], "alpha:install");
    assert_eq!(
        manifest(&key("alpha:test"))["deps"]["alpha:install"],
        "ignored"
    );
    let mut proven = c.proven(&run, &report).unwrap().proven;
    proven.sort();
    assert_eq!(proven, ["alpha:install", "alpha:test"]);
}

/// Design D1 of the change `a-signed-run-without-a-sandbox-proves-its-
/// passes` (C.2 moon row; rule core.9), the pass-proof spec's "moon kept
/// the manifest in the checkout" and "Neither store holds it": on the
/// layout of `a_key_is_read_under_the_home_the_toolchain_gives_moon`, a
/// manifest moon kept in the checkout's own `.moon/cache` and not in the
/// shared store the run's record names proves its key; one in neither is
/// a pass the run kept no proof of, naming the shared store.
#[test]
fn a_manifest_moon_kept_in_the_checkout_proves_its_key() {
    let src = workspace("moon-checkout-store-src");
    let scratch = support::Scratch::new("moon-checkout-store");
    let bare = scratch.path().join("repo.git");
    let worktree = scratch.path().join("main");
    let home = scratch.path().join("moon-home");
    src.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
    src.git(&[
        "--git-dir",
        bare.to_str().unwrap(),
        "worktree",
        "add",
        "-q",
        worktree.to_str().unwrap(),
        "main",
    ]);
    let mut req = request(&src, "p1", &["alpha:test"], None);
    req.place.path = worktree.clone();
    req.tests.insert(
        "toolchain".into(),
        Setting::List(vec![
            "echo".into(),
            format!(
                "export MOON_HOME='{}' MOON_CACHE_SHARED_WORKTREE_CACHE=true \
                 MOON_EXPERIMENT_CAS_OUTPUTS_CACHE=true",
                home.display()
            ),
        ]),
    );
    let c = checks_in(&bare, Vec::new());
    let (run, report) = finish_run(&c, &req);
    assert_eq!(
        tasks(&report),
        [("alpha:test".into(), Outcome::Pass, false)]
    );

    let key = &report.tasks[0].hash;
    let shared = home.join("cache/shared");
    let manifest = |root: &Path| root.join("blobs").join(&key[..2]).join(&key[2..]);
    let own = manifest(&worktree.join(".moon/cache"));
    std::fs::create_dir_all(own.parent().unwrap()).unwrap();
    std::fs::rename(manifest(&shared), &own).unwrap();
    assert!(
        !manifest(&shared).exists(),
        "no manifest in the shared store"
    );
    let proof = c.proven(&run, &report).unwrap();
    assert_eq!(proof.proven, ["alpha:test"]);
    assert_eq!(proof.unkept, []);

    std::fs::remove_file(&own).unwrap();
    let proof = c.proven(&run, &report).unwrap();
    assert_eq!(proof.proven, Vec::<String>::new());
    assert_eq!(proof.unkept.len(), 1, "{proof:?}");
    assert_eq!(proof.unkept[0].task, "alpha:test");
    assert!(
        proof.unkept[0].reason.contains(&format!(
            "moon's manifest of it is not in {}",
            shared.display()
        )),
        "{proof:?}"
    );
}

/// The moon runner's contract with real moon: what moon reads as a range's
/// affected tasks, a second run replayed under the same keys, the format
/// of moon's hash manifests and a key checked against the tree with no run,
/// a tracked link hashed by the file it names, where moon keeps manifests
/// in a bare repository's worktree, and the manifest moon keeps for a task
/// it does not cache. Each step is a behaviour of moon that the profile's
/// units take as given.
#[test]
fn the_moon_runner_against_real_moon() {
    the_tasks_a_range_affects();
    a_second_run_replays_under_the_same_keys();
    a_key_is_checked_against_the_tree_without_running();
    a_key_whose_input_is_a_link_is_proven();
    a_key_run_in_a_bare_repositorys_worktree_is_proven();
    a_task_moon_does_not_cache_and_its_dependent_are_proven();
}
