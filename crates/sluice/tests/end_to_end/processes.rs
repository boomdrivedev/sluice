//! See the module's line in `main.rs`.
//!
//! Each test here checks the real side of a seam: what real processes,
//! their groups and the sandbox do at each of the seam's calls, and what
//! the container engine's client reads over real sockets. What sluice
//! decides at each call is a unit over the seam's fake, in the module that
//! holds the logic (`src/runs.rs`,
//! `src/profiles/checks.rs`, `src/profiles/checks/engine.rs`). No test
//! here waits a fixed time: each waits on the fact, a lock let go or a
//! file made.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use nix::errno::Errno;
use nix::sys::signal::{kill, killpg};
use nix::unistd::Pid;
use sluice::runs::{Ended, Request, RunState, Runs};
use weir_resident::kit::Kit;

use crate::support;

/// Block until `path` is there: a wait on the file system's events in its
/// folder, with no bound on time of its own.
fn until_there(path: &Path) {
    use notify_debouncer_full::notify::{self, RecursiveMode, Watcher as _};
    let (told, events) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(told).expect("a watcher");
    // The folder resolved: the system's events name resolved paths, and
    // the watch passes over any other.
    let folder = std::fs::canonicalize(path.parent().expect("a file in a folder"))
        .expect("the folder, resolved");
    watcher
        .watch(&folder, RecursiveMode::NonRecursive)
        .expect("a watch on the folder");
    while !path.exists() {
        let _ = events.recv().expect("the watcher's events");
    }
}

/// The number the file at `path` holds.
fn number(path: &Path) -> i32 {
    std::fs::read_to_string(path)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// Whether no process of the group `pgid` is left.
fn group_gone(pgid: i32) -> bool {
    killpg(Pid::from_raw(pgid), None) == Err(Errno::ESRCH)
}

/// The runs of `common`, supervised by the kit's `sluice supervise`, each
/// program of their places run through the kit's.
fn runs(kit: &Kit, common: &Path) -> Runs {
    Runs::new(common, support::kit_sluice(kit), support::programs(kit))
}

/// `script` run under `sh` in `place`, with `limit`, given a second's grace.
fn request(place: &Path, script: &str, limit: Option<u64>) -> Request {
    Request {
        argv: vec!["/bin/sh".into(), "-c".into(), script.into()],
        cwd: place.to_path_buf(),
        env: BTreeMap::from([("PATH".into(), "/usr/bin:/bin".into())]),
        limit,
        grace: 1,
        meta: serde_json::Value::Null,
        release: None,
        watch: None,
    }
}

/// `request` with a watch beside it that writes its line at once.
fn watched(place: &Path, script: &str) -> Request {
    Request {
        watch: Some(vec![
            "/bin/sh".into(),
            "-c".into(),
            "echo ready; exec sleep 300".into(),
        ]),
        ..request(place, script, Some(600))
    }
}

/// How the run of `name` ended: its supervisor holds the run's lock until
/// it wrote that, so the wait takes the lock.
fn finished(runs: &Runs, name: &str) -> Ended {
    let lock = File::open(runs.dir(name).join("lock")).unwrap();
    lock.lock().unwrap();
    drop(lock);
    match runs.state(name).unwrap() {
        RunState::Finished(e) => e,
        other => panic!("{other:?}"),
    }
}

/// spec resident-workers, "A release command that leaves a process": a
/// checkout's release command that starts `sleep 600` in the background
/// and exits 0 ends with exit 0, run through the kit's children, and what
/// it left of its group, the `sleep`, is killed at once as it ends.
#[test]
fn a_release_that_leaves_a_process_has_it_killed() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let (common, place) = (kit.state().join("repo.git"), kit.state().join("place"));
        std::fs::create_dir_all(&common).unwrap();
        std::fs::create_dir_all(&place).unwrap();
        let programs =
            sluice::programs::Programs::new(std::sync::Arc::new(kit.children().await), None);
        let runs = Runs::new(
            &common,
            PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
            programs,
        );
        let req = Request {
            release: Some(vec![
                "/bin/sh".into(),
                "-c".into(),
                "sleep 600 & echo $! > sleep.pid; exit 0".into(),
            ]),
            ..request(&place, "true", Some(60))
        };
        // A run whose checks ended, its request held in its folder.
        let dir = runs.prepare("p1").unwrap();
        std::fs::write(dir.join("request.json"), serde_json::to_vec(&req).unwrap()).unwrap();
        let left = place.join("sleep.pid");
        let sleep = kit
            .tasks()
            .core(move || {
                runs.remove("p1").expect("the release exits 0");
                number(&left)
            })
            .await;
        assert_eq!(
            sluice::protect::started(sleep),
            None,
            "the sleep {sleep} is left"
        );
    });
}

