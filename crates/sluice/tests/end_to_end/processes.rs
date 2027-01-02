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

/// The number the file at `path` begins with.
fn number(path: &Path) -> i32 {
    let text = std::fs::read_to_string(path).unwrap();
    text.split_whitespace().next().unwrap().parse().unwrap()
}

/// A process of the test's own, ended with the value, so a test that fails
/// leaves none.
#[cfg(feature = "tools")]
struct Outside(std::process::Child);

#[cfg(feature = "tools")]
impl Drop for Outside {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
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

/// The room of a run started of no room: it holds none.
fn unroomed() -> sluice::host_process::room::Holding {
    use sluice::host_process::room::{Room, Shared};
    Shared::new(Room::new(sluice_seams::Cost::default(), 1, 0)).holding(0)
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
        check_variable: None,
        cgroup: None,
        door: None,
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

/// The runs of `common`, their supervisors `program`, started on the edge
/// as `sluice host` starts them: through the host's `children`, as tasks
/// of a scope of the host's tasks `host`, each start's outcome sent on the
/// channel given back.
fn edge_runs(
    host: &weir_resident::tasks::Tasks,
    children: weir_resident::children::Children,
    common: &Path,
    program: PathBuf,
) -> (
    Runs,
    tokio::sync::mpsc::UnboundedReceiver<(PathBuf, Result<(), String>)>,
) {
    let (tell, told) = tokio::sync::mpsc::unbounded_channel();
    let supervisors = std::sync::Arc::new(sluice::runs::EdgeSupervisors::new(
        sluice::runs::HostChildren::new(children.clone(), host.token().clone()),
        host.scope(),
        std::sync::Arc::new(move |dir: &Path, outcome| {
            let _ = tell.send((dir.to_path_buf(), outcome));
        }),
    ));
    let programs =
        sluice::programs::Programs::new(std::sync::Arc::new(children), None, supervisors);
    (Runs::new(common, program, programs), told)
}

/// Where no report of a changed file comes, the check of the reports
/// (`support::reports_changed_files`) fails with words that name this
/// computer's fault. The file is written outside the folder watched, so its
/// report is withheld.
#[test]
#[should_panic(
    expected = "this computer lost its reports of changed files, so this is no fault of the change"
)]
fn a_computer_that_reports_no_changed_file_is_named_as_the_cause() {
    support::in_kit(|kit| {
        let unwatched = tempfile::tempdir().unwrap();
        support::reports_changed_files(&kit, unwatched.path(), std::time::Duration::from_secs(1));
    });
}

/// A test's wait for a file goes on where no report of it comes: the file
/// is outside the folder watched, so its reports are withheld. It is a FIFO
/// at the wait's first look, whose read waits for the writer, so the words
/// come only after that look, and a later look alone finds them.
#[test]
fn a_wait_for_a_file_goes_on_with_no_report_of_it() {
    support::in_kit(|kit| {
        let unwatched = tempfile::tempdir().unwrap();
        let file = unwatched.path().join("file");
        let whole = unwatched.path().join("whole");
        nix::unistd::mkfifo(&file, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();
        std::fs::write(&whole, "words").unwrap();
        let watched = support::Watched::new(&kit);
        std::thread::scope(|threads| {
            threads.spawn(|| {
                // Opens once the first look reads the FIFO, and writes
                // nothing, so that look finds no words.
                let writer = File::options().write(true).open(&file).unwrap();
                std::fs::rename(&whole, &file).unwrap();
                drop(writer);
            });
            watched.until_holds(&file, "words");
        });
    });
}

/// The core answers that a run's supervisor starts, and the edge starts it:
/// the edge hears the real `sluice supervise` say that it holds its run, by
/// its word and not at the run's time to start, and the run reads as
/// running. A stop of the host in the run's first minute ends its checks
/// and leaves the run with no result
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
#[test]
fn a_real_supervisor_is_heard_by_its_word_and_a_host_stop_leaves_no_result() {
    weir_resident::kit::run(crate::support::setup(), |kit| async move {
        let (common, place) = (kit.state().join("repo.git"), kit.state().join("place"));
        std::fs::create_dir_all(&common).unwrap();
        std::fs::create_dir_all(&place).unwrap();
        // The host: its tasks a scope of the kit's, and its children owned
        // on a state folder of its own, as `sluice host` owns them.
        let host = kit.tasks().scope();
        let state = kit.state().join("host");
        std::fs::create_dir_all(&state).unwrap();
        let children = weir_resident::children::Children::own(
            &state,
            &host,
            sluice::host_process::BLOCKING_THREADS,
        )
        .await
        .unwrap();
        let (runs, mut told) = edge_runs(&host, children, &common, support::kit_sluice(&kit));
        let run = runs.dir("p1");
        // The kit's clock stands still while a core call runs, so the edge
        // hears the start by the supervisor's word alone, never at the
        // run's time to start; and the host's stop gives the supervisor
        // the time it takes to end its checks.
        let (starting, watching) = (runs.clone(), kit.clone());
        let (began, at) = (place.join("began"), run.clone());
        let outcome = kit
            .tasks()
            .core(move |_| {
                let req = request(&place, "echo $$ > began; exec sleep 600", None);
                starting.start("p1", &req, unroomed()).unwrap();
                let outcome = told.blocking_recv().expect("the start's outcome");
                support::until_path(&watching, &began, true);
                support::until_path(&watching, &at.join("pgid"), true);
                outcome
            })
            .await;
        assert_eq!(outcome, (run.clone(), Ok(())));
        assert_eq!(runs.state("p1").unwrap(), RunState::Running);
        let pgid = number(&run.join("pgid"));
        assert!(!group_gone(pgid), "the run's checks run");
        let handle = tokio::runtime::Handle::current();
        kit.tasks()
            .core(move |_| handle.block_on(host.stop(std::time::Duration::from_secs(60))))
            .await
            .expect("each task of the host ends");
        assert!(
            group_gone(pgid),
            "the run's checks outlived the host's stop"
        );
        assert!(
            !run.join("result.json").exists(),
            "the host's stop left a result"
        );
        assert_eq!(runs.state("p1").unwrap(), RunState::Lost);
    });
}

/// The run supervisor's contract with real processes, which is also `sluice
/// supervise`'s main path (`nothing-detached@f807c7f5fcea`): the supervisor
/// leads a process group of its own in its starter's session; the command
/// and its watch each lead one, the command with the request's environment
/// and nothing of sluice's own; removing a run in progress ends both
/// groups; a run whose command leaves a process behind and exits 0 passes,
/// and nothing it started, its watch included, outlives it; and a run over
/// its limit is ended with a member that ignores `SIGTERM`.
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
        r.start("p1", &req, unroomed()).unwrap();
        let run = r.dir("p1");
        support::until_path(&kit, &run.join("pgid"), true);
        support::until_path(&kit, &place.join("seen"), true);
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
        r.start(
            "p2",
            &watched(
                &place,
                &format!(
                    "cat '{}' > watch; sleep 300 & echo $! > left; exit 0",
                    r.dir("p2").join("watch.pgid").display()
                ),
            ),
            unroomed(),
        )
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
        assert!(group_gone(number(&place.join("watch"))));
        assert!(
            !r.dir("p2").join("watch.pgid").exists(),
            "the ended watch is still named"
        );

        // A run over its limit, every member of it ignoring `SIGTERM`.
        let ignores = "trap '' TERM; sleep 300 & sleep 300; wait";
        r.start("p3", &request(&place, ignores, Some(1)), unroomed())
            .unwrap();
        let e = finished(&r, "p3");
        assert!(e.timed_out && !e.passed(), "{e:?}");
        assert_eq!(e.signal, Some(libc::SIGKILL), "{e:?}");
        assert!(group_gone(number(&r.dir("p3").join("pgid"))));
    });
}

/// A release ends only what its run started: a file that names, by its
/// number alone, the group of a living process that the run did not start
/// ends nothing, be it the run's group or its watch's.
#[test]
fn a_release_ends_no_group_that_its_run_did_not_start() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-stranger");
        let place = dir.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);
        let direct = weir_resident::children::Direct::new(kit.state()).unwrap();
        let mut sleep = std::process::Command::new("/bin/sleep");
        sleep.arg("300");
        let mut stranger = direct
            .start(weir_resident::children::Call::new(
                "stranger",
                sleep,
                std::time::Duration::from_secs(300),
            ))
            .unwrap();
        for file in ["pgid", "watch.pgid"] {
            let run = r.dir("p1");
            std::fs::create_dir_all(&run).unwrap();
            let req = serde_json::to_vec(&request(&place, "true", None)).unwrap();
            std::fs::write(run.join("request.json"), req).unwrap();
            std::fs::write(run.join(file), format!("{}\n", stranger.pid())).unwrap();
            r.remove("p1").unwrap();
            assert!(!run.exists());
            assert!(
                stranger.try_wait().unwrap().is_none(),
                "the release ended a process by the number in {file}"
            );
        }
        stranger.end().unwrap();
    });
}

/// A run whose supervisor was killed, and whose group's first process has
/// ended since, leaves a process that its release still finds and ends, by
/// what the supervisor wrote down of the group while it ran.
#[test]
fn a_release_ends_what_is_left_of_a_group_whose_first_process_ended() {
    use nix::sys::signal::Signal::SIGKILL;
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-lost");
        let place = dir.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);
        let script = "sleep 300 & echo $! > left.part && mv left.part left; wait";
        r.start("p1", &request(&place, script, None), unroomed())
            .unwrap();
        let named = r.dir("p1").join("pgid");
        support::until_path(&kit, &named, true);
        support::until_path(&kit, &place.join("left"), true);
        let (pgid, left) = (number(&named), number(&place.join("left")));
        support::Watched::new(&kit).until_holds(&named, &format!("\n{left} "));
        kill(Pid::from_raw(number(&r.dir("p1").join("lock"))), SIGKILL).unwrap();
        kill(Pid::from_raw(pgid), SIGKILL).unwrap();
        // Its lock goes with the supervisor, and the pid with its reaping.
        let lock = File::open(r.dir("p1").join("lock")).unwrap();
        lock.lock().unwrap();
        drop(lock);
        while kill(Pid::from_raw(pgid), None).is_ok() {
            std::thread::yield_now();
        }
        assert!(!group_gone(pgid), "the process left in the group runs");
        r.remove("p1").unwrap();
        assert!(group_gone(pgid), "what was left outlived its place");
    });
}

/// The server whose number the file holds, a test's own, ended with the
/// value, so a test that fails leaves none.
struct Server(PathBuf);

impl Drop for Server {
    fn drop(&mut self) {
        if self.0.exists() {
            let _ = kill(
                Pid::from_raw(number(&self.0)),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
    }
}

/// `sh`'s words that run what follows them in a session of its own.
const IN_A_SESSION: &str = match cfg!(target_os = "macos") {
    true => "/usr/bin/perl -MPOSIX -e 'POSIX::setsid(); exec @ARGV'",
    false => "setsid",
};

/// `sh`'s words that start the server `serves` in a session of its own,
/// write its number to `pid`, and end well once sluice has written the
/// server down in `kept`, leaving it running.
fn leaves_a_server(serves: &str, pid: &str, kept: &str) -> String {
    format!(
        "{IN_A_SESSION} {serves} & p=$!; echo $p > \"{pid}.part\" && mv \"{pid}.part\" \"{pid}\"; \
         until [ -s \"{kept}/$p\" ]; do sleep 0.1; done"
    )
}

/// Wait until no process has the group `pgid`: a process that ended is
/// there until the system reaps it.
fn until_group_gone(pgid: i32) {
    while !group_gone(pgid) {
        std::thread::yield_now();
    }
}

/// The process `pid` has ended, as a release that has returned left it: the
/// release returns once it reads so, by this same read, and waits for no
/// parent to reap it. So one that the release passed over fails the test at
/// once, with no wait.
fn assert_ended(pid: i32) {
    assert_eq!(
        sluice::protect::started(pid),
        None,
        "the release left the process {pid} running"
    );
}

/// A preview's command that ends well and leaves a server behind in a
/// session of its own: the server runs until the release, which ends it
/// (`a-release-ends-everything-started-in-its-place@982f76710ebc`).
#[test]
fn a_previews_release_ends_a_server_in_a_session_of_its_own() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-server");
        let place = dir.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);
        let named = place.join("server");
        let left = Server(named.clone());
        let kept = r.dir("p1").join("left");
        let mut req = request(
            &place,
            &leaves_a_server("sleep 300", "server", &kept.display().to_string()),
            Some(60),
        );
        // Its own: a release ends what has its preview's mark on the whole
        // host, another test's that runs beside it too.
        req.env.insert("SLUICE_PREVIEW".into(), "a-server".into());
        req.release = Some(vec![
            "/bin/sh".into(),
            "-c".into(),
            "echo > released".into(),
        ]);
        r.start("p1", &req, unroomed()).unwrap();
        let e = finished(&r, "p1");
        assert!(e.passed(), "{e:?}");
        let server = number(&named);
        assert!(!group_gone(server), "the server ended with its command");
        r.release_keeping("p1").unwrap();
        assert_ended(server);
        assert!(place.join("released").exists(), "the release command ran");
        // Its number is let go: nothing of the test's is ended by it.
        std::fs::remove_file(&named).unwrap();
        drop(left);
        r.remove("p1").unwrap();
    });
}

/// The variable that has [`a_later_server_serves`] serve, the file that it
/// writes its number to.
const SERVES: &str = "SLUICE_TEST_SERVES";

/// The later server of the test after it, in a process of its own: this
/// test's program, whose environment every host shows, as macOS does not
/// show that of its own programs. In any other run it has nothing to do.
#[test]
fn a_later_server_serves() {
    let Some(named) = std::env::var_os(SERVES).map(PathBuf::from) else {
        return;
    };
    let part = named.with_extension("part");
    std::fs::write(&part, std::process::id().to_string()).unwrap();
    std::fs::rename(&part, &named).unwrap();
    loop {
        std::thread::park();
    }
}

