//! See the module's line in `main.rs`.
//!
//! Each test here checks the real side of a seam: what real processes,
//! their groups and the sandbox do at each of the seam's calls, and what
//! the container engine's client reads over real sockets. What sluice
//! decides at each call is a unit over the seam's fake, in the module that
//! holds the logic (`src/runs.rs`, `src/workers.rs`,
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

use crate::support::Scratch;

/// Block until `path` is there: a wait on the file system's events in its
/// folder, with no bound on time of its own.
fn until_there(path: &Path) {
    use notify_debouncer_full::notify::{self, RecursiveMode, Watcher as _};
    let (told, events) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(told).expect("a watcher");
    let folder = path.parent().expect("a file in a folder");
    watcher
        .watch(folder, RecursiveMode::NonRecursive)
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

/// The runs of `common`, supervised by `sluice supervise`.
fn runs(common: &Path) -> Runs {
    Runs::new(
        common,
        PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
        crate::support::direct_programs(common),
    )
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
    let dir = Scratch::new("e2e-supervisor");
    let state = Scratch::new("e2e-supervisor-state");
    std::env::set_var("XDG_STATE_HOME", state.path());
    std::env::set_var("SLUICE_TEST_LEAK", "leaked");
    let place = dir.path().join("place");
    std::fs::create_dir_all(&place).unwrap();
    let r = runs(dir.path());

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
}

/// Run `f` on a thread of its own and wait for its answer: a call of the
/// workers' core waits on the edge, which runs on this test's thread, and
/// a blocking task of tokio would hold its paused clock.
async fn off<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (answer, answered) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = answer.send(f());
    });
    answered.await.expect("the thread's answer")
}

/// A pipe whose writing end each process of a group inherits as the
/// descriptor its `FD` names: its reading end reads to its end once no
/// process of the group is left.
fn group_pipe(command: &mut std::process::Command) -> (File, std::os::fd::OwnedFd) {
    use std::os::fd::AsRawFd as _;
    let (read, write) = nix::unistd::pipe().expect("a pipe");
    command.env("FD", write.as_raw_fd().to_string());
    (File::from(read), write)
}

/// The first line `pipe` gives, a pid, and the rest of the pipe.
fn first_pid(pipe: File) -> (i32, std::io::BufReader<File>) {
    use std::io::BufRead as _;
    let mut pipe = std::io::BufReader::new(pipe);
    let mut line = String::new();
    pipe.read_line(&mut line).expect("a line");
    (line.trim().parse().expect("a pid"), pipe)
}

/// Read `pipe` to its end: no process holds it any more.
fn to_its_end(mut pipe: impl std::io::Read) {
    let mut rest = Vec::new();
    pipe.read_to_end(&mut rest)
        .expect("the pipe read to its end");
}

/// Block until the child `pid` has ended, and leave it unwaited on, a
/// zombie: the system's `waitid` with `WNOWAIT`, which nix gives on Linux
/// alone.
fn until_ended_unwaited(pid: i32) {
    // SAFETY: siginfo_t is plain data, and zeroed is a valid value.
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: waitid writes only `info`, which it is given.
        let asked = unsafe {
            libc::waitid(
                libc::P_PID,
                pid as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOWAIT,
            )
        };
        if asked == 0 {
            return;
        }
        let e = std::io::Error::last_os_error();
        assert_eq!(e.raw_os_error(), Some(libc::EINTR), "waitid {pid}: {e}");
    }
}

