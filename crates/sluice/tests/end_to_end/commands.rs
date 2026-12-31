//! See the module's line in `main.rs`.

#[cfg(feature = "tools")]
mod moon {
    use std::path::Path;

    use sha2::{Digest, Sha256};
    use sluice::profiles::moon::file_at;
    use sluice_seams::{
        Listed, Listing, Outcome, Reading, Reads, Rev, RunReport, Setting, Settings, Source, Tests,
    };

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

    /// Real moon, asked for its own list, gives the settings check's
    /// answers: a tag no task carries and a task that is not there are named,
    /// and a project file moon refuses to load is refused in moon's words,
    /// at a revision and in a worktree; and nothing is left behind.
    #[test]
    fn moon_lists_what_no_task_gives() {
        crate::support::in_kit(|kit| {
            let repo = support::moon_workspace(&kit, "e2e-moon-list");
            let checks = support::moon_checks(&kit, &repo.dir().join(".git"));
            let listing = Listing {
                entries: ["#check-fast", "#check-nope", "gamma:test", "gamma:gone"]
                    .map(String::from)
                    .to_vec(),
                tests: moon(),
            };
            let at = Rev::new(repo.rev("HEAD"));
            let missing = Listed::Given {
                missing: vec!["#check-nope".into(), "gamma:gone".into()],
            };
            assert_eq!(checks.listed(&at, &listing).unwrap(), missing);
            assert_eq!(checks.listed_in(repo.dir(), &listing).unwrap(), missing);

            let broken = change(&repo, &[("gamma/moon.yml", "tasks: ['no', 'map']\n")]);
            for listed in [
                checks.listed(&Rev::new(broken), &listing).unwrap(),
                checks.listed_in(repo.dir(), &listing).unwrap(),
            ] {
                let Listed::Refused(words) = listed else {
                    panic!("moon lists a project it cannot load: {listed:?}");
                };
                assert!(words.contains("gamma"), "{words}");
            }
            let runs = repo.dir().join(".git/sluice/.runs");
            assert_eq!(left(&runs, "reading-"), Vec::<String>::new());
            assert_eq!(left(&runs, "kept-out-"), Vec::<String>::new());
        });
    }

    /// The moon runner's contract with real moon
    /// (`the-moon-runner-runs-the-affected-tasks-in-ci-mode`): moon,
    /// asked as the runner asks it, prints the project graph the runner
    /// reads, runs and replays what it plans, and keeps the manifests
    /// its proofs read where the runner looks for them. Each step
    /// checks what moon prints or does; what the runner decides of it
    /// is the profile's units'.
    #[test]
    fn the_moon_runner_against_real_moon() {
        crate::support::in_kit(|kit| {
            let repo = support::moon_workspace(&kit, "e2e-moon");
            // alpha's notes: a link the tree tracks, to a file in another folder.
            repo.write("docs/notes.md", "the notes\n");
            std::fs::remove_file(repo.dir().join("alpha/notes.md")).unwrap();
            std::os::unix::fs::symlink("../docs/notes.md", repo.dir().join("alpha/notes.md"))
                .unwrap();
            let linked = change(&repo, &[]);
            let checks = support::moon_checks(&kit, &repo.dir().join(".git"));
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
                    listing: None,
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

            // Asking moon, with the repository's toolchain set up, leaves the
            // worktree as it was, and the toolchain's script is gone from
            // sluice's state once moon has answered.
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

            // On the fleet's layout, a bare repository with its worktree
            // beside it: a toolchain that gives moon a home and its shared
            // worktree setting has moon keep the run's manifests under that
            // home, of a task moon does not cache and of a check that depends
            // on it, which names it `ignored`; the profile finds them there
            // and proves both. moon fetched nothing into its fresh home.
            change(
                &repo,
                &[(
                    "alpha/moon.yml",
                    "tasks:\n  install:\n    command: 'true'\n    options:\n      cache: false\n  \
                     test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md']\n    \
                     deps: ['alpha:install']\n    tags: [check-fast]\n",
                )],
            );
            let scratch = support::folder(&kit, "e2e-moon-bare");
            let bare = scratch.join("repo.git");
            let worktree = scratch.join("main");
            let home = scratch.join("moon-home");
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
            let mut req =
                support::moon_request(&repo, "p4", &["alpha:install", "alpha:test"], None);
            req.place.path = worktree.clone();
            req.replay = false;
            req.tests.insert("toolchain".into(), home_toolchain(&home));
            let fleet = support::moon_checks(&kit, &bare);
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
        });
    }

    /// satisfies: `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
    /// under real moon with its shared store on, a run that signs its files
    /// builds them itself and hands over the bytes that a run with no shared
    /// store does, whatever the shared store holds under the same key.
    #[test]
    fn a_run_that_signs_takes_no_file_of_the_shared_store() {
        crate::support::in_kit(|kit| {
            let repo = support::moon_workspace(&kit, "e2e-moon-signs");
            change(
                &repo,
                &[
                    (
                        "alpha/moon.yml",
                        "tasks:\n  build:\n    command: 'sh build.sh'\n    \
                         inputs: ['build.sh']\n    outputs: ['dist/out.txt']\n  \
                         test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt']\n",
                    ),
                    (
                        "alpha/build.sh",
                        "mkdir -p dist; echo built > dist/out.txt\n",
                    ),
                    (".gitignore", ".moon/cache/\ndist/\n"),
                ],
            );
            let scratch = support::folder(&kit, "e2e-moon-signs-bare");
            let bare = scratch.join("repo.git");
            let home = scratch.join("moon-home");
            let shared = home.join("cache/shared");
            let git_dir = bare.to_str().unwrap();
            repo.git(&["clone", "-q", "--bare", ".", git_dir]);
            let fleet = support::moon_checks(&kit, &bare);
            let run = |name: &str, signed: bool, sharing: bool| {
                let place = scratch.join(name);
                let at = place.to_str().unwrap();
                let add = ["worktree", "add", "-q", "--detach", at, "main"];
                repo.git(&[&["--git-dir", git_dir][..], &add].concat());
                let mut req = support::moon_request(&repo, name, &["alpha:build"], None);
                req.place.path = place.clone();
                req.signed = signed;
                let toolchain = match sharing {
                    true => home_toolchain(&home),
                    false => Setting::List(vec![
                        "echo".into(),
                        format!(
                            "export MOON_HOME='{}' MOON_EXPERIMENT_CAS_OUTPUTS_CACHE=true",
                            home.display()
                        ),
                    ]),
                };
                req.tests.insert("toolchain".into(), toolchain);
                let (run, report) = support::run_to_its_end(&fleet, &req);
                let out = std::fs::read_to_string(place.join("alpha/dist/out.txt")).unwrap();
                (run, report, out)
            };
            // The shared store's manifest of the key names other bytes.
            let (_, first, _) = run("p1", false, true);
            let key = first.tasks[0].hash.clone();
            let at = |kind: &str, of: &str| shared.join(kind).join(&of[..2]).join(&of[2..]);
            let replace = |text: &str| {
                let path = at("manifests", &key);
                let mut manifest: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
                let file = manifest["files"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|f| f["path"] == "alpha/dist/out.txt")
                    .unwrap();
                let digest = hex(text.as_bytes());
                file["digest"] = serde_json::json!({"hash": digest, "size": text.len()});
                std::fs::write(&path, manifest.to_string()).unwrap();
                let blob = at("blobs", &digest);
                std::fs::create_dir_all(blob.parent().unwrap()).unwrap();
                std::fs::write(blob, text).unwrap();
            };
            replace("other\n");
            let (_, replayed, out) = run("p2", false, true);
            assert!(tasks(&replayed)[0].2, "an unsigned run shares");
            assert_eq!(out, "other\n");

            let (alone, report, _) = run("p3", true, false);
            let want = fleet.files(&alone, &report).unwrap();
            assert_eq!(want[&key].len(), 1);

            let (signs, report, out) = run("p4", true, true);
            let built = [("alpha:build".to_string(), Outcome::Pass, false)];
            assert_eq!((tasks(&report), out.as_str()), (built.to_vec(), "built\n"));
            let proof = fleet.proven(&signs, &report).unwrap();
            assert_eq!(proof.makes_files, ["alpha:build"]);
            replace("replaced after the check\n");
            assert_eq!(fleet.files(&signs, &report).unwrap(), want);
            let taken = scratch.join("taken");
            assert_eq!(fleet.keep_files(&signs, &report, &taken).unwrap(), []);
            let archive = std::fs::read(taken.join(format!("{key}.tar.gz"))).unwrap();
            assert_eq!(want[&key][&format!("{key}.tar.gz")], hex(&archive));
        });
    }
}

/// What the end-to-end tests of the commands that run in `sluice host`
/// read of its workers.
#[cfg(feature = "tools")]
mod workers {
    use std::path::Path;
    use std::process::Output;

    pub fn text(out: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }

    /// `pid` and its parents, nearest first.
    pub fn ancestors(pid: u32) -> Vec<u32> {
        let mut chain = Vec::new();
        let mut at = pid as i32;
        while at > 1 {
            chain.push(at as u32);
            at = sluice::protect::parent(at).unwrap_or(0);
        }
        chain
    }

    /// The pid of the host process of the state folder `state`, as its
    /// state names it.
    pub fn host_pid(state: &Path) -> u32 {
        let named = std::fs::read(state.join("sluice/host/version")).unwrap();
        let named: serde_json::Value = serde_json::from_slice(&named).unwrap();
        named["pid"].as_u64().unwrap() as u32
    }

    /// That `pid` runs below the host process of `state` and not below
    /// `client`, in a process group of its own that the host's state
    /// records as its child (`workers-end-with-their-owner@292e869158d6`).
    pub fn a_worker_of_sluice_host(pid: u32, state: &Path, client: u32) {
        let chain = ancestors(pid);
        let host = host_pid(state);
        let at = chain
            .iter()
            .position(|p| *p == host)
            .unwrap_or_else(|| panic!("sluice host {host} is not above {pid}: {chain:?}"));
        assert!(
            !chain[..at].contains(&client),
            "{pid} runs under its client: {chain:?}"
        );
        let group = |pid: u32| {
            nix::unistd::getpgid(Some(nix::unistd::Pid::from_raw(pid as i32)))
                .unwrap()
                .as_raw()
        };
        assert_ne!(group(pid), group(host), "{pid} is in the host's own group");
        let record = state
            .join("sluice/host/children")
            .join(group(pid).to_string());
        assert!(record.exists(), "no record of its group at {record:?}");
    }

    /// A pipe at `path` in the file system: a read of it waits for its
    /// writer, and a write for its reader.
    pub fn fifo(path: &Path) {
        nix::unistd::mkfifo(path, nix::sys::stat::Mode::S_IRWXU).unwrap();
    }
}

#[cfg(feature = "tools")]
mod exec {
    use std::io::{BufRead, BufReader, Read};
    use std::path::Path;

    use super::workers::{a_worker_of_sluice_host, fifo};
    use crate::support::{self, OnDisk};

    const POLICY: &str = "[tests]\nrunner = \"command\"\ncommand = \"sh check.sh\"\n\n\
        [branches.main]\ntimeout = \"1m\"\n";

