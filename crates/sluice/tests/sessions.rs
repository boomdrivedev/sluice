//! The host's session runs on a real filesystem: records beside the
//! host's blocks of ports, live while their run is under way, begun under
//! the host's lock. It needs no tool, so it is in the fast tier.

/// The parts of the tests' support that these tests take.
mod support {
    pub mod folders;
    pub mod kit;

    pub use folders::*;
    pub use kit::*;
}

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use sluice::runs::DirectSupervisors;
use sluice::sessions::{SessionRun, Sessions};

/// The session runs kept under `dir`, in a process that is starting none.
fn sessions(dir: &Path) -> Sessions {
    let supervisors = std::sync::Arc::new(DirectSupervisors::new(dir.join("direct")));
    Sessions::new(dir.join("sessions"), supervisors)
}

fn run(worktree: &str, run_dir: &Path) -> SessionRun {
    SessionRun {
        worktree: worktree.into(),
        place: format!("session/{worktree}"),
        branch: "bolt/x".into(),
        pid: std::process::id(),
        started: "2026-10-14T09:00:00Z".into(),
        run_dir: run_dir.to_path_buf(),
        command: None,
        tasks: Vec::new(),
    }
}

/// A run directory whose lock is held, as a supervisor holds it, until
/// the returned file is dropped.
fn supervised(dir: &Path, name: &str) -> (PathBuf, File) {
    let run_dir = dir.join(name);
    std::fs::create_dir_all(&run_dir).unwrap();
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(run_dir.join("lock"))
        .unwrap();
    lock.lock().unwrap();
    (run_dir, lock)
}

/// A session run is a file a reader finds with no sluice process
/// running, counted while its supervisor holds its run directory; its
/// end removes it.
#[test]
fn a_session_run_is_written_read_and_ended() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "sessions");
        let s = sessions(dir.as_path());
        assert!(s.running().unwrap().is_empty());
        let (da, _la) = supervised(dir.as_path(), "run-a");
        let (db, _lb) = supervised(dir.as_path(), "run-b");
        let a = run("/work/a", &da);
        let b = run("/work/b", &db);
        {
            let held = s.lock().unwrap();
            s.begin(&held, &a).unwrap();
            s.begin(&held, &b).unwrap();
        }
        assert_eq!(
            sessions(dir.as_path()).running().unwrap(),
            vec![a.clone(), b.clone()]
        );
        let file = dir.as_path().join("sessions/%2Fwork%2Fa.json");
        let on_disk: SessionRun = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(on_disk, a);
        s.end("/work/a").unwrap();
        assert!(!file.exists());
        assert_eq!(s.running().unwrap(), vec![b]);
        // Ending one never recorded is nothing.
        s.end("/work/none").unwrap();
    });
}

/// A running session run's tasks are kept on its record, the rest of it as
/// it was; keeping them for a run not recorded is nothing.
#[test]
fn a_session_runs_tasks_are_kept_on_its_record() {
    support::in_kit(|kit| {
        use sluice_seams::{TaskProgress, TaskState};
        let dir = support::folder(&kit, "sessions");
        let s = sessions(dir.as_path());
        let (da, _la) = supervised(dir.as_path(), "run-a");
        let mut a = run("/work/a", &da);
        a.command = Some("make e2e".into());
        {
            let held = s.lock().unwrap();
            s.begin(&held, &a).unwrap();
        }
        let tasks = vec![TaskProgress {
            target: "web:test".into(),
            state: TaskState::Running,
            started: None,
            ended: None,
            exit: None,
        }];
        s.keep_tasks("/work/a", &tasks).unwrap();
        a.tasks = tasks;
        assert_eq!(s.running().unwrap(), vec![a]);
        s.keep_tasks("/work/none", &[]).unwrap();
        assert_eq!(s.running().unwrap().len(), 1);
    });
}

/// A session run whose supervisor let go of its run directory no longer
/// counts against the bound, and the next start drops its record.
#[test]
fn a_session_run_whose_supervisor_is_gone_is_dropped() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "sessions-dead");
        let s = sessions(dir.as_path());
        let (dead_dir, dead) = supervised(dir.as_path(), "run-dead");
        s.begin(&s.lock().unwrap(), &run("/work/dead", &dead_dir))
            .unwrap();
        assert_eq!(s.running().unwrap().len(), 1);
        drop(dead);
        assert!(s.running().unwrap().is_empty());
        // A run directory that never had a supervisor is no run either.
        let never = dir.as_path().join("run-never");
        s.begin(&s.lock().unwrap(), &run("/work/never", &never))
            .unwrap();
        assert!(s.running().unwrap().is_empty());

        let (live_dir, _live_lock) = supervised(dir.as_path(), "run-live");
        let live = run("/work/live", &live_dir);
        s.begin(&s.lock().unwrap(), &live).unwrap();
        assert!(!dir.as_path().join("sessions/%2Fwork%2Fdead.json").exists());
        assert!(!dir.as_path().join("sessions/%2Fwork%2Fnever.json").exists());
        assert_eq!(s.running().unwrap(), vec![live]);
    });
}

/// A starter holds the host's lock across reading the count and recording
/// its run, so a second starter waits. The first holds the lock through a
/// file of its own, as another process would: a lock of one open file holds
/// off every other.
#[test]
fn a_session_run_is_begun_under_the_hosts_lock() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "sessions-lock");
        let first = sessions(dir.as_path());
        let held = first.lock().unwrap();
        let path = dir.clone();
        let waiter = std::thread::spawn(move || {
            let (run_dir, lock) = supervised(&path, "run-b");
            let s = sessions(&path);
            s.begin(&s.lock().unwrap(), &run("/work/b", &run_dir))
                .unwrap();
            let n = s.running().unwrap().len();
            drop(lock);
            n
        });
        assert!(
            !waiter.is_finished(),
            "began a session run under a lock the first starter holds"
        );
        drop(held);
        assert_eq!(waiter.join().unwrap(), 1);
    });
}