/// The workers' contract with real processes and process-wrap
/// (`each-worker-starts-through-process-wrap@025fae162990`,
/// `workers-end-with-their-owner@292e869158d6`,
/// `nothing-detached@f807c7f5fcea`): the system's table gives a live
/// child's parent, start and arguments, and nothing of a zombie; the
/// sweep reaps a child that ended unwaited; a worker records itself
/// before its command runs; a worker leads a group of its own, dropping
/// it ends the whole group and its leader is reaped; what its leader left
/// in its group is ended once the leader ends; and a command at its limit
/// ends with its group. tokio's clock is paused: it moves only while no
/// blocking read holds it, so the limit comes once the group is there. It
/// makes this process the owner of its workers and binds their edge to
/// its runtime, which hold for the process's life, so it needs the
/// process of its own that cargo-nextest gives each test
/// (`each-tools-tests-run-under-cargo-nextest@e5955548c6c9`).
#[tokio::test(start_paused = true)]
async fn the_workers_against_real_processes() {
    use sluice::workers;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    let me = std::process::id() as i32;
    let host = Scratch::new("e2e-workers-host");
    let group_of = |p: i32| {
        nix::unistd::getpgid(Some(Pid::from_raw(p)))
            .unwrap()
            .as_raw()
    };

    // The system's table of a live child, then of a zombie.
    let before = workers::now();
    let mut sleep = Command::new("sleep");
    sleep.arg("30");
    let child = crate::support::child::spawn(sleep).unwrap();
    let pid = child.id() as i32;
    assert_eq!(sluice::protect::parent(pid), Some(me));
    let started = sluice::protect::started(pid).expect("the child's start");
    assert!((before..=workers::now()).contains(&started), "{started}");
    assert_eq!(
        sluice::protect::arguments(pid),
        Some(vec!["sleep".to_string(), "30".to_string()])
    );
    kill(Pid::from_raw(pid), nix::sys::signal::Signal::SIGKILL).unwrap();
    until_ended_unwaited(pid);
    assert_eq!(sluice::protect::started(pid), None, "a zombie runs no more");
    assert_eq!(sluice::protect::parent(pid), None, "a zombie runs no more");

    // The sweep at start reaps it, a child this image left unwaited.
    let (told, mut ended) = tokio::sync::mpsc::unbounded_channel();
    let owner = workers::own(host.path(), move || {
        let _ = told.send(());
    })
    .unwrap();
    let swept = workers::sweep(&owner);
    assert!(swept.reaped.contains(&pid), "{swept:?}");
    assert_eq!(
        kill(Pid::from_raw(pid), None),
        Err(Errno::ESRCH),
        "a zombie"
    );
    drop(child);
    workers::edge(tokio::runtime::Handle::current());

    // A worker's record, written before its command runs.
    let mut cat = workers::command("/bin/sh", "test");
    cat.args(["-c", "cat \"$0/$$\""]).arg(&owner.dir);
    let out = off(move || workers::output(&mut cat)).await.unwrap();
    assert!(out.status.success(), "{out:?}");
    let held: workers::Held = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        held,
        workers::Held {
            owner: owner.pid,
            owner_start: owner.start,
            what: "test".into()
        }
    );

    // A worker dropped while it runs.
    let mut leader = workers::command("/bin/sh", "test");
    leader
        .args(["-c", "sleep 600 & echo $! >&$FD; wait"])
        .stdin(Stdio::null());
    let (pipe, write) = group_pipe(&mut leader);
    let worker = off(move || workers::start(&mut leader, Duration::from_secs(1)))
        .await
        .unwrap();
    drop(write);
    let group = worker.id() as i32;
    let (left, pipe) = off(move || first_pid(pipe)).await;
    assert_eq!((group_of(group), group_of(left)), (group, group));
    drop(worker);
    ended.recv().await.expect("its owner said it ended");
    assert_eq!(
        kill(Pid::from_raw(group), None),
        Err(Errno::ESRCH),
        "a zombie"
    );
    off(move || to_its_end(pipe)).await;

    // A worker whose leader ends, leaving a process in its group.
    let mut leaves = workers::command("/bin/sh", "test");
    leaves
        .args(["-c", "sleep 600 & echo $! >&$FD"])
        .stdin(Stdio::null());
    let (pipe, write) = group_pipe(&mut leaves);
    let worker = off(move || workers::start(&mut leaves, Duration::from_secs(1)))
        .await
        .unwrap();
    drop(write);
    worker.keep();
    ended.recv().await.expect("its owner said it ended");
    off(move || to_its_end(pipe)).await;

    // A command at its limit: the clock moves once its group is there.
    let mut limited = workers::command("/bin/sh", "test");
    limited
        .args(["-c", "sleep 600 & echo $! >&$FD; wait"])
        .stdin(Stdio::null());
    let (pipe, write) = group_pipe(&mut limited);
    let there = tokio::task::spawn_blocking(move || first_pid(pipe));
    let ran = off(move || {
        workers::output_within(
            &mut limited,
            Duration::from_secs(60),
            Duration::from_secs(1),
        )
    });
    let (there, ran) = tokio::join!(there, ran);
    let (_, pipe) = there.unwrap();
    assert!(ran.unwrap().is_none(), "the command came before its limit");
    drop(write);
    off(move || to_its_end(pipe)).await;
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
    use crate::support::{moon_checks, run_to_its_end, Repo};
    use sluice_seams::Outcome;
    let state = Scratch::new("e2e-command-runner-state");
    std::env::set_var("XDG_STATE_HOME", state.path());
    let repo = Repo::new("e2e-command-runner");
    repo.write(
        "tools",
        // bash 4's case fall-through, as real toolchains print: sourced by a
        // bash 3 it stops the script before the export.
        "#!/bin/sh\necho 'echo setting up'\n\
         echo 'case x in x) true ;& y) true ;; esac'\n\
         echo 'export ENTERED=yes'\n",
    );
    let tools = repo.dir().join("tools");
    std::fs::set_permissions(&tools, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let checks = moon_checks(&repo.dir().join(".git"));

    let passes = command_tests("test -f README && test \"$ENTERED\" = yes", Some(&tools));
    let (_, report) = run_to_its_end(&checks, &run_request(&repo, "p1", passes));
    assert_eq!(report.tasks.len(), 1, "{report:?}");
    assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{report:?}");

    let fails = command_tests("exit 3", None);
    let (_, report) = run_to_its_end(&checks, &run_request(&repo, "p2", fails));
    assert_eq!(report.tasks[0].outcome, Outcome::Fail, "{report:?}");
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
    use crate::support::{moon_checks, run_to_its_end, Repo};
    use sluice::profiles::checks::{Checks, ENGINE_SOCKETS_VAR};
    use sluice_seams::{Limits, Network, Outcome, Refusals, RunReport, Source, Tests as _};
    let state = Scratch::new("e2e-sandbox-state");
    std::env::set_var("XDG_STATE_HOME", state.path());
    let repo = Repo::new("e2e-sandbox");
    let outside = Scratch::new("e2e-sandbox-outside");
    let short = Scratch::short();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let engine_port = crate::support::tcp_engine("HTTP/1.0 200 OK");
    let engine_socket = crate::support::engine(short.path(), "HTTP/1.0 200 OK");
    // The engine where the host's environment names it alone: its socket
    // and its TCP address.
    std::env::set_var(
        ENGINE_SOCKETS_VAR,
        format!("{}:tcp://127.0.0.1:{engine_port}", engine_socket.display()),
    );
    let checks = moon_checks(&repo.dir().join(".git"));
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
    let ran = |c: &Checks, req| -> (sluice_seams::RunHandle, RunReport) { run_to_its_end(c, &req) };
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
    let escape = format!("/usr/bin/touch {}/escaped", outside.path().display());
    let (run, report) = ran(&checks, request("p2", &escape, None, false));
    assert_eq!(report.tasks[0].outcome, Outcome::Fail);
    assert!(!outside.path().join("escaped").exists());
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
    let stamp = format!("touch {}/.last-used", outside.path().display());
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
    req.place.tmp = short.path().join("t");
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
    let workspace = crate::support::moon_workspace("e2e-sandbox-moon");
    let moon = moon_checks(&workspace.dir().join(".git"));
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
    use crate::support::{container, REFUSED};
    use sluice::profiles::checks::{
        end_containers, Checks, Endpoint, EngineTls, ENGINE_SOCKETS_VAR, PLACE_LABEL,
    };
    use sluice_seams::{Limits, Tests as _};

    let short = Scratch::short();
    let certs = Scratch::new("e2e-engine-certs");
    let place = sluice_seams::Place {
        name: "preview/0123456789ab".into(),
        path: short.path().join("checkout"),
        tmp: short.path().join("scratch"),
        env: BTreeMap::from([("SLUICE_PLACE".into(), "sluice-0a1b2c3d4e".into())]),
    };
    let tcp = |port, tls| Endpoint::Tcp {
        host: "127.0.0.1".into(),
        port,
        tls,
    };
    let unix = crate::support::containers_engine(short.path());
    let held_open = short.path().join("open");
    std::fs::create_dir_all(&held_open).unwrap();
    let open = crate::support::containers_engine(&held_open);
    open.keep_open();
    let plain = crate::support::tcp_containers_engine();
    let tls = crate::support::tls_containers_engine(certs.path());
    let client = EngineTls {
        verify: true,
        certs: certs.path().to_path_buf(),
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
            &short.path().join("common"),
            PathBuf::from("sluice"),
            instance(),
            crate::support::direct_programs(short.path()),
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
}