/// spec resident-workers, "A check that leaves a process": a
/// combination's check that starts `sleep 600` in the background and
/// exits 0 passes, and no `sleep` of the check runs once its result is
/// written: `sluice supervise`, run for the kit's children, looked at the
/// check's end through its `Direct`, which killed what was left of its
/// group at once.
#[test]
fn a_check_that_leaves_a_process_has_it_killed() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let (common, place) = (kit.state().join("repo.git"), kit.state().join("place"));
        std::fs::create_dir_all(&common).unwrap();
        std::fs::create_dir_all(&place).unwrap();
        let children = kit.children().await;
        let runs = Runs::new(
            &common,
            PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
            sluice::programs::Programs::new(std::sync::Arc::new(children.clone()), None),
        );
        let req = request(&place, "sleep 600 & echo $! > sleep.pid; exit 0", Some(60));
        let dir = runs.prepare("p1").unwrap();
        std::fs::write(dir.join("request.json"), serde_json::to_vec(&req).unwrap()).unwrap();
        // The supervisor runs for the kit's children, as for sluice host:
        // its Direct records its checks under them.
        let (owner, named) = children.owner();
        let mut supervise = std::process::Command::new(env!("CARGO_BIN_EXE_sluice"));
        supervise
            .arg("supervise")
            .arg(&dir)
            .env(owner, named)
            .stdin(std::process::Stdio::null());
        let mut supervisor = children
            .start(weir_resident::children::Call::new("supervisor", supervise))
            .await
            .unwrap();
        let exit = supervisor.wait().await.unwrap();
        assert!(exit.status.success(), "{exit:?}");
        let ended = match runs.state("p1").unwrap() {
            RunState::Finished(e) => e,
            other => panic!("{other:?}"),
        };
        let sleep = number(&place.join("sleep.pid"));
        assert_eq!(ended.exit, Some(0), "{ended:?}");
        assert!(!ended.timed_out, "{ended:?}");
        assert_eq!(
            sluice::protect::started(sleep),
            None,
            "the sleep {sleep} is left"
        );
    });
}

/// A `sluice` of a test's own at `path`, whose `supervise <dir>` runs
/// `script` with `$2` the run's folder.
fn a_sluice(path: &Path, script: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_path_buf()
}

/// The runs of `common` in the kit, their supervisors `program`, started
/// on the edge as `sluice host` starts them: through the kit's children,
/// as tasks of a scope of the kit's tasks, each start's outcome sent on
/// the channel given back.
async fn edge_runs(
    kit: &weir_resident::kit::Kit,
    common: &Path,
    program: PathBuf,
) -> (
    Runs,
    tokio::sync::mpsc::UnboundedReceiver<(PathBuf, Result<(), String>)>,
) {
    let children = kit.children().await;
    let (tell, told) = tokio::sync::mpsc::unbounded_channel();
    let supervisors = std::sync::Arc::new(sluice::runs::EdgeSupervisors::new(
        children.clone(),
        kit.tasks().scope(),
        std::sync::Arc::new(move |dir: &Path, outcome| {
            let _ = tell.send((dir.to_path_buf(), outcome));
        }),
    ));
    let programs =
        sluice::programs::Programs::new(std::sync::Arc::new(children), None).starting(supervisors);
    (Runs::new(common, program, programs), told)
}