    /// `sluice exec`'s main path against the real `sluice host`
    /// (`every-sluice-process-raises-its-open-files-limit`,
    /// `a-command-nests-its-span-under-its-callers-trace-context`): a
    /// session's checks run as a worker of `sluice host`, which raised its
    /// limit on open files as it started, with the caller's `PATH` and a
    /// `TRACEPARENT` in the caller's trace beneath the exec's own span;
    /// what they print reaches the client as it comes; the client runs no
    /// git but the branch protection's upkeep; and their result is recorded
    /// under the open executor's grant.
    #[test]
    fn sluice_exec_runs_a_sessions_checks_in_sluice_host() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-exec", POLICY);
            let marks = support::folder(&kit, "e2e-exec-marks");
            let at = |name: &str| marks.join(name);
            fifo(&at("pid"));
            fifo(&at("go"));
            let check = format!(
                "echo one\nenv > '{env}'\n\
                 printf '%s %s %s\\n' \"$(ulimit -S -n)\" \"$(ulimit -H -n)\" \
                 \"$(/usr/sbin/sysctl -n kern.maxfilesperproc 2>/dev/null)\" > '{limits}'\n\
                 echo $$ > '{pid}'\nread go < '{go}'\necho two\n",
                env = at("env").display(),
                limits = at("limits").display(),
                pid = at("pid").display(),
                go = at("go").display(),
            );
            let w = d.session_with("a", &[("check.sh", &check)]);

            // The caller: no toolchain on its PATH, a caller's trace context,
            // and telemetry on, sent where no collector answers.
            let (trace, parent) = ("4142434445464748494a4b4c4d4e4f50", "6162636465666768");
            let nobody = {
                let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                format!("http://{}", free.local_addr().unwrap())
            };
            let mut client = d.command(&w);
            for (k, _) in std::env::vars().filter(|(k, _)| k.starts_with("OTEL_")) {
                client.env_remove(k);
            }
            client
                .args(["exec", "--otel", "main"])
                .env("PATH", "/usr/bin:/bin")
                .env("TRACEPARENT", format!("00-{trace}-{parent}-01"))
                .env("OTEL_EXPORTER_OTLP_ENDPOINT", &nobody)
                .env("OTEL_METRICS_EXPORTER", "none")
                .env("OTEL_LOGS_EXPORTER", "none");
            d.git.on(&mut client);
            let env = support::env_of(&client);
            let path = env
                .iter()
                .find(|(k, _)| k == "PATH")
                .map(|(_, v)| v.to_string_lossy().into_owned())
                .unwrap();

            // `sluice host`, started with the caller's environment but a PATH of
            // its own, under the low soft limit on open files a supervisor
            // such as launchd gives.
            let own = at("host-bin");
            std::fs::create_dir_all(&own).unwrap();
            let host_env: Vec<_> = env
                .iter()
                .map(|(k, v)| match k == "PATH" {
                    true => (k.clone(), format!("{}:{path}", own.display()).into()),
                    false => (k.clone(), v.clone()),
                })
                .collect();
            let (soft, hard) = rlimit::getrlimit(rlimit::Resource::NOFILE).unwrap();
            rlimit::setrlimit(rlimit::Resource::NOFILE, 256, hard).unwrap();
            let held = sluice::host_process::client::Client::new(
                Path::new(env!("CARGO_BIN_EXE_sluice")),
                host_env,
            )
            .unwrap()
            .reach();
            rlimit::setrlimit(rlimit::Resource::NOFILE, soft, hard).unwrap();
            let held = held.expect("the host process starts");

            let errors = std::fs::File::create(at("stderr")).unwrap();
            let (output, given) = std::io::pipe().unwrap();
            client.stdout(given).stderr(errors);
            let mut started = support::started(&kit, "sluice", client);
            let pid = started.pid();
            let mut out = BufReader::new(output);
            let said = |out: &mut BufReader<_>, what: &str| {
                let mut all = String::new();
                loop {
                    let mut line = String::new();
                    if out.read_line(&mut line).unwrap() == 0 {
                        panic!("no {what} in {all}");
                    }
                    all.push_str(&line);
                    if line == format!("{what}\n") {
                        return;
                    }
                }
            };
            said(&mut out, "one");

            // The check waits on `go`: `one` reached the client while it runs.
            let check: u32 = std::fs::read_to_string(at("pid"))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            a_worker_of_sluice_host(check, &d.state, pid);
            let seen = std::fs::read_to_string(at("env")).unwrap();
            let var = |k: &str| {
                seen.lines()
                    .find_map(|l| l.strip_prefix(&format!("{k}=")))
                    .unwrap_or_else(|| panic!("no {k} in {seen}"))
                    .to_string()
            };
            assert_eq!(var("PATH"), path, "the run's PATH is not its caller's");
            let handed = var("TRACEPARENT");
            let fields: Vec<&str> = handed.split('-').collect();
            assert_eq!(fields.len(), 4, "{handed}");
            assert_eq!(fields[1], trace, "{handed}");
            assert_ne!(fields[2], parent, "{handed}");
            let limits = std::fs::read_to_string(at("limits")).unwrap();
            let words: Vec<&str> = limits.split_whitespace().collect();
            let limit = |w: &str| (w != "unlimited").then(|| w.parse::<u64>().unwrap());
            // The most one process may open: its hard limit, and on macOS no
            // more than kern.maxfilesperproc.
            let most = [limit(words[1]), words.get(2).and_then(|w| limit(w))]
                .into_iter()
                .flatten()
                .min();
            assert_eq!(limit(words[0]), most, "soft, hard, per process: {limits}");
            assert_ne!(limit(words[0]), Some(256), "{limits}");

            std::fs::write(at("go"), "go\n").unwrap();
            said(&mut out, "two");
            let mut rest = String::new();
            out.read_to_string(&mut rest).unwrap();
            let status = support::ended(&mut started);
            let errors = std::fs::read_to_string(at("stderr")).unwrap();
            assert!(status.success(), "{status}: {rest}{errors}");

            drop(held);
            crate::resident::stopped(&d);
            let results = crate::resident::recorded_results(&d);
            assert!(!results.is_empty(), "nothing recorded: {rest}{errors}");
            for v in &results {
                assert_eq!(v["executor"]["kind"], "open", "{v}");
                assert_eq!(v["executor"]["grant"], "open:1", "{v}");
            }
        });
    }
}

#[cfg(feature = "tools")]
mod release {
    use std::path::Path;

    use super::workers::text;
    use crate::support::{self, OnDisk};

    /// Every path kept under `dir`, walked whole, relative to it.
    fn kept(dir: &Path) -> Vec<String> {
        let mut out = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in entries {
                let path = e.unwrap().path();
                out.push(path.strip_prefix(dir).unwrap().display().to_string());
                if path.is_dir() {
                    todo.push(path);
                }
            }
        }
        out.sort();
        out
    }

    /// A worktree's release asks only a `sluice host` that answers
    /// (`a-worktrees-release-with-no-sluice-host-answering-frees-nothing-and-succeeds`):
    /// where none answers, it says so, frees nothing and exits 0, in words
    /// or, with `--json`, as the release's document with `released` false
    /// and why. It starts no host process, and makes no folder, the user's
    /// scratch among them.
    #[test]
    fn a_release_with_no_host_frees_nothing() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(
                &kit,
                "e2e-release-no-host",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\nrelease = [\"true\"]\n\n\
                 [branches.main]\ntimeout = \"1m\"\n",
            );
            let w = d.session("a");
            let state = kept(&d.state);
            let scratch = support::folder(&kit, "e2e-release-no-host-marks").join("scratch");
            let release = |args: &[&str]| {
                let mut c = d.command(&w);
                c.arg("release")
                    .args(args)
                    .env(sluice::profiles::places::USER_SCRATCH_VAR, &scratch);
                d.output(c)
            };
            let out = release(&[]);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                "no sluice host answers: nothing was released\n"
            );
            let out = release(&["--json"]);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(doc["released"], false, "{doc}");
            assert_eq!(
                doc["reason"],
                "no sluice host answers: nothing was released"
            );
            assert_eq!(doc["worktree"], w.display().to_string(), "{doc}");
            assert_eq!(kept(&d.state), state, "a host process was started");
            assert!(!scratch.exists(), "{:?}", kept(&scratch));
        });
    }

    /// `sluice release`'s main path against the real `sluice host`
    /// (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process`):
    /// with `sluice host` serving, in a worktree sluice holds nothing for,
    /// under a policy that names no release command, it says `nothing to
    /// release`, exits 0, and makes nothing, no record, lock or folder under
    /// the repository's `sluice/`, and starts no other host process. Once the
    /// policy names a release command, a list, and a run of the checks holds
    /// the worktree's place, the command runs as a worker of `sluice host`, and
    /// the client runs no git but the branch protection's upkeep. The script's
    /// parent is read after the release ended: only a parent that still runs,
    /// `sluice host`, has a parent to read.
    ///
    /// The worktree's path, written as one file name, is longer than any file
    /// name may be: its checks run and are recorded, it is listed by its whole
    /// path, every file name sluice keeps for it fits the file system, and its
    /// release finds it by its record.
    #[test]
    fn a_worktrees_release_runs_in_sluice_host() {
        crate::support::in_kit(|kit| {
            let marks = support::folder(&kit, "e2e-release-marks");
            let parent = marks.join("parent");
            let script = marks.join("release.sh");
            std::fs::write(&script, format!("echo $PPID > '{}'\n", parent.display())).unwrap();
            let policy = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
                          [branches.main]\ntimeout = \"1m\"\n";
            let d = OnDisk::new(&kit, "e2e-release", policy);
            let w = d
                .sessions
                .join(["a-rather-long-directory-name"; 10].join("/"));
            d.repo.git(&[
                "worktree",
                "add",
                "-q",
                "-b",
                "unit/long",
                w.to_str().unwrap(),
                "main",
            ]);
            std::fs::write(w.join("a.txt"), "a").unwrap();
            d.repo.git(&["-C", w.to_str().unwrap(), "add", "-A"]);
            d.repo
                .git(&["-C", w.to_str().unwrap(), "commit", "-q", "-m", "a"]);
            let canon = std::fs::canonicalize(&w).unwrap();
            assert!(canon.as_os_str().len() > 255, "{}", canon.display());
            // What `sluice status` lists of the worktree, by its whole path.
            let listed = || {
                let _held = d.client(d.repo.dir()).reach().expect("the host process");
                let mut c = d.command(&w);
                c.args(["status", "--json"]);
                let out = d.output(c);
                assert!(out.status.success(), "{}", text(&out));
                let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
                let all = doc["worktrees"].as_array().cloned().unwrap_or_default();
                let ours: Vec<serde_json::Value> = all
                    .into_iter()
                    .filter(|t| t["worktree"] == canon.to_str().unwrap())
                    .collect();
                ours
            };

            let sluice = d.repo.dir().join(".git/sluice");
            // `sluice host` first: a worktree's release asks only one that
            // answers.
            let serving = d.client(&w).reach().expect("the host process starts");
            let host = super::workers::host_pid(&d.state);
            let before = kept(&sluice);
            let mut c = d.command(&w);
            c.arg("release");
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert_eq!(String::from_utf8_lossy(&out.stdout), "nothing to release\n");
            assert_eq!(kept(&sluice), before);
            assert_eq!(
                super::workers::host_pid(&d.state),
                host,
                "another host process started"
            );
            drop(serving);

            d.repo.write(
                ".config/sluice.toml",
                &policy.replace(
                    "[tests]\n",
                    &format!("[tests]\nrelease = [\"sh\", \"{}\"]\n", script.display()),
                ),
            );
            d.repo.git(&["commit", "-q", "-am", "a release command"]);
            let mut c = d.command(&w);
            c.args(["exec", "main"]);
            let out = d.output(c);
            assert!(out.status.success(), "{}", text(&out));
            let worktrees = listed();
            assert_eq!(worktrees.len(), 1, "{worktrees:?}");
            assert_eq!(worktrees[0]["removed"], false);
            assert_eq!(worktrees[0]["last_result"]["outcome"], "pass");
            let mut names = kept(&sluice);
            names.extend(kept(&d.state));
            let names: Vec<String> = names
                .iter()
                .flat_map(|p| p.split('/').map(String::from).collect::<Vec<_>>())
                .collect();
            assert!(names.iter().any(|n| n.contains("%~")), "{names:?}");
            assert!(names.iter().all(|n| n.len() <= 255), "{names:?}");
            // `sluice host`, held with the test's own PATH, its tools on it.
            let held = d.client(&w).reach().expect("the host process starts");
            let mut c = d.command(&w);
            c.arg("release").env("PATH", "/usr/bin:/bin");
            d.git.on(&mut c);
            let (said, errors) = (marks.join("stdout"), marks.join("stderr"));
            c.stdout(std::fs::File::create(&said).unwrap())
                .stderr(std::fs::File::create(&errors).unwrap());
            let mut client = support::started(&kit, "sluice", c);
            let pid = client.pid();
            let status = support::ended(&mut client);
            let said = std::fs::read_to_string(&said).unwrap();
            let errors = std::fs::read_to_string(&errors).unwrap();
            assert_eq!(status.code(), Some(0), "{said}{errors}");
            assert!(said.starts_with("released "), "{said}{errors}");
            let parent: u32 = std::fs::read_to_string(&parent)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let chain = super::workers::ancestors(parent);
            let host = super::workers::host_pid(&d.state);
            assert!(
                chain.contains(&host),
                "the release command is not under sluice host {host}: {chain:?}"
            );
            let below = &chain[..chain.iter().position(|p| *p == host).unwrap()];
            assert!(
                !below.contains(&pid),
                "the release command is under sluice release: {chain:?}"
            );
            assert_eq!(listed(), Vec::<serde_json::Value>::new());

            // The run's result is in the store, whatever became of its place.
            drop(held);
            crate::resident::stopped(&d);
            let results = crate::resident::recorded_results(&d);
            assert!(!results.is_empty(), "nothing recorded");
            assert!(
                results.iter().all(|r| r["outcome"] == "pass"),
                "{results:?}"
            );
        });
    }
}

