//! The count of who is connected, over a cloud made of what the cloud's own
//! test holds it to (`workers/control-plane/test/seam/connected-hosts.test.ts`
//! of boomdrive-cloud), on tokio's paused clock.

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};
use sluice_seams::connected::Presence;
use weir_resident::kit::Kit;

use super::*;
use crate::drive::tests::run;

const LEASE: Duration = Duration::from_secs(300);
const MINUTE: Duration = Duration::from_secs(60);

/// How long a test waits first, so that it looks and acts between two reads
/// and never at the moment of one.
pub(crate) const SETTLED: Duration = Duration::from_secs(70);

/// How old a socket's last reply may be for its host to count as connected.
const SEEN_WITHIN: Duration = Duration::from_secs(30);

/// A client pings at its connect and every 10 seconds, and the cloud's runtime
/// answers each ping by itself.
const PING: Duration = Duration::from_secs(10);

/// The object of one store in the cloud.
#[derive(Clone, Default)]
pub(crate) struct Cloud(Arc<Mutex<Inside>>);

#[derive(Default)]
struct Inside {
    sockets: Vec<Socket>,
    connects: u64,
    /// It does not know the question, as before the cloud's 4d2f8cb261.
    old: bool,
    /// Which of the reads fail, by their number from here on.
    fails: Option<fn(usize) -> bool>,
    since_then: usize,
    /// How many reads each host made.
    reads: BTreeMap<String, usize>,
}

struct Socket {
    /// The name that the cloud holds for the host.
    name: String,
    facts: Option<Value>,
    connect: u64,
    connected: Instant,
    /// From when it answers no more, though nobody closed it.
    silent: Option<Instant>,
}

impl Socket {
    fn last_reply(&self, now: Instant) -> Instant {
        let until = self.silent.unwrap_or(now).min(now) - self.connected;
        let pings = until.as_secs() / PING.as_secs();
        self.connected + PING * u32::try_from(pings).unwrap()
    }
}

/// The facts of the host `name` that the cloud's test gives its `studio`.
pub(crate) fn facts(name: &str) -> Value {
    json!({
        "host": name,
        "signer": name,
        "signer_key_fingerprint": "SHA256:FLERNAwV33Oo5uEsZVW5xjK2hOWcWg0ZAiBHpvY7/XM",
        "platforms": ["aarch64-darwin"],
        "free_cpu_cores": 6,
        "free_memory_bytes": 17_179_869_184_u64,
        "is_draining": false,
        "unpushable_repositories": [],
    })
}

/// [`facts`], which name `repositories` as those that it can not push to.
pub(crate) fn unpushable(name: &str, repositories: &[&str]) -> Value {
    let mut facts = facts(name);
    facts["unpushable_repositories"] = json!(repositories);
    facts
}

/// Why the cloud refuses `facts` of the host that it holds as `name`, in its
/// own words.
fn refused(facts: &str, name: &str) -> Option<String> {
    let thousands = |n: usize| format!("{},{:03}", n / 1000, n % 1000);
    if facts.len() > 2_048 {
        let size = thousands(facts.len());
        return Some(format!(
            "a host's facts are at most 2,048 bytes of JSON, and these are {size}"
        ));
    }
    let facts: Value = serde_json::from_str(facts).unwrap();
    let host = facts["host"].as_str().unwrap();
    (host != name).then(|| {
        format!(
            "these facts name the host {host}, and the cloud holds this host as {name}; give the \
             name it attached under"
        )
    })
}

