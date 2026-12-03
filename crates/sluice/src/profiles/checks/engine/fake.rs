//! Container engines in this process, for unit tests: each call the engine
//! client makes reaches a fake by the endpoint it names, with no
//! connection, so a test of what sluice does with an engine's answers binds
//! no socket.
//!
//! [`Engines`] are the engines a test serves, each at an endpoint. An
//! endpoint where none is served refuses the connection, as one that
//! nothing listens on does. A unix socket's path is matched by the path it
//! resolves to, so a link to it reaches its engine; the client looks for a
//! file at the path before it asks, so a test makes one there. Each
//! [`Engine`] answers a ping `200`, unless told to fail it; lists the
//! containers it holds, less those removed; removes one asked with
//! `force=true&v=true` and answers `204`, a `404` for one it does not hold,
//! or [`REFUSED`] while told to refuse it; answers a `400` to a removal
//! without both of its parameters, and a `404` to any other call. Every
//! ping and call is kept, at whatever endpoint.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::Endpoint;
use super::Transport;

/// What an [`Engine`] answers a removal it refuses: its status and its
/// `message`.
pub(crate) const REFUSED: (u16, &str) = (
    500,
    "could not kill the container: the fake engine refuses it",
);

/// What an endpoint where no engine is served says to a ping or a call.
pub(crate) const NOTHING_LISTENS: &str = "refused the connection";

/// The containers an [`Engine`] holds, made at each ask.
type Held = Box<dyn Fn() -> serde_json::Value + Send>;

/// What an [`Engine`] holds and was asked.
struct State {
    /// What it answers a ping.
    ping: Result<(), String>,
    held: Held,
    /// The ids removed, in order: no longer listed.
    removed: Vec<String>,
    /// The removals still to refuse, by id.
    refuse: BTreeMap<String, u32>,
    /// How many times its containers were listed.
    listings: u32,
}

/// One fake engine, served at an endpoint by [`Engines::serve`].
#[derive(Clone)]
pub(crate) struct Engine(Arc<Mutex<State>>);

impl Engine {
    /// Hold `containers`, a list as `GET /containers/json` gives one.
    pub(crate) fn hold(&self, containers: serde_json::Value) -> &Engine {
        self.hold_with(move || containers.clone())
    }

    /// Hold the containers `make` makes, at each listing and each removal.
    pub(crate) fn hold_with(
        &self,
        make: impl Fn() -> serde_json::Value + Send + 'static,
    ) -> &Engine {
        self.0.lock().unwrap().held = Box::new(make);
        self
    }

    /// Answer each ping as an engine that does not answer `200`, with
    /// `words`.
    pub(crate) fn failing_ping(&self, words: &str) -> &Engine {
        self.0.lock().unwrap().ping = Err(words.to_string());
        self
    }

    /// Refuse the next `times` removals of `id` with [`REFUSED`].
    pub(crate) fn refuse(&self, id: &str, times: u32) -> &Engine {
        self.0.lock().unwrap().refuse.insert(id.to_string(), times);
        self
    }

    /// The ids removed, in order.
    pub(crate) fn removed(&self) -> Vec<String> {
        self.0.lock().unwrap().removed.clone()
    }

    /// How many times its containers were listed.
    pub(crate) fn listings(&self) -> u32 {
        self.0.lock().unwrap().listings
    }

    /// Its answer to `method` at `target`: a status and a body.
    fn answer(&self, method: &str, target: &str) -> (u16, Vec<u8>) {
        let message = |m: &str| serde_json::json!({ "message": m }).to_string();
        let mut s = self.0.lock().unwrap();
        let (status, body) = match (method, target.split_once('?')) {
            ("GET", Some(("/containers/json", "all=true"))) => {
                s.listings += 1;
                let listed: Vec<_> = (s.held)()
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| !s.removed.iter().any(|r| c["Id"] == r.as_str()))
                    .cloned()
                    .collect();
                (200, serde_json::Value::from(listed).to_string())
            }
            ("DELETE", Some((path, query))) if path.starts_with("/containers/") => {
                let id = &path["/containers/".len()..];
                if query != "force=true&v=true" {
                    (400, message(&format!("asked {query}")))
                } else if s.refuse.get(id).is_some_and(|n| *n > 0) {
                    *s.refuse.get_mut(id).unwrap() -= 1;
                    (REFUSED.0, message(REFUSED.1))
                } else {
                    let holds = (s.held)()
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|c| c["Id"] == id)
                        && !s.removed.iter().any(|r| r == id);
                    match holds {
                        true => {
                            s.removed.push(id.to_string());
                            (204, String::new())
                        }
                        false => (404, message(&format!("No such container: {id}"))),
                    }
                }
            }
            _ => (404, message("page not found")),
        };
        (status, body.into_bytes())
    }
}

