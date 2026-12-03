//! The check seam's profile where it starts no process: the runs it
//! refuses before anything of them runs, and the container engine it
//! looks for and asks over the engine's API, a server of the test's own.
//! What it does with real processes is in the end-to-end binary
//! (`tests/end_to_end/processes.rs`).

mod support;

use std::path::{Path, PathBuf};
use std::time::Duration;

use sluice::instance::{HostCache, Instance};
use sluice::profiles::checks::{docker_host, Checks, Endpoint, EngineTls};
use sluice_seams::{Limits, Network, Place, RunRequest, Setting, Settings, Tests};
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

/// The limits of a run that may reach the container engine.
fn docker() -> Limits {
    Limits {
        docker: true,
        ..Limits::default()
    }
}

/// 84, record 0074 (design D2): an engine that answers `200` to `GET
/// /_ping` at a socket the run would reach meets a run that asks for one;
/// a path with no socket beside it is passed over.
fn an_engine_that_answers_meets_a_run_that_asks_for_one() {
    let repo = Scratch::new("checks-engine");
    let dir = Scratch::short();
    let socket = support::engine(dir.path(), "HTTP/1.0 200 OK");
    let c = profile(&repo).with_engine_sockets(vec![dir.path().join("none.sock"), socket]);
    assert_eq!(c.unmet(&docker()).unwrap(), None);
}