#[cfg(feature = "tools")]
mod previews {
    use std::fs::File;
    use std::io::{BufRead, BufReader, Read};
    use std::process::Command;
    use std::time::{Duration, Instant};

    use sluice_events::v8;
    use sluice_store::drive::{Drive, Stores};
    use sluice_store::Event;

    use super::workers::{a_worker_of_sluice_host, fifo, text};
    use crate::support::{self, Engine, OnDisk};

    /// A policy of `main` whose preview's command is `command`.
    fn policy(command: &str) -> String {
        format!(
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
             [checkout]\nports = [\"web\"]\n\n\
             [branches.main]\ntimeout = \"1m\"\n\n\
             [preview]\ncommand = \"{command}\"\n"
        )
    }

    /// The binary in `d`'s repository given `args`, its container engine
    /// `engine`, never the host's.
    fn command(d: &OnDisk, engine: &Engine, args: &[&str]) -> Command {
        let mut c = d.command(d.repo.dir());
        c.env("SLUICE_ROUND_SLEEP", "record")
            .env(
                sluice::profiles::checks::ENGINE_SOCKETS_VAR,
                engine.socket(),
            )
            .args(args);
        c
    }

    /// `sluice preview`'s main path against the real `sluice host`: the
    /// preview's command is given the host's caches as any run is, runs as
    /// a worker of `sluice host`, and stays after the client that asked for
    /// it ended, until `sluice release` ends it and ends its containers at
    /// the engine sluice was given. The command says its pid on a pipe it
    /// holds open, so the test waits on the pipe for the command's start
    /// and for its end.
    #[test]
    fn a_previews_command_runs_in_sluice_host_until_its_release() {
        crate::support::in_kit(|kit| {
            let marks = support::folder(&kit, "e2e-preview-marks");
            let (env, alive) = (marks.join("env"), marks.join("alive"));
            fifo(&alive);
            let d = OnDisk::new(
                &kit,
                "e2e-preview",
                &policy(&format!(
                    "env > '{}'; exec 3> '{}'; echo $$ >&3; exec tail -f /dev/null",
                    env.display(),
                    alive.display()
                )),
            );
            std::fs::create_dir_all(d.config.join("sluice")).unwrap();
            std::fs::write(
                d.config.join("sluice/config.toml"),
                format!(
                    "[[caches]]\ndir = {:?}\nenv = {{ SCCACHE_DIR = \"/caches/sccache\" }}\n",
                    d.config.join("cache").display().to_string()
                ),
            )
            .unwrap();
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);

            let rev = d.repo.rev("main");
            let (said, errors) = (marks.join("stdout"), marks.join("stderr"));
            let mut c = command(&d, &engine, &["preview", "main", &rev, "--json"]);
            c.stdout(File::create(&said).unwrap())
                .stderr(File::create(&errors).unwrap());
            let mut client = support::started(&kit, "sluice", c);
            let pid = client.pid();
            let status = support::ended(&mut client);
            let said = std::fs::read_to_string(&said).unwrap();
            let errors = std::fs::read_to_string(&errors).unwrap();
            assert!(status.success(), "{said}{errors}");
            let doc: serde_json::Value =
                serde_json::from_str(&said).unwrap_or_else(|_| panic!("{said}{errors}"));
            let name = doc["name"].as_str().unwrap().to_string();

            // Its client has ended; the command says its pid only now.
            let mut alive = BufReader::new(File::open(&alive).unwrap());
            let mut line = String::new();
            alive.read_line(&mut line).unwrap();
            let command_pid: u32 = line.trim().parse().unwrap();
            a_worker_of_sluice_host(command_pid, &d.state, pid);
            let seen = std::fs::read_to_string(&env).unwrap();
            assert!(
                seen.lines().any(|l| l == "SCCACHE_DIR=/caches/sccache"),
                "{seen}"
            );

            let out = d.output(command(&d, &engine, &["release", &name]));
            assert!(out.status.success(), "{}", text(&out));
            // The pipe ends once the command, its one writer, has ended.
            let mut rest = String::new();
            alive.read_to_string(&mut rest).unwrap();
            assert_eq!(engine.listings(), 1, "its release asked its own engine");
        });
    }

    /// `sluice previews`' main path against the real `sluice host`: with a
    /// preview of `main` up, `sluice previews --json` prints it as `sluice
    /// host` answers it, which its log does not name, as a read that is
    /// answered well, and exits 0.
    #[test]
    fn the_previews_are_answered_by_sluice_host() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-previews", &policy("true"));
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            let rev = d.repo.rev("main");
            let out = d.output(command(
                &d,
                &engine,
                &["preview", "main", &rev, "--wait", "--json"],
            ));
            let doc: serde_json::Value =
                serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
            assert_eq!(doc["state"], "up", "{doc}");
            let name = doc["name"].as_str().unwrap().to_string();

