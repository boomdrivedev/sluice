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
}

/// What the end-to-end tests of the commands that run in `sluice host`
/// read of its workers.
#[cfg(feature = "tools")]
mod workers {
    use std::path::Path;
    use std::process::Output;

    use crate::support::CountingGit;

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

    /// The client `pid` ran no git: `sluice host` reads where the hook
    /// goes with gix (the change `sluices-clients-reach-sluice-host-alone`).
    pub fn ran_no_git(git: &CountingGit, pid: u32) {
        let ran: Vec<String> = git
            .parented()
            .into_iter()
            .filter(|(p, _)| *p == pid)
            .map(|(_, call)| call)
            .collect();
        assert!(ran.is_empty(), "the client ran git: {ran:#?}");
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

    use super::workers::{a_worker_of_sluice_host, fifo, ran_no_git};
    use crate::support::{self, OnDisk};

    const POLICY: &str = "[tests]\nrunner = \"command\"\ncommand = \"sh check.sh\"\n\n\
        [branches.main]\ntimeout = \"1m\"\n";

    /// `sluice exec`'s main path against the real `sluice host`
    /// (session-runs-1 89 to 92; resident-workers, "A session's checks",
    /// "The output reaches the client as it comes" and "The caller's
    /// PATH"; 135, record 0126; 153, design D1, D8): a session's checks
    /// run as a worker of `sluice host`, which raised its limit on open
    /// files as it started, with the caller's `PATH` and a `TRACEPARENT`
    /// in the caller's trace beneath the exec's own span; what they print
    /// reaches the client as it comes; the client runs no git but the
    /// branch protection's upkeep; and their result is recorded under the
    /// open executor's grant.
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
            .subscribe(Vec::new());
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
            ran_no_git(&d.git, pid);

            let results = std::fs::read_to_string(d.repo.dir().join(".git/sluice/results.jsonl"))
                .unwrap_or_default();
            assert!(!results.is_empty(), "nothing recorded: {rest}{errors}");
            for l in results.lines() {
                let v: serde_json::Value = serde_json::from_str(l).unwrap();
                assert_eq!(v["executor"]["kind"], "open", "{l}");
                assert_eq!(v["executor"]["grant"], "open:1", "{l}");
            }
            drop(held);
        });
    }
}

#[cfg(feature = "tools")]
mod release {
    use std::path::Path;

    use super::workers::{ran_no_git, text};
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

    /// A worktree's release asks only a `sluice host` that answers (the
    /// change `sluices-clients-reach-sluice-host-alone`, design "A
    /// worktree's release asks sluice host alone"): where none answers, it
    /// says so, frees nothing and exits 0, in words or, with `--json`, as
    /// the release's document with `released` false and why. It opens no
    /// repository and starts no git, with a counting git first on its
    /// path, and no host process, and makes no folder, the user's scratch
    /// among them.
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
            assert_eq!(
                d.git.starts(),
                Vec::<String>::new(),
                "the release started git"
            );
            assert_eq!(kept(&d.state), state, "a host process was started");
            assert!(!scratch.exists(), "{:?}", kept(&scratch));
        });
    }

    /// `sluice release`'s main path against the real `sluice host`
    /// (session-runs-1 95; rule core.10; record 0120 as amended
    /// 2026-11-17; resident-workers, "A worktree's release"): with `sluice
    /// host` serving, in a worktree sluice holds nothing for, under a
    /// policy that names no release command, it says `nothing to release`,
    /// exits 0, and makes nothing, no record, lock or folder under the
    /// repository's `sluice/`, and starts no other host process. Once the policy names a release
    /// command, a list, and a run
    /// of the checks holds the worktree's place, the command runs as a
    /// worker of `sluice host`, and the client runs no git but the branch
    /// protection's upkeep. The script's parent is read after the release
    /// ended: only a parent that still runs, `sluice host`, has a parent to
    /// read.
    ///
    /// 89, 26, rule core.11: the worktree's path, written as one file name,
    /// is longer than any file name may be: its checks run and are
    /// recorded, it is listed by its whole path, every file name sluice
    /// keeps for it fits the file system, and its release finds it by its
    /// record.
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
            let serving = d
                .client(&w)
                .subscribe(Vec::new())
                .expect("the host process starts");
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
            let results = std::fs::read_to_string(d.repo.dir().join(".git/sluice/results.jsonl"))
                .unwrap_or_default();
            assert!(results.contains("\"outcome\":\"pass\""), "{results}");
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
            let _held = d
                .client(&w)
                .subscribe(Vec::new())
                .expect("the host process starts");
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
            ran_no_git(&d.git, pid);
            assert_eq!(listed(), Vec::<serde_json::Value>::new());
        });
    }
}