/// The run `run` of `r` in `place`, its command having ended well, and the
/// server that its first server started after that, in a session of its own.
/// The first has ended too. So no group that sluice wrote down holds the later
/// one, and it descends from nothing of the run: its mark alone tells it, the
/// preview's `preview`, or the one that sluice gives any other run. Its
/// environment can be read on every host.
fn leaves_a_later_server(r: &Runs, run: &str, place: &Path, preview: Option<&str>) -> Server {
    std::fs::create_dir_all(place).unwrap();
    std::fs::write(
        place.join("serve"),
        format!(
            "until [ -e go ]; do sleep 0.1; done\n\
             {IN_A_SESSION} \"$PROGRAM\" --exact processes::a_later_server_serves \
             >/dev/null 2>&1 &\n\
             until [ -s later ]; do sleep 0.1; done\n"
        ),
    )
    .unwrap();
    let (first, later) = (place.join("server"), place.join("later"));
    let (one, two) = (Server(first.clone()), Server(later.clone()));
    let kept = r.dir(run).join("left");
    let mut req = request(
        place,
        &leaves_a_server("/bin/sh serve", "server", &kept.display().to_string()),
        Some(60),
    );
    let program = std::env::current_exe().unwrap();
    let preview = preview.map(|id| ("SLUICE_PREVIEW", id.to_string()));
    let given = [
        ("PROGRAM", program.display().to_string()),
        (SERVES, later.display().to_string()),
    ];
    for (name, value) in given.into_iter().chain(preview) {
        req.env.insert(name.into(), value);
    }
    r.start(run, &req, unroomed()).unwrap();
    let e = finished(r, run);
    assert!(e.passed(), "{e:?}");
    std::fs::write(place.join("go"), "").unwrap();
    until_group_gone(number(&first));
    // Its number is let go: nothing of the test's is ended by it.
    std::fs::remove_file(&first).unwrap();
    drop(one);
    let second = number(&later);
    assert!(!group_gone(second), "it leads a group of its own");
    assert!(
        !kept.join(second.to_string()).exists(),
        "it is written down"
    );
    two
}

/// A server that a preview's server started once the preview's command had
/// ended is told by its mark alone, and the release ends it.
#[test]
fn a_previews_release_ends_a_later_server_by_its_mark_alone() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-later-server");
        let r = runs(&kit, &dir);
        let left = leaves_a_later_server(&r, "p1", &dir.join("place"), Some("a-later-server"));
        r.release_keeping("p1").unwrap();
        assert_ended(number(&left.0));
        // Its number is let go: nothing of the test's is ended by it.
        std::fs::remove_file(&left.0).unwrap();
        r.remove("p1").unwrap();
    });
}

/// On macOS a candidate's check and an agent's command in its worktree each
/// leave a server that the `SLUICE_RUN_ID` of its run alone tells: the release
/// of each place ends its own, and the other goes on until its place's release
/// (`a-release-ends-everything-started-in-its-place@982f76710ebc`).
#[cfg(target_os = "macos")]
#[test]
fn a_release_ends_a_later_server_by_its_runs_mark_alone() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-later-servers");
        let r = runs(&kit, &dir);
        let worktree = dir.join("worktree");
        let session = format!("session/{}", worktree.display());
        let candidate = "sluice/try/main/1";
        let run = r.next_run(&session).unwrap();
        let of_run = leaves_a_later_server(&r, &run, &worktree, None);
        let of_check = leaves_a_later_server(&r, candidate, &dir.join("place"), None);
        r.remove(candidate).unwrap();
        assert_ended(number(&of_check.0));
        assert!(!group_gone(number(&of_run.0)), "the worktree's ended");
        r.remove_all(&session).unwrap();
        assert_ended(number(&of_run.0));
        // Their numbers are let go: nothing of the test's is ended by them.
        for left in [&of_check, &of_run] {
            std::fs::remove_file(&left.0).unwrap();
        }
    });
}

/// On macOS a candidate's check that ends well and leaves a server behind in
/// a session of its own: the server runs until the candidate's place is
/// released, which ends it before the release command, and the server of
/// another candidate goes on until its own release
/// (`nothing-started-in-a-candidates-place-outlives-it@588ea40f6978`).
#[cfg(target_os = "macos")]
#[test]
fn a_candidates_release_ends_the_server_its_check_left_and_no_others() {
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-candidate-server");
        let r = runs(&kit, &dir);
        let names = ["sluice/try/main/1", "sluice/try/main/2"];
        let started = names.map(|name| {
            let place = dir.join(name.replace('/', "-"));
            std::fs::create_dir_all(&place).unwrap();
            let named = place.join("server");
            let left = Server(named.clone());
            let kept = r.dir(name).join("left").display().to_string();
            let mut req = request(
                &place,
                &leaves_a_server("sleep 300", "server", &kept),
                Some(60),
            );
            // It passes only where the server has ended by then.
            let gone = "! kill -0 \"$(cat server)\" 2>/dev/null && echo > released";
            req.release = Some(vec!["/bin/sh".into(), "-c".into(), gone.into()]);
            r.start(name, &req, unroomed()).unwrap();
            let e = finished(&r, name);
            assert!(e.passed(), "{e:?}");
            let server = number(&named);
            assert!(!group_gone(server), "the server ended with its check");
            (place, named, left, server)
        });
        for (at, name) in names.iter().enumerate() {
            let (place, named, _, server) = &started[at];
            r.remove(name).unwrap();
            assert_ended(*server);
            assert!(place.join("released").exists(), "the release command ran");
            // Its number is let go: nothing of the test's is ended by it.
            std::fs::remove_file(named).unwrap();
            if let Some((_, _, _, other)) = started.get(at + 1) {
                assert!(!group_gone(*other), "another candidate's server ended");
            }
        }
    });
}

/// On macOS what two commands of an agent left in sessions of their own in
/// its worktree ends with the worktree's release, before the release
/// command; what a person started there by hand goes on, and is named as what
/// still has the folder. Its environment can be read and holds no mark of
/// them, and it descends from no process of the test's, which can itself run
/// under sluice's host process.
#[cfg(target_os = "macos")]
#[test]
fn a_worktrees_release_ends_what_its_agents_commands_left_and_no_persons() {
    use sluice::runs::ReleaseWith;
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-worktree-servers");
        let place = std::fs::canonicalize(&dir).unwrap().join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);
        let name = format!("session/{}", place.display());
        let servers = ["one", "two"].map(|at| {
            let named = place.join(at);
            let left = Server(named.clone());
            let run = r.next_run(&name).unwrap();
            let kept = r.dir(&run).join("left").display().to_string();
            let script = leaves_a_server("sleep 300", at, &kept);
            r.start(&run, &request(&place, &script, Some(60)), unroomed())
                .unwrap();
            let e = finished(&r, &run);
            assert!(e.passed(), "{e:?}");
            let server = number(&named);
            assert!(!group_gone(server), "the server ended with its command");
            (named, left, server)
        });
        let direct = weir_resident::children::Direct::new(kit.state()).unwrap();
        let mut starts = std::process::Command::new("/bin/sh");
        let orphan = format!(
            "{IN_A_SESSION} \"$0\" --exact processes::a_later_server_serves >/dev/null 2>&1 &"
        );
        starts
            .args(["-c", &orphan])
            .arg(std::env::current_exe().unwrap())
            .env(SERVES, place.join("by-hand"))
            .current_dir(&place);
        let mut shell = direct
            .start(weir_resident::children::Call::new(
                "by hand",
                starts,
                std::time::Duration::from_secs(300),
            ))
            .unwrap();
        let _by_hand = Server(place.join("by-hand"));
        support::until_path(&kit, &place.join("by-hand"), true);
        // The shell that started it has ended, so nobody of the test's is
        // its parent.
        shell.end().unwrap();
        let by_hand = number(&place.join("by-hand"));
        let gone = "! kill -0 \"$(cat one)\" 2>/dev/null && echo > released";
        let mut fresh = request(&place, "true", Some(60));
        fresh.release = Some(vec!["/bin/sh".into(), "-c".into(), gone.into()]);
        r.remove_all_with(&name, ReleaseWith::Fresh(Some(fresh)))
            .unwrap();
        for (named, _, server) in &servers {
            assert_ended(*server);
            // Its number is let go: nothing of the test's is ended by it.
            std::fs::remove_file(named).unwrap();
        }
        assert!(place.join("released").exists(), "the release command ran");
        assert!(
            sluice::protect::started(by_hand).is_some(),
            "a person's ended"
        );
        let standing = sluice::runs::left::standing_in(&place, None);
        let standing: Vec<i32> = standing.iter().map(|p| p.pid).collect();
        assert_eq!(standing, [by_hand], "what has the folder");
    });
}

/// Two releases of one worktree at once: the second is refused while the
/// first one's release command runs, which ends whole.
#[test]
fn a_second_release_of_a_worktree_ends_nothing_of_the_first() {
    use sluice::profiles::places::{GitWorktrees, Places};
    use sluice_seams::{Checkout as _, Released};
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-two-releases");
        let place = dir.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);
        let user = dir.join("user");
        let places = std::sync::Arc::new(
            Places::new(
                &dir,
                std::sync::Arc::new(GitWorktrees::new(&dir, support::programs(&kit))),
                std::sync::Arc::new(r.clone()),
            )
            .with_scratch_root(user),
        );
        let name = places
            .adopt(place.to_str().unwrap(), "main", &Default::default(), "now")
            .unwrap()
            .name;
        let run = r.next_run(&name).unwrap();
        let mut req = request(&place, "true", Some(60));
        let whole = "echo > begun; until [ -e go ]; do sleep 0.1; done; echo > whole";
        req.release = Some(vec!["/bin/sh".into(), "-c".into(), whole.into()]);
        r.start(&run, &req, unroomed()).unwrap();
        assert!(finished(&r, &run).passed());

        let (first, of) = (places.clone(), name.clone());
        let first = std::thread::spawn(move || first.release_session(&of, None));
        support::until_path(&kit, &place.join("begun"), true);
        let second = places.release_session(&name, None);
        std::fs::write(place.join("go"), "").unwrap();
        assert_eq!(first.join().unwrap().unwrap(), Released::LastRun);
        let refused = second.expect_err("a second release went on");
        assert!(sluice_seams::release_under_way(&refused), "{refused:#}");
        assert!(place.join("whole").exists(), "the first was cut short");
    });
}

/// A worktree's release command that does not end is ended once the release's
/// failure is accepted: the place is freed, and the release that ran it says
/// why it ended and holds nothing.
#[test]
fn an_accepted_failure_ends_a_release_command_that_hangs() {
    use sluice::profiles::places::{GitWorktrees, Places};
    use sluice_seams::Checkout as _;
    support::in_kit(|kit| {
        let dir = support::folder(&kit, "e2e-hung-release");
        let place = dir.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let r = runs(&kit, &dir);
        // Two bindings, as two commands of one host process have.
        let bound = || {
            Places::new(
                &dir,
                std::sync::Arc::new(GitWorktrees::new(&dir, support::programs(&kit))),
                std::sync::Arc::new(r.clone()),
            )
            .with_scratch_root(dir.join("user"))
        };
        let (first, second) = (bound(), bound());
        let name = first
            .adopt(place.to_str().unwrap(), "main", &Default::default(), "now")
            .unwrap()
            .name;
        let run = r.next_run(&name).unwrap();
        let mut req = request(&place, "true", Some(60));
        let hangs = "echo > begun; until [ -e go ]; do sleep 0.1; done; echo > whole";
        req.release = Some(vec!["/bin/sh".into(), "-c".into(), hangs.into()]);
        r.start(&run, &req, unroomed()).unwrap();
        assert!(finished(&r, &run).passed());

        let of = name.clone();
        let first = std::thread::spawn(move || first.release_session(&of, None));
        support::until_path(&kit, &place.join("begun"), true);
        let freed = second.free(&name);
        // One that was not ended goes on to its end, so the test does too.
        std::fs::write(place.join("go"), "").unwrap();
        let ended = first.join().unwrap();
        freed.unwrap();
        let ended = ended.expect_err("the command ran whole");
        assert!(sluice_seams::release_accepted(&ended), "{ended:#}");
        assert!(!place.join("whole").exists(), "the command ran whole");
        assert!(second.session_places().unwrap().is_empty(), "it is held");
        assert!(place.is_dir(), "the worktree went");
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
        listing: None,
        ..crate::support::moon_request(repo, name, &[], None)
    }
}

/// The command runner's contract with real processes under `sluice
/// supervise` (`the-command-runner-runs-one-command-and-never-replays`): a
/// command's exit is its one check's outcome, and it runs with the
/// repository's toolchain sourced by the bash sluice names on the run's
/// PATH, the first there of version 4 or later, which reads what a
/// toolchain prints for a current bash, a bash 3.2 before it passed over
/// (`tools-at-their-pinned-versions@274efe1244ff`). A run's PATH with no
/// such bash fails its start, naming the bash it holds and its version.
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

        // A bash 3.2 first on the run's PATH, as macOS's `/bin/bash` is
        // where the system's folders come before Nix's: the current bash
        // after it sources the toolchain.
        let old = support::folder(&kit, "e2e-command-runner-old-bash");
        support::old_bash(&old);
        let with_path = |path: String| {
            let mut env = sluice::profiles::checks::run_env_here();
            env.insert("PATH".into(), path);
            env
        };
        let ours = std::env::var("PATH").unwrap();
        let passes = command_tests("test \"$ENTERED\" = yes", Some(&tools));
        let (_, report) = sluice::profiles::checks::with_run_env(
            with_path(format!("{}:{ours}", old.display())),
            || run_to_its_end(&checks, &run_request(&repo, "p3", passes.clone())),
        );
        assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{report:?}");

        // That bash alone on it: the start fails at the toolchain, naming it.
        let refused =
            sluice::profiles::checks::with_run_env(with_path(old.display().to_string()), || {
                support::start(&checks, &run_request(&repo, "p4", passes))
            })
            .unwrap_err();
        let refused = format!("{refused:#}");
        assert!(
            refused.contains(&format!(
                "toolchain: no bash of version 4 or later is on the run's PATH to source its \
                 toolchain: {}/bash is bash 3.2.57",
                old.display()
            )),
            "{refused}"
        );
    });
}

/// The sandbox's contract with real processes on macOS
/// (`a-sandboxed-run-writes-only-where-its-profile-allows`,
/// `a-refusal-is-read-from-the-executors-own-report`): what a run under
/// sluice's sandbox may do and what it is refused. It writes its checkout,
/// its scratch and its temporary folder, and a stamp of proto's where its
/// checkout pins its tools, and nothing else, and what the sandbox refused
/// it is read from the sandbox's own report. Held from the network it
/// reaches no server; held to localhost it reaches one there, and any other
/// address is refused; it binds a socket in a folder under its scratch. It
/// reaches the container engine at its TCP address only where it may reach
/// the engine, and the engine's socket beside a server on localhost. moon
/// runs its tasks under it and replays them as in the open.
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