            let out = d.output(command(&d, &engine, &["previews", "--json"]));
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let listed: serde_json::Value =
                serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
            assert_eq!(listed[0]["name"], name.as_str(), "{listed}");
            let log = std::fs::read_to_string(d.state.join("sluice/host/log")).unwrap_or_default();
            assert!(log.contains(" started, pid "), "{log}");
            assert!(!log.contains("\"ask\":\"previews\""), "{log}");
            let out = d.output(command(&d, &engine, &["release", &name]));
            assert!(out.status.success(), "{}", text(&out));
        });
    }

    /// A preview's life reaches its drive's store through the real `sluice
    /// host` (`sluices-store-records-a-preview-by-its-start-its-up-and-its-end`,
    /// `a-previews-drive-is-the-one-its-caller-names`): a preview of `main`
    /// that names the drive `d1`, waited for and then released, puts its
    /// start, its being ready and its end, `stopped`, in that order, in
    /// `host/stores/sluice_d1/`, and none of them in
    /// `host/stores/sluice_local/`.
    #[test]
    fn a_previews_life_reaches_its_drives_store() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-preview-store", &policy("true"));
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            let rev = d.repo.rev("main");
            let out = d.output(command(
                &d,
                &engine,
                &["preview", "main", &rev, "--drive", "d1", "--wait", "--json"],
            ));
            let doc: serde_json::Value =
                serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
            assert_eq!(doc["state"], "up", "{doc}");
            let name = doc["name"].as_str().unwrap().to_string();
            let out = d.output(command(&d, &engine, &["release", &name]));
            assert!(out.status.success(), "{}", text(&out));
            crate::resident::stopped(&d);

            let events = crate::resident::drive_store_events(&d, "d1");
            let names: Vec<&str> = events.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(
                names,
                ["v8.PreviewStarted", "v8.PreviewReady", "v8.PreviewEnded"],
                "{events:?}"
            );
            assert_eq!(events[0].1["revision"], rev.as_str(), "{events:?}");
            assert_eq!(events[2].1["reason"], "stopped", "{events:?}");
            let host = sluice::profiles::checks::hostname();
            for (name, args) in &events {
                assert_eq!(args["host"], host.as_str(), "{name}");
            }
            let local = d.state.join("sluice/host/stores/sluice_local");
            if local.join("eventlog.db").is_file() {
                let previews: Vec<String> = crate::resident::drive_store_events(&d, "local")
                    .into_iter()
                    .map(|(name, _)| name)
                    .filter(|name| name.starts_with("v8.Preview"))
                    .collect();
                assert!(previews.is_empty(), "{previews:?}");
            }
        });
    }

    // The cloud's asks of a preview, through the real `sluice host`
    // (`sluice-host-takes-a-previews-ask-from-its-drives-store`): each test
    // attaches the host to the drive `d1` at an origin that refuses every
    // connection, so its store never syncs, and writes the cloud's events
    // to `host/stores/sluice_d1/` itself, as the drive's sync would bring
    // them.

    /// The host's id its `host.toml` gives.
    const HOST: &str = "hst-21fe31dfa154a261626bf854046fd227";
    /// The ask's preview id.
    const ASKED: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
    /// The ids of the events of the ask and of its stop.
    const REQUEST: &str = "0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91";
    const STOP: &str = "0190b1c2-0068-7c3e-9e21-4f0d6b7c8a91";

    /// Writes the account `acct-1`'s `host.toml` in `d`'s config,
    /// attaching the host to `d1` at an origin that refuses every
    /// connection, the file registering no repository to it.
    fn attach(d: &OnDisk) {
        registers(d, "[]");
    }

    /// [`attach`], the file registering `repositories`, a list in TOML, to
    /// `d1`. It is written whole beside its place, then moved there.
    fn registers(d: &OnDisk, repositories: &str) {
        let path = d.config.join("flume/accounts/acct-1/host.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let written = d.config.join("host.toml.written");
        let _ = std::fs::remove_file(&written);
        weir_attach::write_attachment(
            &written,
            &weir_attach::Attachment {
                host_id: HOST.into(),
                account_id: "acct-1".into(),
                cloud_origin: weir_attach::Origin::of_address("http://127.0.0.1:9").unwrap(),
                drives: vec![weir_attach::Drive {
                    id: "d1".into(),
                    name: None,
                    stores: vec![sluice_store::drive::STORE.into()],
                }],
                tools: Default::default(),
            },
        )
        .unwrap();
        let mut text = std::fs::read_to_string(&written).unwrap();
        text.push_str(&format!(
            "\n[registered_repositories]\nd1 = {repositories}\n"
        ));
        std::fs::write(&written, text).unwrap();
        std::fs::rename(&written, &path).unwrap();
    }

    /// Commits `events` to `d`'s store of `d1`, which no host process
    /// holds.
    fn commit(d: &OnDisk, events: Vec<Event>) {
        let stores = Stores::new(
            &d.state.join("sluice/host"),
            d.kit().tasks(),
            sluice_store::drive::SPOKEN,
            sluice::store_build(),
        );
        stores.commit(&Drive::named("d1"), events).unwrap();
        tokio::runtime::Handle::current().block_on(stores.shut());
    }

    /// The repository as sluice names it.
    fn named(d: &OnDisk) -> String {
        sluice::profiles::local_refs::LocalRefs::open(d.repo.dir())
            .unwrap()
            .repository_name()
            .unwrap()
    }

    /// A lease's end two hours on.
    fn lease() -> String {
        (chrono::Utc::now() + chrono::TimeDelta::hours(2))
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    }

    /// The cloud's ask of a preview of `main` at `revision` naming this
    /// host, its lease ending at `lease`.
    fn asked(d: &OnDisk, revision: &str, lease: &str) -> Event {
        Event::PreviewRequested(v8::PreviewRequested {
            at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            branch: "main".into(),
            branch_has_remote: false,
            cause: Some("the cloud's request".into()),
            event_id: REQUEST.into(),
            expires_at: lease.into(),
            host: None,
            preview_id: ASKED.into(),
            repository: named(d),
            requested_by_member_id: "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f".into(),
            requested_host_id: HOST.into(),
            revision: revision.into(),
        })
    }

    /// The cloud's stop of the ask.
    fn stop(d: &OnDisk) -> Event {
        Event::PreviewStopRequested(v8::PreviewStopRequested {
            at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            branch: "main".into(),
            branch_has_remote: false,
            cause: Some("the cloud's request".into()),
            event_id: STOP.into(),
            host: None,
            preview_id: ASKED.into(),
            repository: named(d),
            requested_by_member_id: "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f".into(),
        })
    }

    /// The binary in `d`'s repository given `args`, its engine
    /// `engine`, its host process taking passes of its own.
    fn hosted(d: &OnDisk, engine: &Engine, args: &[&str]) -> Command {
        let mut c = d.command(d.repo.dir());
        c.env(
            sluice::profiles::checks::ENGINE_SOCKETS_VAR,
            engine.socket(),
        )
        .args(args);
        c
    }

    /// The previews `sluice previews --json` lists.
    fn listed(d: &OnDisk, engine: &Engine) -> Vec<serde_json::Value> {
        let out = d.output(hosted(d, engine, &["previews", "--json"]));
        assert!(out.status.success(), "{}", text(&out));
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)))
    }

    /// The previews listed once `fact` holds of them, within a minute and
    /// a half: a host whose file events do not reach it reads its accounts
    /// folder again at the minute's backstop.
    fn until(
        d: &OnDisk,
        engine: &Engine,
        fact: impl Fn(&[serde_json::Value]) -> bool,
    ) -> Vec<serde_json::Value> {
        let by = Instant::now() + Duration::from_secs(90);
        loop {
            let previews = listed(d, engine);
            if fact(&previews) {
                return previews;
            }
            assert!(Instant::now() < by, "{previews:?}\n{}", log(d));
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn log(d: &OnDisk) -> String {
        std::fs::read_to_string(d.state.join("sluice/host/log")).unwrap_or_default()
    }

    /// The repository noted in the host's index by a session's command,
    /// the host then stopped, so the next host process finds it as it
    /// starts.
    fn noted(d: &OnDisk, engine: &Engine) {
        let out = d.output(hosted(d, engine, &["exec", "main", "--", "true"]));
        assert!(out.status.success(), "{}", text(&out));
        crate::resident::stopped(d);
    }

    fn of<'a>(previews: &'a [serde_json::Value], rev: &str) -> Option<&'a serde_json::Value> {
        previews.iter().find(|p| p["revision"] == rev)
    }

    fn names(events: &[(String, serde_json::Value)]) -> Vec<&str> {
        events.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// An ask in an attached drive's store, committed while no host
    /// process runs, is taken when the host starts: its preview is
    /// listed with its lease, and comes up; the store holds its start
    /// and its up under the ask's id.
    #[test]
    fn an_ask_in_the_drives_store_starts_its_preview() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-ask", &policy("true"));
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            attach(&d);
            noted(&d, &engine);
            let (rev, lease) = (d.repo.rev("main"), lease());
            commit(&d, vec![asked(&d, &rev, &lease)]);

            let previews = until(&d, &engine, |p| {
                of(p, &rev).is_some_and(|p| p["state"] == "up")
            });
            assert_eq!(of(&previews, &rev).unwrap()["lease"], lease.as_str());
            crate::resident::stopped(&d);
            let events = crate::resident::drive_store_events(&d, "d1");
            assert_eq!(
                names(&events),
                [
                    "v8.PreviewRequested",
                    "v8.PreviewStarted",
                    "v8.PreviewReady"
                ],
                "{events:?}"
            );
            assert_eq!(events[1].1["preview_id"], ASKED);
            assert_eq!(events[1].1["revision"], rev.as_str());
            assert_eq!(events[2].1["preview_id"], ASKED);
        });
    }

    /// A stop committed between two runs of the host ends the ask's
    /// preview, `stopped`.
    #[test]
    fn a_stop_in_the_drives_store_ends_its_preview() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-ask-stop", &policy("true"));
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            attach(&d);
            noted(&d, &engine);
            let rev = d.repo.rev("main");
            commit(&d, vec![asked(&d, &rev, &lease())]);
            until(&d, &engine, |p| {
                of(p, &rev).is_some_and(|p| p["state"] == "up")
            });
            crate::resident::stopped(&d);

            commit(&d, vec![stop(&d)]);
            until(&d, &engine, |p| of(p, &rev).is_none());
            crate::resident::stopped(&d);
            let events = crate::resident::drive_store_events(&d, "d1");
            assert_eq!(
                names(&events),
                [
                    "v8.PreviewRequested",
                    "v8.PreviewStarted",
                    "v8.PreviewReady",
                    "v8.PreviewStopRequested",
                    "v8.PreviewEnded"
                ],
                "{events:?}"
            );
            assert_eq!(events[4].1["reason"], "stopped");
            assert_eq!(events[4].1["cause"], STOP);
            assert_eq!(events[4].1["preview_id"], ASKED);
        });
    }

    /// A preview the cloud asked for in a repository that only the host's
    /// drive registers is up as the drive registers the repository no more
    /// (`one-sluice-serves-every-repository-on-a-host@c122dfd48228`): the
    /// daemon neither declines its ask nor lets it go. At its lease's end,
    /// or at a stop that reaches a daemon started after the repository left,
    /// the daemon releases it, and the store holds its end, `expired` or `stopped`. No
    /// command ran in the repository, so the index never lists it.
    fn ends_after_its_drive(name: &str, lease: chrono::TimeDelta, stopped: bool) {
        let name = name.to_string();
        crate::support::in_kit(move |kit| {
            let d = OnDisk::new(&kit, &name, &policy("true"));
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            let root = support::folder(&kit, "clones");
            let clone = root.join("acme/atlas/atlas.git");
            support::Repo::bare_clone_of(&kit, &d.repo.dir().join(".git"), &clone);
            let rev = d.repo.rev("main");
            let heads = clone.join("refs/heads");
            std::fs::create_dir_all(&heads).unwrap();
            std::fs::write(heads.join("main"), format!("{rev}\n")).unwrap();
            std::fs::create_dir_all(d.config.join("sluice")).unwrap();
            std::fs::write(
                d.config.join("sluice/config.toml"),
                format!("[clones]\nroot = {:?}\n", root.display().to_string()),
            )
            .unwrap();
            registers(&d, "[\"acme/atlas\"]");
            let ends =
                (chrono::Utc::now() + lease).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
            let atlas = |event: Event| match event {
                Event::PreviewRequested(mut ask) => {
                    ask.repository = "atlas".into();
                    Event::PreviewRequested(ask)
                }
                Event::PreviewStopRequested(mut stop) => {
                    stop.repository = "atlas".into();
                    Event::PreviewStopRequested(stop)
                }
                event => event,
            };
            commit(&d, vec![atlas(asked(&d, &rev, &ends))]);

            let nowhere = support::folder(&kit, "nowhere");
            let socket = engine.socket();
            let env = [(
                sluice::profiles::checks::ENGINE_SOCKETS_VAR,
                socket.as_ref(),
            )];
            let start = || crate::resident::Resident::start_with(&d, &nowhere, "daemon", &env);
            let watched = support::Watched::new(&kit);
            let mut daemon = start();
            let record = clone.join(format!("sluice/.previews/preview%2F{}.json", &rev[..12]));
            watched.until_holds(&record, "\"up\":");
            registers(&d, "[]");
            if stopped {
                assert!(daemon.stop().success());
                commit(&d, vec![atlas(stop(&d))]);
                daemon = start();
            }
            watched.until(&record, false);
            assert!(daemon.stop().success());

            let events = crate::resident::drive_store_events(&d, "d1");
            let mut expected = vec![
                "v8.PreviewRequested",
                "v8.PreviewStarted",
                "v8.PreviewReady",
            ];
            expected.extend(stopped.then_some("v8.PreviewStopRequested"));
            expected.push("v8.PreviewEnded");
            assert_eq!(names(&events), expected, "{events:?}\n{}", log(&d));
            let ended = &events.last().unwrap().1;
            let (reason, cause) = match stopped {
                true => ("stopped", STOP),
                false => ("expired", REQUEST),
            };
            assert_eq!(ended["reason"], reason);
            assert_eq!(ended["cause"], cause);
            assert_eq!(ended["preview_id"], ASKED);
            assert!(!d.state.join("sluice/host/repositories").exists());
        });
    }

    /// At its lease's end, in the daemon that made it.
    #[test]
    fn an_asked_preview_ends_at_its_lease_though_its_repository_left_the_drive() {
        ends_after_its_drive("e2e-left-lease", chrono::TimeDelta::seconds(60), false);
    }

    /// At its stop, in a daemon started after the repository left.
    #[test]
    fn an_asked_preview_ends_at_its_stop_though_its_repository_left_the_drive() {
        ends_after_its_drive("e2e-left-stop", chrono::TimeDelta::hours(2), true);
    }

    /// An ask of a revision `main` has not landed is declined once, its
    /// words saying so, and nothing is made.
    #[test]
    fn an_ask_of_an_unlanded_revision_is_declined() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-ask-unlanded", &policy("true"));
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            attach(&d);
            noted(&d, &engine);
            let unlanded =
                d.repo
                    .git(&["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "unlanded"]);
            commit(&d, vec![asked(&d, &unlanded, &lease())]);

            listed(&d, &engine);
            let by = Instant::now() + Duration::from_secs(60);
            while !log(&d).contains(&format!("declined the preview asked as {ASKED}")) {
                assert!(Instant::now() < by, "{}", log(&d));
                std::thread::sleep(Duration::from_millis(250));
            }
            assert!(listed(&d, &engine).is_empty());
            crate::resident::stopped(&d);
            let events = crate::resident::drive_store_events(&d, "d1");
            assert_eq!(
                names(&events),
                ["v8.PreviewRequested", "v8.PreviewDeclined"],
                "{events:?}"
            );
            let words = events[1].1["error_message"].as_str().unwrap();
            assert!(words.contains("main has not landed"), "{words}");
        });
    }

    /// An ask that reaches a host whose bound is full waits, its preview
    /// listed `waiting` with no start; the host stopped and started
    /// again takes up the same preview, which starts once.
    #[test]
    fn an_ask_waits_for_room_and_starts_once() {
        crate::support::in_kit(|kit| {
            // The previews' command outlasts the minute the host's backstop
            // may take to read its accounts folder.
            let d = OnDisk::new(
                &kit,
                "e2e-ask-room",
                &format!("{}timeout = \"10m\"\n", policy("exec sleep 600")),
            );
            std::fs::create_dir_all(d.config.join("sluice")).unwrap();
            std::fs::write(d.config.join("sluice/config.toml"), "[runs]\nmax = 1\n").unwrap();
            let engine_dir = support::folder(&kit, "e");
            let engine = support::containers_engine(&engine_dir);
            let held = d.repo.rev("main");
            d.repo.write("lib.txt", "2");
            d.repo.git(&["add", "-A"]);
            d.repo.git(&["commit", "-q", "-m", "a second landing"]);
            let rev = d.repo.rev("main");

            // A caller's preview of the first landing holds the bound.
            let out = d.output(hosted(&d, &engine, &["preview", "main", &held, "--json"]));
            assert!(out.status.success(), "{}", text(&out));
            // The ask, then the host attached while it runs.
            commit(&d, vec![asked(&d, &rev, &lease())]);
            attach(&d);
            let previews = until(&d, &engine, |p| of(p, &rev).is_some());
            assert_eq!(of(&previews, &rev).unwrap()["state"], "waiting");

            crate::resident::stopped(&d);
            let events = crate::resident::drive_store_events(&d, "d1");
            assert_eq!(names(&events), ["v8.PreviewRequested"], "{events:?}");
            until(&d, &engine, |p| {
                of(p, &rev).is_some_and(|p| p["state"] == "starting" || p["state"] == "up")
            });
            crate::resident::stopped(&d);
            let events = crate::resident::drive_store_events(&d, "d1");
            let started: Vec<&serde_json::Value> = events
                .iter()
                .filter(|(name, _)| name == "v8.PreviewStarted")
                .map(|(_, args)| args)
                .collect();
            assert_eq!(started.len(), 1, "{events:?}");
            assert_eq!(started[0]["preview_id"], ASKED);
        });
    }
}