/// The change `sluice-runs-on-the-residents-skeleton`, design "The core
/// answers that a run's supervisor starts": a supervisor that `sluice
/// host`'s edge started and that never holds its run is ended once the
/// run's time to start passes, and the run ends with the words of a
/// supervisor that did not start.
#[test]
fn a_supervisor_that_never_holds_its_run_is_ended() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let (common, place) = (kit.state().join("repo.git"), kit.state().join("place"));
        std::fs::create_dir_all(&common).unwrap();
        std::fs::create_dir_all(&place).unwrap();
        let program = a_sluice(&kit.state().join("never-holds"), "exec sleep 600");
        let (runs, mut told) = edge_runs(&kit, &common, program).await;
        let starting = runs.clone();
        let req = request(&place, "true", None);
        kit.tasks()
            .core(move || starting.start("p1", &req))
            .await
            .unwrap();
        assert_eq!(runs.state("p1").unwrap(), RunState::Starting);
        // The edge's task has started the supervisor, and set its time to
        // start, once the kit counts it among its children.
        let mut count = kit.children().await.count();
        count.wait_for(|n| *n >= 1).await.unwrap();
        // The kit's clock stands still while the supervisor runs: moved
        // past the run's time to start.
        tokio::time::advance(std::time::Duration::from_secs(61)).await;
        let (dir, outcome) = told.recv().await.expect("the start's outcome");
        assert_eq!(dir, runs.dir("p1"));
        assert_eq!(
            outcome,
            Err("the supervisor of p1 did not start".to_string())
        );
        match runs.state("p1").unwrap() {
            RunState::Finished(e) => {
                assert_eq!(
                    e.error.as_deref(),
                    Some("the supervisor of p1 did not start")
                )
            }
            other => panic!("{other:?}"),
        }
    });
}

/// spec resident-workers, "A dropped worker with a process of its own":
/// a supervisor whose program started `sleep` in its group, held by its
/// task of the runs' scope while it starts, ends with its whole group
/// once the run is ended and the task is dropped.
#[test]
fn a_supervisor_dropped_with_its_task_ends_with_its_group() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let (common, place) = (kit.state().join("repo.git"), kit.state().join("place"));
        std::fs::create_dir_all(&common).unwrap();
        std::fs::create_dir_all(&place).unwrap();
        let program = a_sluice(
            &kit.state().join("with-a-sleep"),
            "sleep 600 & echo $! > \"$2/sleep.part\"; mv \"$2/sleep.part\" \"$2/sleep\"; \
             echo $$ > \"$2/sh\"; wait",
        );
        let (runs, _told) = edge_runs(&kit, &common, program).await;
        let ending = runs.clone();
        let req = request(&place, "true", None);
        let (sh, sleep) = kit
            .tasks()
            .core(move || {
                ending.start("p1", &req).unwrap();
                let dir = ending.dir("p1");
                until_there(&dir.join("sleep"));
                let pids = (number(&dir.join("sh")), number(&dir.join("sleep")));
                ending.end("p1").unwrap();
                pids
            })
            .await;
        let mut count = kit.children().await.count();
        count.wait_for(|n| *n == 0).await.unwrap();
        assert_eq!(
            sluice::protect::started(sh),
            None,
            "the supervisor {sh} is left"
        );
        assert_eq!(
            sluice::protect::started(sleep),
            None,
            "its sleep {sleep} is left"
        );
    });
}

