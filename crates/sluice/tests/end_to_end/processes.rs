//! See the module's line in `main.rs`.
//!
//! Each test here checks the real side of a seam: what real processes,
//! their groups and the sandbox do at each of the seam's calls. What
//! sluice decides at each call is a unit over the seam's fake, in the
//! module that holds the logic (`src/runs.rs`, `src/workers.rs`,
//! `src/profiles/checks.rs`). No test here waits a fixed time: each waits
//! on the fact, a lock let go or a file made.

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
    Runs::new(common, PathBuf::from(env!("CARGO_BIN_EXE_sluice")))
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
/// blocking read holds it, so the limit comes once the group is there.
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
    assert_eq!(workers::parent(pid), Some(me));
    let started = workers::started(pid).expect("the child's start");
    assert!((before..=workers::now()).contains(&started), "{started}");
    assert_eq!(
        workers::arguments(pid),
        Some(vec!["sleep".to_string(), "30".to_string()])
    );
    kill(Pid::from_raw(pid), nix::sys::signal::Signal::SIGKILL).unwrap();
    until_ended_unwaited(pid);
    assert_eq!(workers::started(pid), None, "a zombie runs no more");
    assert_eq!(workers::parent(pid), None, "a zombie runs no more");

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