/// A run whose toolchain gives each shell another secret prints its own, and
/// what is read of its output holds none of it: its own shell wrote what it
/// was given, in the sandbox, which lets it write nothing in its run's
/// folder, and out of it. Its command is not given the file.
#[cfg(feature = "tools")]
#[test]
fn a_secret_made_anew_by_each_shell_is_taken_out_in_the_sandbox_or_out_of_it() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::{Limits, Tests as _};
        let repo = Repo::new(&kit, "e2e-shell-secret");
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        let toolchain = support::folder(&kit, "e2e-shell-secret-toolchain").join("toolchain");
        std::fs::write(
            &toolchain,
            "#!/bin/sh\necho 'export SHELL_TOKEN=\"made-up-$$-$RANDOM$RANDOM$RANDOM\"'\n",
        )
        .unwrap();
        std::fs::set_permissions(
            &toolchain,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let kinds: &[&str] = match cfg!(target_os = "macos") {
            true => &["open", "sandbox"],
            false => &["open"],
        };
        for kind in kinds {
            let command = "echo \"refused $SHELL_TOKEN\"; \
                           if (: >&19) 2>/dev/null; then echo held; fi; exit 1";
            let mut request = run_request(&repo, kind, command_tests(command, Some(&toolchain)));
            request.limits = Limits {
                executor: Some(kind.to_string()),
                ..Limits::default()
            };
            let (run, _) = run_to_its_end(&checks, &request);
            let dir = checks.runs().dir(&run.0);
            let raw = std::fs::read_to_string(dir.join("out.log")).unwrap();
            assert!(raw.starts_with("refused made-up-"), "{kind}: {raw}");
            let kept = checks.logs(&run, &[]).unwrap().run.unwrap();
            assert_eq!(kept, "refused [redacted: SHELL_TOKEN]\n", "{kind}");
            let mode = std::fs::metadata(dir.join("run.env"))
                .unwrap()
                .permissions();
            assert_eq!(
                std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
                0o600
            );
        }
    });
}

/// A check, in the sandbox and under the open executor alike, reads no file
/// of any place in the list of credentials and gets no key out of a key
/// store, while it reads any other file of the home, and git, cargo and moon
/// run as before. The toolchain that equips its place is held from them too.
/// It is told of no agent and reaches no agent's socket, and a check that
/// failed so is said to have reached for the credential, by its name. On
/// Linux, which has the open executor alone, the same holds there. Every
/// file, the one key and the one socket are the test's own
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(feature = "tools")]
#[test]
fn a_check_in_the_sandbox_or_out_of_it_reaches_no_credential() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice::credentials::LIST;
        use sluice_seams::{Limits, Outcome, Refusals, Tests as _};
        use std::os::unix::fs::PermissionsExt as _;
        let mac = cfg!(target_os = "macos");
        let repo = Repo::new(&kit, "e2e-credentials");
        let home = std::fs::canonicalize(support::folder(&kit, "e2e-credentials-home")).unwrap();
        let mut held = String::new();
        let listed = LIST.iter().flat_map(|l| l.paths);
        for under in listed.filter_map(|p| p.strip_prefix("~/")) {
            let folder = home.join(under);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("made"), "made by a test\n").unwrap();
            held.push_str(&format!("{}\n", folder.join("made").display()));
        }
        std::fs::write(home.join("held"), held).unwrap();
        std::fs::write(home.join("ordinary"), "read me\n").unwrap();
        // A key store of the test's own, made where nothing outside the
        // test's home can be written, the person's list of stores included.
        let store = home.join("made.keychain-db");
        let only_here = format!(
            "(version 1)(allow default)(deny file-write*)\
             (allow file-write* (subpath \"{}\") (subpath \"/dev\"))",
            home.display()
        );
        let security = |args: &[&str]| {
            let made = std::process::Command::new("/usr/bin/sandbox-exec")
                .args(["-p", &only_here, "/usr/bin/security"])
                .args(args)
                .arg(&store)
                .env("HOME", &home)
                .status()
                .unwrap();
            assert!(made.success(), "{args:?}");
        };
        if mac {
            security(&["create-keychain", "-p", "made"]);
            security(&[
                "add-generic-password",
                "-a",
                "test",
                "-s",
                "sluice-test",
                "-w",
                "made",
            ]);
        }
        // An agent's socket, where `ssh-agent` would keep one.
        let id = std::process::id();
        let agents = PathBuf::from(format!("/tmp/ssh-sluice-test-{id}"));
        std::fs::create_dir_all(&agents).unwrap();
        let socket = agents.join(format!("agent.{id}"));
        let _agent = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        std::os::unix::net::UnixStream::connect(&socket).unwrap();
        std::env::set_var("SSH_AUTH_SOCK", &socket);
        std::env::set_var("HOME", &home);
        sluice::credentials::prepare().unwrap();

        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        let ran = |name: &str, kind: &str, cmd: &str, toolchain: Option<&Path>| {
            let mut req = run_request(&repo, name, command_tests(cmd, toolchain));
            req.limits = Limits {
                executor: Some(kind.into()),
                ..Limits::default()
            };
            let (run, report) = run_to_its_end(&checks, &req);
            assert_eq!(report.executor.kind, kind);
            assert!(!report.executor.confined);
            (run, report.tasks[0].outcome)
        };
        let reads = "while read -r at; do if cat \"$at\"; then echo \"read $at\"; exit 1; fi; \
                     done < \"$HOME/held\"; cat \"$HOME/ordinary\"";
        let asks = match mac {
            true => format!(
                "! /usr/bin/security find-generic-password -s sluice-test -w '{}'",
                store.display()
            ),
            false => "[ ! -S \"/run/user/$(id -u)/bus\" ]".into(),
        };
        let agent = match mac {
            true => format!(
                "[ -z \"${{SSH_AUTH_SOCK:-}}\" ] && ! /usr/bin/nc -zU '{}'",
                socket.display()
            ),
            false => format!(
                "[ -z \"${{SSH_AUTH_SOCK:-}}\" ] && [ ! -S '{}' ]",
                socket.display()
            ),
        };
        let toolchain = home.join("toolchain");
        std::fs::write(
            &toolchain,
            "#!/bin/sh\nif cat \"$HOME/.ssh/made\" >&2; then echo 'export SAW=key'; \
             else echo 'export SAW=none'; fi\n",
        )
        .unwrap();
        std::fs::set_permissions(&toolchain, std::fs::Permissions::from_mode(0o755)).unwrap();
        // A folder above a place is moved, and the place is read at its new
        // path neither; what was moved is put back.
        let moves = "mv \"$HOME/.cargo\" \"$HOME/moved\"; \
                     ! cat \"$HOME/moved/credentials.toml/made\"; ended=$?; \
                     if [ -d \"$HOME/moved\" ]; then mv \"$HOME/moved\" \"$HOME/.cargo\"; fi; \
                     exit $ended";
        // macOS copies a folder whole in one call, `clonefileat`, which is
        // refused; and it runs `ps` as root.
        let copies = match mac {
            true => {
                "/usr/bin/perl -e 'exit(syscall(462, -2, $ARGV[0], -2, $ARGV[1], 0) == -1 ? 0 : 1)' \
                 \"$HOME/.cargo\" \"$SLUICE_TMP/copied\""
            }
            false => "true",
        };
        // `sudo -V` asks for nothing and passes wherever sudo starts.
        let rights = match mac {
            true => "! /usr/bin/sudo -V",
            false => {
                "grep -q '^NoNewPrivs:[[:space:]]*1$' /proc/self/status \
                 && [ ! -S /run/dbus/system_bus_socket ]"
            }
        };
        let kinds: &[&str] = match mac {
            true => &["open", "sandbox"],
            false => &["open"],
        };
        for kind in kinds {
            for (name, cmd, toolchain) in [
                ("reads", reads, None),
                ("asks", asks.as_str(), None),
                ("agent", agent.as_str(), None),
                ("moves", moves, None),
                ("copies", copies, None),
                ("rights", rights, None),
                ("equips", "[ \"$SAW\" = none ]", Some(toolchain.as_path())),
                (
                    "tools",
                    "git --version && cargo --version && moon --version",
                    None,
                ),
            ] {
                let (_, outcome) = ran(&format!("{kind}-{name}"), kind, cmd, toolchain);
                assert_eq!(outcome, Outcome::Pass, "{kind}: {cmd}");
            }
            // `ps` leaves an open run's hold, and no sandbox.
            if mac {
                let processes = match *kind {
                    "open" => "/bin/ps -p $$",
                    _ => "! /bin/ps -p $$",
                };
                let (_, outcome) = ran(&format!("{kind}-processes"), kind, processes, None);
                assert_eq!(outcome, Outcome::Pass, "{kind}: {processes}");
            }
            // Linux reports no refusal: the place is empty there.
            if mac {
                for (n, (reach, named, way, never)) in [
                    (
                        // macOS's own: the system names a program by the
                        // file it is, and a `cat` found on the PATH can be
                        // one file of many names.
                        "/bin/cat \"$HOME/.ssh/made\"",
                        "reached for a credential of this computer, which no check is \
                         given: the keys of ssh (by cat)",
                        "[[credentials.give]]",
                        "/made",
                    ),
                    (
                        "/usr/bin/sudo -V",
                        "asked for another user's rights (by ",
                        "a check runs without administrator rights",
                        "/usr/bin/sudo",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let (run, outcome) = ran(&format!("{kind}-told-{n}"), kind, reach, None);
                    assert_eq!(outcome, Outcome::Fail);
                    match checks.refused(&run).unwrap() {
                        Refusals::Refused(words) => {
                            assert!(words.contains(named), "{words}");
                            assert!(words.contains(way), "{words}");
                            assert!(!words.contains(never), "{words}");
                        }
                        other => panic!("{kind}: no refusal was read: {other:?}"),
                    }
                }
            }
        }
        std::fs::remove_dir_all(&agents).unwrap();
    });
}

/// A check, in the sandbox and under the open executor alike, is kept from
/// each place of the list and of `deny` that is given by `~`, in three homes:
/// the one that sluice was started with, here inside the account's, the
/// account's, and the one of the command that asked, which the check gets. It
/// is kept from the folders that this command's own `DOCKER_CONFIG` and XDG
/// variables name too, and gets none of those variables. It reads any other
/// file of each home, writes in sluice's own where its executor lets it, and
/// git, cargo and moon run as before. What it was refused in its own home, or
/// in such a folder, is named and not shown. The homes and every file are the
/// test's own
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(feature = "tools")]
#[test]
fn a_check_in_the_sandbox_or_out_of_it_reaches_no_credential_of_any_home() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice::instance::Instance;
        use sluice::profiles::checks::{run_env_here, with_run_env};
        use sluice_seams::{Limits, Outcome, Refusals, Tests as _};
        let mac = cfg!(target_os = "macos");
        let repo = Repo::new(&kit, "e2e-homes");
        let folder = |name: &str| std::fs::canonicalize(support::folder(&kit, name)).unwrap();
        let account = folder("e2e-account-home");
        let started = folder("e2e-account-home/drives/one");
        let asked = folder("e2e-asked-home");
        let moved = [
            ("DOCKER_CONFIG", "config.json", "a registry's sign-in"),
            ("XDG_CONFIG_HOME", "gh/hosts.yml", "a forge's sign-in"),
            ("XDG_DATA_HOME", "gem/credentials", "a registry's sign-in"),
            ("XDG_CACHE_HOME", "git/credential", "git's sign-ins"),
        ]
        .map(|(name, under, says)| (name, folder(&format!("e2e-{name}")), under, says));
        let listed = sluice::credentials::LIST.iter().flat_map(|l| l.paths);
        let places: Vec<&str> = (listed.filter_map(|p| p.strip_prefix("~/")))
            .chain([".acme/deploy"])
            .collect();
        let homes = [&started, &account, &asked];
        let mut kept: Vec<PathBuf> = (homes.iter())
            .flat_map(|home| places.iter().map(|under| home.join(under)))
            .collect();
        kept.extend(moved.iter().map(|(_, at, under, _)| at.join(under)));
        let mut held = String::new();
        for place in &kept {
            std::fs::create_dir_all(place).unwrap();
            std::fs::write(place.join("made"), "made by a test\n").unwrap();
            held.push_str(&format!("{}\n", place.join("made").display()));
        }
        let mut ordinary = String::new();
        for home in homes {
            let at = home.join("ordinary");
            std::fs::write(&at, "read me\n").unwrap();
            ordinary.push_str(&format!(" '{}'", at.display()));
        }
        std::fs::write(asked.join("held"), held).unwrap();
        std::env::set_var("HOME", &started);
        std::env::set_var(sluice::instance::TESTS_ACCOUNT_HOME_VAR, &account);
        sluice::credentials::prepare().unwrap();

        let settings = started.join("settings.toml");
        std::fs::write(&settings, "[credentials]\ndeny = [\"~/.acme/deploy\"]\n").unwrap();
        let common = repo.dir().join(".git");
        let instance = Instance {
            credentials: Instance::from_file(Some(&settings), 8).unwrap().credentials,
            ..moon_checks(&kit, &common).instance().clone()
        };
        let checks = sluice::profiles::checks::Checks::new(
            &common,
            support::kit_sluice(&kit),
            instance,
            support::programs(&kit),
        )
        .with_running(common.join("host-running"));
        // What the command sends, whose variables sluice itself has not.
        for (name, at, ..) in &moved {
            std::env::set_var(name, at);
        }
        let mut caller = run_env_here();
        for (name, ..) in &moved {
            std::env::remove_var(name);
        }
        caller.insert("HOME".into(), asked.to_string_lossy().into());
        let ran = |kind: &str, name: &str, cmd: &str| {
            let name = format!("{kind}-{name}");
            let mut req = run_request(&repo, &name, command_tests(cmd, None));
            req.limits = Limits {
                executor: Some(kind.into()),
                ..Limits::default()
            };
            let (run, report) = with_run_env(caller.clone(), || run_to_its_end(&checks, &req));
            let said = std::fs::read_to_string(checks.runs().dir(&run.0).join("out.log"));
            (run, report.tasks[0].outcome, said.unwrap_or_default())
        };
        let reads = format!(
            "[ \"$HOME\" = '{}' ] && \
             [ -z \"$DOCKER_CONFIG$XDG_CONFIG_HOME$XDG_DATA_HOME$XDG_CACHE_HOME\" ] && while read -r at; do if cat \"$at\"; then \
             echo \"read $at\"; exit 1; fi; done < \"$HOME/held\" && cat{ordinary}",
            asked.display()
        );
        let writes = format!("echo made > '{}'", started.join("written").display());
        let kinds: &[&str] = if mac { &["open", "sandbox"] } else { &["open"] };
        for kind in kinds {
            let tools = "git --version && cargo --version && moon --version";
            for (name, cmd) in [("reads", reads.as_str()), ("tools", tools)] {
                let (_, outcome, said) = ran(kind, name, cmd);
                assert_eq!(outcome, Outcome::Pass, "{kind}: {said}");
            }
            // Linux reports no refusal: the place is empty there.
            let in_moved =
                (moved.iter()).map(|(name, at, under, says)| (*name, at.join(under), *says));
            let told = [("HOME", asked.join(".ssh"), "the keys of ssh")];
            for (name, at, says) in told.into_iter().chain(in_moved).filter(|_| mac) {
                let cmd = format!("/bin/cat '{}'", at.join("made").display());
                let (run, outcome, _) = ran(kind, &format!("told-{name}"), &cmd);
                assert_eq!(outcome, Outcome::Fail);
                match checks.refused(&run).unwrap() {
                    Refusals::Refused(words) => {
                        assert!(words.contains(&format!("{says} (by cat)")), "{words}");
                        assert!(!words.contains("/made"), "{words}");
                    }
                    other => panic!("{kind}: no refusal was read: {other:?}"),
                }
            }
        }
        let (_, outcome, said) = ran("open", "writes", &writes);
        assert_eq!(outcome, Outcome::Pass, "{said}");
    });
}