/// The run supervisor's contract with real processes, which is also
/// `sluice supervise`'s main path (32, 34, 35, 37, 66; design D5; rule
/// core.10; `nothing-detached@f807c7f5fcea`): the supervisor leads a
/// process group of its own in its starter's session; the command and its
/// watch each lead one, the command with the request's environment and
/// nothing of sluice's own; removing a run in progress ends both groups; a
/// run whose command leaves a process behind and exits 0 passes, and
/// nothing it started, its watch included, outlives it; and a run over its
/// limit is ended with a member that ignores `SIGTERM`.
#[test]
fn the_run_supervisor_against_real_processes() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-supervisor");
        std::env::set_var("SLUICE_TEST_LEAK", "leaked");
        let place = dir.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);

        // A run in progress, beside its watch.
        let mut req = watched(
            &place,
            "env > seen.part && mv seen.part seen; exec sleep 300",
        );
        req.env.insert("SLUICE_TMP".into(), "/scratch".into());
        r.start("p1", &req).unwrap();
        let run = r.dir("p1");
        until_there(&run.join("pgid"));
        until_there(&place.join("seen"));
        let supervisor = Pid::from_raw(number(&run.join("lock")));
        assert_eq!(nix::unistd::getpgid(Some(supervisor)).unwrap(), supervisor);
        assert_eq!(
            nix::unistd::getsid(Some(supervisor)).unwrap(),
            nix::unistd::getsid(None).unwrap()
        );
        let (pgid, watch) = (number(&run.join("pgid")), number(&run.join("watch.pgid")));
        assert_ne!(pgid, watch);
        assert!(!group_gone(pgid) && !group_gone(watch));
        r.remove("p1").unwrap();
        assert!(group_gone(pgid), "the run's group outlived its removal");
        assert!(group_gone(watch), "the watch outlived its run's removal");
        assert!(!run.exists());
        let seen = std::fs::read_to_string(place.join("seen")).unwrap();
        assert!(seen.contains("SLUICE_TMP=/scratch"), "{seen}");
        assert!(!seen.contains("SLUICE_TEST_LEAK"), "{seen}");

        // A command that leaves a process behind and exits 0.
        r.start("p2", &watched(&place, "sleep 300 & echo $! > left; exit 0"))
            .unwrap();
        let e = finished(&r, "p2");
        assert!(e.passed(), "{e:?}");
        let left = Pid::from_raw(number(&place.join("left")));
        assert_eq!(
            kill(left, None),
            Err(Errno::ESRCH),
            "{left} outlived its run"
        );
        assert!(group_gone(number(&r.dir("p2").join("pgid"))));
        assert!(group_gone(number(&r.dir("p2").join("watch.pgid"))));

        // A run over its limit, every member of it ignoring `SIGTERM`.
        let ignores = "trap '' TERM; sleep 300 & sleep 300; wait";
        r.start("p3", &request(&place, ignores, Some(1))).unwrap();
        let e = finished(&r, "p3");
        assert!(e.timed_out && !e.passed(), "{e:?}");
        assert_eq!(e.signal, Some(libc::SIGKILL), "{e:?}");
        assert!(group_gone(number(&r.dir("p3").join("pgid"))));
    });
}

/// The `command` runner's `[tests]` running `command`, with the toolchain
/// `toolchain` where it is given.
fn command_tests(command: &str, toolchain: Option<&Path>) -> sluice_seams::Settings {
    use sluice_seams::Setting;
    let mut tests = sluice_seams::Settings::from([
        ("runner".into(), Setting::Text("command".into())),
        ("command".into(), Setting::Text(command.into())),
    ]);
    if let Some(t) = toolchain {
        tests.insert(
            "toolchain".into(),
            Setting::List(vec![t.to_string_lossy().into()]),
        );
    }
    tests
}

/// A run of `tests` in the place `name`, `repo`'s worktree at its `HEAD`,
/// under the open executor, its limit 2 minutes.
fn run_request(
    repo: &crate::support::Repo,
    name: &str,
    tests: sluice_seams::Settings,
) -> sluice_seams::RunRequest {
    sluice_seams::RunRequest {
        tests,
        required: Vec::new(),
        replay: false,
        ..crate::support::moon_request(repo, name, &[], None)
    }
}

/// The command runner's contract with real processes under `sluice
/// supervise` (37, 16, 84, 147): a command's exit is its one check's
/// outcome, and it runs with the repository's toolchain sourced by the
/// `bash` on its path, which reads what a toolchain prints for a current
/// bash.
#[test]
fn the_command_runner_against_real_processes() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::Outcome;
        let repo = Repo::new(&kit, "e2e-command-runner");
        repo.write(
            "tools",
            // bash 4's case fall-through, as real toolchains print: sourced by a
            // bash 3 it stops the script before the export.
            "#!/bin/sh\necho 'echo setting up'\n\
             echo 'case x in x) true ;& y) true ;; esac'\n\
             echo 'export ENTERED=yes'\n",
        );
        let tools = repo.dir().join("tools");
        std::fs::set_permissions(&tools, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let checks = moon_checks(&kit, &repo.dir().join(".git"));

        let passes = command_tests("test -f README && test \"$ENTERED\" = yes", Some(&tools));
        let (_, report) = run_to_its_end(&checks, &run_request(&repo, "p1", passes));
        assert_eq!(report.tasks.len(), 1, "{report:?}");
        assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{report:?}");

        let fails = command_tests("exit 3", None);
        let (_, report) = run_to_its_end(&checks, &run_request(&repo, "p2", fails));
        assert_eq!(report.tasks[0].outcome, Outcome::Fail, "{report:?}");
    });
}