impl Cloud {
    fn inside(&self) -> std::sync::MutexGuard<'_, Inside> {
        locked(&self.0)
    }

    /// A cloud that does not know the question.
    pub(crate) fn old() -> Cloud {
        let cloud = Cloud::default();
        cloud.inside().old = true;
        cloud
    }

    /// The computer that the cloud holds as `name` connects, with no facts yet.
    pub(crate) fn door(&self, name: &str) -> Arc<Door> {
        let door = Arc::new(Door {
            cloud: self.clone(),
            name: name.into(),
            line: watch::channel(Line::Down).0,
            facts: Mutex::default(),
        });
        door.connect();
        door
    }

    /// Another host connects with `facts`, or changes them.
    pub(crate) fn has(&self, facts: Value) {
        let name = facts["host"].as_str().unwrap().to_string();
        let mut inside = self.inside();
        let open = |s: &&mut Socket| s.name == name && s.silent.is_none();
        if let Some(socket) = inside.sockets.iter_mut().find(open) {
            socket.facts = Some(facts);
            return;
        }
        inside.connect(&name, Some(facts));
    }

    /// The host `name` stops with no word: its socket stays open and answers
    /// no more.
    pub(crate) fn hush(&self, name: &str) {
        let now = Instant::now();
        let mut inside = self.inside();
        let of_it = inside.sockets.iter_mut().filter(|s| s.name == name);
        of_it.for_each(|s| s.silent = Some(now));
    }

    /// The host `name` closes its connection.
    pub(crate) fn leaves(&self, name: &str) {
        self.inside().sockets.retain(|s| s.name != name);
    }

    /// From now each read whose number, from 0, `fails` names fails.
    fn fail(&self, fails: fn(usize) -> bool) {
        let mut inside = self.inside();
        (inside.fails, inside.since_then) = (Some(fails), 0);
    }

    /// How often `name` read the list.
    pub(crate) fn reads(&self, name: &str) -> usize {
        self.inside().reads.get(name).copied().unwrap_or_default()
    }

    /// The facts of `name` as the cloud has them.
    pub(crate) fn facts_of(&self, name: &str) -> Option<HostFacts> {
        let inside = self.inside();
        let facts = inside.sockets.iter().rev().find(|s| s.name == name)?;
        serde_json::from_value(facts.facts.clone()?).unwrap()
    }
}

impl Inside {
    fn connect(&mut self, name: &str, facts: Option<Value>) -> u64 {
        self.connects += 1;
        self.sockets.push(Socket {
            name: name.into(),
            facts,
            connect: self.connects,
            connected: Instant::now(),
            silent: None,
        });
        self.connects
    }

    /// Of the sockets with facts whose last reply is at most 30 seconds old,
    /// the newest of each host, ordered by name.
    fn hosts(&self) -> Value {
        let now = Instant::now();
        let mut newest = BTreeMap::new();
        for socket in &self.sockets {
            let reply = socket.last_reply(now);
            let Some(facts) = socket.facts.as_ref().filter(|_| now - reply <= SEEN_WITHIN) else {
                continue;
            };
            let at = chrono::DateTime::from_timestamp(1_798_275_605, 0).unwrap();
            let at = at - (now - reply);
            let mut line = facts.clone();
            line["last_seen_at"] = json!(at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            newest.insert(socket.name.clone(), line);
        }
        newest.into_values().collect()
    }
}

/// A computer's connection to the object, as weir is to give it.
pub(crate) struct Door {
    cloud: Cloud,
    name: String,
    line: watch::Sender<Line>,
    facts: Mutex<Option<String>>,
}

impl Door {
    /// Connects, with the facts that it has.
    pub(crate) fn connect(&self) {
        let facts = locked(&self.facts).clone();
        let mut inside = self.cloud.inside();
        // An old cloud does not read them.
        let read = facts.as_ref().filter(|_| !inside.old);
        let line = match read.and_then(|facts| refused(facts, &self.name)) {
            Some(words) => Line::Refused(words),
            None => {
                let facts = facts.map(|facts| serde_json::from_str(&facts).unwrap());
                Line::Up(inside.connect(&self.name, facts))
            }
        };
        drop(inside);
        self.line.send_replace(line);
    }

    /// Its connection breaks.
    pub(crate) fn lose(&self) {
        let connect = match *self.line.borrow() {
            Line::Up(connect) => connect,
            _ => 0,
        };
        self.cloud.inside().sockets.retain(|s| s.connect != connect);
        self.line.send_replace(Line::Down);
    }
}

impl Link for Door {
    fn say(&self, facts: &HostFacts) {
        let facts = serde_json::to_string(facts).unwrap();
        *locked(&self.facts) = Some(facts.clone());
        let line = self.line.borrow().clone();
        let Line::Up(connect) = line else {
            return;
        };
        let changed = {
            let mut inside = self.cloud.inside();
            let own = inside.sockets.iter_mut().find(|s| s.connect == connect);
            let own = own.filter(|s| s.facts.is_some() && refused(&facts, &self.name).is_none());
            own.map(|s| s.facts = Some(serde_json::from_str(&facts).unwrap()))
        };
        // One that is open with none, and one that is refused.
        if changed.is_none() {
            self.lose();
            self.connect();
        }
    }