/// 84, record 0074 (design D2): a socket that answers anything but `200`,
/// one nothing listens on, and none at all each leave a run that asks for
/// an engine unmet, saying where the look found none and what it found.
#[test]
fn a_host_whose_engine_does_not_answer_does_not_meet_it() {
    let repo = Scratch::new("checks-no-engine");

    let dir = Scratch::short();
    let socket = support::engine(dir.path(), "HTTP/1.0 500 Internal Server Error");
    let c = profile(&repo).with_engine_sockets(vec![socket.clone()]);
    let why = c.unmet(&docker()).unwrap().expect("unmet");
    assert!(why.contains(&socket.display().to_string()), "{why}");
    assert!(why.contains("500"), "{why}");

    let dir = Scratch::short();
    let (socket, why) = support::at_a_closed_socket(
        dir.path(),
        |socket| {
            let c = profile(&repo).with_engine_sockets(vec![socket.to_path_buf()]);
            c.unmet(&docker()).unwrap().expect("unmet")
        },
        |_, why| why.contains("refused"),
    );
    assert!(socket.exists(), "the socket nothing listens on stays");
    assert!(why.contains(&socket.display().to_string()), "{why}");
    assert!(why.contains("refused"), "{why}");

    let dir = Scratch::short();
    let socket = dir.path().join("e.sock");
    let c = profile(&repo).with_engine_sockets(vec![socket.clone()]);
    let why = c.unmet(&docker()).unwrap().expect("unmet");
    assert_eq!(
        why,
        format!(
            "no container engine answers: no socket at {}",
            socket.display()
        )
    );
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

/// Design D5; the host-requirements spec's "An engine at a TCP address"
/// and "Nothing answers at the TCP address": an engine answering `200` at
/// a TCP address meets a run that asks for one; an address nothing
/// listens on, and one answering `500`, leave it unmet, naming the address
/// and what it did.
#[test]
fn an_engine_at_a_tcp_address_is_looked_for_there() {
    let repo = Scratch::new("checks-engine-tcp");
    let port = support::tcp_engine("HTTP/1.0 200 OK");
    let c = profile(&repo).with_engine_endpoints(vec![local(port, None)]);
    assert_eq!(c.unmet(&docker()).unwrap(), None);

    let refusal = |closed: u16| {
        format!("no container engine answers: tcp://127.0.0.1:{closed} refused the connection")
    };
    let (closed, why) = support::at_a_closed_port(
        |closed| {
            let c = profile(&repo).with_engine_endpoints(vec![local(closed, None)]);
            c.unmet(&docker()).unwrap()
        },
        |closed, why| why.as_deref() == Some(refusal(closed).as_str()),
    );
    assert_eq!(why.as_deref(), Some(refusal(closed).as_str()));

    let failing = support::tcp_engine("HTTP/1.0 500 Internal Server Error");
    let c = profile(&repo).with_engine_endpoints(vec![local(failing, None)]);
    assert_eq!(
        c.unmet(&docker()).unwrap().as_deref(),
        Some(
            format!("no container engine answers: tcp://127.0.0.1:{failing} answered 500 Internal Server Error").as_str()
        )
    );
}

/// Design D5; the host-requirements spec's "An engine over TLS": an engine
/// that takes only a client certificate its own CA signed is found with
/// the certificate and key `DOCKER_CERT_PATH` holds, verified against its
/// `ca.pem`; without them, or verified against another CA, it is not.
fn an_engine_over_tls_is_found_with_the_clients_certificate() {
    let repo = Scratch::new("checks-engine-tls");
    let certs = Scratch::new("checks-engine-tls-certs");
    let port = support::tls_engine(certs.path());
    let tls = |verify, certs: &std::path::Path| {
        Some(EngineTls {
            verify,
            certs: certs.to_path_buf(),
        })
    };
    let c = profile(&repo).with_engine_endpoints(vec![local(port, tls(true, certs.path()))]);
    assert_eq!(c.unmet(&docker()).unwrap(), None);

    // No client certificate: the engine refuses the connection's TLS.
    let bare = Scratch::new("checks-engine-tls-bare");
    std::fs::copy(certs.path().join("ca.pem"), bare.path().join("ca.pem")).unwrap();
    let c = profile(&repo).with_engine_endpoints(vec![local(port, tls(true, bare.path()))]);
    let why = c.unmet(&docker()).unwrap().expect("unmet");
    assert!(
        why.starts_with(&format!(
            "no container engine answers: tcp://127.0.0.1:{port} "
        )),
        "{why}"
    );

    // Another CA: the engine is not the one its client trusts.
    let other = Scratch::new("checks-engine-tls-other");
    support::tls_engine(other.path());
    for f in ["cert.pem", "key.pem"] {
        std::fs::copy(certs.path().join(f), other.path().join(f)).unwrap();
    }
    let c = profile(&repo).with_engine_endpoints(vec![local(port, tls(true, other.path()))]);
    let why = c.unmet(&docker()).unwrap().expect("unmet");
    assert!(why.contains("invalid peer certificate"), "{why}");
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

/// 84, 87 (design D2): a limit the executor cannot hold leaves a run
/// unmet in the words its start refuses it with, the open executor's and
/// the macOS sandbox's, before any socket is looked at; limits the
/// executor holds are met, and a run that asks for no engine has none
/// looked for.
#[test]
fn a_limit_the_executor_cannot_hold_leaves_a_run_unmet_before_any_socket() {
    let repo = Scratch::new("checks-limits-unmet");
    let dir = Scratch::short();
    let socket = dir.path().join("e.sock");
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let c = profile(&repo).with_engine_sockets(vec![socket]);
    let gig = Some(1 << 30);
    let open = Limits {
        memory: gig,
        ..docker()
    };
    assert_eq!(
        c.unmet(&open).unwrap().as_deref(),
        Some("[executor] memory = 1073741824 bytes: the open executor cannot hold a memory limit")
    );
    let offline = Limits {
        network: Some(Network::Denied),
        ..Limits::default()
    };
    assert_eq!(
        c.unmet(&offline).unwrap().as_deref(),
        Some("[executor] network = Denied: the open executor cannot hold a run's network")
    );
    if cfg!(target_os = "macos") {
        let sandbox = |memory, network| Limits {
            executor: Some("sandbox".into()),
            memory,
            network,
            docker: false,
        };
        assert_eq!(
            c.unmet(&sandbox(gig, None)).unwrap().as_deref(),
            Some(
                "[executor] memory = 1073741824 bytes: the sandbox executor on macOS cannot \
                 hold a memory limit"
            )
        );
        assert_eq!(
            c.unmet(&sandbox(None, Some(Network::Denied))).unwrap(),
            None
        );
    }
    assert_eq!(c.unmet(&Limits::default()).unwrap(), None);
    assert!(
        matches!(listener.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "no socket was looked at"
    );
}

/// A preview's place under `dir`, as the place profile hands it to the
/// end of its containers: its checkout, made, its scratch, its `web` port
/// and its `SLUICE_PLACE` (record 0121).
fn preview_place(dir: &Path) -> Place {
    let path = dir.join("previews/preview+2F0123456789ab");
    std::fs::create_dir_all(path.join("tls")).unwrap();
    Place {
        name: "preview/0123456789ab".into(),
        path,
        tmp: dir.join("scratch/0123456789"),
        env: [
            ("SLUICE_PLACE", "sluice-0a1b2c3d4e"),
            ("SLUICE_PORT_WEB", "20000"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect(),
    }
}

/// Record 0121's four containers for `place`: one mounting a file of its
/// checkout, one publishing its `web` port, one labelled with its
/// `SLUICE_PLACE`, and one of another checkout that does none of these.
fn four_containers(place: &Place, dir: &Path) -> serde_json::Value {
    let other = dir.join("previews/preview+2F0123456789ab-other/tls");
    serde_json::json!([
        support::container("mounts", &[&place.path.join("tls/cert.pem")], &[], &[]),
        support::container("publishes", &[], &[20000], &[]),
        support::container(
            "labelled",
            &[],
            &[],
            &[(sluice::profiles::checks::PLACE_LABEL, "sluice-0a1b2c3d4e")]
        ),
        support::container(
            "other",
            &[&other],
            &[20001],
            &[("sluice.place", "sluice-ffffffffff")]
        ),
    ])
}

/// 34, previews-1 clause 101, record 0121 (design D2, D4), the
/// preview-release spec's "Another checkout's container is left" at the
/// check profile's level: a container that mounts the checkout, one that
/// publishes its port and one labelled with its place are removed, and
/// one of another checkout is left; a link to the engine's socket is the
/// same engine, asked once.
fn the_places_containers_are_removed_and_no_other() {
    let dir = Scratch::short();
    let engine = support::containers_engine(dir.path());
    let place = preview_place(dir.path());
    engine.hold(four_containers(&place, dir.path()));
    let link = dir.path().join("l.sock");
    std::os::unix::fs::symlink(engine.socket(), &link).unwrap();

    sluice::profiles::checks::end_containers(
        &[Endpoint::Unix(link), Endpoint::Unix(engine.socket())],
        &place,
    )
    .unwrap();
    assert_eq!(engine.removed(), ["mounts", "publishes", "labelled"]);
    assert_eq!(engine.listings(), 1, "one engine, asked once");
}

/// Record 0121 (design D5): a removal the engine refuses is named with
/// the engine's words, the other containers are removed all the same, and
/// one the engine says is gone counts as removed.
#[test]
fn a_removal_the_engine_refuses_is_named_and_the_rest_go_on() {
    let dir = Scratch::short();
    let engine = support::containers_engine(dir.path());
    let place = preview_place(dir.path());
    let shown = four_containers(&place, dir.path());
    let asked = std::sync::atomic::AtomicU32::new(0);
    engine.hold_with(move || {
        let mut all = shown.clone();
        // Listed, then gone before its removal: the engine answers 404.
        if asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            let vanished = support::container("vanished", &[], &[20000], &[]);
            all.as_array_mut().unwrap().push(vanished);
        }
        all
    });
    engine.refuse("mounts", 1);

    let e = sluice::profiles::checks::end_containers(&[Endpoint::Unix(engine.socket())], &place)
        .unwrap_err()
        .to_string();
    assert_eq!(
        e,
        format!(
            "could not remove the containers preview/0123456789ab left: mounts: {}",
            support::REFUSED.1
        )
    );
    assert_eq!(engine.removed(), ["publishes", "labelled"]);

    // The next try removes it.
    sluice::profiles::checks::end_containers(&[Endpoint::Unix(engine.socket())], &place).unwrap();
    assert_eq!(engine.removed(), ["publishes", "labelled", "mounts"]);
}

/// Record 0121 (design D4): where no engine answers, there is nothing to
/// end: no endpoint, a socket path with nothing at it, and an engine that
/// answers its ping with a 500 are each passed over.
#[test]
fn a_host_with_no_engine_has_no_container_to_end() {
    let dir = Scratch::short();
    let place = preview_place(dir.path());
    let end = |endpoints: &[Endpoint]| sluice::profiles::checks::end_containers(endpoints, &place);
    end(&[]).unwrap();
    end(&[Endpoint::Unix(dir.path().join("none.sock"))]).unwrap();
    let failing = Scratch::short();
    let socket = support::engine(failing.path(), "HTTP/1.0 500 Internal Server Error");
    end(&[Endpoint::Unix(socket)]).unwrap();
}

/// Record 0121 (design D4): an engine at a TCP address is listed and its
/// containers removed as one on a socket is.
fn a_tcp_engine_is_asked_as_a_socket_is() {
    let dir = Scratch::short();
    let engine = support::tcp_containers_engine();
    let place = preview_place(dir.path());
    engine.hold(four_containers(&place, dir.path()));
    engine.refuse("labelled", 1);
    let at = Endpoint::Tcp {
        host: "127.0.0.1".into(),
        port: engine.port(),
        tls: None,
    };
    let e = sluice::profiles::checks::end_containers(std::slice::from_ref(&at), &place)
        .unwrap_err()
        .to_string();
    assert!(
        e.ends_with(&format!("labelled: {}", support::REFUSED.1)),
        "{e}"
    );
    assert_eq!(engine.removed(), ["mounts", "publishes"]);
    sluice::profiles::checks::end_containers(&[at], &place).unwrap();
    assert_eq!(engine.removed(), ["mounts", "publishes", "labelled"]);
    assert_eq!(engine.listings(), 2);
}

/// The container engine's contract over its API: an engine that answers
/// meets a run that asks for one, over a socket, over TLS with the
/// client's certificate and over TCP, and a place's containers are removed
/// and no other.
#[test]
fn the_container_engine_over_its_api() {
    an_engine_that_answers_meets_a_run_that_asks_for_one();
    an_engine_over_tls_is_found_with_the_clients_certificate();
    a_tcp_engine_is_asked_as_a_socket_is();
    the_places_containers_are_removed_and_no_other();
}