/// The sandbox's contract with real processes on macOS (83, 84, 35, 139;
/// ADR 0016; design D5; record 0072; the C.4 sandbox row): what a run
/// under sluice's sandbox may do and what it is refused. It writes its
/// checkout, its scratch and its temporary folder, and a stamp of proto's
/// where its checkout pins its tools, and nothing else, and what the
/// sandbox refused it is read from the sandbox's own report. Held from
/// the network it reaches no server; held to localhost it reaches one
/// there, and any other address is refused; it binds a socket in a folder
/// under its scratch. It reaches the container engine at its TCP address
/// only where it may reach the engine, and the engine's socket beside a
/// server on localhost. moon runs its tasks under it and replays them as
/// in the open.
#[cfg(all(target_os = "macos", feature = "tools"))]
#[test]
fn the_sandbox_against_real_processes() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice::profiles::checks::{Checks, ENGINE_SOCKETS_VAR};
        use sluice_seams::{Limits, Network, Outcome, Refusals, RunReport, Source, Tests as _};
        let repo = Repo::new(&kit, "e2e-sandbox");
        let outside = support::folder(&kit, "e2e-sandbox-outside");
        let short = support::folder(&kit, "s");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let engine_port = crate::support::tcp_engine("HTTP/1.0 200 OK");
        let engine_socket = crate::support::engine(&short, "HTTP/1.0 200 OK");
        // The engine where the host's environment names it alone: its socket
        // and its TCP address.
        std::env::set_var(
            ENGINE_SOCKETS_VAR,
            format!("{}:tcp://127.0.0.1:{engine_port}", engine_socket.display()),
        );
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        let request = |name: &str, cmd: &str, network: Option<Network>, docker: bool| {
            let mut req = run_request(&repo, name, command_tests(cmd, None));
            req.limits = Limits {
                executor: Some("sandbox".into()),
                network,
                memory: None,
                docker,
            };
            req
        };
        let ran =
            |c: &Checks, req| -> (sluice_seams::RunHandle, RunReport) { run_to_its_end(c, &req) };
        let outcome = |name: &str, cmd: &str, network, docker| {
            ran(&checks, request(name, cmd, network, docker)).1.tasks[0].outcome
        };

        // Its own folders, and nothing outside them.
        let inside = "touch \"$SLUICE_CHECKOUT/in\" \"$SLUICE_TMP/in\" \"$TMPDIR/t\"";
        let (_, report) = ran(&checks, request("p1", inside, Some(Network::Denied), false));
        assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{report:?}");
        assert_eq!(report.executor.kind, "sandbox");
        assert!(!report.executor.confined);
        assert_eq!(report.executor.network, Some(Network::Denied));
        let escape = format!("/usr/bin/touch {}/escaped", outside.as_path().display());
        let (run, report) = ran(&checks, request("p2", &escape, None, false));
        assert_eq!(report.tasks[0].outcome, Outcome::Fail);
        assert!(!outside.as_path().join("escaped").exists());
        match checks.refused(&run).unwrap() {
            Refusals::Refused(words) => {
                assert!(
                    words.starts_with("sluice's sandbox refused the run file-write-create "),
                    "{words}"
                );
                assert!(words.contains("/escaped (by touch)"), "{words}");
            }
            other => panic!("{other:?}"),
        }
        let stamp = format!("touch {}/.last-used", outside.as_path().display());
        assert_eq!(outcome("p3", &stamp, None, false), Outcome::Fail);
        std::fs::write(repo.dir().join(".prototools"), "").unwrap();
        assert_eq!(outcome("p4", &stamp, None, false), Outcome::Pass);
        std::fs::remove_file(repo.dir().join(".prototools")).unwrap();

        // The network: none, all of it, or localhost alone.
        let connect = format!("/usr/bin/nc -z -w 2 127.0.0.1 {port}");
        assert_eq!(
            outcome("p5", &connect, Some(Network::Denied), false),
            Outcome::Fail
        );
        let (_, open) = ran(&checks, request("p6", &connect, None, false));
        assert_eq!(open.tasks[0].outcome, Outcome::Pass);
        assert_eq!(open.executor.network, None);
        let (_, local) = ran(
            &checks,
            request("p7", &connect, Some(Network::Localhost), false),
        );
        assert_eq!(local.tasks[0].outcome, Outcome::Pass);
        assert_eq!(local.executor.network, Some(Network::Localhost));
        // Passes only when the connection is refused as not permitted.
        let elsewhere = "/usr/bin/perl -MIO::Socket::INET -e \
            'IO::Socket::INET->new(PeerAddr => \"192.0.2.1:9\", Timeout => 1) and exit 2; \
             exit($! =~ /not permitted/ ? 0 : 1)'";
        assert_eq!(
            outcome("p8", elsewhere, Some(Network::Localhost), false),
            Outcome::Pass
        );

        // A socket bound in a folder under its scratch, whose path fits.
        let bind = "d=\"$SLUICE_TMP/x/sessions/work\" && mkdir -p \"$d\" && \
            /usr/bin/perl -MIO::Socket::UNIX -e \
            'IO::Socket::UNIX->new(Local => $ARGV[0], Listen => 1) or die \"binding $ARGV[0]: $!\\n\"' \
            \"$d/x.sock\"";
        let mut req = request("p9", bind, Some(Network::Localhost), false);
        req.place.tmp = short.join("t");
        std::fs::create_dir_all(&req.place.tmp).unwrap();
        let (_, report) = ran(&checks, req);
        assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{report:?}");

        // The container engine: its TCP address where the run may reach it,
        // and its socket beside a server on localhost.
        let engine = format!("/usr/bin/nc -z -w 2 127.0.0.1 {engine_port}");
        assert_eq!(
            outcome("p10", &engine, Some(Network::Denied), true),
            Outcome::Pass
        );
        assert_eq!(
            outcome("p11", &engine, Some(Network::Denied), false),
            Outcome::Fail
        );
        let beside = format!(
            "/usr/bin/perl -MIO::Socket::UNIX -e \
             'IO::Socket::UNIX->new(Peer => $ARGV[0]) or die \"$ARGV[0]: $!\\n\"' '{}' && {connect}",
            engine_socket.display()
        );
        assert_eq!(
            outcome("p12", &beside, Some(Network::Localhost), true),
            Outcome::Pass
        );
        drop(listener);

        // moon's tasks, run and then replayed.
        let workspace = crate::support::moon_workspace(&kit, "e2e-sandbox-moon");
        let moon = moon_checks(&kit, &workspace.dir().join(".git"));
        let mut req = crate::support::moon_request(&workspace, "p1", &["#check-fast"], None);
        req.limits = Limits {
            executor: Some("sandbox".into()),
            network: Some(Network::Denied),
            memory: None,
            docker: false,
        };
        let tasks = |r: &RunReport| -> Vec<(String, Outcome, bool)> {
            r.tasks
                .iter()
                .map(|t| {
                    let replayed = matches!(t.source, Source::Replayed { .. });
                    (t.task.clone(), t.outcome, replayed)
                })
                .collect()
        };
        let (_, first) = run_to_its_end(&moon, &req);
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
        let (_, second) = run_to_its_end(&moon, &req);
        assert!(tasks(&second).iter().all(|t| t.2), "{:?}", tasks(&second));
    });
}

