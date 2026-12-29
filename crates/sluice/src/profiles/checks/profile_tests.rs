//! The check seam's profile where it starts no process: the runs it
//! refuses before anything of them runs, and where it looks for the
//! container engine. What it does with real processes, and what the
//! engine's client reads over real sockets, is in the end-to-end binary
//! (`tests/end_to_end/processes.rs`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::instance::{HostCache, Instance};
use crate::profiles::checks::{docker_host, Checks, Endpoint, EngineTls};
use sluice_seams::{Limits, Place, RunRequest, Setting, Settings, Tests};

/// A folder of the test's own, `name` under the kit's state folder, and
/// the programs of the kit's scripted child call.
struct Scratch {
    path: PathBuf,
    programs: crate::programs::Programs,
}

impl Scratch {
    fn new(kit: &weir_resident::kit::Kit, name: &str) -> Scratch {
        let path = kit.state().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Scratch {
            path,
            programs: crate::kit_programs(kit),
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

/// A run of `request` started on a part held for `main`'s queue.
fn start(tests: &dyn Tests, request: &RunRequest) -> anyhow::Result<sluice_seams::RunHandle> {
    let part = tests
        .hold(
            sluice_seams::RunKind::Queue,
            "main",
            &sluice_seams::DeclaredCost::EVEN_SHARE,
        )?
        .ok_or(sluice_seams::AtBound)?;
    tests.start(request, part)
}

/// The check profile of a test that runs nothing, over `common`, a
/// scratch directory standing for the repository's common directory:
/// nothing of git is read, so none is made.
fn profile(common: &Scratch) -> Checks {
    caching_at(&common.programs, common.path(), Vec::new())
}

/// The check profile of the repository whose common directory is
/// `common`, on a host that declares `caches`.
fn caching_at(
    programs: &crate::programs::Programs,
    common: &Path,
    caches: Vec<HostCache>,
) -> Checks {
    Checks::new(
        common,
        PathBuf::from("sluice"),
        Instance {
            bound: 2,
            reserved: 0,
            processors: 8,
            memory: 16 << 30,
            forge: None,
            signing: None,
            peers: Default::default(),
            systems: None,
            caches,
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            managed: false,
            clones: Default::default(),
            early_check: None,
            aws: None,
            credentials: Default::default(),
            machine: crate::instance::Machine::Shared,
        },
        programs.clone(),
    )
    .with_running(common.join("host-running"))
}

fn command(cmd: &str) -> Settings {
    Settings::from([
        ("runner".into(), Setting::Text("command".into())),
        ("command".into(), Setting::Text(cmd.into())),
    ])
}

/// A run of `name` in the folder `dir` at `revision`, under `tests`: a
/// run refused before anything of it runs needs no repository there.
fn placed(dir: &Path, revision: &str, name: &str, tests: Settings) -> RunRequest {
    let tmp = dir.join(".git/sluice/.tmp").join(name);
    std::fs::create_dir_all(&tmp).unwrap();
    RunRequest {
        place: Place {
            name: name.into(),
            path: dir.to_path_buf(),
            tmp,
            env: Default::default(),
        },
        revision: sluice_seams::Rev::new(revision),
        required: vec![],
        since: None,
        always: Vec::new(),
        beyond: Vec::new(),
        limit: Some(Duration::from_secs(60)),
        limits: Limits::default(),
        tests,
        command: None,
        replay: true,
        listing: None,
        system: None,
        pushes: false,
    }
}

/// A declared cache that is the run's checkout, holds it or lies inside it
/// refuses the run before anything of it runs, naming the cache.
#[test]
fn a_cache_holding_the_checkout_is_refused() {
    crate::in_kit(|kit, programs| {
        let repo = Scratch::new(&kit, "checks-cache-checkout");
        let common = repo.path().join(".git");
        std::fs::create_dir_all(&common).unwrap();
        let at = "0123456789abcdef0123456789abcdef01234567";
        let parent = repo.path().parent().unwrap().to_path_buf();
        for (name, dir, how) in [
            ("p1", parent, "holds"),
            ("p2", repo.path().to_path_buf(), "is"),
            ("p3", repo.path().join(".cache/sccache"), "lies inside"),
        ] {
            let c = caching_at(
                &programs,
                &common,
                vec![HostCache {
                    dir: dir.clone(),
                    socket: None,
                    env: Default::default(),
                }],
            );
            let err = format!(
                "{:#}",
                start(&c, &placed(repo.path(), at, name, command("touch ran"))).unwrap_err()
            );
            assert!(
                err.contains(&format!("dir {} {how} this run's checkout", dir.display())),
                "{err}"
            );
            assert!(err.contains("outside every checkout"), "{err}");
            assert!(!c.runs().dir(name).join("request.json").exists());
        }
        assert!(!repo.path().join("ran").exists());
    })
}

/// The bound is the instance's, from the host's own settings
/// (`what-is-the-hosts-is-set-in-the-hosts-own-settings`).
#[test]
fn the_bound_is_the_instances() {
    crate::in_kit(|kit, _| {
        let repo = Scratch::new(&kit, "checks-bound");
        assert_eq!(profile(&repo).bound().unwrap(), 2);
    })
}

/// A policy that names no runner, or one sluice lacks, refuses the run.
#[test]
fn an_unknown_runner_is_refused() {
    crate::in_kit(|kit, programs| {
        let dir = Scratch::new(&kit, "checks-runner");
        let common = dir.path().join(".git");
        std::fs::create_dir_all(&common).unwrap();
        let c = caching_at(&programs, &common, Vec::new());
        let at = "0123456789abcdef0123456789abcdef01234567";
        assert!(start(&c, &placed(dir.path(), at, "p1", Settings::new())).is_err());
        let tests = Settings::from([("runner".into(), Setting::Text("make".into()))]);
        assert!(start(&c, &placed(dir.path(), at, "p2", tests)).is_err());
    })
}

/// A run that asks for no engine is met, with no socket looked at.
#[test]
fn a_run_that_asks_for_no_engine_is_met_with_none() {
    crate::in_kit(|kit, _| {
        let repo = Scratch::new(&kit, "checks-engine-unasked");
        let dir = Scratch::new(&kit, "e");
        let c = profile(&repo).with_engine_sockets(vec![dir.path().join("e.sock")]);
        assert_eq!(c.unmet(&Limits::default()).unwrap(), None);
    })
}

/// A TCP endpoint on this host's loopback at `port`, plain or over `tls`.
fn local(port: u16, tls: Option<EngineTls>) -> Endpoint {
    Endpoint::Tcp {
        host: "127.0.0.1".into(),
        port,
        tls,
    }
}

/// `DOCKER_HOST` read as the engine's client reads it.
#[test]
fn docker_host_names_a_unix_socket_or_a_tcp_address() {
    let tls = Some(EngineTls {
        verify: true,
        certs: "/certs".into(),
    });
    assert_eq!(
        docker_host("unix:///var/run/docker.sock", None),
        Some(Endpoint::Unix("/var/run/docker.sock".into()))
    );
    assert_eq!(
        docker_host("tcp://127.0.0.1:2375", None),
        Some(local(2375, None))
    );
    assert_eq!(
        docker_host("tcp://127.0.0.1", None),
        Some(local(2375, None))
    );
    assert_eq!(
        docker_host("tcp://127.0.0.1", tls.clone()),
        Some(local(2376, tls.clone()))
    );
    assert_eq!(
        docker_host("tcp://[::1]:2375/", None),
        Some(Endpoint::Tcp {
            host: "::1".into(),
            port: 2375,
            tls: None
        })
    );
    assert_eq!(
        docker_host("tcp://build-engine:2376", tls.clone())
            .unwrap()
            .to_string(),
        "tcp://build-engine:2376"
    );
    assert_eq!(docker_host("ssh://me@build-engine", None), None);
    assert_eq!(docker_host("npipe:////./pipe/docker_engine", None), None);
}

/// A run directory whose lock is held, as a supervisor holds it, until
/// the returned file is dropped.
fn supervised(dir: &Path, name: &str) -> (PathBuf, std::fs::File) {
    let run_dir = dir.join(name);
    std::fs::create_dir_all(&run_dir).unwrap();
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(run_dir.join("lock"))
        .unwrap();
    lock.lock().unwrap();
    (run_dir, lock)
}

/// The check seam reports the host's running checks by kind, every
/// repository's, from the host's registry of them: the count the core
/// subtracts from the bound.
#[test]
fn the_check_seam_counts_the_hosts_running_checks() {
    crate::in_kit(|kit, programs| {
        use crate::host_count::{Entry, Kind};
        use crate::instance::Instance;
        use crate::profiles::checks::Checks;
        use sluice_seams::{Running, Tests};

        let dir = Scratch::new(&kit, "sessions-checks");
        let checks = Checks::new(
            dir.path(),
            PathBuf::from("sluice"),
            Instance {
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
                machine: crate::instance::Machine::Shared,
            },
            programs.clone(),
        )
        .with_sessions(dir.path().join("sessions"))
        .with_running(dir.path().join("running"));
        assert_eq!(checks.running().unwrap(), Running::default());
        let (run_dir, a) = supervised(dir.path(), "run-a");
        let entry = Entry {
            kind: Kind::Session,
            repository: dir.path().join("another.git"),
            place: "session//work/a".into(),
            run_dir,
            pid: std::process::id(),
            admitted: "2026-10-23T09:00:00Z".into(),
            branch: None,
            cost: None,
            asked: false,
        };
        checks
            .host_count()
            .unwrap()
            .admit(
                &entry,
                sluice_seams::Cost {
                    cores: 2,
                    memory: 0,
                },
                1,
            )
            .unwrap()
            .expect("room under the bound")
            .started();
        assert_eq!(
            checks.running().unwrap(),
            Running {
                queue: 0,
                sessions: 1
            }
        );
        drop(a);
        assert_eq!(checks.running().unwrap(), Running::default());
    })
}

/// `the-command-runner-runs-one-command-and-never-replays@ef0f0297f709`: a
/// suite is one command where `[tests] runner` says `command`, and no one
/// command under moon.
#[test]
fn a_suite_is_one_command_under_the_command_runner_alone() {
    crate::in_kit(|kit, _| {
        let checks = profile(&Scratch::new(&kit, "one-command"));
        let moon = Settings::from([("runner".into(), Setting::Text("moon".into()))]);
        assert!(checks.one_command(&command("true")).unwrap());
        assert!(!checks.one_command(&moon).unwrap());
    })
}

/// `the-hosts-bound-is-one-count-that-sluice-host-keeps@4502b07d8c28`: a
/// run whose supervisor has not taken its lock yet keeps its room. At a
/// bound of one the next ask is refused, its entry is still there, and
/// `sluice status`, which reads the room and the registry, counts it.
#[test]
fn a_starting_run_keeps_its_room_until_its_supervisor_holds_it() {
    use crate::host_count::HostCount;
    use crate::host_process::room::{Room, Shared};
    use crate::profiles::checks::RoomHandle;
    use crate::runs::edge::{Does, Fake};
    use sluice_seams::{Cost, DeclaredCost, RunKind, Running};
    use std::sync::Arc;

    weir_resident::kit::run(crate::kit_setup(), |kit| async move {
        let runs = kit.tasks().scope();
        // The supervisor never says its word, nor takes its lock.
        let edge = Arc::new(crate::runs::EdgeSupervisors::new(
            Fake::doing(&[Does::Never], runs.token().clone()),
            runs.clone(),
            Arc::new(|_: &Path, _| {}),
        ));
        let mut dir = Scratch::new(&kit, "checks-starting");
        dir.programs = crate::programs::Programs::new(Arc::new(kit.scripted()), None, edge);
        let count = HostCount::new(dir.path().join("running"));
        let one = Cost {
            cores: 4,
            memory: 16 << 30,
        };
        let room = Shared::new(Room::over(count.clone(), one, 1, 0));
        let checks = profile(&dir)
            .with_running(dir.path().join("running"))
            .with_room(RoomHandle::Here(room.clone()));
        kit.tasks()
            .core(move |_| {
                let at = "0123456789abcdef0123456789abcdef01234567";
                let request = placed(dir.path(), at, "p1", command("true"));
                let run = start(&checks, &request).unwrap();
                let run_dir = checks.runs().dir(&run.0);
                let second = checks
                    .hold(RunKind::Queue, "main", &DeclaredCost::EVEN_SHARE)
                    .unwrap();
                assert!(
                    second.is_none(),
                    "a second run took the starting run's room"
                );
                let entries: Vec<_> = count.checks().unwrap();
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].run_dir, run_dir);
                let starting = Running {
                    queue: 1,
                    sessions: 0,
                };
                assert_eq!(checks.running().unwrap(), starting);
                assert_eq!(crate::host_process::view_of(&room).unwrap().queue, 1);
            })
            .await;
        runs.stop(Duration::from_secs(30)).await.unwrap();
    });
}

/// The record of the session run in `run_dir`, of the worktree `worktree`.
fn session_of(worktree: &str, run_dir: PathBuf) -> crate::sessions::SessionRun {
    crate::sessions::SessionRun {
        worktree: worktree.into(),
        place: format!("session/{worktree}"),
        branch: "main".into(),
        pid: std::process::id(),
        started: "2026-12-24T09:00:00Z".into(),
        run_dir,
        command: None,
        tasks: Vec::new(),
    }
}

/// `run` recorded in the list of `checks`, as its `sluice exec` records it.
fn begin(checks: &Checks, run: &crate::sessions::SessionRun) {
    let sessions = checks.host_sessions().unwrap();
    let held = sessions.lock().unwrap();
    sessions.begin(&held, run).unwrap();
}

/// The worktree of each session run in the list of `checks`.
fn listed(checks: &Checks) -> Vec<String> {
    let runs = checks.session_runs().unwrap();
    runs.into_iter().map(|r| r.worktree).collect()
}

/// A session's run whose supervisor has not taken its lock yet is in the
/// list, and the beginning of another session's run leaves it there. Once
/// it is ended, it leaves the list, and the next beginning drops its record.
#[test]
fn a_starting_session_run_stays_in_the_list() {
    use crate::runs::edge::{Does, Fake};
    use std::sync::Arc;

    weir_resident::kit::run(crate::kit_setup(), |kit| async move {
        let runs = kit.tasks().scope();
        // The supervisor never says its word, nor takes its lock.
        let edge = Arc::new(crate::runs::EdgeSupervisors::new(
            Fake::doing(&[Does::Never], runs.token().clone()),
            runs.clone(),
            Arc::new(|_: &Path, _| {}),
        ));
        let mut dir = Scratch::new(&kit, "sessions-starting");
        dir.programs = crate::programs::Programs::new(Arc::new(kit.scripted()), None, edge);
        kit.tasks()
            .core(move |_| {
                let checks = profile(&dir).with_sessions(dir.path().join("sessions"));
                let at = "0123456789abcdef0123456789abcdef01234567";
                let request = placed(dir.path(), at, "p1", command("true"));
                let run = start(&checks, &request).unwrap();
                begin(&checks, &session_of("/work/a", checks.runs().dir(&run.0)));
                let (run_dir, _b) = supervised(dir.path(), "run-b");
                begin(&checks, &session_of("/work/b", run_dir));
                assert_eq!(
                    listed(&checks),
                    ["/work/a", "/work/b"],
                    "a run that is starting left the list"
                );

                checks.runs().end(&run.0).unwrap();
                assert_eq!(listed(&checks), ["/work/b"], "an ended run is listed");
                let (run_dir, _c) = supervised(dir.path(), "run-c");
                begin(&checks, &session_of("/work/c", run_dir));
                assert!(!dir.path().join("sessions/%2Fwork%2Fa.json").exists());
            })
            .await;
        runs.stop(Duration::from_secs(30)).await.unwrap();
    });
}

/// A session's run whose supervisor failed to start leaves the list, and
/// the beginning of another run drops its record.
#[test]
fn a_session_run_whose_start_failed_leaves_the_list() {
    use crate::runs::edge::{Does, Fake};
    use std::sync::Arc;

    weir_resident::kit::run(crate::kit_setup(), |kit| async move {
        let runs = kit.tasks().scope();
        let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
        let edge = Arc::new(crate::runs::EdgeSupervisors::new(
            Fake::doing(&[Does::EndsFirst(1)], runs.token().clone()),
            runs.clone(),
            Arc::new(move |_: &Path, outcome: Result<(), String>| {
                let _ = tell.send(outcome);
            }),
        ));
        let mut dir = Scratch::new(&kit, "sessions-failed");
        dir.programs = crate::programs::Programs::new(Arc::new(kit.scripted()), None, edge);
        let checks = profile(&dir).with_sessions(dir.path().join("sessions"));
        let (dir, checks) = kit
            .tasks()
            .core(move |_| {
                let at = "0123456789abcdef0123456789abcdef01234567";
                let request = placed(dir.path(), at, "p1", command("true"));
                let run = start(&checks, &request).unwrap();
                begin(&checks, &session_of("/work/a", checks.runs().dir(&run.0)));
                (dir, checks)
            })
            .await;
        told.recv().await.unwrap().expect_err("the start failed");
        kit.tasks()
            .core(move |_| {
                assert!(listed(&checks).is_empty(), "a failed start is listed");
                let (run_dir, _b) = supervised(dir.path(), "run-b");
                begin(&checks, &session_of("/work/b", run_dir));
                assert_eq!(listed(&checks), ["/work/b"]);
                assert!(!dir.path().join("sessions/%2Fwork%2Fa.json").exists());
            })
            .await;
        runs.stop(Duration::from_secs(30)).await.unwrap();
    });
}