    fn read(&self) -> Reading<'_> {
        let mut inside = self.cloud.inside();
        *inside.reads.entry(self.name.clone()).or_default() += 1;
        let number = inside.since_then;
        inside.since_then += 1;
        let answer = match inside.fails {
            _ if inside.old => Err("404 not found".to_string()),
            Some(fails) if fails(number) => Err("503".to_string()),
            _ => Ok(Heard {
                asked: Instant::now(),
                hosts: serde_json::from_value(inside.hosts()).unwrap(),
            }),
        };
        Box::pin(std::future::ready(answer))
    }

    fn line(&self) -> watch::Receiver<Line> {
        self.line.subscribe()
    }
}

/// The count of one computer, `deneb` unless a test says another.
struct Watching {
    live: Arc<Live>,
    door: Arc<Door>,
    host: &'static str,
    look: Arc<Mutex<Look>>,
    stood: watch::Sender<u64>,
    told: Arc<AtomicUsize>,
    tasks: Tasks,
}

/// The sign of life of `host`, with 6 cores and 16 GiB free of 8 and 24.
pub(crate) fn alive_of(host: &str) -> Alive {
    let cost = |cores, gib: u64| Cost {
        cores,
        memory: gib << 30,
    };
    Alive {
        host: host.into(),
        signer: Some(host.into()),
        system: Some("aarch64-darwin".into()),
        allocation: Some(cost(8, 24)),
        holds: Some(cost(2, 8)),
        share: Some(2),
        ..Alive::default()
    }
}

/// `host` connected to `cloud`, with something to count or nothing.
fn watching(kit: &Kit, cloud: &Cloud, host: &'static str, counts: bool) -> Watching {
    let door = cloud.door(host);
    over(kit, door, host, counts)
}

fn over(kit: &Kit, door: Arc<Door>, host: &'static str, counts: bool) -> Watching {
    let watching = quiet(kit, door, host, counts);
    watching.live.shows("acme/shop", alive_of(host));
    watching
}

/// [`over`], with no sign of life.
fn quiet(kit: &Kit, door: Arc<Door>, host: &'static str, counts: bool) -> Watching {
    let told = Arc::new(AtomicUsize::new(0));
    let more = told.clone();
    let tell: Tell = Arc::new(move || {
        more.fetch_add(1, Ordering::Relaxed);
    });
    let tells = Arc::new(Mutex::new(vec![tell]));
    let live = Arc::new(Live::new(Some(door.clone() as Arc<dyn Link>), EVERY, tells));
    let look = Arc::new(Mutex::new(Look {
        counts,
        host: Some(host.into()),
        signer_key: Some("SHA256:own".into()),
        ..Look::default()
    }));
    let (stood, moves) = watch::channel(0);
    let tasks = kit.tasks().scope();
    let looks = look.clone();
    live.serve(&tasks, move || Ok(locked(&looks).clone()), moves);
    Watching {
        live,
        door,
        host,
        look,
        stood,
        told,
        tasks,
    }
}

impl Watching {
    fn here(&self) -> Here {
        match self.live.connected(self.host, true) {
            Connected::Here(here) => here,
            other => panic!("{other:?}"),
        }
    }

    /// How long it misses vega.
    fn unseen(&self) -> Duration {
        match Connected::Here(self.here()).of("vega") {
            Presence::NotConnected { unseen } => unseen,
            other => panic!("{other:?}"),
        }
    }

    fn told(&self) -> usize {
        self.told.swap(0, Ordering::Relaxed)
    }
}

/// `time` passes, and all that is due in it happens.
pub(crate) async fn pass(time: Duration) {
    tokio::time::sleep(time).await;
}

