//! See the module's line in `main.rs`.

#[cfg(feature = "tools")]
mod moon {
    use std::path::Path;

    use sha2::{Digest, Sha256};
    use sluice::profiles::moon::file_at;
    use sluice_seams::{Outcome, Reading, Reads, Rev, RunReport, Setting, Settings, Source, Tests};

    use crate::support::{self, Repo};

    /// A commit on `repo`'s `HEAD` writing `changes`, and whatever else
    /// its worktree holds: its revision.
    fn change(repo: &Repo, changes: &[(&str, &str)]) -> String {
        for (path, content) in changes {
            repo.write(path, content);
        }
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "change"]);
        repo.rev("HEAD")
    }

    fn moon() -> Settings {
        Settings::from([("runner".into(), Setting::Text("moon".into()))])
    }

    /// A toolchain that gives moon `home` and its shared worktree setting,
    /// as sluice's own devenv gives moon its home.
    fn home_toolchain(home: &Path) -> Setting {
        Setting::List(vec![
            "echo".into(),
            format!(
                "export MOON_HOME='{}' MOON_CACHE_SHARED_WORKTREE_CACHE=true \
                 MOON_EXPERIMENT_CAS_OUTPUTS_CACHE=true",
                home.display()
            ),
        ])
    }

    /// Each check of `report`: its name, its outcome, and whether it was
    /// replayed.
    fn tasks(report: &RunReport) -> Vec<(String, Outcome, bool)> {
        let mut tasks: Vec<_> = report
            .tasks
            .iter()
            .map(|t| {
                (
                    t.task.clone(),
                    t.outcome,
                    matches!(t.source, Source::Replayed { .. }),
                )
            })
            .collect();
        tasks.sort_by(|a, b| a.0.cmp(&b.0));
        tasks
    }

    fn hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The manifest moon keeps under `key` in its store at `store`, which
    /// hashes to the key.
    fn manifest(store: &Path, key: &str) -> serde_json::Value {
        let at = store.join("blobs").join(&key[..2]).join(&key[2..]);
        let bytes =
            std::fs::read(&at).unwrap_or_else(|_| panic!("no manifest at {}", at.display()));
        assert_eq!(hex(&bytes), key, "the manifest hashes to its key");
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()[0].clone()
    }

    /// The names in `dir` that start with `prefix`.
    fn left(dir: &Path, prefix: &str) -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.starts_with(prefix))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Every file under `dir`, relative to it, but what is under `cache`.
    fn held(dir: &Path, under: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let name = format!("{under}{}", e.file_name().to_string_lossy());
            if e.file_type().unwrap().is_dir() {
                if name != "cache" {
                    held(&e.path(), &format!("{name}/"), out);
                }
            } else {
                out.push(name);
            }
        }
    }

    /// The moon runner's contract with real moon (C.2 moon row; 36, 38,
    /// 140; design D8, D9 of `peers`): moon, asked as the runner asks it,
    /// prints the project graph the runner reads, runs and replays what it
    /// plans, and keeps the manifests its proofs read where the runner
    /// looks for them. Each step checks what moon prints or does; what the
    /// runner decides of it is the profile's units'.
    #[test]
    fn the_moon_runner_against_real_moon() {
        let repo = support::moon_workspace("e2e-moon");
        // alpha's notes: a link the tree tracks, to a file in another folder.
        repo.write("docs/notes.md", "the notes\n");
        std::fs::remove_file(repo.dir().join("alpha/notes.md")).unwrap();
        std::os::unix::fs::symlink("../docs/notes.md", repo.dir().join("alpha/notes.md")).unwrap();
        let linked = change(&repo, &[]);
        let checks = support::moon_checks(&repo.dir().join(".git"));
        let runs = repo.dir().join(".git/sluice/.runs");

        // The project graph: what a range affects, its dependents
        // downstream, and the projects by their folders, which a project's
        // own moon.yml is read by. The reading's worktree is gone once
        // moon has answered.
        let input = change(&repo, &[("alpha/value.txt", "ok\nmore\n")]);
        let gamma = std::fs::read_to_string(repo.dir().join("gamma/moon.yml")).unwrap();
        let project = change(&repo, &[("gamma/moon.yml", &format!("{gamma}# changed\n"))]);
        let reads = checks
            .reads(&Reading {
                required: vec!["#check-fast".into(), "#check-tools".into()],
                tests: moon(),
                pairs: vec![
                    (Rev::new(linked), Rev::new(input.clone())),
                    (Rev::new(input), Rev::new(project)),
                ],
            })
            .unwrap();
        assert_eq!(
            reads,
            [
                Reads::Checks(vec!["alpha:test".into(), "beta:test".into()]),
                Reads::Checks(vec!["gamma:test".into()]),
            ]
        );
        assert_eq!(left(&runs, "reading-"), Vec::<String>::new());
        let list = repo.git(&["worktree", "list", "--porcelain"]);
        assert_eq!(list.matches("worktree ").count(), 1, "{list}");

        // A run's results: the first run of the checks runs each under a
        // key, on the run's share of the cores; a second replays them under
        // the same keys.
        let (first_run, first) = support::run_to_its_end(
            &checks,
            &support::moon_request(&repo, "p1", &["#check-fast"], None),
        );
        assert_eq!(
            tasks(&first),
            [
                ("alpha:test".into(), Outcome::Pass, false),
                ("beta:test".into(), Outcome::Pass, false)
            ]
        );
        assert_eq!(first.executor.kind, "open");
        assert_eq!(first.executor.processors, Some(4));
        let (_, second) = support::run_to_its_end(
            &checks,
            &support::moon_request(&repo, "p2", &["#check-fast"], None),
        );
        assert!(tasks(&second).iter().all(|t| t.2), "{:?}", tasks(&second));
        let keys = |r: &RunReport| {
            let mut keys: Vec<_> = r
                .tasks
                .iter()
                .map(|t| (t.task.clone(), t.hash.clone()))
                .collect();
            keys.sort();
            keys
        };
        assert_eq!(keys(&first), keys(&second));

        // Its archives: each key is the sha256 of the manifest moon keeps
        // under it, which names its task and each input with the sha256 of
        // the file the tree holds there, a tracked link by the file it
        // names; a dependency with no outputs is `ignored`. The profile
        // proves both keys.
        let store = repo.dir().join(".moon/cache");
        let head = repo.rev("HEAD");
        for t in &first.tasks {
            assert_eq!(t.hash.len(), 64, "{t:?}");
            let m = manifest(&store, &t.hash);
            assert_eq!(m["target"], t.task.as_str());
            let inputs = m["inputs"].as_object().unwrap();
            assert!(!inputs.is_empty(), "{m}");
            for (path, sum) in inputs {
                let file = file_at(repo.dir(), &head, path)
                    .unwrap_or_else(|| panic!("{path} in the tree"));
                assert_eq!(sum, &hex(&file), "{path} as the tree holds it");
            }
        }
        let key = |task: &str| {
            first
                .tasks
                .iter()
                .find(|t| t.task == task)
                .unwrap()
                .hash
                .clone()
        };
        assert_eq!(
            manifest(&store, &key("alpha:test"))["inputs"]["alpha/notes.md"],
            hex(b"the notes\n"),
            "moon hashes the link by the file it names"
        );
        assert_eq!(
            manifest(&store, &key("beta:test"))["deps"]["alpha:test"],
            "ignored"
        );
        let mut proven = checks.proven(&first_run, &first).unwrap().proven;
        proven.sort();
        assert_eq!(proven, ["alpha:test", "beta:test"]);

        // What a worktree's own change affects, the files handed to moon on
        // its stdin: beta's notes, beta's check alone.
        let since = repo.rev("HEAD");
        change(&repo, &[("beta/notes.md", "more\n")]);
        let (_, own) = support::run_to_its_end(
            &checks,
            &support::moon_request(&repo, "p3", &["#check-fast"], Some(&since)),
        );
        assert_eq!(tasks(&own), [("beta:test".into(), Outcome::Pass, false)]);

        // ADR 0050: asking moon, with the repository's toolchain set up,
        // leaves the worktree as it was, and the toolchain's script is gone
        // from sluice's state once moon has answered.
        let mut tests = moon();
        tests.insert(
            "toolchain".into(),
            Setting::List(vec!["echo".into(), "export SLUICE_TOOLCHAIN=1".into()]),
        );
        let kept = checks
            .kept_out(repo.dir(), &tests, &["#check-fast".to_string()])
            .unwrap();
        assert!(kept.is_empty(), "{kept:?}");
        assert_eq!(
            repo.git(&["status", "--porcelain", "--untracked-files=all"]),
            ""
        );
        assert_eq!(left(&runs, "kept-out-"), Vec::<String>::new());

        // Design D8 on the fleet's layout, a bare repository with its
        // worktree beside it: a toolchain that gives moon a home and its
        // shared worktree setting has moon keep the run's manifests under
        // that home, of a task moon does not cache and of a check that
        // depends on it, which names it `ignored`; the profile finds them
        // there and proves both. moon fetched nothing into its fresh home.
        change(
            &repo,
            &[(
                "alpha/moon.yml",
                "tasks:\n  install:\n    command: 'true'\n    options:\n      cache: false\n  \
                 test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md']\n    \
                 deps: ['alpha:install']\n    tags: [check-fast]\n",
            )],
        );
        let scratch = support::Scratch::new("e2e-moon-bare");
        let bare = scratch.path().join("repo.git");
        let worktree = scratch.path().join("main");
        let home = scratch.path().join("moon-home");
        repo.git(&["clone", "-q", "--bare", ".", bare.to_str().unwrap()]);
        repo.git(&[
            "--git-dir",
            bare.to_str().unwrap(),
            "worktree",
            "add",
            "-q",
            worktree.to_str().unwrap(),
            "main",
        ]);
        let mut req = support::moon_request(&repo, "p4", &["alpha:install", "alpha:test"], None);
        req.place.path = worktree.clone();
        req.replay = false;
        req.tests.insert("toolchain".into(), home_toolchain(&home));
        let fleet = support::moon_checks(&bare);
        let (run, report) = support::run_to_its_end(&fleet, &req);
        assert_eq!(
            tasks(&report),
            [
                ("alpha:install".into(), Outcome::Pass, false),
                ("alpha:test".into(), Outcome::Pass, false),
            ]
        );
        let shared = home.join("cache/shared");
        let key = |task: &str| {
            report
                .tasks
                .iter()
                .find(|t| t.task == task)
                .unwrap()
                .hash
                .clone()
        };
        assert_eq!(
            manifest(&shared, &key("alpha:install"))["target"],
            "alpha:install"
        );
        assert_eq!(
            manifest(&shared, &key("alpha:test"))["deps"]["alpha:install"],
            "ignored"
        );
        for task in ["alpha:install", "alpha:test"] {
            let key = key(task);
            let own = worktree
                .join(".moon/cache/blobs")
                .join(&key[..2])
                .join(&key[2..]);
            assert!(!own.exists(), "{task}'s manifest in the worktree");
        }
        let mut proven = fleet.proven(&run, &report).unwrap().proven;
        proven.sort();
        assert_eq!(proven, ["alpha:install", "alpha:test"]);
        let mut files = Vec::new();
        held(&home, "", &mut files);
        files.sort();
        assert!(
            files.iter().all(|f| f == "id"
                || f.starts_with("plugins/toolchains/system-") && f.ends_with(".wasm")),
            "{files:?}"
        );
    }
}