#[cfg(feature = "tools")]
mod previews {
    use std::fs::File;
    use std::io::{BufRead, BufReader, Read};
    use std::process::Command;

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
    /// `engine`, never the host's (record 0121).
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

    /// `sluice preview`'s main path against the real `sluice host`
    /// (previews-1 98, 101; 35; resident-workers, "A preview's command";
    /// record 0121): the preview's command is given the host's caches as
    /// any run is, runs as a worker of `sluice host`, and stays after the
    /// client that asked for it ended, until `sluice release` ends it and
    /// ends its containers at the engine sluice was given. The command
    /// says its pid on a pipe it holds open, so the test waits on the pipe
    /// for the command's start and for its end.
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

    /// `sluice previews`' main path against the real `sluice host` (the
    /// change `sluice-host-makes-each-change`, design D1; resident-reads,
    /// "The previews"): with a preview of `main` up, `sluice previews
    /// --json` prints it as `sluice host` answers it, which its log names,
    /// and exits 0.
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
            assert!(
                log.lines()
                    .any(|l| l.contains(": change {") && l.contains("\"ask\":\"previews\"")),
                "{log}"
            );
            let out = d.output(command(&d, &engine, &["release", &name]));
            assert!(out.status.success(), "{}", text(&out));
        });
    }
}

#[cfg(feature = "tools")]
mod equip {
    use std::fs::File;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use super::workers::ran_no_git;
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