/// The one that has something to count sees the other with all that it says of
/// itself, and the other, which leads, never reads.
#[test]
fn a_computer_sees_the_lead_and_what_it_says() {
    run(|kit| async move {
        let cloud = Cloud::default();
        let vega = watching(&kit, &cloud, "vega", false);
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(SETTLED).await;
        let here = deneb.here();
        assert_eq!(here.hosts.keys().collect::<Vec<_>>(), ["deneb", "vega"]);
        let of = &here.hosts["vega"];
        assert!(of.connected_for >= Duration::from_secs(25), "{of:?}");
        let said = Facts {
            signer: Some("vega".into()),
            signer_key: Some("SHA256:own".into()),
            systems: BTreeSet::from(["aarch64-darwin".into()]),
            free_cores: 6.0,
            free_memory: 16 << 30,
            draining: false,
            unpushable: BTreeSet::new(),
        };
        assert_eq!(of.facts, said);
        assert_eq!(cloud.reads("vega"), 0);
        assert_eq!(vega.live.connected("vega", true), Connected::Unknown);
    });
}

/// A host that stops with no word is missed from the first list without it,
/// each change is told once, and time alone is no change.
#[test]
fn a_host_that_goes_with_no_word_is_missed_from_then() {
    run(|kit| async move {
        let cloud = Cloud::default();
        cloud.has(facts("vega"));
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(SETTLED).await;
        deneb.told();
        pass(5 * MINUTE).await;
        assert_eq!(deneb.told(), 0, "nothing changed");
        let mut busy = facts("vega");
        busy["free_cpu_cores"] = json!(1);
        cloud.has(busy.clone());
        pass(SETTLED).await;
        assert_eq!(deneb.told(), 0, "only its free room changed");
        busy["is_draining"] = json!(true);
        cloud.has(busy);
        pass(SETTLED).await;
        assert_eq!(deneb.told(), 1, "it takes no new work");
        cloud.hush("vega");
        pass(LEASE).await;
        assert!(deneb.unseen() < LEASE, "the cloud itself waits 30 seconds");
        assert_eq!(deneb.told(), 1);
        pass(Duration::from_secs(95)).await;
        assert!(deneb.unseen() >= LEASE);
        assert_eq!(deneb.told(), 0);
    });
}

/// While the list stands still for nine minutes nobody is there or gone, and
/// after it every count begins again: vega came back unseen and went just now.
#[test]
fn a_list_that_stands_still_ends_every_count() {
    run(|kit| async move {
        let cloud = Cloud::default();
        cloud.has(facts("vega"));
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(SETTLED).await;
        cloud.leaves("vega");
        pass(MINUTE).await;
        assert!(deneb.unseen() > Duration::ZERO);
        deneb.told();
        cloud.fail(|_| true);
        pass(9 * MINUTE).await;
        assert_eq!(deneb.live.connected("deneb", true), Connected::Unknown);
        assert_eq!(deneb.told(), 1);
        cloud.fail(|_| false);
        pass(EVERY).await;
        assert!(deneb.unseen() < EVERY);
        assert_eq!(deneb.told(), 1);
    });
}

/// Neither every second read that fails nor two in a row end a count.
#[test]
fn reads_that_fail_between_others_end_no_count() {
    for fails in [|n| n % 2 == 0, |n| n % 3 != 2] as [fn(usize) -> bool; 2] {
        run(|kit| async move {
            let cloud = Cloud::default();
            cloud.has(facts("vega"));
            let deneb = watching(&kit, &cloud, "deneb", true);
            pass(SETTLED).await;
            cloud.leaves("vega");
            cloud.fail(fails);
            pass(Duration::from_secs(90)).await;
            for _ in 0..30 {
                // Asked at any moment, it is known.
                deneb.unseen();
                pass(Duration::from_secs(13)).await;
            }
            assert!(deneb.unseen() >= LEASE);
        });
    }
}