/// The host's settings of a check profile that holds no repository.
fn instance() -> sluice::instance::Instance {
    sluice::instance::Instance {
        bound: 2,
        reserved: 0,
        processors: 2,
        forge: None,
        signing: None,
        peers: Default::default(),
        systems: None,
        caches: Vec::new(),
        expire_after: sluice_core::EXPIRE_AFTER,
        telemetry: None,
        aws: Default::default(),
        managed: false,
    }
}

/// The container engine's client against an engine's API over each of its
/// transports (34, 84; records 0074 and 0121; design D2, D4, D5): over a
/// unix socket, at a TCP address, and over TLS with the client's
/// certificate and the engine verified against its CA, and over a unix
/// socket to an engine that answers in HTTP/1.1 and holds each connection
/// open after its answer, as one host's did (2026-11-11), the client's
/// ping is answered, the engine's containers are listed, a place's
/// container is removed, and a removal the engine refuses is read with the
/// engine's words; the next try removes it. The client reads each answer
/// to the end it gives itself, and never waits for a close. What sluice decides of each answer is a
/// unit over the engine's fake, in `src/profiles/checks.rs` and
/// `src/profiles/checks/engine.rs`.
#[test]
fn the_container_engine_over_its_sockets() {
    support::in_kit(|kit| {
        use crate::support::{container, REFUSED};
        use sluice::profiles::checks::{
            end_containers, Checks, Endpoint, EngineTls, ENGINE_SOCKETS_VAR, PLACE_LABEL,
        };
        use sluice_seams::{Limits, Tests as _};

        let short = support::folder(&kit, "s");
        let certs = support::folder(&kit, "e2e-engine-certs");
        let place = sluice_seams::Place {
            name: "preview/0123456789ab".into(),
            path: short.join("checkout"),
            tmp: short.join("scratch"),
            env: BTreeMap::from([("SLUICE_PLACE".into(), "sluice-0a1b2c3d4e".into())]),
        };
        let tcp = |port, tls| Endpoint::Tcp {
            host: "127.0.0.1".into(),
            port,
            tls,
        };
        let unix = crate::support::containers_engine(&short);
        let held_open = short.join("open");
        std::fs::create_dir_all(&held_open).unwrap();
        let open = crate::support::containers_engine(&held_open);
        open.keep_open();
        let plain = crate::support::tcp_containers_engine();
        let tls = crate::support::tls_containers_engine(&certs);
        let client = EngineTls {
            verify: true,
            certs: certs.clone(),
        };
        for (engine, at) in [
            (&unix, Endpoint::Unix(unix.socket())),
            (&open, Endpoint::Unix(open.socket())),
            (&plain, tcp(plain.port(), None)),
            (&tls, tcp(tls.port(), Some(client))),
        ] {
            let label = [(PLACE_LABEL, "sluice-0a1b2c3d4e")];
            engine.hold(serde_json::json!([
                container("ended", &[], &[], &label),
                container("refused", &[], &[], &label),
            ]));
            engine.refuse("refused", 1);
            // The look a run that may reach the engine is held to, at the
            // endpoints that the host's environment names alone.
            std::env::set_var(ENGINE_SOCKETS_VAR, at.to_string());
            match &at {
                Endpoint::Tcp { tls: Some(t), .. } => {
                    std::env::set_var("DOCKER_TLS_VERIFY", "1");
                    std::env::set_var("DOCKER_CERT_PATH", &t.certs);
                }
                _ => {
                    std::env::remove_var("DOCKER_TLS_VERIFY");
                    std::env::remove_var("DOCKER_CERT_PATH");
                }
            }
            let checks = Checks::new(
                &short.join("common"),
                PathBuf::from("sluice"),
                instance(),
                support::programs(&kit),
            );
            let docker = Limits {
                docker: true,
                ..Limits::default()
            };
            assert_eq!(checks.unmet(&docker).unwrap(), None, "{at}");
            let at = [at];

            let e = end_containers(&at, &place).unwrap_err().to_string();
            assert_eq!(
                e,
                format!(
                    "could not remove the containers preview/0123456789ab left: refused: {}",
                    REFUSED.1
                ),
                "{}",
                at[0]
            );
            assert_eq!(engine.removed(), ["ended"], "{}", at[0]);
            end_containers(&at, &place).unwrap();
            assert_eq!(engine.removed(), ["ended", "refused"], "{}", at[0]);
            assert_eq!(engine.listings(), 2, "{}", at[0]);
        }
    });
}