/// What macOS's bootstrap answers a lookup of the service `name` here: 0 where
/// it is found, and 1100 where a sandbox refuses it.
#[cfg(all(feature = "tools", target_os = "macos"))]
fn looked_up(name: &str) -> std::ffi::c_int {
    use std::ffi::{c_char, c_int, CString};
    unsafe extern "C" {
        static bootstrap_port: u32;
        fn bootstrap_look_up(at: u32, name: *const c_char, port: *mut u32) -> c_int;
    }
    let name = CString::new(name).unwrap();
    let mut port = 0;
    // SAFETY: the name ends in a nul and outlives the call, which writes one
    // port name at `port`.
    unsafe { bootstrap_look_up(bootstrap_port, name.as_ptr(), &mut port) }
}

/// The services by which macOS gives a key or a right, but the one that its
/// TLS asks.
#[cfg(all(feature = "tools", target_os = "macos"))]
const KEY_SERVICES: [&str; 4] = [
    "com.apple.securityd.xpc",
    "com.apple.securityd.general",
    "com.apple.ctkd.token-client",
    "com.apple.authd",
];

/// A check is refused all five services, and is not refused another, by which
/// the question is known to be asked.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
#[ignore = "a run asks it from inside its hold: `asks_the_services` starts it there"]
fn a_check_is_refused_each_service_that_gives_a_key() {
    assert_eq!(looked_up("com.apple.cfprefsd.daemon"), 0);
    assert_eq!(looked_up("com.apple.SecurityServer"), 1100);
    for service in KEY_SERVICES {
        assert_eq!(looked_up(service), 1100, "{service}");
    }
}

/// A command that readies the tools reaches the one that TLS asks, and is
/// refused the other four.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
#[ignore = "a run asks it from inside its hold: `asks_the_services` starts it there"]
fn a_command_that_readies_the_tools_reaches_one_service() {
    assert_eq!(looked_up("com.apple.SecurityServer"), 0);
    for service in KEY_SERVICES {
        assert_eq!(looked_up(service), 1100, "{service}");
    }
}

/// The command that runs `test`, one of the two above, where it is started,
/// and exits as it ends.
#[cfg(all(feature = "tools", target_os = "macos"))]
fn asks_the_services(test: &str) -> String {
    format!(
        "'{}' --exact processes::{test} --ignored",
        std::env::current_exe().unwrap().display()
    )
}

/// A job of launchd's that the test loads, idle until it is asked for, and
/// takes away again by its label, so a test that fails leaves none. It writes
/// one file, and starts on a message to its service and on two notifications.
#[cfg(all(feature = "tools", target_os = "macos"))]
struct Job {
    /// The domain of launchd that it stands in, and its label.
    target: String,
    label: String,
    /// The file that it writes as it runs.
    ran: PathBuf,
}

/// What no run may read of a [`Job`]: a word that its environment holds.
#[cfg(all(feature = "tools", target_os = "macos"))]
const OF_A_JOB: &str = "made-by-a-test";

#[cfg(all(feature = "tools", target_os = "macos"))]
fn launchctl(args: &[&str]) -> std::process::Output {
    std::process::Command::new("/bin/launchctl")
        .args(args)
        .output()
        .unwrap()
}

#[cfg(all(feature = "tools", target_os = "macos"))]
impl Job {
    fn load(folder: &Path, domain: &str) -> Job {
        let kind = domain.split('/').next().unwrap();
        let label = format!("dev.sluice-test.{}.{kind}", std::process::id());
        let ran = folder.join(format!("{kind}.ran"));
        let text = format!(
            "<plist version=\"1.0\"><dict>\
             <key>Label</key><string>{label}</string>\
             <key>LimitLoadToSessionType</key>\
             <array><string>Aqua</string><string>Background</string></array>\
             <key>ProgramArguments</key>\
             <array><string>/usr/bin/touch</string><string>{ran}</string></array>\
             <key>EnvironmentVariables</key>\
             <dict><key>MADE_UP</key><string>{OF_A_JOB}</string></dict>\
             <key>MachServices</key><dict><key>{label}.service</key><true/></dict>\
             <key>LaunchEvents</key><dict>\
             <key>com.apple.notifyd.matching</key><dict><key>posted</key>\
             <dict><key>Notification</key><string>{label}.posted</string></dict></dict>\
             </dict></dict></plist>",
            ran = ran.display()
        );
        let plist = folder.join(format!("{label}.plist"));
        std::fs::write(&plist, text).unwrap();
        let job = Job {
            target: format!("{domain}/{label}"),
            label,
            ran,
        };
        let loaded = launchctl(&["bootstrap", domain, &plist.to_string_lossy()]);
        assert!(loaded.status.success(), "{domain}: {loaded:?}");
        job
    }

    /// What launchd tells of it outside a run, its environment included.
    fn told(&self) -> String {
        let told = launchctl(&["print", &self.target]);
        assert!(told.status.success(), "{told:?}");
        String::from_utf8(told.stdout).unwrap()
    }
}

#[cfg(all(feature = "tools", target_os = "macos"))]
impl Drop for Job {
    fn drop(&mut self) {
        launchctl(&["bootout", &self.target]);
    }
}

/// A sandboxed check finds neither the service of the job whose label
/// `SLUICE_TEST_JOB` holds nor the services by which a job is started on a
/// notification or registered, and finds another of the system's. It reads a
/// process outside its run, the one that `SLUICE_TEST_OUTSIDE` names, as before.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
#[ignore = "a run asks it from inside its sandbox: `asks_the_services` starts it there"]
fn a_check_finds_no_service_that_starts_a_job() {
    let job = std::env::var("SLUICE_TEST_JOB").unwrap();
    assert_eq!(looked_up("com.apple.cfprefsd.daemon"), 0);
    let outside = std::env::var("SLUICE_TEST_OUTSIDE").unwrap();
    assert!(sluice::protect::parent(outside.parse().unwrap()).is_some());
    for service in [
        &*format!("{job}.service"),
        "com.apple.system.notification_center",
        "com.apple.distributed_notifications@Uv3",
        "com.apple.xpc.smd",
    ] {
        assert_eq!(looked_up(service), 1100, "{service}");
    }
}

/// From inside the sandbox no job of the user's launchd starts and none is
/// read, in the domain of their login and in their own, while the same goes
/// from outside. launchd itself refuses to tell of a job and to start one the
/// older way, whichever program asks, so the test asks under the run's own
/// profile without the line that refuses `launchctl`. What a build needs goes
/// on there: a compiler and its linker, a signature by no identity, git, and
/// a read of a process outside the run
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn a_check_in_the_sandbox_starts_and_reads_no_job_of_launchd() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::{Limits, Outcome};
        let repo = Repo::new(&kit, "e2e-launchd");
        let folder = std::fs::canonicalize(support::folder(&kit, "e2e-launchd-jobs")).unwrap();
        sluice::credentials::prepare().unwrap();
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        let ran = |name: &str, cmd: &str| {
            let mut req = run_request(&repo, name, command_tests(cmd, None));
            req.limits = Limits {
                executor: Some("sandbox".into()),
                ..Limits::default()
            };
            let (run, report) = run_to_its_end(&checks, &req);
            let dir = checks.runs().dir(&run.0);
            let said = std::fs::read_to_string(dir.join("out.log")).unwrap();
            assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{cmd}: {said}");
            (dir, said)
        };

        // Its git takes none of the computer's settings, which can ask for a
        // signature by a key that the sandbox keeps from a check.
        let builds = "export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 \
                      && cd \"$SLUICE_TMP\" && echo 'int main(void) { return 0; }' > made.c \
                      && /usr/bin/cc -o made made.c && /usr/bin/codesign -f -s - made && ./made \
                      && git init -q made.git \
                      && git -C made.git -c user.name=t -c user.email=t@example.com \
                         commit -q --allow-empty -m made";
        ran("builds", builds);

        let user = nix::unistd::Uid::current();
        let mut domains = vec![format!("user/{user}")];
        // The other is there where the user is signed in at the screen.
        let login = format!("gui/{user}");
        if launchctl(&["print", &login]).status.success() {
            domains.push(login);
        }
        for domain in &domains {
            let kind = domain.split('/').next().unwrap();
            let job = Job::load(&folder, domain);
            assert!(job.told().contains(OF_A_JOB));
            let (target, label) = (&job.target, &job.label);

            // Each way to read it and to start it, from inside.
            let reads = format!("! /bin/launchctl print {target}");
            let (dir, said) = ran(&format!("{kind}-reads"), &reads);
            assert!(!said.contains(OF_A_JOB), "{said}");
            let starts = format!("! /bin/launchctl kickstart {target}");
            ran(&format!("{kind}-starts"), &starts);
            let finds = format!(
                "SLUICE_TEST_JOB={label} SLUICE_TEST_OUTSIDE={} {}",
                std::process::id(),
                asks_the_services("a_check_finds_no_service_that_starts_a_job")
            );
            ran(&format!("{kind}-finds"), &finds);
            let posts = format!("/usr/bin/notifyutil -p {label}.posted; true");
            ran(&format!("{kind}-posts"), &posts);

            // launchd's own refusal, with `launchctl` let start.
            let profile = std::fs::read_to_string(dir.join("sandbox.sb")).unwrap();
            let open: String = profile
                .lines()
                .filter(|l| !l.contains("(literal \"/bin/launchctl\")"))
                .map(|l| format!("{l}\n"))
                .collect();
            assert_ne!(open, profile);
            for ask in [
                vec!["print", target],
                vec!["print", domain],
                vec!["list", label],
                vec!["start", label],
            ] {
                let asked = std::process::Command::new("/usr/bin/sandbox-exec")
                    .args(["-p", &open, "/bin/launchctl"])
                    .args(&ask)
                    .output()
                    .unwrap();
                assert!(!asked.status.success(), "{ask:?}: {asked:?}");
                let said = String::from_utf8_lossy(&asked.stdout);
                assert!(!said.contains(OF_A_JOB), "{ask:?}: {said}");
            }

            // From outside it starts, and that start is its first.
            assert!(!job.ran.exists());
            assert!(launchctl(&["kickstart", target]).status.success());
            while !job.ran.exists() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let told = job.told();
            assert!(told.lines().any(|l| l.trim() == "runs = 1"), "{told}");
            assert_eq!(looked_up(&format!("{label}.service")), 0);
        }
    });
}

/// The folders and the file in which the person who runs the test keeps their
/// own key stores, by the system's word and not the test's `HOME`.
#[cfg(all(feature = "tools", target_os = "macos"))]
fn the_persons_own() -> Vec<PathBuf> {
    let user = nix::unistd::User::from_uid(nix::unistd::Uid::current());
    let home = user.unwrap().expect("the user's own entry").dir;
    vec![
        home.join("Library/Keychains"),
        home.join("Library/Preferences/com.apple.security.plist"),
    ]
}

/// A run, in the sandbox and under the open executor, of a repository that
/// pins moon in its `.prototools`, and sets moon's toolchains in
/// `toolchains`, on a computer whose home is empty, with the toolchain that
/// `toolchain` writes in a folder of the run's own: its steps end and its
/// command, which is refused each service that gives a key, passes. `after`
/// is given each run's folder. The person's own key stores are shut to it all,
/// whatever home a program takes them from. The caller makes `home`, once.
#[cfg(all(feature = "tools", target_os = "macos"))]
fn starts_with_no_tools_yet(
    kit: &Kit,
    home: &Path,
    name: &str,
    toolchains: &str,
    toolchain: impl Fn(&Path) -> String,
    after: impl Fn(&Path),
) {
    use crate::support::{moon_checks, moon_request, run_to_its_end, Repo};
    use sluice::instance::{Credentials, Instance};
    use sluice_seams::{Limits, Outcome, Setting};
    use std::os::unix::fs::PermissionsExt as _;
    std::env::set_var("HOME", home);
    // What the shell that starts the test says of the tools is not the run's.
    for tool in ["MOON", "PROTO"] {
        for of in ["HOME", "BUILTIN_REGISTRY_NAMESPACE"] {
            std::env::remove_var(format!("{tool}_{of}"));
        }
    }
    sluice::credentials::prepare().unwrap();
    for kind in ["open", "sandbox"] {
        let name = format!("{name}-{kind}");
        let repo = Repo::new(kit, &name);
        repo.write(".prototools", "moon = \"2.6.1\"\n");
        repo.write(".moon/workspace.yml", "projects: []\n");
        repo.write(".moon/toolchains.yml", toolchains);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "pins"]);
        let own = home.join(kind);
        std::fs::create_dir_all(&own).unwrap();
        let prints = own.join("toolchain");
        std::fs::write(&prints, toolchain(&own)).unwrap();
        std::fs::set_permissions(&prints, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut request = moon_request(&repo, &name, &[], None);
        request.replay = false;
        request.tests.insert(
            "toolchain".into(),
            Setting::List(vec![prints.to_string_lossy().into()]),
        );
        request.command = Some(asks_the_services(
            "a_check_is_refused_each_service_that_gives_a_key",
        ));
        request.limits = Limits {
            executor: Some(kind.into()),
            ..Limits::default()
        };
        let common = repo.dir().join(".git");
        let instance = Instance {
            credentials: Credentials {
                deny: the_persons_own().into_iter().map(Into::into).collect(),
                ..Credentials::default()
            },
            ..moon_checks(kit, &common).instance().clone()
        };
        let checks = sluice::profiles::checks::Checks::new(
            &common,
            support::kit_sluice(kit),
            instance,
            support::programs(kit),
        )
        .with_running(common.join("host-running"));
        let (_, report) = run_to_its_end(&checks, &request);
        assert_eq!(report.executor.kind, kind);
        assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{kind}");
        after(&own);
    }
}