    /// `sluice equip`'s main path against the real `sluice host` (147, S72;
    /// rule core.46; resident-workers, "sluice equip with no tools of its
    /// own"): run in a folder below the top of a worktree sluice never ran
    /// in, whose pins nothing has installed, with no toolchain and no task
    /// runner on its own PATH, `sluice equip main` equips the top, says so
    /// first, runs the check profile's one sequence there in order, each
    /// step passing, exits 0, and runs no git but the branch protection's
    /// upkeep. Stand-ins for proto and moon log each call; the policy's
    /// toolchain, outside the repository, puts them on the path, and the
    /// stand-in `moon` is there only once the stand-in `proto install` has
    /// written it.
    #[test]
    fn sluice_equip_equips_a_worktree_in_sluice_host() {
        crate::support::in_kit(|kit| {
            let tools = support::folder(&kit, "e2e-equip-tools");
            let bin = tools.as_path().join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            let log = tools.as_path().join("log");
            let at = tools.as_path().join("where");
            let script = |path: &Path, body: String| {
                std::fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
            };
            let (log_s, at_s) = (log.display().to_string(), at.display().to_string());
            script(
                &tools.as_path().join("moon.in"),
                format!(
                    "echo \"moon $*\" >> '{log_s}'\npwd -P >> '{at_s}'\n\
                     if [ \"$1\" = --version ]; then echo 'moon 2.6.1'; fi\n"
                ),
            );
            script(
                &bin.join("proto"),
                format!(
                    "echo \"proto $*\" >> '{log_s}'\npwd -P >> '{at_s}'\n\
                     if [ \"$1\" = install ]; then cp '{tools}/moon.in' '{bin}/moon'; fi\n",
                    tools = tools.as_path().display(),
                    bin = bin.display(),
                ),
            );
            script(
                &tools.as_path().join("toolchain"),
                format!(
                    "echo toolchain >> '{log_s}'\npwd -P >> '{at_s}'\n\
                     echo 'export PATH=\"{bin}:$PATH\"'\n",
                    bin = bin.display(),
                ),
            );
            let d = OnDisk::new(
                &kit,
                "e2e-equip",
                &format!(
                    "[tests]\nrunner = \"moon\"\ntoolchain = [\"/bin/sh\", \"{}\"]\n\n\
                     [branches.main]\ntimeout = \"1m\"\n",
                    tools.as_path().join("toolchain").display()
                ),
            );
            d.repo.write(".prototools", "moon = \"2.6.1\"\n");
            d.repo.git(&["add", "-A"]);
            d.repo.git(&["commit", "-q", "-m", "pins"]);
            let w = std::fs::canonicalize(d.session("a")).unwrap();
            let below = w.join("app/src");
            std::fs::create_dir_all(&below).unwrap();

            // `sluice host`, held with the test's own PATH, its tools on it.
            let _held = d
                .client(&w)
                .subscribe(Vec::new())
                .expect("the host process starts");
            let mut c = d.command(&below);
            c.args(["equip", "main"]).env("PATH", "/usr/bin:/bin");
            d.git.on(&mut c);
            let (said, errors) = (
                tools.as_path().join("stdout"),
                tools.as_path().join("stderr"),
            );
            c.stdout(File::create(&said).unwrap())
                .stderr(File::create(&errors).unwrap());
            let mut client = support::started(&kit, "sluice", c);
            let pid = client.pid();
            let status = support::ended(&mut client);
            let said = std::fs::read_to_string(&said).unwrap();
            let errors = std::fs::read_to_string(&errors).unwrap();
            assert_eq!(status.code(), Some(0), "{said}{errors}");
            let rev = d.repo.rev("main");
            assert_eq!(
                said.lines().next().unwrap(),
                format!("equipping {} for main at {}", w.display(), &rev[..7]),
                "{said}"
            );
            for step in ["toolchain", "proto install", "moon --version", "moon setup"] {
                assert!(said.contains(&format!("\n{step}: passed\n")), "{said}");
            }
            assert_eq!(lines(&log), EQUIPPED);
            let top = w.display().to_string();
            assert!(lines(&at).iter().all(|d| *d == top), "{:?}", lines(&at));
            ran_no_git(&d.git, pid);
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
    /// watch a pane keeps (resident-subscriptions, "Two folders from the
    /// input", "A forecast asked on the subscription" and "The watch
    /// command serves the folders named on its input"; the change
    /// `sluice-host-answers-every-read`, design D7): `sluice overview
    /// --json --watch --stdin` reads `add` for worktrees of two
    /// repositories and prints a line for each with its `folder`; a line
    /// `forecast main <worktree>` prints the worktree's forecast with its
    /// `folder` and `branch`; once both folders are removed and its input
    /// ends, it ends, 0. It holds one connection to `sluice host`
    /// throughout. Each line is read as it comes, with no bound on when.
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

    /// `sluice overview --json --watch --stdin` follows a worktree named
    /// on its input (the change `sluices-clients-reach-sluice-host-alone`,
    /// design "The watch command takes `worktree <folder>`"): a line
    /// `worktree <folder>` prints the worktree's line, with its folder, its
    /// branch and its head, and a commit there prints the new line; once
    /// the folder is removed and its input ends, it ends, 0, having held
    /// one connection to `sluice host`.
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
}

/// spec host-process, "No host process": `sluice host --stop` where no
/// host process runs exits 0 at once, and no host process runs after it.
#[test]
fn host_stop_with_no_host_exits_at_once() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let env = crate::support::host_env(&kit);
        let ended = kit
            .children()
            .await
            .output(crate::support::sluice_call(&env, &["host", "--stop"]))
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

/// spec host-process, "A stop while a combination is under test": while
/// `sluice host` runs a combination's check, `sluice host --stop` exits 0
/// once the host process has exited, and no process of the check runs.
/// The stop comes in the run's first minute, and leaves the run with no
/// result (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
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

/// What `wt-submit` starts (the change
/// `sluices-clients-reach-sluice-host-alone`, design "The client half of
/// `main` moves into the library" and "wt-submit reads worktrunk's setting
/// from its file").
#[cfg(feature = "tools")]
mod wt_submit {
    use std::path::{Path, PathBuf};

    use super::workers::text;
    use crate::support::{self, OnDisk};

    /// A policy whose check takes three seconds, so a wait of one ends
    /// before it.
    const SLOW: &str =
        "[tests]\nrunner = \"command\"\ncommand = \"sleep 3\"\n\n[branches.main]\ntimeout = \"1m\"\n";

    /// A folder of the kit's whose `bin` holds a `sluice` and a `wt` that
    /// each write their arguments to `log` and then run the real program.
    fn recording(kit: &weir_resident::kit::Kit, name: &str) -> PathBuf {
        let dir = support::folder(kit, name);
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let real_wt = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|d| d.join("wt"))
            .find(|p| p.is_file())
            .expect("wt on the path");
        for (program, real) in [
            ("sluice", PathBuf::from(env!("CARGO_BIN_EXE_sluice"))),
            ("wt", real_wt),
        ] {
            let script = bin.join(program);
            std::fs::write(
                &script,
                format!(
                    "#!/bin/sh\nprintf '%s %s\\n' '{program}' \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                    dir.join("log").display(),
                    real.display()
                ),
            )
            .unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        dir
    }

    /// `wt-submit` with `args` in `dir`, the recording folder `recorded`'s
    /// programs first on its path.
    fn wt_submit(d: &OnDisk, recorded: &Path, dir: &Path, args: &[&str]) -> std::process::Output {
        let mut c = d.command(dir);
        let path = std::env::join_paths(
            std::iter::once(recorded.join("bin")).chain(std::env::split_paths(
                &c.get_envs()
                    .find(|(k, _)| *k == "PATH")
                    .and_then(|(_, v)| v.map(|v| v.to_os_string()))
                    .unwrap_or_else(|| std::env::var_os("PATH").unwrap_or_default()),
            )),
        )
        .unwrap();
        let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_wt-submit"));
        for (k, v) in c.get_envs() {
            match v {
                Some(v) => run.env(k, v),
                None => run.env_remove(k),
            };
        }
        run.env("PATH", path).current_dir(dir).args(args);
        let _ = &mut c;
        d.output(run)
    }

    /// `wt-submit` asks `sluice host` in its own process and starts no
    /// `sluice`, nor `wt` but to remove a landed worktree: a first run
    /// under a time limit shorter than the check submits and times out
    /// (exit 5); a waiting run again follows the submission until it
    /// lands, exits 0, and removes the worktree with `wt remove`.
    #[test]
    fn wt_submit_starts_no_sluice() {
        support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "wt-no-sluice", SLOW);
            let recorded = recording(&kit, "wt-no-sluice-recorded");
            let a = d.session("a");

            let out = wt_submit(&d, &recorded, &a, &["main", "--timeout", "1s"]);
            assert_eq!(out.status.code(), Some(5), "{}", text(&out));
            let out = wt_submit(&d, &recorded, &a, &["main"]);
            assert_eq!(out.status.code(), Some(0), "{}", text(&out));
            assert!(text(&out).contains("landed"), "{}", text(&out));
            assert!(
                !a.exists(),
                "the landed worktree is removed: {}",
                text(&out)
            );

            let log = std::fs::read_to_string(recorded.join("log")).unwrap_or_default();
            let starts: Vec<&str> = log.lines().collect();
            assert!(
                starts
                    .iter()
                    .all(|s| s.starts_with("wt ") && s.contains(" remove")),
                "wt-submit started {starts:#?}"
            );
            assert_eq!(starts.len(), 1, "one wt remove: {starts:#?}");
        });
    }
}