/// The kit's end with `sluice host`: each test runs an inner kit, as a
/// test of sluice runs in one, and reads what runs once that kit has
/// ended (spec test-children). The hosts and their checks need git, so
/// these are in the check-tools tier.
#[cfg(feature = "tools")]
mod kit_end {
    use std::sync::{mpsc, Arc, Mutex};

    use crate::resident::{alive, answering, queued_live, Held};
    use crate::support::{self, OnDisk};

    /// A policy whose `main` runs one check of `sh`, which ends at once.
    const POLICY: &str = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
                          [branches.main]\ntimeout = \"1m\"\n";

    /// The host of `d`'s state folder, started by a command of the test,
    /// `sluice overview`, which starts it where none answers: its pid.
    fn started_by_a_command(d: &OnDisk) -> u32 {
        let out = d.sluice(&["overview", "--json"]);
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        answering(d).expect("the host process runs")
    }

    /// spec test-children, "A test that leaves a run": a test submits
    /// work, its combination's check starts, and the test ends while the
    /// check runs. The kit runs the stop command of the test's `sluice
    /// host`, and neither the host nor the check runs once the test ends.
    #[test]
    fn a_kit_that_ends_while_checks_run_leaves_no_process() {
        let (host, check) = support::in_kit(|kit| {
            let held = Held::new(&kit, "kit-end-marks");
            let d = OnDisk::new(&kit, "kit-end", &held.policy());
            let a = d.session("a");
            queued_live(&d, &a);
            held.began();
            let host = answering(&d).expect("the host process runs");
            let check = held.check().expect("the check runs");
            (host, check)
        });
        assert!(!alive(host), "the host process {host} runs");
        assert!(!alive(check), "the check {check} runs");
    }