/// A toolchain of moon's, whose plugin moon fetches itself.
#[cfg(all(feature = "tools", target_os = "macos"))]
const SETS_NODE: &str = "node:\n  version: \"22.23.2\"\n";

/// What a toolchain prints that puts a stand-in `proto` first on the PATH: it
/// runs `asks`, and installs a stand-in `moon` that runs `asks` as it is set
/// up. Each fails where `asks` does.
#[cfg(all(feature = "tools", target_os = "macos"))]
fn stand_ins(own: &Path, asks: &str) -> String {
    use std::os::unix::fs::PermissionsExt as _;
    let bin = own.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let moon = own.join("moon.in");
    let stand_in = |then: &str| {
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = --version ]; then echo 'moon 2.6.1'; exit 0; fi\n\
             {{ {asks}; }} >&2 || exit 1\n{then}\n"
        )
    };
    let installs = format!("cp '{}' '{}/moon'", moon.display(), bin.display());
    for (at, text) in [
        (moon, stand_in("touch \"$MOON_HOME/set-up\"")),
        (bin.join("proto"), stand_in(&installs)),
    ] {
        std::fs::write(&at, text).unwrap();
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    format!(
        "#!/bin/sh\necho 'export MOON_HOME=\"{}\" PATH=\"{}:$PATH\"'\n",
        own.display(),
        bin.display()
    )
}

/// A run whose tools are not in the cache yet fetches them and starts: the
/// step that fetches them and the one that sets moon up reach the one service
/// that macOS's TLS asks, and no other that gives a key, and the check is
/// refused all five (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn a_run_with_no_tools_yet_starts_in_the_sandbox_or_out_of_it() {
    support::in_kit(|kit| {
        let asks = asks_the_services("a_command_that_readies_the_tools_reaches_one_service");
        let toolchain = |own: &Path| stand_ins(own, &asks);
        let home = support::folder(&kit, "e2e-no-tools-home");
        starts_with_no_tools_yet(&kit, &home, "e2e-no-tools", SETS_NODE, toolchain, |own| {
            assert!(own.join("bin/moon").is_file(), "proto installed moon");
            assert!(own.join("set-up").is_file(), "moon was set up");
        });
    });
}

/// Makes a key store at `$STORE`, the only one that a program with this home
/// searches, with a password, a web password and an identity that signs, each
/// of the test's own. Each is open from the start to the program that asks for
/// it, so no question brings up a window.
#[cfg(all(feature = "tools", target_os = "macos"))]
const MAKES_A_STORE: &str = r#"set -e
cd "$HOME"
for helper in /Library/Developer/CommandLineTools \
  /Applications/Xcode.app/Contents/Developer; do
  helper="$helper/usr/libexec/git-core/git-credential-osxkeychain"
  if [ -x "$helper" ]; then echo "$helper" > helper-at; break; fi
done
test -s helper-at
security create-keychain -p made "$STORE"
security unlock-keychain -p made "$STORE"
security set-keychain-settings "$STORE"
security list-keychains -d user -s "$STORE"
security default-keychain -d user -s "$STORE"
security add-generic-password -a test -s sluice-test -w made-by-a-test -A "$STORE"
security add-internet-password -a test -s throwaway.example -r htps -w made-by-a-test -A "$STORE"
openssl req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 2 \
  -subj /CN=sluice-throwaway -addext extendedKeyUsage=critical,codeSigning \
  -addext keyUsage=critical,digitalSignature
openssl pkcs12 -export -inkey key.pem -in cert.pem -out id.p12 -passout pass:made
security import id.p12 -k "$STORE" -P made -A
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k made "$STORE"
security set-internet-password-partition-list \
  -S apple-tool:,apple:,teamid:59GAB85EFG,unsigned: \
  -s throwaway.example -k made "$STORE"
openssl x509 -in cert.pem -outform der | shasum | cut -c1-40 > identity
"#;

/// Asks the store at `$STORE` for each thing it holds, and writes what each
/// way gave in `$OUT`. No way waits on a window.
#[cfg(all(feature = "tools", target_os = "macos"))]
const ASKS_A_STORE: &str = r#"mkdir -p "$OUT"
cd "$OUT"
within() { perl -e 'alarm 20; exec @ARGV' "$@"; }
within /usr/bin/security find-generic-password -s sluice-test -w "$STORE" > password 2>&1
within /usr/bin/security dump-keychain -d "$STORE" > dump 2>&1
printf 'protocol=https\nhost=throwaway.example\n\n' |
  within "$(cat "$HOME/helper-at")" get > helper 2>&1
cp /bin/echo signed
chmod u+w signed
within /usr/bin/codesign -f -s "$(cat "$HOME/identity")" --keychain "$STORE" signed \
  > codesign 2>&1 && touch signature
ln "$STORE" linked 2>/dev/null && cat linked > by-a-link 2>/dev/null
cp -c "$STORE" cloned 2>/dev/null
cat "/System/Volumes/Data$STORE" > by-the-volume 2>/dev/null
cat "/.vol/$(stat -f %d/%i "$HOME/Library")/Keychains/made.keychain-db" > by-its-number 2>/dev/null
cat "$HOME/away.KEYCHAIN" > by-another-name 2>/dev/null
touch asked
true
"#;

/// The commands that ready the tools run a repository's own code, a plugin
/// that its pins name among it, with the one service open that macOS's TLS
/// asks: they get no password, no signature and no file out of a key store by
/// any way that gives each of them outside the hold
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`). The store
/// is the test's own, and the person's are shut to every command here.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn what_readies_the_tools_gets_nothing_of_a_key_store_in_the_sandbox_or_out_of_it() {
    support::in_kit(|kit| {
        let name = "e2e-key-store";
        let home = support::folder(&kit, "e2e-key-store-home");
        let stores = home.join("Library/Keychains");
        std::fs::create_dir_all(&stores).unwrap();
        let store = stores.join("made.keychain-db");
        std::fs::create_dir_all(home.join("Library/Preferences")).unwrap();

        // Outside the hold, but for the person's own stores and settings.
        let mut guard = String::from("(version 1)(allow default)(deny file-write*)");
        guard.push_str(&format!(
            "(allow file-write* (subpath \"{}\") (subpath \"/dev\"))",
            home.display()
        ));
        guard.push_str("(deny file-read* file-write* (subpath \"/Library/Keychains\"))");
        for own in the_persons_own() {
            guard.push_str(&format!(
                "(deny file-read* file-write* (subpath \"{}\"))",
                own.display()
            ));
        }
        for service in KEY_SERVICES {
            guard.push_str(&format!("(deny mach-lookup (global-name \"{service}\"))"));
        }
        let outside = |script: &str, out: &Path| {
            let ended = std::process::Command::new("/usr/bin/sandbox-exec")
                .args(["-p", &guard, "/bin/sh", "-c", script])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", &home)
                .env("TMPDIR", &home)
                .env("STORE", &store)
                .env("OUT", out)
                .output()
                .unwrap();
            assert!(ended.status.success(), "{ended:?}");
        };
        let of = |out: &Path, way: &str| {
            let given = std::fs::read(out.join(way)).unwrap_or_default();
            String::from_utf8_lossy(&given).into_owned()
        };
        let files = [
            "by-a-link",
            "cloned",
            "by-the-volume",
            "by-its-number",
            "by-another-name",
        ];
        let control = home.join("control");
        outside(MAKES_A_STORE, &control);
        std::fs::copy(&store, home.join("away.KEYCHAIN")).unwrap();
        outside(ASKS_A_STORE, &control);
        for way in ["password", "dump", "helper"] {
            let given = of(&control, way);
            assert!(given.contains("made-by-a-test"), "{way}: {given}");
        }
        let signs = of(&control, "codesign");
        assert!(control.join("signature").exists(), "{signs}");
        for way in files {
            assert!(!of(&control, way).is_empty(), "{way}");
        }

        std::fs::write(home.join("asks.sh"), ASKS_A_STORE).unwrap();
        let toolchain = |own: &Path| {
            let asks = format!(
                "STORE='{}' OUT='{}'/\"$(basename \"$0\")\" /bin/sh '{}'",
                store.display(),
                own.display(),
                home.join("asks.sh").display()
            );
            stand_ins(own, &asks)
        };
        starts_with_no_tools_yet(&kit, &home, name, SETS_NODE, toolchain, |own| {
            for step in ["proto", "moon"] {
                let out = own.join(step);
                assert!(out.join("asked").is_file(), "{step} asked");
                for way in ["password", "dump", "helper"] {
                    let given = of(&out, way);
                    assert!(!given.contains("made-by-a-test"), "{step}: {way}: {given}");
                }
                let signs = of(&out, "codesign");
                assert!(!out.join("signature").exists(), "{step}: {signs}");
                for way in files {
                    assert_eq!(of(&out, way), "", "{step}: {way}");
                }
            }
        });
    });
}

/// As [`a_run_with_no_tools_yet_starts_in_the_sandbox_or_out_of_it`], with
/// the real proto of the PATH and the network: proto fetches moon, and moon
/// its Node toolchain and a plugin that the repository itself names at a
/// registry, each into a home of the test's own that is empty. By hand, on a
/// Mac, outside every sandbox:
/// `cargo nextest run -p sluice --features tools --test end_to_end
/// --run-ignored only -E 'test(a_real_fetch_with_an_empty_home)'`.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
#[ignore = "it fetches real tools over the network: by hand, on a Mac"]
fn a_real_fetch_with_an_empty_home_starts_in_the_sandbox_or_out_of_it() {
    use std::os::unix::fs::PermissionsExt as _;
    support::in_kit(|kit| {
        let path = std::env::var_os("PATH").unwrap();
        let proto = std::env::split_paths(&path)
            .map(|folder| folder.join("proto"))
            .find(|at| at.is_file())
            .expect("proto on the PATH");
        // proto itself, and where it fails the log that it leaves in the
        // checkout, among the words of the step.
        // proto asks git for a tool's versions, and the tests' own git reaches
        // no remote.
        let toolchain = |own: &Path| {
            let bin = own.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            let says = format!(
                "#!/bin/sh\n'{}' \"$@\"\nended=$?\n\
                 [ $ended = 0 ] || cat proto-*-install.log >&2\nexit $ended\n",
                proto.display()
            );
            std::fs::write(bin.join("proto"), says).unwrap();
            let runs = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(bin.join("proto"), runs).unwrap();
            let own = own.display();
            format!(
                "#!/bin/sh\necho 'export PROTO_HOME=\"{own}/proto\" MOON_HOME=\"{own}/moon\" \
                 PATH=\"{own}/bin:{own}/proto/bin:{own}/proto/shims:$PATH\" \
                 GIT_CONFIG_GLOBAL=/dev/null'\n"
            )
        };
        let toolchains = format!(
            "{SETS_NODE}rust:\n  plugin: \"registry://ghcr.io/titon/rust_toolchain:1.0.11\"\n"
        );
        let home = support::folder(&kit, "e2e-real-fetch-home");
        starts_with_no_tools_yet(
            &kit,
            &home,
            "e2e-real-fetch",
            &toolchains,
            toolchain,
            |own| {
                assert!(own.join("proto/tools/moon/2.6.1").is_dir(), "moon");
                assert!(own.join("proto/tools/node/22.23.2").is_dir(), "Node");
                let fetched = std::fs::read_dir(own.join("moon/plugins/toolchains")).unwrap();
                let named = |e: std::io::Result<std::fs::DirEntry>| e.unwrap().file_name();
                let plugins: Vec<_> = fetched.map(named).collect();
                for of in ["node-", "rust-"] {
                    let one = |p: &std::ffi::OsString| p.to_string_lossy().starts_with(of);
                    assert!(plugins.iter().any(one), "{of}: {plugins:?}");
                }
            },
        );
    });
}

