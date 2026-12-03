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