#[cfg(feature = "tools")]
mod equip {
    use std::fs::File;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};

    use weir_resident::kit::Kit;

    use crate::support::{self, OnDisk};

    /// What every working copy a command runs in is equipped by, in order.
    const EQUIPPED: [&str; 4] = [
        "toolchain",
        "proto install --config-mode upwards",
        "moon --version",
        "moon setup",
    ];

    fn lines(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// `body` written to `path` as a shell script that may be run.
    fn script(path: &Path, body: String) {
        std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A stand-in in `tools` that logs its name and any arguments to
    /// `tools/log` and the folder it ran in to `tools/where`, then runs
    /// `then`.
    fn logs(tools: &Path, name: &str, then: &str) -> String {
        format!(
            "echo \"{name}${{*:+ $*}}\" >> '{log}'\npwd -P >> '{at}'\n{then}",
            log = tools.join("log").display(),
            at = tools.join("where").display(),
        )
    }

    /// Stand-ins for the toolchain, proto and moon in `tools`, each one
    /// logging as [`logs`] says: the toolchain, outside the repository,
    /// puts `tools/bin` on the path, and the stand-in `moon` is there only
    /// once the stand-in `proto install` has written it. Its `bin`.
    fn stand_ins(tools: &Path) -> PathBuf {
        let bin = tools.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        script(
            &tools.join("moon.in"),
            logs(
                tools,
                "moon",
                "if [ \"$1\" = --version ]; then echo 'moon 2.6.1'; fi\n",
            ),
        );
        script(
            &bin.join("proto"),
            logs(
                tools,
                "proto",
                &format!(
                    "if [ \"$1\" = install ]; then cp '{tools}/moon.in' '{bin}/moon'; fi\n",
                    tools = tools.display(),
                    bin = bin.display(),
                ),
            ),
        );
        script(
            &tools.join("toolchain"),
            logs(
                tools,
                "toolchain",
                &format!("echo 'export PATH=\"{}:$PATH\"'\n", bin.display()),
            ),
        );
        bin
    }

    /// The repository `name`, its policy the moon runner with the
    /// toolchain in `tools` and `executor`, its `main` pinning moon and
    /// holding `files`; and a session's worktree of it, resolved.
    fn pinned(
        kit: &Kit,
        name: &str,
        tools: &Path,
        executor: &str,
        files: &[(&str, &str)],
    ) -> (OnDisk, PathBuf) {
        let d = OnDisk::new(
            kit,
            name,
            &format!(
                "[tests]\nrunner = \"moon\"\ntoolchain = [\"/bin/sh\", \"{}\"]\n\n\
                 [branches.main]\ntimeout = \"1m\"\n{executor}",
                tools.join("toolchain").display()
            ),
        );
        d.repo.write(".prototools", "moon = \"2.6.1\"\n");
        for (path, text) in files {
            d.repo.write(path, text);
        }
        d.repo.git(&["add", "-A"]);
        d.repo.git(&["commit", "-q", "-m", "pins"]);
        let w = std::fs::canonicalize(d.session("a")).unwrap();
        (d, w)
    }

    /// `sluice equip main` run in `from`, a folder of the worktree `w`,
    /// with no tools on its own PATH but the system's and a current bash,
    /// which sources the toolchain, against `sluice host` held with the
    /// test's own PATH: its exit, what it printed and what it said on its
    /// errors, kept in `tools`.
    fn equip_main(
        kit: &Kit,
        d: &OnDisk,
        w: &Path,
        from: &Path,
        tools: &Path,
    ) -> (Option<i32>, String, String) {
        let _held = d.client(w).reach().expect("the host process starts");
        let bash = tools.join("current");
        current_bash(&bash);
        let mut c = d.command(from);
        c.args(["equip", "main"])
            .env("PATH", format!("{}:/usr/bin:/bin", bash.display()));
        d.git.on(&mut c);
        let (said, errors) = (tools.join("stdout"), tools.join("stderr"));
        c.stdout(File::create(&said).unwrap())
            .stderr(File::create(&errors).unwrap());
        let mut client = support::started(kit, "sluice", c);
        let status = support::ended(&mut client);
        (
            status.code(),
            std::fs::read_to_string(&said).unwrap(),
            std::fs::read_to_string(&errors).unwrap(),
        )
    }

    /// `sluice equip`'s main path against the real `sluice host`, with no
    /// tools of its own
    /// (`every-working-copy-is-equipped-by-one-sequence`): run in a
    /// folder below the top of a worktree sluice never ran in, whose pins
    /// nothing has installed, with no toolchain and no task runner on its
    /// own PATH, `sluice equip main` equips the top, says so first, runs
    /// the check profile's one sequence there in order, each step
    /// passing, exits 0, and runs no git but the branch protection's
    /// upkeep. Stand-ins for proto and moon log each call; the policy's
    /// toolchain, outside the repository, puts them on the path, and the
    /// stand-in `moon` is there only once the stand-in `proto install`
    /// has written it.
    #[test]
    fn sluice_equip_equips_a_worktree_in_sluice_host() {
        crate::support::in_kit(|kit| {
            let tools = support::folder(&kit, "e2e-equip-tools");
            stand_ins(&tools);
            let (d, w) = pinned(&kit, "e2e-equip", &tools, "", &[]);
            let below = w.join("app/src");
            std::fs::create_dir_all(&below).unwrap();
            let (code, said, errors) = equip_main(&kit, &d, &w, &below, &tools);
            assert_eq!(code, Some(0), "{said}{errors}");
            let rev = d.repo.rev("main");
            assert_eq!(
                said.lines().next().unwrap(),
                format!("equipping {} for main at {}", w.display(), &rev[..7]),
                "{said}"
            );
            for step in ["toolchain", "proto install", "moon --version", "moon setup"] {
                assert!(said.contains(&format!("\n{step}: passed\n")), "{said}");
            }
            assert_eq!(lines(&tools.join("log")), EQUIPPED);
            let top = w.display().to_string();
            let at = lines(&tools.join("where"));
            assert!(at.iter().all(|d| *d == top), "{at:?}");
        });
    }

    /// Where the policy it reads holds the branch's runs from the network
    /// and the worktree's top holds `Cargo.lock` beside `Cargo.toml`,
    /// `sluice equip` ends the sequence with `cargo fetch`, which sluice
    /// host runs at the worktree's top, from the caches alone first
    /// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`). A
    /// stand-in `cargo` on the toolchain's path logs its call and exits 0.
    #[test]
    fn sluice_equip_fetches_where_its_policy_holds_runs() {
        crate::support::in_kit(|kit| {
            let tools = support::folder(&kit, "e2e-equip-fetch-tools");
            let bin = stand_ins(&tools);
            script(&bin.join("cargo"), logs(&tools, "cargo", ""));
            let (d, w) = pinned(
                &kit,
                "e2e-equip-fetch",
                &tools,
                "\n[executor]\nnetwork = \"localhost\"\n",
                &[
                    ("Cargo.toml", "[package]\nname = \"app\"\n"),
                    ("Cargo.lock", "version = 4\n"),
                ],
            );
            let (code, said, errors) = equip_main(&kit, &d, &w, &w, &tools);
            assert_eq!(code, Some(0), "{said}{errors}");
            assert!(
                said.contains("\nmoon setup: passed\ncargo fetch: passed\n"),
                "{said}"
            );
            let mut want = EQUIPPED.to_vec();
            want.push("cargo fetch --locked --offline");
            assert_eq!(lines(&tools.join("log")), want);
            let top = w.display().to_string();
            let at = lines(&tools.join("where"));
            assert!(at.iter().all(|d| *d == top), "{at:?}");
        });
    }

    /// The first `bash` on the test's own PATH, the development shell's
    /// bash 5, linked as `folder/bash` alone.
    fn current_bash(folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        let path = std::env::var_os("PATH").unwrap();
        let bash = std::env::split_paths(&path)
            .map(|d| d.join("bash"))
            .find(|b| b.is_file())
            .expect("a bash on the test's PATH");
        std::os::unix::fs::symlink(bash, folder.join("bash")).unwrap();
    }

    /// A toolchain is sourced by a bash that sluice names on the run's
    /// PATH, the first of version 4 or later, never the first `bash` there
    /// (`tools-at-their-pinned-versions@274efe1244ff`): with a bash 3.2
    /// first on the caller's PATH, as macOS's `/bin/bash` is where the
    /// system's folders come before Nix's, and a current bash after it,
    /// `sluice exec main -- moon --version` in a worktree whose toolchain
    /// prints bash 4's `;&` before it puts moon on the path equips the
    /// worktree, runs the command and exits 0.
    #[test]
    fn a_toolchain_is_sourced_by_the_first_current_bash_on_the_runs_path() {
        crate::support::in_kit(|kit| {
            let tools = support::folder(&kit, "e2e-old-bash-tools");
            let bin = tools.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            script(
                &bin.join("moon"),
                "if [ \"$1\" = --version ]; then echo 'moon 2.6.1'; fi\n".into(),
            );
            script(
                &tools.join("toolchain"),
                format!(
                    "echo 'case x in x) true ;& y) true ;; esac'\n\
                     echo 'export PATH=\"{}:$PATH\"'\n",
                    bin.display()
                ),
            );
            support::old_bash(&tools.join("old"));
            current_bash(&tools.join("current"));
            let d = OnDisk::new(
                &kit,
                "e2e-old-bash",
                &format!(
                    "[tests]\nrunner = \"moon\"\ntoolchain = [\"/bin/sh\", \"{}\"]\n\n\
                     [branches.main]\ntimeout = \"1m\"\n",
                    tools.join("toolchain").display()
                ),
            );
            let w = std::fs::canonicalize(d.session("a")).unwrap();
            let _held = d.client(&w).reach().expect("the host process starts");
            let mut c = d.command(&w);
            c.args(["exec", "main", "--", "moon", "--version"]).env(
                "PATH",
                format!(
                    "{}:{}:/usr/bin:/bin",
                    tools.join("old").display(),
                    tools.join("current").display()
                ),
            );
            d.git.on(&mut c);
            let (said, errors) = (tools.join("stdout"), tools.join("stderr"));
            c.stdout(File::create(&said).unwrap())
                .stderr(File::create(&errors).unwrap());
            let mut client = support::started(&kit, "sluice", c);
            let status = support::ended(&mut client);
            let (said, errors) = (
                std::fs::read_to_string(&said).unwrap(),
                std::fs::read_to_string(&errors).unwrap(),
            );
            assert_eq!(status.code(), Some(0), "{said}{errors}");
            assert!(said.contains("moon 2.6.1"), "{said}{errors}");
        });
    }
}

#[cfg(feature = "tools")]
mod overview {
    use std::collections::BTreeSet;
    use std::fs::File;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::path::Path;

    use crate::support::{self, OnDisk};

    const MAIN: &str =
        "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n";

    /// `sluice overview`'s main path against the real `sluice host`, the
    /// watch a pane keeps, which serves the folders named on its input:
    /// `sluice overview --json --watch --stdin` reads `add` for worktrees
    /// of two repositories and prints a line for each with its `folder`; a
    /// line `forecast main <worktree>`, a forecast asked on the
    /// subscription, prints the worktree's forecast with its `folder` and
    /// `branch`; once both folders are removed and its input ends, it ends
    /// with 0. It holds one connection to `sluice host` throughout. Each
    /// line is read as it comes, with no bound on when.
    #[test]
    fn the_watch_serves_the_folders_on_its_input() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-watch", MAIN);
            let b = d.another("e2e-watch-b", MAIN);
            let head = d
                .repo
                .branch("work", "main", &[("work.txt", Some("work\n"))]);
            let work = support::folder(&kit, "e2e-watch-work");
            let at = work.join("w");
            d.repo
                .git(&["worktree", "add", "-q", at.to_str().unwrap(), "work"]);
            // A watch is a read, which starts no host process
            // (`a-read-of-sluice-changes-nothing`).
            let _daemon = d.daemon(d.repo.dir());
            let errors = work.join("stderr");
            let (given, mut input) = std::io::pipe().unwrap();
            let (output, said) = std::io::pipe().unwrap();
            let mut c = d.command(d.repo.dir());
            c.args(["overview", "--json", "--watch", "--stdin"])
                .stdin(given)
                .stdout(said)
                .stderr(File::create(&errors).unwrap());
            let mut watch = support::started(&kit, "sluice", c);
            let mut out = BufReader::new(output);
            let mut next = || -> serde_json::Value {
                let mut line = String::new();
                if out.read_line(&mut line).unwrap() == 0 {
                    panic!(
                        "the watch ended: {}",
                        std::fs::read_to_string(&errors).unwrap()
                    );
                }
                serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
            };
            let say = |input: &mut std::io::PipeWriter, line: String| {
                writeln!(input, "{line}").unwrap();
                input.flush().unwrap();
            };
            let shown = |p: &Path| p.display().to_string();

            say(&mut input, format!("add {}", shown(d.repo.dir())));
            say(&mut input, format!("add {}", shown(b.dir())));
            let mut folders = BTreeSet::new();
            while folders.len() < 2 {
                let line = next();
                assert_eq!(line["schema"], "sluice/overview@1", "{line}");
                folders.insert(line["folder"].as_str().unwrap().to_string());
            }
            assert_eq!(
                folders,
                BTreeSet::from([shown(d.repo.dir()), shown(b.dir())])
            );

            say(&mut input, format!("forecast main {}", shown(&at)));
            let line = loop {
                let line = next();
                if line.get("forecast").is_some() {
                    break line;
                }
            };
            assert_eq!(line["folder"], shown(&at), "{line}");
            assert_eq!(line["branch"], "main", "{line}");
            assert_eq!(
                line["forecast"]["conflict"],
                serde_json::Value::Null,
                "{line}"
            );
            assert_eq!(line["forecast"]["head"], head, "{line}");

            say(&mut input, format!("remove {}", shown(d.repo.dir())));
            say(&mut input, format!("remove {}", shown(b.dir())));
            drop(input);
            drop(next);
            let mut rest = String::new();
            out.read_to_string(&mut rest).unwrap();
            let status = support::ended(&mut watch);
            let errors = std::fs::read_to_string(&errors).unwrap();
            assert!(status.success(), "{status}: {errors}");
            // One connection: the host process accepted one for the watch,
            // which subscribed once.
            let log = std::fs::read_to_string(d.state.join("sluice/host/log")).unwrap_or_default();
            assert!(!log.contains("a connection:"), "{log}");
        });
    }

    /// `sluice overview --json --watch --stdin` follows a worktree named on
    /// its input: a line `worktree <folder>` prints the worktree's line,
    /// with its folder, its branch and its head, and a commit there prints
    /// the new line; once the folder is removed and its input ends, it
    /// ends, 0, having held one connection to `sluice host`.
    #[test]
    fn the_watch_follows_a_worktree_named_on_its_input() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-watch-worktree", MAIN);
            d.repo
                .branch("work", "main", &[("work.txt", Some("work\n"))]);
            let work = support::folder(&kit, "e2e-watch-worktree-work");
            let at = work.join("w");
            d.repo
                .git(&["worktree", "add", "-q", at.to_str().unwrap(), "work"]);
            // A watch is a read, which starts no host process
            // (`a-read-of-sluice-changes-nothing`).
            let _daemon = d.daemon(d.repo.dir());
            let errors = work.join("stderr");
            let (given, mut input) = std::io::pipe().unwrap();
            let (output, said) = std::io::pipe().unwrap();
            let mut c = d.command(d.repo.dir());
            c.args(["overview", "--json", "--watch", "--stdin"])
                .stdin(given)
                .stdout(said)
                .stderr(File::create(&errors).unwrap());
            let mut watch = support::started(&kit, "sluice", c);
            let mut out = BufReader::new(output);
            let mut next = || -> serde_json::Value {
                let mut line = String::new();
                if out.read_line(&mut line).unwrap() == 0 {
                    panic!(
                        "the watch ended: {}",
                        std::fs::read_to_string(&errors).unwrap()
                    );
                }
                serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
            };
            let shown = |p: &Path| p.display().to_string();

            writeln!(input, "worktree {}", shown(&at)).unwrap();
            input.flush().unwrap();
            let line = next();
            assert_eq!(line["worktree"]["folder"], shown(&at), "{line}");
            assert_eq!(line["worktree"]["branch"], "work", "{line}");
            assert_eq!(line["worktree"]["head"], d.repo.rev("work"), "{line}");

            std::fs::write(at.join("more.txt"), "more\n").unwrap();
            d.repo.git(&["-C", at.to_str().unwrap(), "add", "-A"]);
            d.repo
                .git(&["-C", at.to_str().unwrap(), "commit", "-q", "-m", "more"]);
            let head = d.repo.rev("work");
            let line = loop {
                let line = next();
                if line["worktree"]["head"] == head.as_str() {
                    break line;
                }
            };
            assert_eq!(line["worktree"]["folder"], shown(&at), "{line}");

            writeln!(input, "remove {}", shown(&at)).unwrap();
            drop(input);
            drop(next);
            let mut rest = String::new();
            out.read_to_string(&mut rest).unwrap();
            let status = support::ended(&mut watch);
            let errors = std::fs::read_to_string(&errors).unwrap();
            assert!(status.success(), "{status}: {errors}");
            let log = std::fs::read_to_string(d.state.join("sluice/host/log")).unwrap_or_default();
            assert!(!log.contains("a connection:"), "{log}");
        });
    }

    /// The daemon's own log: an overview that is answered is no line of it,
    /// one that fails the same way five times is one line with its reason
    /// and, as the daemon ends, a count, and no line holds a variable of the
    /// asker's environment.
    #[test]
    fn a_daemons_log_holds_no_line_for_a_read_that_is_answered() {
        use sluice::host_process::protocol::{Answer, Request};

        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-own-log", MAIN);
            let _daemon = d.daemon(d.repo.dir());
            let client = d.client(d.repo.dir());
            let token = "a-token-of-the-tests-own";
            let ask = |request: &Request| {
                let mut c = client.answering().unwrap().expect("the daemon answers");
                match c.ask(request).unwrap() {
                    Answer::Output(output) => output.code,
                    other => panic!("{other:?}"),
                }
            };
            let caller = || {
                [("GH_TOKEN".to_string(), token.to_string())]
                    .into_iter()
                    .collect()
            };
            let overview = |folder: &Path| Request::Overview {
                folder: folder.to_path_buf(),
                caller: caller(),
                json: true,
            };
            let nowhere = support::folder(&kit, "e2e-own-log-nowhere");
            for _ in 0..5 {
                assert_eq!(ask(&overview(d.repo.dir())), 0);
                assert_eq!(ask(&overview(&nowhere)), 3);
            }
            ask(&Request::ForgeCheck {
                folder: d.repo.dir().to_path_buf(),
                caller: caller(),
                branch: None,
                json: true,
            });
            crate::resident::stopped(&d);

            let log = std::fs::read_to_string(d.state.join("sluice/host/log")).unwrap();
            assert!(
                log.contains("sluice daemon ") && log.contains(" started, pid "),
                "{log}"
            );
            assert!(log.contains(" ends\n"), "{log}");
            let reads: Vec<&str> = log.lines().filter(|l| l.contains("overview")).collect();
            assert_eq!(reads.len(), 2, "{log}");
            assert!(
                reads.iter().all(|l| l.contains("failed, exit 3: ")),
                "{log}"
            );
            assert!(reads[1].contains("(again 4 times since "), "{log}");
            assert!(!log.contains(token) && !log.contains("\"caller\""), "{log}");
        });
    }

    /// A daemon that finds its log too big already turns it over as it
    /// starts and deletes none of it; one that is small it writes on in.
    #[test]
    fn a_log_that_is_too_big_is_turned_over_at_the_next_start() {
        use sluice::host_process::own_log::TURNS_AT;

        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-big-log", MAIN);
            let host = d.state.join("sluice/host");
            std::fs::create_dir_all(&host).unwrap();
            let mut big = File::create(host.join("log")).unwrap();
            big.write_all(b"the first line\n").unwrap();
            big.set_len(TURNS_AT + 1).unwrap();
            for starts in 1..=2 {
                let _daemon = d.daemon(d.repo.dir());
                crate::resident::stopped(&d);
                let log = std::fs::read_to_string(host.join("log")).unwrap();
                assert_eq!(log.matches(" started, pid ").count(), starts, "{log}");
                assert!(!log.contains("the first line"), "{log}");
                let mut kept = File::open(host.join("log.1")).unwrap();
                assert_eq!(kept.metadata().unwrap().len(), TURNS_AT + 1);
                let mut first = [0; 15];
                kept.read_exact(&mut first).unwrap();
                assert_eq!(&first, b"the first line\n");
                assert!(!host.join("log.2").exists());
            }
        });
    }
}