/// The cloud refuses the facts of a computer that attached under another name:
/// the answer is its words with the line to write, and nobody is known to be
/// gone. Under that name the computer is connected, and may lead.
#[test]
fn a_refused_name_is_told_with_the_line_to_write() {
    run(|kit| async move {
        let cloud = Cloud::default();
        cloud.has(facts("vega"));
        let deneb = over(&kit, cloud.door("studio"), "deneb", true);
        pass(SETTLED).await;
        let words = "these facts name the host deneb, and the cloud holds this host as studio; \
                     give the name it attached under. Write `name = \"studio\"` under [peers] \
                     in this host's own file, then run `sluice host --stop`: the next command \
                     starts it again";
        let now = deneb.live.connected("deneb", true);
        assert_eq!(now, Connected::Refused(words.into()));
        assert_eq!(now.of("vega"), Presence::Refused(words));
        assert_eq!(deneb.live.connected("deneb", false), now);
        assert!(deneb.told() >= 1);
        let studio = over(&kit, cloud.door("studio"), "studio", true);
        pass(SETTLED).await;
        let now = studio.live.connected("studio", false);
        assert!(
            matches!(now.of("studio"), Presence::Connected(_)),
            "{now:?}"
        );
    });
}

/// A cloud that does not know the question answers for nobody, however long it
/// is asked, and for a branch that nobody leads too.
#[test]
fn an_old_cloud_knows_nobody() {
    run(|kit| async move {
        let cloud = Cloud::old();
        cloud.has(facts("vega"));
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(30 * MINUTE).await;
        deneb.live.greet().await;
        for of_another in [true, false] {
            let now = deneb.live.connected("deneb", of_another);
            assert_eq!(now, Connected::Unknown);
        }
        assert!(!deneb.live.ask().await);
    });
}

/// This computer's own reconnect begins every count again.
#[test]
fn a_reconnect_begins_every_count_again() {
    run(|kit| async move {
        let cloud = Cloud::default();
        cloud.has(facts("vega"));
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(SETTLED).await;
        cloud.leaves("vega");
        pass(4 * MINUTE).await;
        assert!(deneb.unseen() > 3 * MINUTE);
        deneb.told();
        deneb.door.lose();
        assert_eq!(deneb.live.connected("deneb", true), Connected::Unknown);
        pass(MINUTE).await;
        assert_eq!(deneb.told(), 1);
        deneb.door.connect();
        pass(Duration::from_secs(1)).await;
        assert!(deneb.unseen() < Duration::from_secs(1));
        assert!(deneb.told() >= 1);
        let own = cloud.facts_of("deneb").expect("the connect carries them");
        assert_eq!(own.free_cpu_cores, 6.0);
    });
}

/// With nothing to count nobody reads. A branch that nobody leads and where
/// nothing waits needs the cloud's answer once for each connect; then the
/// connection is enough for it, and still nobody is known for a branch that
/// another host leads.
#[test]
fn with_nothing_to_count_the_list_is_not_read() {
    run(|kit| async move {
        let cloud = Cloud::default();
        cloud.has(facts("vega"));
        let deneb = watching(&kit, &cloud, "deneb", false);
        pass(60 * MINUTE).await;
        assert_eq!(cloud.reads("deneb"), 0);
        assert_eq!(deneb.live.connected("deneb", false), Connected::Unknown);

        for _ in 0..3 {
            deneb.live.greet().await;
            pass(20 * MINUTE).await;
        }
        assert_eq!(cloud.reads("deneb"), 1);
        assert_eq!(deneb.live.connected("deneb", true), Connected::Unknown);
        let now = deneb.live.connected("deneb", false);
        assert!(matches!(now, Connected::Here(_)));
        let unseen = Duration::ZERO;
        assert_eq!(now.of("vega"), Presence::NotConnected { unseen });

        // Work comes to a branch that vega leads.
        locked(&deneb.look).counts = true;
        deneb.stood.send_modify(|n| *n += 1);
        pass(10 * MINUTE).await;
        let reads = cloud.reads("deneb");
        assert!((20..=22).contains(&reads), "{reads} in ten minutes");
        assert!(deneb.here().hosts.contains_key("vega"));
    });
}