/// The Claude Code guard's command (the change
/// `sluices-clients-reach-sluice-host-alone`, design "The Claude Code
/// guard asks sluice host through `sluice guard`").
#[cfg(feature = "tools")]
mod guard {
    use std::path::Path;

    use super::workers::text;
    use crate::support::{self, OnDisk};

    /// `sluice guard` with Claude Code's `PreToolUse` input for the Bash
    /// call `command` run in `dir`, a recording `gh` first on its path
    /// beside the setup's counting git.
    fn guarded(d: &OnDisk, gh: &Path, dir: &Path, command: &str) -> std::process::Output {
        let input = serde_json::json!({
            "tool_name": "Bash",
            "tool_input": {"command": command},
            "cwd": dir,
        });
        let mut c = d.command(dir);
        let path = c
            .get_envs()
            .find(|(k, _)| *k == "PATH")
            .and_then(|(_, v)| v.map(|v| v.to_os_string()))
            .unwrap_or_else(|| std::env::var_os("PATH").unwrap_or_default());
        let path = std::env::join_paths(
            std::iter::once(gh.to_path_buf()).chain(std::env::split_paths(&path)),
        )
        .unwrap();
        c.arg("guard").env("PATH", path);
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
    /// and each exits 0. No git and no `gh` start, in the command or in
    /// `sluice host`.
    #[test]
    fn sluice_guard_refuses_a_push_to_main_with_no_git() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(
                &kit,
                "e2e-guard",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n",
            );
            let a = d.session("a");
            let marks = support::folder(&kit, "e2e-guard-marks");
            let bin = marks.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            let gh = bin.join("gh");
            std::fs::write(
                &gh,
                format!(
                    "#!/bin/sh\necho \"gh $*\" >> '{}'\nexit 1\n",
                    marks.join("gh.log").display()
                ),
            )
            .unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();

            let out = guarded(&d, &bin, &a, "git push origin HEAD:main");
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
                let out = guarded(&d, &bin, &a, command);
                assert_eq!(out.status.code(), Some(0), "{command}: {}", text(&out));
                assert!(out.stdout.is_empty(), "{command}: {}", text(&out));
            }
            assert_eq!(d.git.starts(), Vec::<String>::new(), "git started");
            assert!(!marks.join("gh.log").exists(), "gh started");
        });
    }
}