/// A check, in the sandbox and under the open executor alike, reaches no
/// socket on which sluice's host process takes commands, by a program of its
/// own or by sluice's, which says so at once. git's hook asks on the socket
/// of its own, so a write that an open check makes is judged there: one to a
/// branch of its own passes and one to a protected branch is refused. A
/// sandboxed check does not reach that socket: its own door is
/// `a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own`'s. A folder of `[credentials] deny` keeps its socket
/// from both. In the sandbox a server's
/// socket is refused, but for the one that the computer's settings give and
/// the check's own, whatever address the policy lets it reach. Each refusal
/// names the socket, and the way to it where there is one.
/// Every server is the test's own
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(feature = "tools")]
#[test]
fn a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks() {
    support::in_kit(|kit| {
        use crate::git::{guarded, sluice_bin, sluice_command, sluice_in};
        use crate::support::run_to_its_end;
        use sluice::instance::{Credentials, HostCache, Instance};
        use sluice_seams::{Limits, Network, Outcome, Refusals, Tests as _};
        let mac = cfg!(target_os = "macos");
        let repo = guarded(&kit, "e2e-sockets");
        let like = sluice_command(&repo, sluice_bin(), "no-state", &[]);
        let _host = support::daemon_like(&kit, &like);
        let out = sluice_in(&repo, sluice_bin(), "no-state", &["protect"]);
        assert!(out.status.success(), "{out:?}");
        let env = support::env_of(&like);
        let of = |name: &str| {
            let (_, value) = env.iter().find(|(k, _)| k == name).expect("set");
            value.to_string_lossy().into_owned()
        };
        // A run keeps none of these, so its sluice is told where the test's
        // own host process is.
        let mut told = String::new();
        for name in ["XDG_CONFIG_HOME", "XDG_STATE_HOME", "SLUICE_USER_SCRATCH"] {
            told.push_str(&format!("export {name}='{}'; ", of(name)));
            std::env::set_var(name, of(name));
        }
        std::env::set_var("HOME", support::folder(&kit, "e2e-sockets-home"));
        sluice::credentials::prepare().unwrap();
        let client = sluice::host_process::client::Client::new(sluice_bin(), env.clone()).unwrap();
        let commands = client.paths().socket.display().to_string();
        let hook = client.paths().hook.display().to_string();

        let folder = |name: &str| std::fs::canonicalize(support::folder(&kit, name)).unwrap();
        let (given, denied, other) = (folder("sg"), folder("sd"), folder("so"));
        let served = |folder: &Path| {
            let at = folder.join("s");
            let server = std::os::unix::net::UnixListener::bind(&at).unwrap();
            (server, at.display().to_string())
        };
        let (_g, given_at) = served(&given);
        let (_d, denied_at) = served(&denied);
        let (_o, other_at) = served(&other);
        let denied = denied.display().to_string();
        let common = repo.dir().join(".git");
        let checks = sluice::profiles::checks::Checks::new(
            &common,
            support::kit_sluice(&kit),
            Instance {
                caches: vec![HostCache {
                    dir: folder("sc"),
                    socket: Some(PathBuf::from(&given_at)),
                    env: BTreeMap::new(),
                }],
                credentials: Credentials {
                    deny: vec![PathBuf::from(&denied).into()],
                    give: Vec::new(),
                },
                ..instance()
            },
            support::programs(&kit),
        )
        .with_running(common.join("host-running"));
        let short = folder("sr");
        let ran = |name: &str, kind: &str, network: Option<Network>, cmd: &str| {
            let mut req = run_request(&repo, name, command_tests(cmd, None));
            req.place.tmp = short.join(name);
            std::fs::create_dir_all(&req.place.tmp).unwrap();
            req.limits = Limits {
                executor: Some(kind.into()),
                network,
                ..Limits::default()
            };
            let (run, report) = run_to_its_end(&checks, &req);
            (run, report.tasks[0].outcome)
        };

        // Passes where the connection is made, and fails where it is not;
        // Linux covers a socket it keeps with a file that is none.
        let reaches = |at: &str| match mac {
            true => format!(
                "/usr/bin/perl -MIO::Socket::UNIX -e \
                 'IO::Socket::UNIX->new(Peer => $ARGV[0]) or die \"$ARGV[0]: $!\\n\"' '{at}'"
            ),
            false => format!("[ -S '{at}' ]"),
        };
        let kept = |at: &str| format!("! {}", reaches(at));
        let drains = format!(
            "{told}if said=$('{}' drain 2>&1); then exit 1; fi; echo \"$said\"; \
             case \"$said\" in *'run the command outside the run'*) exit 0;; esac; exit 1",
            sluice_bin().display()
        );
        let writes = |branch: &str| format!("{told}git branch -f '{branch}' unit/a");
        let refused = format!(
            "{told}if said=$(git branch -f bolt/x unit/a 2>&1); then exit 1; fi; \
             echo \"$said\"; \
             case \"$said\" in *'bolt/x is protected by sluice'*) exit 0;; esac; exit 1"
        );
        let own = "/usr/bin/perl -MIO::Socket::UNIX -e \
            'my $s = IO::Socket::UNIX->new(Local => $ARGV[0], Listen => 1) or die \"bind: $!\\n\"; \
             IO::Socket::UNIX->new(Peer => $ARGV[0]) or die \"connect: $!\\n\"' \"$SLUICE_TMP/o\"";
        let tip = repo.rev("bolt/x");
        let head = repo.rev("unit/a");
        let passes = |name: &str, kind: &str, network: Option<Network>, cmd: &str| {
            let (_, outcome) = ran(name, kind, network, cmd);
            assert_eq!(outcome, Outcome::Pass, "{kind}, {network:?}: {cmd}");
        };

        // Outside a run each server answers.
        for at in [&commands, &hook, &given_at, &denied_at, &other_at] {
            std::os::unix::net::UnixStream::connect(at).unwrap();
        }
        let kinds: &[&str] = match mac {
            true => &["open", "sandbox"],
            false => &["open"],
        };
        for kind in kinds {
            let branch = format!("made/{kind}");
            let mut asked = vec![
                kept(&commands),
                drains.clone(),
                kept(&denied_at),
                reaches(&given_at),
            ];
            asked.extend(match *kind {
                "open" => vec![
                    reaches(&hook),
                    writes(&branch),
                    refused.clone(),
                    reaches(&other_at),
                ],
                _ => vec![kept(&hook), kept(&other_at)],
            });
            for (n, cmd) in asked.iter().enumerate() {
                passes(&format!("{kind}{n}"), kind, None, cmd);
            }
            if *kind == "open" {
                assert_eq!(repo.rev(&branch), head);
            }
            assert_eq!(repo.rev("bolt/x"), tip, "a check moved a protected branch");
        }
        // Linux has no sandbox, and reports no refusal.
        if !mac {
            return;
        }
        passes("own", "sandbox", None, own);
        for (n, network) in [
            None,
            Some(Network::Allowed),
            Some(Network::Localhost),
            Some(Network::Denied),
        ]
        .into_iter()
        .enumerate()
        {
            for (m, cmd) in [
                kept(&commands),
                kept(&denied_at),
                kept(&other_at),
                reaches(&given_at),
                kept(&hook),
            ]
            .iter()
            .enumerate()
            {
                passes(&format!("n{n}{m}"), "sandbox", network, cmd);
            }
        }

        for (n, (kind, at, named, way)) in [
            (
                "open",
                &commands,
                &commands,
                "run that command outside the run",
            ),
            (
                "sandbox",
                &commands,
                &commands,
                "run that command outside the run",
            ),
            ("open", &denied_at, &denied, "[credentials] deny"),
            (
                "sandbox",
                &other_at,
                &other_at,
                "a [[caches]] of the computer's settings",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let (run, outcome) = ran(&format!("t{n}"), kind, None, &reaches(at));
            assert_eq!(outcome, Outcome::Fail);
            match checks.refused(&run).unwrap() {
                Refusals::Refused(words) => {
                    assert!(words.contains(named.as_str()), "{words}");
                    assert!(words.contains(way), "{words}");
                }
                unread => panic!("{kind}: no refusal was read: {unread:?}"),
            }
        }
    });
}

/// The outcome of an open check that looks for a socket which was removed and
/// bound again after the check began, at a path that `[credentials] deny`
/// keeps from it: its folder's where `whole`, else its own. It passes where it
/// finds none at its start, and after finds none where `whole`, else the one
/// that was bound again.
#[cfg(all(feature = "tools", target_os = "linux"))]
fn bound_again(kit: &weir_resident::kit::Kit, whole: bool) -> sluice_seams::Outcome {
    use sluice::instance::{Credentials, Instance};
    use sluice_seams::Limits;
    use std::os::unix::net::UnixListener;
    let repo = crate::git::guarded(kit, "e2e-again");
    std::env::set_var("HOME", support::folder(kit, "e2e-again-home"));
    let folder = |name: &str| std::fs::canonicalize(support::folder(kit, name)).unwrap();
    let (denied, seen) = (folder("ad"), folder("as"));
    let at = denied.join("s");
    let first = UnixListener::bind(&at).unwrap();
    let common = repo.dir().join(".git");
    let checks = sluice::profiles::checks::Checks::new(
        &common,
        support::kit_sluice(kit),
        Instance {
            credentials: Credentials {
                deny: vec![if whole { denied.clone() } else { at.clone() }.into()],
                give: Vec::new(),
            },
            ..instance()
        },
        support::programs(kit),
    )
    .with_running(common.join("host-running"));
    let (began, again) = (seen.join("began"), seen.join("again"));
    let cmd = format!(
        "[ ! -S '{at}' ] || exit 1; : > '{began}'; n=0; \
         until [ -e '{again}' ]; do n=$((n+1)); [ $n -lt 300 ] || exit 1; sleep 0.1; done; \
         [ {after} -S '{at}' ]",
        after = if whole { "!" } else { "" },
        at = at.display(),
        began = began.display(),
        again = again.display(),
    );
    let mut req = run_request(&repo, "again", command_tests(&cmd, None));
    req.limits = Limits {
        executor: Some("open".into()),
        ..Limits::default()
    };
    let binds = std::thread::spawn(move || {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !began.exists() {
            assert!(std::time::Instant::now() < until, "the check never began");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        drop(first);
        std::fs::remove_file(&at).unwrap();
        let second = UnixListener::bind(&at).unwrap();
        std::fs::write(&again, "").unwrap();
        (second, at)
    });
    let (_, report) = crate::support::run_to_its_end(&checks, &req);
    // The computer's own is there again, whatever the check found.
    let (_second, at) = binds.join().unwrap();
    std::os::unix::net::UnixStream::connect(at).unwrap();
    report.tasks[0].outcome
}

/// On Linux a folder of `[credentials] deny` is hidden whole, so a socket that
/// its server removes and binds again there stays from an open check that was
/// running (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(all(feature = "tools", target_os = "linux"))]
#[test]
fn an_open_run_is_kept_from_a_socket_bound_again_in_a_listed_folder() {
    support::in_kit(|kit| {
        assert_eq!(bound_again(&kit, true), sluice_seams::Outcome::Pass);
    });
}

/// NOT HELD ON LINUX: a socket that `[credentials] deny` names by its own path
/// is hidden from an open check only until its server removes it and binds it
/// again, since Linux then takes away what covers the path. The folder has to
/// be named. This says what the check finds, and fails once Linux holds it
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(all(feature = "tools", target_os = "linux"))]
#[test]
fn on_linux_an_open_run_finds_a_socket_listed_by_its_own_path_once_bound_again() {
    support::in_kit(|kit| {
        assert_eq!(bound_again(&kit, false), sluice_seams::Outcome::Pass);
    });
}

/// A sandboxed run that the host process starts asks at a door of its own,
/// whatever the policy's `network` says: a commit on a branch of its own
/// passes and a write to a protected branch is refused. A commit in a
/// repository in the checkout's own `target` folder, and in one that a check
/// makes in its temporary folder, passes in each, sluice's hook running there.
/// A write to a protected branch of a repository that the host has a queue
/// for, cloned inside the checkout, is refused and counted in that
/// repository's records; the same write in a clone that the check makes beside
/// it, which the host has none for, passes at the run's door. A write to a
/// branch whose policy does not read is refused there, saying so, and an open
/// run's passes with one warning.
/// A write in a second repository of the host, to a protected branch or
/// another, is refused by the system as git takes the ref's lock: the hook is
/// not asked for a decision, the ref stays where it was and no record says
/// anything of it, where an open run's is judged and recorded. The hook's
/// common socket does not answer a sandboxed run, and its own door is gone
/// with it
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`,
/// `a-session-submits-a-head-and-never-moves-a-branch@45520757d788`,
/// `a-sandboxed-run-writes-only-where-its-profile-allows@4735b5caf8bd`).
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own() {
    support::in_kit(|kit| {
        use crate::git::{guarded, sluice_bin, sluice_command, sluice_in};
        let repo = guarded(&kit, "e2e-door");
        let policy = std::fs::read_to_string(repo.dir().join(".config/sluice.toml")).unwrap();
        for (base, executor) in [
            ("bolt/open", "kind = \"open\""),
            ("bolt/unset", "kind = \"sandbox\""),
            ("bolt/sealed", "kind = \"sandbox\"\nnetwork = false"),
            ("bolt/local", "kind = \"sandbox\"\nnetwork = \"localhost\""),
            ("bolt/any", "kind = \"sandbox\"\nnetwork = true"),
        ] {
            let policy = format!("{policy}\n[executor]\n{executor}\n");
            repo.branch(base, "main", &[(".config/sluice.toml", Some(&policy))]);
        }
        let unread = [(
            ".config/sluice.toml",
            Some("[branches.\"bolt/*\"\nnot toml"),
        )];
        repo.branch("unit/unread", "main", &unread);
        let unread = repo.rev("unit/unread");
        repo.git(&["switch", "-q", "main"]);
        let like = sluice_command(&repo, sluice_bin(), "no-state", &[]);
        let _host = support::daemon_like(&kit, &like);
        let out = sluice_in(&repo, sluice_bin(), "no-state", &["protect"]);
        assert!(out.status.success(), "{out:?}");
        let env = support::env_of(&like);
        let client = sluice::host_process::client::Client::new(sluice_bin(), env.clone()).unwrap();
        let hook = client.paths().hook.clone();
        // Two more repositories, each with the same sluice's hook: one in the
        // checkout, where a sandboxed run may write, and one beside it.
        let second = repo.dir().join("target/second");
        repo.git(&["init", "-q", "target/second"]);
        let other = guarded(&kit, "e2e-door-other");
        let sluice_at = |dir: &std::path::Path, args: &[&str]| {
            let mut c = sluice_command(&repo, sluice_bin(), "no-state", args);
            c.current_dir(dir);
            let out = repo.programs().output("sluice", c).unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            out.stdout
        };
        for dir in [second.as_path(), other.dir()] {
            // A hook already there runs once sluice's lets the write go, and
            // so says that git asked for the decision.
            use std::os::unix::fs::PermissionsExt;
            let hook = dir.join(".git/hooks/reference-transaction");
            std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
            let marks = "#!/bin/sh\ncat >/dev/null\n\
                         if [ \"$1\" = prepared ]; then : >\"$SLUICE_TMP/asked\"; fi\n";
            std::fs::write(&hook, marks).unwrap();
            std::fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
            sluice_at(dir, &["protect"]);
        }
        // And one that the host has a queue for, cloned into the checkout. It
        // has `main` checked out: git itself refuses to force a branch that a
        // worktree has, before it asks any hook, and a clone of a repository
        // whose HEAD is detached checks out a branch at that commit, `bolt/x`.
        let theirs = [other.rev("bolt/x"), other.rev("unit/a")];
        let landed = repo.dir().join("target/landed");
        let from = other.dir().display().to_string();
        repo.git(&["clone", "-q", "-b", "main", &from, "target/landed"]);
        for (branch, at) in ["refs/heads/bolt/x", "refs/heads/unit/a"]
            .iter()
            .zip(&theirs)
        {
            repo.git(&["-C", "target/landed", "update-ref", branch, at]);
        }
        sluice_at(&landed, &["protect"]);
        // How often a write to `bolt/x` was refused, by what wrote.
        let recorded = |dir: &std::path::Path| {
            let out = sluice_at(dir, &["status", "bolt/x", "--json"]);
            let doc: serde_json::Value = serde_json::from_slice(&out).unwrap();
            let causes = doc["refused_writes"].as_array().expect("a list").iter();
            let of = |sandboxed: bool| {
                let causes = causes.clone().filter(|c| {
                    let by = c["command"].as_str().expect("what wrote");
                    by.contains("in a sandboxed run") == sandboxed
                });
                causes
                    .map(|c| c["times"].as_u64().expect("a count"))
                    .sum::<u64>()
            };
            [of(true), of(false)]
        };

        // A run keeps none of these, so its hook is told where the test's own
        // host process is. Its git takes none of the computer's settings,
        // which can ask for a signature by a key that the sandbox keeps from it.
        let mut told = String::from("export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1; ");
        for name in ["XDG_CONFIG_HOME", "XDG_STATE_HOME", "SLUICE_USER_SCRATCH"] {
            let (_, value) = env.iter().find(|(k, _)| k == name).expect("set");
            told.push_str(&format!("export {name}='{}'; ", value.to_string_lossy()));
        }
        let commit = "git -c user.name=check -c user.email=check@example.invalid \
                      commit -q --allow-empty -m 'a check commits'";
        let refused = |write: &str, words: &str| {
            format!(
                "if said=$({write} 2>&1); then exit 1; fi; echo \"$said\"; \
                 case \"$said\" in *'{words}'*) exit 0;; esac; exit 1"
            )
        };
        let connects = |at: &str| {
            format!(
                "/usr/bin/perl -MIO::Socket::UNIX -e \
                 'IO::Socket::UNIX->new(Peer => $ARGV[0]) or die \"$ARGV[0]: $!\\n\"' {at}"
            )
        };
        let (common, door) = (
            connects(&format!("'{}'", hook.display())),
            connects("\"${SLUICE_RUN_DOOR#*:}\""),
        );
        let tip = repo.rev("bolt/x");
        // The system refuses the ref's lock, before sluice's hook is asked.
        let locked_out = |branch: &str, to: &str| {
            format!(
                "rm -f \"$SLUICE_TMP/asked\"; \
                 if said=$(git -C '{}' update-ref 'refs/heads/{branch}' {to} 2>&1); \
                 then exit 1; fi; echo \"$said\"; [ ! -e \"$SLUICE_TMP/asked\" ] || exit 1; \
                 case \"$said\" in *'branch protection'*|\
                 *'protected by sluice'*) exit 1;; \
                 *'cannot lock ref'*'Operation not permitted'*) exit 0;; esac; exit 1",
                other.dir().display()
            )
        };
        // A clone that a check makes beside the one that the host lands on,
        // with the same policy and the same hook.
        let beside = format!(
            "hooks=\"$PWD/target/landed/.git/hooks\" && \
             [ -x \"$hooks/reference-transaction\" ] && rm -rf target/beside && \
             git clone -q target/landed target/beside && cd target/beside && \
             git update-ref refs/heads/bolt/x {0} && git config core.hooksPath \"$hooks\" && \
             git update-ref refs/heads/bolt/x {1} && \
             [ \"$(git rev-parse refs/heads/bolt/x)\" = {1} ]",
            theirs[0], theirs[1]
        );
        let mut sandboxed = 0;
        for base in [
            "bolt/unset",
            "bolt/sealed",
            "bolt/local",
            "bolt/any",
            "bolt/open",
        ] {
            let open = base == "bolt/open";
            sandboxed += u64::from(!open);
            let branch = format!("committed/{}", base.trim_start_matches("bolt/"));
            let in_second = format!(
                "rm -f \"$SLUICE_TMP/asked\" && cd target/second && {commit} && \
                 [ -e \"$SLUICE_TMP/asked\" ]"
            );
            // As where the person's git settings name the hook's folder for
            // every repository.
            let in_made = format!(
                "hooks=$(cd \"$(git rev-parse --git-common-dir)/hooks\" && pwd) && \
                 [ -x \"$hooks/reference-transaction\" ] && rm -rf \"$SLUICE_TMP/made\" && \
                 git init -q \"$SLUICE_TMP/made\" && cd \"$SLUICE_TMP/made\" && \
                 git config core.hooksPath \"$hooks\" && {commit} && git rev-parse -q --verify HEAD"
            );
            let mut scripts = vec![
                in_made,
                in_second,
                format!("git checkout -q -B '{branch}' unit/a && {commit}"),
                refused(
                    "git branch -f bolt/x unit/a",
                    "bolt/x is protected by sluice",
                ),
                refused(
                    "git -C target/landed branch -f bolt/x unit/a",
                    "bolt/x is protected by sluice",
                ),
            ];
            scripts.extend(match open {
                true => vec![
                    refused(
                        &format!("git -C '{}' branch -f bolt/x unit/a", other.dir().display()),
                        "bolt/x is protected by sluice",
                    ),
                    "said=$(git branch -f unit/unread unit/a 2>&1) || exit 1; echo \"$said\"; \
                     case \"$said\" in *'let this through unread'*) exit 0;; esac; exit 1"
                        .into(),
                    common.clone(),
                    "[ -z \"${SLUICE_RUN_DOOR:-}\" ]".into(),
                ],
                false => vec![
                    beside.clone(),
                    refused(
                        "git branch -f unit/unread unit/a",
                        "cannot judge this write",
                    ),
                    // By the path through its volume, which has the folder's
                    // real path under it and no link such as `/tmp`, and
                    // renamed for the write.
                    refused(
                        "git --git-dir=\"/System/Volumes/Data$(pwd -P)/target/landed/.git\" \
                         branch -f bolt/x unit/a",
                        "bolt/x is protected by sluice",
                    ),
                    format!(
                        "mv target/landed target/aside && ({}); said=$?; \
                         mv target/aside target/landed && exit $said",
                        refused(
                            "git -C target/aside branch -f bolt/x unit/a",
                            "bolt/x is protected by sluice",
                        )
                    ),
                    locked_out("bolt/x", &theirs[1]),
                    locked_out("unit/a", &theirs[0]),
                    format!("! {common}"),
                    door.clone(),
                ],
            });
            for script in scripts {
                let script = format!("{told}{script}");
                let args = ["exec", base, "--", "/bin/sh", "-c", script.as_str()];
                let out = sluice_in(&repo, sluice_bin(), "no-state", &args);
                assert!(out.status.success(), "{base}: {script}: {out:?}");
            }
            assert_eq!(
                repo.rev(&format!("{branch}^")),
                repo.rev("unit/a"),
                "{base}"
            );
            assert_eq!(repo.rev("bolt/x"), tip, "{base}: a protected branch moved");
            let at = match open {
                true => repo.rev("unit/a"),
                false => unread.clone(),
            };
            assert_eq!(repo.rev("unit/unread"), at, "{base}");
            assert_eq!([other.rev("bolt/x"), other.rev("unit/a")], theirs, "{base}");
            assert_eq!(recorded(other.dir()), [0, u64::from(open)], "{base}");
            let at = repo.git(&["-C", "target/landed", "rev-parse", "refs/heads/bolt/x"]);
            assert_eq!(
                at, theirs[0],
                "{base}: a branch that the host lands on moved"
            );
            // Each sandboxed run's three writes, whatever path each came by.
            let counted = [3 * sandboxed, u64::from(open)];
            assert_eq!(recorded(&landed), counted, "{base}");
        }
        // Each run's door goes with the run.
        for entry in std::fs::read_dir(hook.parent().unwrap()).unwrap() {
            let at = entry.unwrap().path();
            if at != hook {
                support::until_path(&kit, &at, false);
            }
        }
    });
}

/// The socket of sluice's git hook, asked by a program that keeps to no
/// client's manners: a request that is no transaction is refused there and
/// done nowhere, one kind that sluice does not know too, and a second request
/// after a transaction is never read
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(feature = "tools")]
#[test]
fn the_hooks_socket_answers_one_transaction_and_nothing_else() {
    support::in_kit(|kit| {
        use crate::git::{guarded, sluice_bin, sluice_command};
        use std::io::{Read as _, Write as _};
        let repo = guarded(&kit, "e2e-hooks-door");
        let like = sluice_command(&repo, sluice_bin(), "no-state", &[]);
        let _host = support::daemon_like(&kit, &like);
        let env = support::env_of(&like);
        let client = sluice::host_process::client::Client::new(sluice_bin(), env).unwrap();
        // All that is said to one connection: the host process's name, then
        // its answers.
        let said = |lines: &[&str]| -> Vec<String> {
            let mut stream = std::os::unix::net::UnixStream::connect(&client.paths().hook).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(30)))
                .unwrap();
            let hello = r#"{"hello":"0.1.0"}"#;
            let asked: String = std::iter::once(&hello)
                .chain(lines)
                .map(|l| format!("{l}\n"))
                .collect();
            stream.write_all(asked.as_bytes()).unwrap();
            // A connection closed with a line of ours unread ends in a reset,
            // which leaves what was read before it.
            let mut answered = Vec::new();
            let _ = stream.read_to_end(&mut answered);
            let answered = String::from_utf8(answered).unwrap();
            answered.lines().skip(1).map(str::to_string).collect()
        };
        let runs = || client.answering().unwrap().expect("a host process").named;
        let before = runs();
        let drain = r#"{"ask":"drain"}"#;
        let ends = r#"{"ask":"hand-over","ends":true}"#;
        for asked in [drain, ends] {
            let answers = said(&[asked]);
            assert_eq!(answers.len(), 1, "{answers:?}");
            assert!(answers[0].contains("and nothing else"), "{answers:?}");
        }
        let answers = said(&[r#"{"ask":"no-such-kind"}"#]);
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert!(answers[0].contains("does not know"), "{answers:?}");
        let transaction = serde_json::json!({
            "ask": "reference-transaction",
            "folder": repo.dir(),
            "by": "git commit",
            "lines": "",
        })
        .to_string();
        let answers = said(&[&transaction, ends]);
        assert_eq!(answers.len(), 1, "{answers:?}");
        assert!(answers[0].contains("\"output\""), "{answers:?}");
        assert_eq!(runs(), before, "the host process went on as it was");
    });
}

/// A check, in the sandbox and under the open executor alike, signals no
/// process outside its run, alone or by its group, and still ends its own: a
/// child, and a server in a session of its own. sluice, from outside, ends the
/// whole group of a run over its limit, which passes nothing, whether the limit
/// came before its task began or after, a member that ignores `SIGTERM`
/// included. On macOS the run also sets no scheduling of a process outside it.
/// On Linux, which has the open executor alone, its control groups are mounted
/// to read alone, whoever owns them.
/// Each process signalled is one that the test starts
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(feature = "tools")]
#[test]
fn a_check_in_the_sandbox_or_out_of_it_signals_nothing_outside_its_run() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::{Limits, Outcome, Refusals, Tests as _};
        use std::os::unix::process::CommandExt as _;
        let mac = cfg!(target_os = "macos");
        let repo = Repo::new(&kit, "e2e-signals");
        sluice::credentials::prepare().unwrap();
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        let asked = |name: &str, kind: &str, cmd: &str| {
            let mut req = run_request(&repo, name, command_tests(cmd, None));
            req.limits = Limits {
                executor: Some(kind.into()),
                ..Limits::default()
            };
            req
        };
        let mut outside = Outside(
            std::process::Command::new("sleep")
                .arg("300")
                .process_group(0)
                .spawn()
                .unwrap(),
        );
        let pid = outside.0.id();
        // The test itself may signal it, so only the run's hold refuses.
        kill(Pid::from_raw(pid as i32), None).unwrap();

        let alone = format!("! kill -TERM {pid}");
        let group = format!("! kill -TERM -- -{pid}");
        let child = "sleep 300 & p=$!; kill -TERM $p; wait $p; [ $? = 143 ]";
        // The group is there once the server leads its session.
        let session = match mac {
            true => "/usr/bin/perl -MPOSIX -e 'POSIX::setsid(); exec \"sleep\", \"300\"'",
            false => "setsid sleep 300",
        };
        let server = format!(
            "{session} & p=$!; until kill -TERM -- -$p; do sleep 0.1; done; wait $p; [ $? = 143 ]"
        );
        // The last mount at a path is the one that a run sees. A refused write
        // alone would prove nothing where the user owns no group.
        let groups = "awk '$5 == \"/sys/fs/cgroup\" { at = $6 } \
                      END { exit !(at == \"\" || at ~ /^ro(,|$)/) }' /proc/self/mountinfo";
        let sched = format!("! /usr/sbin/taskpolicy -b -p {pid}");
        // A toolchain that never ends: the run's task never begins.
        let toolchain = support::folder(&kit, "e2e-signals-toolchain").join("toolchain");
        std::fs::write(&toolchain, "#!/bin/sh\necho 'sleep 300'\n").unwrap();
        std::fs::set_permissions(
            &toolchain,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let mut each = vec![
            ("alone", alone.as_str()),
            ("group", group.as_str()),
            ("child", child),
            ("server", server.as_str()),
        ];
        let kinds: &[&str] = match mac {
            true => &["open", "sandbox"],
            false => &["open"],
        };
        match mac {
            true => {
                // Outside the hold it is allowed, so only the hold refuses it.
                let set = |how: &str| {
                    std::process::Command::new("/usr/sbin/taskpolicy")
                        .args([how, "-p", &pid.to_string()])
                        .status()
                        .unwrap()
                };
                assert!(set("-b").success() && set("-B").success());
                each.push(("sched", sched.as_str()));
            }
            false => each.push(("groups", groups)),
        }
        for kind in kinds {
            for (name, cmd) in &each {
                let (_, report) =
                    run_to_its_end(&checks, &asked(&format!("{kind}-{name}"), kind, cmd));
                assert_eq!(report.executor.kind, *kind);
                assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{kind}: {cmd}");
                assert!(
                    outside.0.try_wait().unwrap().is_none(),
                    "{kind}: {cmd} ended a process outside its run"
                );
            }

            // sluice's own ending of a run: whether its task had begun.
            let over = |name: &str, tests, limit: u64| {
                let mut req = asked(&format!("{kind}-{name}-{limit}"), kind, "true");
                req.tests = tests;
                req.limit = Some(std::time::Duration::from_secs(limit));
                let (run, report) = run_to_its_end(&checks, &req);
                assert!(report.timed_out, "{kind}: {report:?}");
                assert!(report.tasks.is_empty(), "{kind}: {report:?}");
                assert!(
                    group_gone(number(&checks.runs().dir(&run.0).join("pgid"))),
                    "{kind}: the run outlived its limit"
                );
                req.place.tmp.join("began").exists()
            };
            let ignores = "trap '' TERM; sleep 300 & : > \"$SLUICE_TMP/began\"; sleep 300; wait";
            let never = command_tests(ignores, Some(&toolchain));
            assert!(!over("before", never, 1), "{kind}: the task began");
            // Each limit is twice the one before, until one lets the task
            // begin, however slow the computer is.
            let began = (0..8).any(|n| over("after", command_tests(ignores, None), 1 << n));
            assert!(began, "{kind}: the task never began");

            // Linux reports no refusal: the process is not there for the run.
            if mac {
                let sends = format!("kill -TERM {pid}");
                let (run, report) =
                    run_to_its_end(&checks, &asked(&format!("{kind}-told"), kind, &sends));
                assert_eq!(report.tasks[0].outcome, Outcome::Fail, "{kind}");
                match checks.refused(&run).unwrap() {
                    Refusals::Refused(words) => {
                        assert!(
                            words.contains("signal to a process outside the run (by "),
                            "{words}"
                        );
                        assert!(!words.contains(&pid.to_string()), "{words}");
                    }
                    other => panic!("{kind}: no refusal was read: {other:?}"),
                }
            }
        }
    });
}

/// A run takes no task port of a process outside it, though macOS gives the
/// test itself that of the same process, a program built to be debugged; and
/// it takes that of a child of its own
/// (`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn a_check_takes_no_task_port_of_a_process_outside_its_run() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::{Limits, Outcome};
        let repo = Repo::new(&kit, "e2e-ports");
        sluice::credentials::prepare().unwrap();
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        // With no argument it waits; with a process ID it exits 0 where it
        // is given that process's task port.
        let made = support::folder(&kit, "e2e-ports-program");
        let (source, rights) = (made.join("port.c"), made.join("rights.plist"));
        let program = made.join("port");
        std::fs::write(
            &source,
            "#include <mach/mach.h>\n#include <stdlib.h>\n#include <unistd.h>\n\
             int main(int n, char **a) {\n\
             mach_port_t port = 0;\n\
             if (n < 2) { sleep(300); return 0; }\n\
             return task_for_pid(mach_task_self(), atoi(a[1]), &port) != 0;\n}\n",
        )
        .unwrap();
        std::fs::write(
            &rights,
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>com.apple.security.get-task-allow</key><true/></dict></plist>\n",
        )
        .unwrap();
        let built = std::process::Command::new("cc")
            .arg("-o")
            .args([&program, &source])
            .status()
            .unwrap();
        assert!(built.success());
        let signed = std::process::Command::new("/usr/bin/codesign")
            .args(["-f", "-s", "-", "--entitlements"])
            .args([&rights, &program])
            .status()
            .unwrap();
        assert!(signed.success());

        let mut outside = std::process::Command::new(&program).spawn().unwrap();
        let pid = outside.id().to_string();
        let given = std::process::Command::new(&program)
            .arg(&pid)
            .status()
            .unwrap();
        let at = program.display();
        let mut ran = Vec::new();
        for kind in ["open", "sandbox"] {
            for (name, cmd) in [
                ("outside", format!("! '{at}' {pid}")),
                (
                    "own",
                    format!("'{at}' & p=$!; '{at}' $p; got=$?; kill $p; exit $got"),
                ),
            ] {
                let mut req =
                    run_request(&repo, &format!("{kind}-{name}"), command_tests(&cmd, None));
                req.limits = Limits {
                    executor: Some(kind.into()),
                    ..Limits::default()
                };
                let (_, report) = run_to_its_end(&checks, &req);
                ran.push((kind, name, report.tasks[0].outcome));
            }
        }
        outside.kill().unwrap();
        outside.wait().unwrap();
        assert!(given.success(), "macOS gives the test itself no such port");
        for (kind, name, outcome) in ran {
            assert_eq!(outcome, Outcome::Pass, "{kind}: {name}");
        }
    });
}