/// How long vega can not push goes on where its names become too many to
/// give, and where they are few again.
#[test]
fn the_one_entry_for_all_goes_on_with_each_count() {
    run(|kit| async move {
        let cloud = Cloud::default();
        cloud.has(unpushable("vega", &["acme/shop"]));
        let deneb = watching(&kit, &cloud, "deneb", true);
        let barred = |name: &str| barred_from(&deneb.here().hosts["vega"], name);
        pass(SETTLED + MINUTE).await;
        cloud.has(unpushable("vega", &["*"]));
        pass(2 * MINUTE).await;
        let (shop, site) = (barred("acme/shop").unwrap(), barred("acme/site").unwrap());
        assert!(shop > 3 * MINUTE, "{shop:?}");
        assert!(site > MINUTE && site < 2 * MINUTE, "{site:?}");
        cloud.has(unpushable("vega", &["acme/site"]));
        pass(2 * MINUTE).await;
        assert_eq!(barred("acme/shop"), None);
        assert!(barred("acme/site").unwrap() > 3 * MINUTE);
    });
}

/// The facts are never past what the cloud takes.
#[test]
fn names_that_are_too_many_become_one_entry() {
    run(|kit| async move {
        let cloud = Cloud::default();
        let deneb = watching(&kit, &cloud, "deneb", false);
        let says = |count: usize| {
            let names = (0..count).map(|n| format!("acme/repository-{n:03}"));
            locked(&deneb.look).unpushable = names.collect();
            deneb.live.wake();
        };
        says(3);
        pass(SETTLED).await;
        let own = || cloud.facts_of("deneb").unwrap().unpushable_repositories;
        assert_eq!(own().len(), 3);
        says(200);
        pass(MINUTE).await;
        assert_eq!(own(), ["*"]);
        says(0);
        pass(MINUTE).await;
        assert!(own().is_empty());
        assert!(matches!(*deneb.door.line.borrow(), Line::Up(_)));
    });
}

/// A computer that never shows a sign of life, since no branch of it asks for
/// one, is in the cloud's list as soon as it has a name.
#[test]
fn a_computer_that_shows_no_sign_of_life_is_listed() {
    run(|kit| async move {
        let cloud = Cloud::default();
        let vega = quiet(&kit, cloud.door("vega"), "vega", false);
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(SETTLED).await;
        assert!(deneb.here().hosts.contains_key("vega"));
        let own = cloud.facts_of("vega").expect("its facts");
        assert_eq!((own.signer, own.signer_key_fingerprint), (None, None));
        drop(vega);
    });
}

/// A host gives its signer and its key together or neither, so that nobody
/// takes it for one that may lead while it finds itself that it may not.
#[test]
fn a_signer_is_given_with_its_key_or_not_at_all() {
    run(|kit| async move {
        let cloud = Cloud::default();
        let deneb = watching(&kit, &cloud, "deneb", false);
        let signs = || {
            let own = cloud.facts_of("deneb").unwrap();
            (own.signer, own.signer_key_fingerprint)
        };
        pass(SETTLED).await;
        assert_eq!(signs(), (Some("deneb".into()), Some("SHA256:own".into())));
        locked(&deneb.look).signer_key = None;
        deneb.live.wake();
        pass(MINUTE).await;
        assert_eq!(signs(), (None, None));
        locked(&deneb.look).signer_key = Some("SHA256:own".into());
        let nameless = Alive {
            signer: None,
            ..alive_of("deneb")
        };
        deneb.live.shows("acme/shop", nameless);
        pass(MINUTE).await;
        assert_eq!(signs(), (None, None));
    });
}

/// Nothing of it runs once the store's tasks have stopped.
#[test]
fn nothing_outlives_the_store() {
    run(|kit| async move {
        let cloud = Cloud::default();
        let deneb = watching(&kit, &cloud, "deneb", true);
        pass(SETTLED).await;
        deneb.tasks.stop(MINUTE).await.unwrap();
        let reads = cloud.reads("deneb");
        assert!(reads > 0);
        assert_eq!(Arc::strong_count(&deneb.live), 1);
        pass(10 * MINUTE).await;
        assert_eq!(cloud.reads("deneb"), reads);
    });
}