/// `sluice protect --list` (the change
/// `sluices-clients-reach-sluice-host-alone`, design "The session start
/// note takes the patterns from `sluice protect --list --json`").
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
    /// hook, and starts no git.
    #[test]
    fn protect_lists_the_patterns_at_the_folders_head() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "e2e-protect-list", POLICY);
            d.repo.bare_origin();
            let a = d.session("a");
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
            assert_eq!(d.git.starts(), Vec::<String>::new(), "git started");
        });
    }
}

/// `sluice init actions` (the change
/// `sluices-clients-reach-sluice-host-alone`, design "The setup commands
/// are asks of sluice host").
#[cfg(feature = "tools")]
mod init_actions {
    use super::workers::text;
    use crate::support::OnDisk;

    /// `sluice init actions` is an `init` request: `sluice host` reads
    /// `refs/remotes/origin/HEAD` with gix, names the branch it points at
    /// as the ref the signer's workflow runs from, and writes the workflow
    /// and the policy in the caller's working copy, not in its own folder.
    /// No git starts, with a counting git first on the command's path.
    #[test]
    fn init_actions_reads_origins_head_with_no_git() {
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
            assert_eq!(d.git.starts(), Vec::<String>::new(), "git started");
        });
    }
}

/// What each command opens and starts (the change
/// `sluices-clients-reach-sluice-host-alone`, design "The setup commands
/// are asks of sluice host").
#[cfg(feature = "tools")]
mod clients {
    use super::workers::text;
    use crate::support::{self, OnDisk};