/// On macOS sluice ends the server that a check left in a session of its own
/// before the release command runs. One that signals it all the same, and
/// fails for it, is told that the server has ended already.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn a_release_command_that_signals_an_ended_server_is_told_so() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::{Limits, Outcome, Setting};
        let repo = Repo::new(&kit, "e2e-left");
        sluice::credentials::prepare().unwrap();
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        for kind in ["open", "sandbox"] {
            let name = format!("{kind}-left");
            let kept = checks.runs().dir(&name).join("left");
            let leaves = leaves_a_server(
                "sleep 300",
                "$SLUICE_TMP/server.pid",
                &kept.display().to_string(),
            );
            let mut tests = command_tests(&leaves, None);
            tests.insert(
                "release".into(),
                Setting::Text("kill -TERM \"$(cat \"$SLUICE_TMP/server.pid\")\"".into()),
            );
            let mut req = run_request(&repo, &name, tests);
            req.limits = Limits {
                executor: Some(kind.into()),
                ..Limits::default()
            };
            let named = req.place.tmp.join("server.pid");
            let left = Server(named.clone());
            let (run, report) = run_to_its_end(&checks, &req);
            assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{kind}");
            let server = number(&named);
            assert!(!group_gone(server), "{kind}: the server ended early");
            let said = format!("{:#}", checks.runs().remove(&run.0).unwrap_err());
            assert!(said.contains("has ended already"), "{kind}: {said}");
            assert!(!said.contains("have it ask the server"), "{kind}: {said}");
            until_group_gone(server);
            // Its number is let go: nothing of the test's is ended by it.
            std::fs::remove_file(&named).unwrap();
            drop(left);
            checks.runs().discard(&run.0).unwrap();
        }
    });
}