/// The engines a test serves, by endpoint, and each ask that reached any
/// endpoint.
#[derive(Clone, Default)]
pub(crate) struct Engines {
    served: Arc<Mutex<Vec<(Endpoint, Engine)>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Engines {
    /// An engine served at `at`, holding no container.
    pub(crate) fn serve(&self, at: Endpoint) -> Engine {
        let engine = Engine(Arc::new(Mutex::new(State {
            ping: Ok(()),
            held: Box::new(|| serde_json::json!([])),
            removed: Vec::new(),
            refuse: BTreeMap::new(),
            listings: 0,
        })));
        let at = resolved(&at);
        self.served.lock().unwrap().push((at, engine.clone()));
        engine
    }

    /// Each ping and call asked, in order: the endpoint as the client
    /// named it, then `ping`, or the call's method and target.
    pub(crate) fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    /// The engine at `at`, once `what` is kept as asked of it.
    fn at(&self, at: &Endpoint, what: &str) -> Option<Engine> {
        self.asked.lock().unwrap().push(format!("{at} {what}"));
        let at = resolved(at);
        let served = self.served.lock().unwrap();
        served
            .iter()
            .find(|(e, _)| *e == at)
            .map(|(_, e)| e.clone())
    }
}

/// `at`, a unix socket's path as it resolves.
fn resolved(at: &Endpoint) -> Endpoint {
    match at {
        Endpoint::Unix(p) => Endpoint::Unix(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())),
        tcp => tcp.clone(),
    }
}

impl Transport for Engines {
    fn ping(&self, at: &Endpoint) -> Result<(), String> {
        match self.at(at, "ping") {
            Some(engine) => engine.0.lock().unwrap().ping.clone(),
            None => Err(NOTHING_LISTENS.into()),
        }
    }

    fn call(
        &self,
        at: &Endpoint,
        method: &str,
        path: &str,
        _wait: Duration,
        _most: u64,
    ) -> Result<(u16, Vec<u8>), String> {
        match self.at(at, &format!("{method} {path}")) {
            Some(engine) => Ok(engine.answer(method, path)),
            None => Err(NOTHING_LISTENS.into()),
        }
    }
}

/// A file at `path`, where the client looks for a unix socket before it
/// asks: its path.
pub(crate) fn socket_at(path: PathBuf) -> PathBuf {
    std::fs::write(&path, "").unwrap();
    path
}

/// A container as an engine lists it: `id`, named `/<id>`, mounting each
/// of `mounts`, publishing each of `ports` on the host, and labelled with
/// each of `labels`.
pub(crate) fn container(
    id: &str,
    mounts: &[&Path],
    ports: &[u16],
    labels: &[(&str, &str)],
) -> serde_json::Value {
    let labels: serde_json::Map<_, _> = labels
        .iter()
        .map(|(k, v)| (k.to_string(), serde_json::Value::from(*v)))
        .collect();
    serde_json::json!({
        "Id": id,
        "Names": [format!("/{id}")],
        "Image": "fake",
        "Labels": labels,
        "Ports": ports
            .iter()
            .map(|p| serde_json::json!({"IP": "0.0.0.0", "PrivatePort": 80, "PublicPort": p, "Type": "tcp"}))
            .collect::<Vec<_>>(),
        "Mounts": mounts
            .iter()
            .map(|m| serde_json::json!({"Type": "bind", "Source": m, "Destination": "/mnt", "RW": true}))
            .collect::<Vec<_>>(),
    })
}