/// No host process: `sluice host --stop` where no host process runs exits 0
/// at once, and no host process runs after it.
#[test]
fn host_stop_with_no_host_exits_at_once() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let env = crate::support::host_env(&kit);
        let ended = kit
            .children()
            .await
            .output(
                crate::support::sluice_call(&env, &["host", "--stop"]),
                &weir_bounded::Halt::default(),
            )
            .await
            .unwrap();
        assert!(
            ended.status.is_some_and(|s| s.success()) && ended.stopped.is_none(),
            "{ended:?}"
        );
        let client = sluice::host_process::client::Client::new(
            std::path::Path::new(env!("CARGO_BIN_EXE_sluice")),
            env,
        )
        .unwrap();
        assert!(client.answering().unwrap().is_none(), "a host process runs");
    });
}

/// Each file named `name` in `folder`, at any depth.
#[cfg(feature = "tools")]
fn files_named(folder: &std::path::Path, name: &str) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            match path.is_dir() {
                true => files_named(&path, name),
                false if entry.file_name() == name => vec![path],
                false => Vec::new(),
            }
        })
        .collect()
}

/// A stop while a combination is under test: while `sluice host` runs a
/// combination's check, `sluice host --stop` exits 0 once the host process
/// has exited, and no process of the check runs. The stop comes in the
/// run's first minute, and leaves the run with no result
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
#[cfg(feature = "tools")]
#[test]
fn host_stop_waits_for_the_host_and_its_checks() {
    crate::support::in_kit(|kit| {
        use crate::resident::{alive, answering, queued_live, Held};
        let held = Held::new(&kit, "host-stop-marks");
        let d = crate::support::OnDisk::new(&kit, "host-stop", &held.policy());
        let a = d.session("a");
        queued_live(&d, &a);
        held.began();
        let host = answering(&d).expect("the host process runs");
        let check = held.check().expect("the check runs");
        let mut stop = d.command(d.repo.dir());
        stop.args(["host", "--stop"]);
        let out = d.output(stop);
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(!alive(host), "the host process {host} runs");
        assert!(!alive(check), "the check {check} runs");
        let runs = d.repo.dir().join(".git/sluice/.runs");
        assert!(
            !files_named(&runs, "request.json").is_empty(),
            "no run in {}",
            runs.display()
        );
        assert_eq!(
            files_named(&runs, "result.json"),
            Vec::<std::path::PathBuf>::new()
        );
    });
}