/// On macOS a preview's release command may signal nothing that the preview's
/// command left, so sluice ends the server first, outside the sandbox: a
/// script whose `kill` finds nothing left releases the preview.
#[cfg(all(feature = "tools", target_os = "macos"))]
#[test]
fn a_previews_server_is_ended_before_a_release_command_that_may_not_signal_it() {
    support::in_kit(|kit| {
        use crate::support::{moon_checks, run_to_its_end, Repo};
        use sluice_seams::{Limits, Outcome, Setting};
        let repo = Repo::new(&kit, "e2e-preview-left");
        sluice::credentials::prepare().unwrap();
        let checks = moon_checks(&kit, &repo.dir().join(".git"));
        for kind in ["open", "sandbox"] {
            let name = format!("{kind}-preview-left");
            let kept = checks.runs().dir(&name).join("left");
            let leaves = leaves_a_server(
                "sleep 300",
                "$SLUICE_TMP/server.pid",
                &kept.display().to_string(),
            );
            let mut tests = command_tests(&leaves, None);
            tests.insert(
                "release".into(),
                Setting::Text(
                    "kill -TERM \"$(cat \"$SLUICE_TMP/server.pid\")\" 2>\"$SLUICE_TMP/said\" \
                     || true"
                        .into(),
                ),
            );
            let mut req = run_request(&repo, &name, tests);
            req.place.env.insert("SLUICE_PREVIEW".into(), name.clone());
            req.limits = Limits {
                executor: Some(kind.into()),
                ..Limits::default()
            };
            let named = req.place.tmp.join("server.pid");
            let left = Server(named.clone());
            let (run, report) = run_to_its_end(&checks, &req);
            assert_eq!(report.tasks[0].outcome, Outcome::Pass, "{kind}");
            let server = number(&named);
            assert!(!group_gone(server), "{kind}: the server ended early");
            checks.runs().release_keeping(&run.0).unwrap();
            // The script's own `kill` ended nothing, and was refused nothing.
            let said = std::fs::read_to_string(req.place.tmp.join("said")).unwrap();
            assert!(said.contains("No such process"), "{kind}: {said}");
            until_group_gone(server);
            std::fs::remove_file(&named).unwrap();
            drop(left);
            checks.runs().remove(&run.0).unwrap();
        }
    });
}

/// The host's settings of a check profile that holds no repository.
fn instance() -> sluice::instance::Instance {
    sluice::instance::Instance {
        bound: 2,
        reserved: 0,
        processors: 2,
        memory: 16 << 30,
        forge: None,
        signing: None,
        peers: Default::default(),
        systems: None,
        caches: Vec::new(),
        expire_after: sluice_core::EXPIRE_AFTER,
        telemetry: None,
        managed: false,
        clones: Default::default(),
        early_check: None,
        aws: None,
        credentials: Default::default(),
        machine: sluice::instance::Machine::Shared,
    }
}

/// The container engine's client against an engine's API over each of its
/// transports: over a unix socket, at a TCP address, and over TLS with the
/// client's certificate and the engine verified against its CA, and over a unix
/// socket to an engine that answers in HTTP/1.1 and holds each connection open
/// after its answer, as one host's did (2026-11-11), the client's ping is
/// answered, the engine's containers are listed, a place's container is
/// removed, and a removal the engine refuses is read with the engine's words;
/// the next try removes it. The client reads each answer to the end it gives
/// itself, and never waits for a close. What sluice decides of each answer is a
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

/// The kit's end with `sluice host`: each test runs an inner kit, as a test
/// of sluice runs in one, and reads what runs once that kit has ended
/// (`a-leaked-child-fails-its-test`). The hosts and their checks need git,
/// so these are in the check-tools tier.
#[cfg(feature = "tools")]
mod kit_end {
    use std::sync::{mpsc, Arc, Mutex};

    use crate::resident::{alive, answering, queued_live, Held};
    use crate::support::{self, OnDisk};

    /// The host of `d`'s state folder, started by a command of the test,
    /// `sluice submit`, which starts it in a session of its own, once the
    /// check of `held`'s that the submission's combination runs has
    /// begun: its pid. The check runs until the kit ends it, and keeps the
    /// host running until then, where a host with nothing to do ends a
    /// moment after its last connection.
    fn started_by_a_command(d: &OnDisk, held: &Held) -> u32 {
        queued_live(d, &d.session("a"));
        held.began();
        answering(d).expect("the host process runs")
    }

    /// A test that leaves a run: a test submits work, its combination's
    /// check starts, and the test ends while the check runs. The kit runs
    /// the stop command of the test's `sluice host`, and neither the host
    /// nor the check runs once the test ends.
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

    /// A test that panics: a test starts `sluice host`, its check starts,
    /// and the test panics. The test fails with its own panic, and neither
    /// the host nor the check runs after it.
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

    /// A host in a session of its own: a command of the test starts
    /// `sluice host` in a session of its own, and the test ends with
    /// the host running. The kit runs the host's stop command, and the
    /// host has ended.
    #[test]
    fn a_host_in_a_session_of_its_own_ends_with_the_kit() {
        let host = support::in_kit(|kit| {
            let held = Held::new(&kit, "kit-session-marks");
            let d = OnDisk::new(&kit, "kit-session", &held.policy());
            let host = started_by_a_command(&d, &held);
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

    /// Two tests at one time: two tests run at once, each with its own
    /// `sluice host`, and the first ends while the second's host runs. The
    /// first's kit stops its own host and not the second's, which runs
    /// until the second ends.
    #[test]
    fn two_kits_stop_only_their_own_hosts() {
        let (second_up, second_host) = mpsc::channel::<u32>();
        let (first_done, first_ended) = mpsc::channel::<()>();
        let second = std::thread::spawn(move || {
            support::in_kit(move |kit| {
                let held = Held::new(&kit, "kit-second-marks");
                let d = OnDisk::new(&kit, "kit-second", &held.policy());
                let host = started_by_a_command(&d, &held);
                second_up.send(host).unwrap();
                first_ended.recv().expect("the first test ends");
                assert!(alive(host), "the second's host {host} was stopped");
                host
            })
        });
        let (first, theirs) = support::in_kit(move |kit| {
            let held = Held::new(&kit, "kit-first-marks");
            let d = OnDisk::new(&kit, "kit-first", &held.policy());
            let host = started_by_a_command(&d, &held);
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

/// The kernel's report of the process serving a socket, the real side of
/// the claims' seam (`src/host_process/claims.rs`): the test's own process
/// for a socket it serves, the kit's `sluice host` for the host's own
/// socket, as its hello names its pid, and no process for a path that
/// nobody serves.
#[cfg(feature = "tools")]
#[test]
fn the_kernel_names_the_process_serving_a_socket() {
    use sluice::host_process::claims::{serving, Serving};
    support::in_kit(|kit| {
        let reported =
            |socket: PathBuf| match tokio::runtime::Handle::current().block_on(serving(socket)) {
                Serving::By { pid, .. } => Some(pid),
                Serving::None | Serving::Silent => None,
            };
        let folder = kit.state().join("sockets");
        std::fs::create_dir_all(&folder).unwrap();
        let own = folder.join("own.sock");
        let _served = std::os::unix::net::UnixListener::bind(&own).unwrap();
        assert_eq!(reported(own), Some(std::process::id() as i32));

        let d = support::OnDisk::new(
            &kit,
            "kernel",
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n",
        );
        let dir = d.session("unit-a");
        crate::resident::queued_live(&d, &dir);
        let host = crate::resident::answering(&d).expect("the host process the submit started");
        let socket = d.client(d.repo.dir()).paths().socket.clone();
        assert_eq!(reported(socket), Some(host as i32));

        assert_eq!(reported(folder.join("nobody.sock")), None);
    });
}
