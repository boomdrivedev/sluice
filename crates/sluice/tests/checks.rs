//! The check seam's profile where it starts no process: the runs it
//! refuses before anything of them runs, and where it looks for the
//! container engine. What it does with real processes, and what the
//! engine's client reads over real sockets, is in the end-to-end binary
//! (`tests/end_to_end/processes.rs`).

mod support;

use std::path::{Path, PathBuf};
use std::time::Duration;

use sluice::instance::{HostCache, Instance};
use sluice::profiles::checks::{docker_host, Checks, Endpoint, EngineTls};
use sluice_seams::{Limits, Place, RunRequest, Setting, Settings, Tests};
use support::Scratch;

/// The check profile of a test that runs nothing, over `common`, a
/// scratch directory standing for the repository's common directory:
/// nothing of git is read, so none is made.
fn profile(common: &Scratch) -> Checks {
    caching_at(common.path(), Vec::new())
}

/// The check profile of the repository whose common directory is
/// `common`, on a host that declares `caches`.
fn caching_at(common: &Path, caches: Vec<HostCache>) -> Checks {
    Checks::new(
        common,
        PathBuf::from(env!("CARGO_BIN_EXE_sluice")),
        Instance {
            bound: 2,
            reserved: 0,
            processors: 8,
            forge: None,
            signing: None,
            peers: Default::default(),
            systems: None,
            caches,
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            aws: Default::default(),
            managed: false,
        },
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
        beyond: Vec::new(),
        limit: Some(Duration::from_secs(60)),
        limits: Limits::default(),
        tests,
        command: None,
        replay: true,
        system: None,
    }
}

/// 35: a declared cache that is the run's checkout, holds it or lies
/// inside it refuses the run before anything of it runs, naming the cache.
#[test]
fn a_cache_holding_the_checkout_is_refused() {
    let repo = Scratch::new("checks-cache-checkout");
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
            &common,
            vec![HostCache {
                dir: dir.clone(),
                socket: None,
                env: Default::default(),
            }],
        );
        let err = format!(
            "{:#}",
            support::start(&c, &placed(repo.path(), at, name, command("touch ran"))).unwrap_err()
        );
        assert!(
            err.contains(&format!("dir {} {how} this run's checkout", dir.display())),
            "{err}"
        );
        assert!(err.contains("outside every checkout"), "{err}");
        assert!(!c.runs().dir(name).join("request.json").exists());
    }
    assert!(!repo.path().join("ran").exists());
}

/// 71: the bound is the instance's.
#[test]
fn the_bound_is_the_instances() {
    let repo = Scratch::new("checks-bound");
    assert_eq!(profile(&repo).bound().unwrap(), 2);
}

/// A policy that names no runner, or one sluice lacks, refuses the run.
#[test]
fn an_unknown_runner_is_refused() {
    let dir = Scratch::new("checks-runner");
    let common = dir.path().join(".git");
    std::fs::create_dir_all(&common).unwrap();
    let c = caching_at(&common, Vec::new());
    let at = "0123456789abcdef0123456789abcdef01234567";
    assert!(support::start(&c, &placed(dir.path(), at, "p1", Settings::new())).is_err());
    let tests = Settings::from([("runner".into(), Setting::Text("make".into()))]);
    assert!(support::start(&c, &placed(dir.path(), at, "p2", tests)).is_err());
}

/// 84: a run that asks for no engine is met, with no socket looked at.
#[test]
fn a_run_that_asks_for_no_engine_is_met_with_none() {
    let repo = Scratch::new("checks-engine-unasked");
    let dir = Scratch::short();
    let c = profile(&repo).with_engine_sockets(vec![dir.path().join("e.sock")]);
    assert_eq!(c.unmet(&Limits::default()).unwrap(), None);
}

/// A TCP endpoint on this host's loopback at `port`, plain or over `tls`.
fn local(port: u16, tls: Option<EngineTls>) -> Endpoint {
    Endpoint::Tcp {
        host: "127.0.0.1".into(),
        port,
        tls,
    }
}

/// Design D5: `DOCKER_HOST` read as the engine's client reads it.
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