/// `wt-submit` in its own process, a client of `sluice host` that reads
/// worktrunk's setting from its file
/// (`clients-never-fetch-or-start-a-tool`).
#[cfg(feature = "tools")]
mod wt_submit {
    use std::path::Path;

    use super::workers::text;
    use crate::support::{self, OnDisk};

    /// A policy whose check takes three seconds, so a wait of one ends
    /// before it.
    const SLOW: &str =
        "[tests]\nrunner = \"command\"\ncommand = \"sleep 3\"\n\n[branches.main]\ntimeout = \"1m\"\n";

    /// `wt-submit` with `args` in `dir`, in the environment of `d`'s
    /// commands.
    fn wt_submit(d: &OnDisk, dir: &Path, args: &[&str]) -> std::process::Output {
        let c = d.command(dir);
        let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_wt-submit"));
        for (k, v) in c.get_envs() {
            match v {
                Some(v) => run.env(k, v),
                None => run.env_remove(k),
            };
        }
        run.current_dir(dir).args(args);
        d.output(run)
    }

    /// `wt-submit` asks `sluice host` as `sluice submit` does: a first run
    /// under a time limit shorter than the check submits and times out
    /// (exit 5); a waiting run again follows the submission until it
    /// lands, says so, exits 0, and removes the landed worktree.
    #[test]
    fn wt_submit_lands_and_removes_the_worktree() {
        support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "wt-lands", SLOW);
            let a = d.session("a");

            let out = wt_submit(&d, &a, &["main", "--timeout", "1s"]);
            assert_eq!(out.status.code(), Some(5), "{}", text(&out));
            let out = wt_submit(&d, &a, &["main"]);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert!(text(&out).contains("landed"), "{}", text(&out));
            assert!(
                !a.exists(),
                "the landed worktree is removed: {}",
                text(&out)
            );
        });
    }
}

/// The Claude Code guard's command, which asks `sluice host` through
/// `sluice guard` (`the-guards-judgment-runs-in-sluice-host`).
#[cfg(feature = "tools")]
mod guard {
    use std::path::Path;

    use super::workers::text;
    use crate::support::OnDisk;

    /// `sluice guard` with Claude Code's `PreToolUse` input for the Bash
    /// call `command` run in `dir`.
    fn guarded(d: &OnDisk, dir: &Path, command: &str) -> std::process::Output {
        let input = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": {"command": command},
            "cwd": dir,
        });
        let mut c = d.command(dir);
        c.arg("guard");
        d.repo
            .programs()
            .output_with("sluice", c, input.to_string().into_bytes())
            .expect("the command ran")
    }

    /// `sluice guard` asks `sluice host`, which reads the policy and the
    /// branch with gix: a push to `main`, which the policy protects, gets
    /// the deny document naming `sluice submit main`; a push of the
    /// session's own branch, a `gh pr merge` sluice holds no request of in
    /// a policy that takes none, and an input with no command get nothing,
    /// and each exits 0.
    #[test]
    fn sluice_guard_refuses_a_push_to_main() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(
                &kit,
                "e2e-guard",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n",
            );
            let a = d.session("a");

            let out = guarded(&d, &a, "git push origin HEAD:main");
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let doc: serde_json::Value =
                serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
            let hook = &doc["hookSpecificOutput"];
            assert_eq!(hook["hookEventName"], "PreToolUse", "{doc}");
            assert_eq!(hook["permissionDecision"], "deny", "{doc}");
            let why = hook["permissionDecisionReason"].as_str().unwrap();
            assert!(
                why.starts_with("sluice protects main: ") && why.contains("`sluice submit main`"),
                "{why}"
            );
            for command in ["git push origin unit/a", "gh pr merge 5", ""] {
                let out = guarded(&d, &a, command);
                assert_eq!(out.status.code(), Some(0), "{command}: {}", text(&out));
                assert!(out.stdout.is_empty(), "{command}: {}", text(&out));
            }
        });
    }
}

/// `sluice protect --list`, from whose `--json` the session start note
/// takes the patterns.
#[cfg(feature = "tools")]
mod protect_list {
    use super::workers::text;
    use crate::support::{self, OnDisk};

    const POLICY: &str = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
        [branches.\"feature/*\"]\nparallel = 2\n\n\
        [branches.main]\nremote = \"origin\"\n\n\
        [branches.main.pull_requests]\nreviews = 0\n";

    /// `sluice protect --list` answers, through `sluice host`, the
    /// patterns of the policy committed at the folder's head, one a line,
    /// or with `--json` as `{"protected", "pull_requests"}`: a worktree cut
    /// before a change of the policy lists the patterns it holds, and a
    /// folder of a repository with no policy lists none. It installs no
    /// hook.
    #[test]
    fn protect_lists_the_patterns_at_the_folders_head() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-protect-list", POLICY);
            d.repo.bare_origin();
            let a = d.session("a");
            // A list is a read, which starts no host process
            // (`a-read-of-sluice-changes-nothing`).
            let _daemon = d.daemon(&support::folder(&kit, "e2e-protect-list-daemon"));
            d.repo.write(
                ".config/sluice.toml",
                &format!("{POLICY}\n[branches.\"release/*\"]\n"),
            );
            d.repo.git(&["commit", "-q", "-am", "release branches"]);
            let list = |dir: &std::path::Path, args: &[&str]| {
                let mut c = d.command(dir);
                c.args(["protect", "--list"]).args(args);
                let out = d.output(c);
                assert_eq!(out.status.code(), Some(0), "{}", text(&out));
                String::from_utf8(out.stdout).unwrap()
            };
            assert_eq!(list(d.repo.dir(), &[]), "feature/*\nmain\nrelease/*\n");
            assert_eq!(list(&a, &[]), "feature/*\nmain\n");
            let doc: serde_json::Value = serde_json::from_str(&list(&a, &["--json"])).unwrap();
            assert_eq!(
                doc,
                serde_json::json!({"protected": ["feature/*", "main"], "pull_requests": ["main"]})
            );
            let plain = support::Repo::new(&kit, "e2e-protect-list-plain");
            let mut c = d.command(plain.dir());
            c.args(["protect", "--list", "--json"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(
                doc,
                serde_json::json!({"protected": [], "pull_requests": []})
            );
            assert!(!d
                .repo
                .dir()
                .join(".git/hooks/reference-transaction")
                .exists());
        });
    }
}

/// `sluice init actions`, an ask of `sluice host`
/// (`a-setup-command-runs-in-sluice-host-with-the-callers-token-and-aws-profile`).
#[cfg(feature = "tools")]
mod init_actions {
    use super::workers::text;
    use crate::support::OnDisk;

    /// `sluice init actions` is an `init` request: `sluice host` reads
    /// `refs/remotes/origin/HEAD` with gix, names the branch it points at
    /// as the ref the signer's workflow runs from, and writes the workflow
    /// and the policy in the caller's working copy, not in its own folder.
    #[test]
    fn init_actions_runs_the_signer_from_origins_head() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(
                &kit,
                "e2e-init-actions",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n",
            );
            d.repo.bare_origin();
            d.repo.git(&["branch", "trunk", "main"]);
            d.repo.git(&[
                "symbolic-ref",
                "refs/remotes/origin/HEAD",
                "refs/remotes/origin/trunk",
            ]);
            let mut c = d.command(d.repo.dir());
            c.args(["init", "actions"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let policy = std::fs::read_to_string(d.repo.dir().join(".config/sluice.toml")).unwrap();
            assert!(policy.contains("ref = \"refs/heads/trunk\""), "{policy}");
            let workflows = d.repo.dir().join(".github/workflows");
            assert!(
                std::fs::read_dir(&workflows).is_ok_and(|mut e| e.next().is_some()),
                "no workflow written: {}",
                text(&out)
            );
        });
    }
}

/// A usage that `sluice` refuses before it asks `sluice host` anything.
#[cfg(feature = "tools")]
mod clients {
    use super::workers::text;
    use crate::support::OnDisk;