    /// spec test-children, "A test that panics": a test starts `sluice
    /// host`, its check starts, and the test panics. The test fails with
    /// its own panic, and neither the host nor the check runs after it.
    #[test]
    fn a_kit_whose_test_panics_leaves_no_process() {
        let seen: Arc<Mutex<Option<(u32, u32)>>> = Arc::default();
        let at = seen.clone();
        let failed = std::panic::catch_unwind(move || {
            support::in_kit(move |kit| {
                let held = Held::new(&kit, "kit-panic-marks");
                let d = OnDisk::new(&kit, "kit-panic", &held.policy());
                let a = d.session("a");
                queued_live(&d, &a);
                held.began();
                let host = answering(&d).expect("the host process runs");
                let check = held.check().expect("the check runs");
                *at.lock().unwrap() = Some((host, check));
                panic!("the test's own panic");
            })
        })
        .expect_err("the test fails");
        let words = failed
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| failed.downcast_ref::<String>().cloned());
        assert_eq!(words.as_deref(), Some("the test's own panic"));
        let (host, check) = seen.lock().unwrap().take().expect("the test saw both");
        assert!(!alive(host), "the host process {host} runs");
        assert!(!alive(check), "the check {check} runs");
    }

    /// spec test-children, "A host in a session of its own": a command of
    /// the test starts `sluice host` in a session of its own, and the test
    /// ends with the host running. The kit runs the host's stop command,
    /// and the host has ended.
    #[test]
    fn a_host_in_a_session_of_its_own_ends_with_the_kit() {
        let host = support::in_kit(|kit| {
            let d = OnDisk::new(&kit, "kit-session", POLICY);
            let host = started_by_a_command(&d);
            let pid = nix::unistd::Pid::from_raw(host as i32);
            assert_eq!(
                nix::unistd::getsid(Some(pid)).expect("its session"),
                pid,
                "the host leads a session of its own"
            );
            host
        });
        assert!(!alive(host), "the host process {host} runs");
    }

    /// spec test-children, "Two tests at one time": two tests run at once,
    /// each with its own `sluice host`, and the first ends while the
    /// second's host runs. The first's kit stops its own host and not the
    /// second's, which runs until the second ends.
    #[test]
    fn two_kits_stop_only_their_own_hosts() {
        let (second_up, second_host) = mpsc::channel::<u32>();
        let (first_done, first_ended) = mpsc::channel::<()>();
        let second = std::thread::spawn(move || {
            support::in_kit(move |kit| {
                let d = OnDisk::new(&kit, "kit-second", POLICY);
                let host = started_by_a_command(&d);
                second_up.send(host).unwrap();
                first_ended.recv().expect("the first test ends");
                assert!(alive(host), "the second's host {host} was stopped");
                host
            })
        });
        let (first, theirs) = support::in_kit(move |kit| {
            let d = OnDisk::new(&kit, "kit-first", POLICY);
            let host = started_by_a_command(&d);
            (host, second_host.recv().expect("the second's host runs"))
        });
        assert!(!alive(first), "the first's host {first} runs");
        assert!(
            alive(theirs),
            "the first's kit stopped the second's host {theirs}"
        );
        first_done.send(()).unwrap();
        let theirs = second.join().expect("the second test passes");
        assert!(!alive(theirs), "the second's host {theirs} runs");
    }
}