    /// Every command but `sluice job`, `sluice supervise` and `sluice
    /// credential` reaches `sluice host` and opens no repository itself: run
    /// with a recording git, gh and wt first on its path, none of them is
    /// started by the command's own process, whatever `sluice host` starts
    /// for it. `sluice submit --check` with several worktrees is refused
    /// before anything is asked.
    #[test]
    fn no_command_but_a_job_opens_a_repository() {
        crate::support::in_kit(|kit| {
            let d = OnDisk::new(
                &kit,
                "e2e-clients",
                "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n",
            );
            let a = d.session("a");
            let b = d.session("b");
            let marks = support::folder(&kit, "e2e-clients-marks");
            let bin = marks.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            let log = marks.join("started");
            for program in ["gh", "wt"] {
                let path = bin.join(program);
                std::fs::write(
                    &path,
                    format!(
                        "#!/bin/sh\nprintf '%s\\t{program} %s\\n' \"$PPID\" \"$*\" >> '{}'\nexit 1\n",
                        log.display()
                    ),
                )
                .unwrap();
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            let a_at = a.to_str().unwrap();
            let b_at = b.to_str().unwrap();
            let commands: Vec<Vec<&str>> = vec![
                vec![],
                vec!["status"],
                vec!["status", "--json"],
                vec!["overview", "--json"],
                vec!["inbox"],
                vec!["confirm", "no-such-key"],
                vec!["submit", "main", "--check", "--json"],
                vec!["submit", "main", "--status", "--json"],
                vec!["submit", "main", "--no-wait", "--json"],
                vec!["wait", "main", "--timeout", "1s"],
                vec!["withdraw", "999"],
                vec!["step", "main"],
                vec!["exec", "main", "--", "true"],
                vec!["previews"],
                vec!["release"],
                vec!["protect", "--list"],
                vec!["protect"],
                vec!["forge", "check", "main"],
                vec!["overview", "--json", "--watch", "--stdin"],
                vec!["guard"],
                vec!["hand-over"],
            ];
            for args in &commands {
                let mut c = d.command(&a);
                let path = c
                    .get_envs()
                    .find(|(k, _)| *k == "PATH")
                    .and_then(|(_, v)| v.map(|v| v.to_os_string()))
                    .unwrap();
                let path = std::env::join_paths(
                    std::iter::once(bin.clone()).chain(std::env::split_paths(&path)),
                )
                .unwrap();
                c.env("PATH", path)
                    .env("SLUICE_ROUND_SLEEP", "record")
                    .args(args)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::fs::File::create(marks.join("errors")).unwrap());
                let mut child = support::started(&kit, "sluice", c);
                let pid = child.pid();
                support::ended(&mut child);
                let errors = std::fs::read_to_string(marks.join("errors")).unwrap();
                assert!(
                    !errors.contains("opens no repository itself"),
                    "sluice {} was not asked of sluice host: {errors}",
                    args.join(" ")
                );
                let git: Vec<String> = d
                    .git
                    .parented()
                    .into_iter()
                    .filter(|(p, _)| *p == pid)
                    .map(|(_, call)| call)
                    .collect();
                assert!(
                    git.is_empty(),
                    "sluice {} started git: {git:#?}",
                    args.join(" ")
                );
                let others: Vec<String> = std::fs::read_to_string(&log)
                    .unwrap_or_default()
                    .lines()
                    .filter(|l| l.split('\t').next() == Some(pid.to_string().as_str()))
                    .map(str::to_string)
                    .collect();
                assert!(
                    others.is_empty(),
                    "sluice {} started {others:#?}",
                    args.join(" ")
                );
            }

            let mut c = d.command(&a);
            c.args([
                "submit",
                "main",
                "--check",
                "--worktree",
                a_at,
                "--worktree",
                b_at,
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