    /// `sluice submit --check` with several worktrees is refused as a
    /// usage, in the words it used before, and asks `sluice host` nothing.
    #[test]
    fn submit_check_takes_one_worktree() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(
                &kit,
                "e2e-clients",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n",
            );
            let a = d.session("a");
            let b = d.session("b");
            let mut c = d.command(&a);
            c.args([
                "submit",
                "main",
                "--check",
                "--worktree",
                a.to_str().unwrap(),
                "--worktree",
                b.to_str().unwrap(),
            ]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(sluice::USAGE), "{}", text(&out));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                "sluice submit: --check takes one worktree; give --worktree once with it\n"
            );
        });
    }
}

/// A read changes nothing (`a-read-of-sluice-changes-nothing`).
#[cfg(feature = "tools")]
mod reads {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use super::workers::text;
    use crate::support::{self, OnDisk};

    const POLICY: &str =
        "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n";

    /// Each read of a person or a session, as its command line gives it.
    const READS: [&[&str]; 16] = [
        &[],
        &["status"],
        &["status", "main", "--json"],
        &["overview"],
        &["overview", "--json"],
        &["overview", "--json", "--watch"],
        &["overview", "--json", "--watch", "--stdin"],
        &["submit", "main", "--check"],
        &["submit", "main", "--status"],
        &["inbox"],
        &["outcomes", "--json"],
        &["outcomes", "--drive", "local", "--json"],
        &["protect", "--list", "--json"],
        &["forge", "check", "main"],
        &["pool", "check", "main"],
        STATUS_OF_CHECKS,
    ];

    /// A status of a named check, at the tag that [`tagged`] makes.
    const STATUS_OF_CHECKS: &[&str] = &["check", "v0.42.0", "--check", "true", "--status"];

    /// The repository's `main` tagged, so a read can name it by its tag.
    fn tagged(d: &OnDisk) {
        d.repo.git(&["tag", "v0.42.0", "main"]);
    }

    /// Every file under `dir`, walked whole, by its path relative to `dir`,
    /// with what it holds; a folder by its path alone.
    fn files(dir: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut out = BTreeMap::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in entries {
                let path = e.unwrap().path();
                let name = path.strip_prefix(dir).unwrap().display().to_string();
                if path.is_dir() {
                    out.insert(name, None);
                    todo.push(path);
                } else {
                    out.insert(name, std::fs::read(&path).ok());
                }
            }
        }
        out
    }

    /// The repository's refs as git lists them, each with its value.
    fn refs(d: &OnDisk) -> String {
        d.repo
            .git(&["for-each-ref", "--format=%(refname) %(objectname)"])
    }

    /// The repository's hooks folder, holding sluice's hook for a sluice
    /// at another path with the same folders, as an older sluice's install
    /// leaves it.
    fn hooked(d: &OnDisk) -> PathBuf {
        let hooks = d.repo.dir().join(".git/hooks");
        let env = support::env_of(&d.command(d.repo.dir()));
        let service = support::service_of(Path::new("/elsewhere/bin/sluice"), &env);
        assert!(sluice::protect::install_at(&hooks, &service).unwrap());
        hooks
    }

    /// Each read with no host (`a-read-of-sluice-changes-nothing`): with no
    /// `sluice host` running, each read in a worktree says that no sluice
    /// host runs and exits 3, a reader of JSON getting the error document.
    /// No read starts a host process: the host's state folder and the
    /// user's scratch hold what they held, the hook that names another
    /// sluice is as it was, and so are the repository's refs.
    #[test]
    fn a_read_with_no_host_starts_none_and_changes_nothing() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-reads-no-host", POLICY);
            let w = d.session("a");
            tagged(&d);
            let hooks = hooked(&d);
            let scratch = support::folder(&kit, "e2e-reads-no-host-marks").join("scratch");
            let (state, hooked, refs_before) = (files(&d.state), files(&hooks), refs(&d));
            for line in READS {
                let mut c = d.command(&w);
                c.args(line)
                    .env(sluice::profiles::places::USER_SCRATCH_VAR, &scratch);
                let out = d.output(c);
                assert_eq!(out.status.code(), Some(3), "{line:?}: {}", text(&out));
                let err = String::from_utf8_lossy(&out.stderr);
                assert!(
                    err.contains("no sluice host runs, and a read starts none"),
                    "{line:?}: {}",
                    text(&out)
                );
                assert!(err.contains("sluice daemon"), "{line:?}: {}", text(&out));
            }
            let mut c = d.command(&w);
            c.args(["status", "main", "--json"])
                .env(sluice::profiles::places::USER_SCRATCH_VAR, &scratch);
            let out = d.output(c);
            let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|e| panic!("{e}: {}", text(&out)));
            assert_eq!(doc["error"]["kind"], "internal", "{doc}");
            assert!(
                doc["error"]["message"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("no sluice host runs")),
                "{doc}"
            );
            assert_eq!(doc["error"]["next"], serde_json::json!(["sluice daemon"]));
            assert_eq!(files(&d.state), state, "a host process was started");
            assert!(!scratch.exists(), "{:?}", files(&scratch));
            assert_eq!(files(&hooks), hooked, "a read rewrote the hooks");
            assert_eq!(refs(&d), refs_before, "a read moved a ref");
        });
    }

    /// A read beside a hook of another sluice
    /// (`a-read-of-sluice-changes-nothing`): with `sluice host` running and
    /// the repository in no index of its, each read, a watch's subscription
    /// and a worktree's follow leave sluice's hook for another sluice as it
    /// was, the repository's refs as they were, and the host's index as it
    /// was: a read adds no repository to the index. A change, `sluice
    /// exec`, then puts the hook back for the host's own sluice and adds
    /// the repository to the index.
    #[test]
    fn a_read_beside_a_host_changes_nothing() {
        use sluice::host_process::protocol::{
            Added, FollowKind, SubscriptionAsk, SubscriptionLine,
        };
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-reads-host", POLICY);
            let w = d.session("a");
            tagged(&d);
            let plain = support::folder(&kit, "e2e-reads-host-plain");
            let _daemon = d.daemon(&plain);
            let hooks = hooked(&d);
            let index = d.client(&w).paths().index();
            let (hooked, refs_before, listed) = (files(&hooks), refs(&d), index.list().unwrap());
            assert!(
                listed.is_empty(),
                "the repository is in the index: {listed:?}"
            );
            for line in READS {
                if line.contains(&"--watch") {
                    continue;
                }
                let mut c = d.command(&w);
                c.args(line);
                let out = d.output(c);
                assert!(
                    !String::from_utf8_lossy(&out.stderr).contains("no sluice host runs"),
                    "{line:?}: {}",
                    text(&out)
                );
                if line == STATUS_OF_CHECKS {
                    assert_eq!(out.status.code(), Some(0), "{line:?}: {}", text(&out));
                    assert!(text(&out).contains("not asked"), "{}", text(&out));
                }
            }
            let folder = std::fs::canonicalize(&w).unwrap();
            let mut sub = d
                .client(&w)
                .subscribe(vec![Added {
                    folder: folder.clone(),
                    kind: FollowKind::Watch,
                }])
                .expect("the daemon answers");
            loop {
                match sub.line(None) {
                    Ok(Some(SubscriptionLine::Document(_))) => break,
                    Ok(_) => {}
                    Err(e) => panic!("the watch ended: {e:#}"),
                }
            }
            sub.say(&SubscriptionAsk::Worktree {
                worktree: folder.clone(),
            })
            .unwrap();
            loop {
                match sub.line(None) {
                    Ok(Some(SubscriptionLine::Worktree(line))) => {
                        assert!(line.set_up, "{line:?}");
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => panic!("the follow ended: {e:#}"),
                }
            }
            drop(sub);
            assert_eq!(files(&hooks), hooked, "a read rewrote the hooks");
            assert_eq!(refs(&d), refs_before, "a read moved a ref");
            assert_eq!(index.list().unwrap(), listed, "a read noted the repository");

            let mut c = d.command(&w);
            c.args(["exec", "main", "--", "true"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let hook = std::fs::read_to_string(hooks.join("reference-transaction")).unwrap();
            assert!(!hook.contains("/elsewhere/bin/sluice"), "{hook}");
            assert_eq!(
                index.list().unwrap().len(),
                1,
                "a change noted no repository"
            );
        });
    }

    /// What sluice keeps of the repository in its git folder: every file
    /// under each `sluice*` folder there, by its path.
    fn sluice_state(d: &OnDisk) -> BTreeMap<String, Option<Vec<u8>>> {
        let git = d.repo.dir().join(".git");
        std::fs::read_dir(&git)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("sluice"))
            })
            .flat_map(|p| {
                let top = p.file_name().unwrap().to_string_lossy().into_owned();
                let mut found = files(&p)
                    .into_iter()
                    .map(|(k, v)| (format!("{top}/{k}"), v))
                    .collect::<Vec<_>>();
                found.push((top, None));
                found
            })
            .collect()
    }

    /// A listing of previews and a wait start no queue
    /// (`a-read-of-sluice-changes-nothing`): with `sluice host` running
    /// and the repository in no index of its, `sluice previews` says that
    /// the repository has no queue on this host and exits 0, `--json`
    /// printing the empty list, and `sluice wait main` says that there is
    /// nothing to wait for and exits 1. The host's index, sluice's state in
    /// the repository, the hook of another sluice and the refs hold what
    /// they held, and the host's log names no change of the repository. A
    /// change, `sluice exec`, then starts its queue, and the listing is
    /// answered as before.
    #[test]
    fn a_listing_or_a_wait_starts_no_queue() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-no-queue", POLICY);
            let w = d.session("a");
            let plain = support::folder(&kit, "e2e-no-queue-plain");
            let _daemon = d.daemon(&plain);
            let hooks = hooked(&d);
            let index = d.client(&w).paths().index();
            let (hooked, refs_before, state) = (files(&hooks), refs(&d), sluice_state(&d));
            assert_eq!(index.list().unwrap(), Vec::<PathBuf>::new());
            const NONE: &str = "this repository has no queue on this host";

            let mut c = d.command(&w);
            c.args(["previews"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                format!("no previews: {NONE}\n")
            );
            let mut c = d.command(&w);
            c.args(["previews", "--json"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            let listed: serde_json::Value = serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|e| panic!("{e}: {}", text(&out)));
            assert_eq!(listed, serde_json::json!([]));
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(NONE),
                "{}",
                text(&out)
            );
            let mut c = d.command(&w);
            c.args(["wait", "main", "--timeout", "1m"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(sluice::FAILED), "{}", text(&out));
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                format!("nothing to wait for: {NONE}\n")
            );

            assert_eq!(index.list().unwrap(), Vec::<PathBuf>::new(), "a queue");
            assert_eq!(sluice_state(&d), state, "a read made a queue's state");
            assert!(state.is_empty(), "{state:?}");
            assert_eq!(files(&hooks), hooked, "a read rewrote the hooks");
            assert_eq!(refs(&d), refs_before, "a read moved a ref");
            let log = std::fs::read_to_string(d.state.join("sluice/host/log")).unwrap_or_default();
            assert!(!log.contains(": change {"), "{log}");

            let mut c = d.command(&w);
            c.args(["exec", "main", "--", "true"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert_eq!(index.list().unwrap().len(), 1, "a change started no queue");
            let mut c = d.command(&w);
            c.args(["previews"]);
            let out = d.output(c);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert_eq!(String::from_utf8_lossy(&out.stdout), "no previews\n");
        });
    }
}
