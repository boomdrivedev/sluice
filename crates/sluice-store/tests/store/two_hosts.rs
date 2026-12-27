//! Computers that share a drive, each with a host folder and stores of its
//! own, on weir's fake cloud on 127.0.0.1. The cloud holds the pushes and the
//! pulls of one computer, so a test forces the order of what they write.
//!
//! The fake cloud knows a computer by its sync token and gives none, so each
//! computer reaches it through a door of its own ([`door`]), which answers
//! the ask for a token and passes on all else.
//!
//! The stores sync over sockets, so their clock goes on by itself. Where a test
//! needs a time to pass, it moves that clock on by hand ([`skip`]) and does not
//! wait.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use sluice_core::deliveries::DriveStore;
use sluice_core::owed::{Collect, ConfirmAs, Confirmation, DeliveryView};
use sluice_core::records::{parse_lines, ResultLine, State as Stage};
use sluice_core::{Peer, Seams, Sluice, Step};
use sluice_events::Event;
use sluice_fakes::Fakes;
use sluice_seams::connected::{Connected, Presence};
use sluice_seams::{
    Brought, Deliveries, Quarantine, QuarantineEvent, QuarantineState, ResultAsk, State,
    StoreEvent, Submitter, Written,
};
use sluice_store::drive::{host_calls, Accounts, Drive, Stores, HOST_TOML, SPOKEN, STORE};
use sluice_store::live::{ConnectedHost, Heard, HostFacts, Line, Link, Links, Reading};
use sluice_store::{StoreDeliveries, StoreQuarantine, StoreState};
use tokio::sync::watch;
use weir_attach::{write_attachment, Attachment, HostKey, KeyName, KeyStore, Origin};
use weir_resident::kit::Cloud;
use weir_resident::store::Build;
use weir_resident::tasks::Tasks;

use crate::cloud::MemoryKeys;
use crate::events::{claimed, finished, formed, lead, passed, planned, submitted};
use crate::git::FakeGit;
use crate::lives::{put, sluice, submit, work, world, POLICY, SIGNED};

const BRANCH: &str = "main";
const DRIVE: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
const REPOSITORY: &str = "o/r";
const ACCOUNT: &str = "acct-1";

/// How long a test waits for a step of its order: past the second or so
/// that a store waits before it pulls again.
const STEP: Duration = Duration::from_secs(30);

/// How long a test looks that nothing comes.
const HELD: Duration = Duration::from_millis(200);

/// Past the time after which a store says that a decision waits for the cloud.
const SAID: Duration = Duration::from_secs(6);

/// A door of a computer to the cloud at `cloud`, which gives it the sync
/// token `token`; the door's origin. While `mute`, no ask who is connected gets
/// an answer. Its threads end with the test program.
fn door(cloud: &str, token: &'static str, mute: &Arc<AtomicBool>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let cloud = cloud.strip_prefix("http://").unwrap().to_string();
    let mute = mute.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            let (cloud, mute) = (cloud.clone(), mute.clone());
            // A connection that breaks is the client's to make again.
            std::thread::spawn(move || drop(pass(stream, &cloud, token, &mute)));
        }
    });
    origin
}

/// Answers the ask for a sync token on `client`, or passes the whole
/// connection on to `cloud`.
fn pass(mut client: TcpStream, cloud: &str, token: &str, mute: &AtomicBool) -> io::Result<()> {
    let mut read = Vec::new();
    let head = loop {
        if let Some(at) = read.windows(4).position(|four| four == b"\r\n\r\n") {
            break at + 4;
        }
        if !more(&mut client, &mut read)? {
            return Ok(());
        }
    };
    if read.starts_with(b"GET /sync/hosts") && mute.load(Ordering::SeqCst) {
        return client.shutdown(Shutdown::Both);
    }
    if !read.starts_with(b"POST /host/v7/sync-token") {
        let mut far = TcpStream::connect(cloud)?;
        far.write_all(&read)?;
        let (mut from, mut to) = (client.try_clone()?, far.try_clone()?);
        std::thread::spawn(move || {
            let _ = io::copy(&mut from, &mut to);
            let _ = to.shutdown(Shutdown::Write);
        });
        let _ = io::copy(&mut far, &mut client);
        return client.shutdown(Shutdown::Both);
    }
    let named = String::from_utf8_lossy(&read[..head]).to_lowercase();
    let length = named
        .lines()
        .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
        .unwrap_or(0);
    while read.len() < head + length {
        if !more(&mut client, &mut read)? {
            return Ok(());
        }
    }
    let ask: Value = serde_json::from_slice(&read[head..head + length])?;
    let ends = chrono::Utc::now() + chrono::Duration::minutes(15);
    let answer = json!({
        "token": token, "store": ask["store"],
        "expires_at": ends.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    })
    .to_string();
    write!(
        client,
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{answer}",
        answer.len()
    )?;
    client.shutdown(Shutdown::Write)
}

/// Reads what comes next of `stream` into `read`; false at its end.
fn more(stream: &mut TcpStream, read: &mut Vec<u8>) -> io::Result<bool> {
    let mut some = [0; 4096];
    let count = stream.read(&mut some)?;
    read.extend(&some[..count]);
    Ok(count > 0)
}

/// Waits until `done`.
fn until(what: &str, done: impl Fn() -> bool) {
    let ends = Instant::now() + STEP;
    while !done() {
        assert!(Instant::now() < ends, "{what} did not come within {STEP:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Moves the clock of the stores on by `by`, at once: each timer that is due
/// by then has its turn, and what goes over a socket takes the time it takes.
/// It is called on a thread that is in the runtime of [`with_cloud`].
fn skip(by: Duration) {
    let runtime = tokio::runtime::Handle::current();
    // On the runtime's own thread, which then looks at its timers again.
    let skips = runtime.spawn(async move {
        tokio::time::pause();
        tokio::time::advance(by).await;
        tokio::time::resume();
    });
    runtime.block_on(skips).unwrap();
}

/// Waits until `done`, which comes only after times that the stores wait by
/// themselves, and skips those.
fn until_skipping(what: &str, done: impl Fn() -> bool) {
    until(what, || {
        let is_done = done();
        if !is_done {
            skip(Duration::from_millis(100));
        }
        is_done
    });
}

/// Who is connected to the drive's store: each computer that said its facts
/// and did not leave.
#[derive(Clone, Default)]
struct Hosts(Arc<Mutex<Inside>>);

#[derive(Default)]
struct Inside {
    there: BTreeMap<String, HostFacts>,
    left: BTreeSet<String>,
}

impl Hosts {
    /// The computer `name` is there no more, whatever it says.
    fn leaves(&self, name: &str) {
        self.0.lock().unwrap().left.insert(name.into());
    }

    fn comes_back(&self, name: &str) {
        self.0.lock().unwrap().left.remove(name);
    }
}

/// The computer of `facts` as the cloud lists it.
fn seen(facts: &HostFacts) -> ConnectedHost {
    let mut line = json!(facts);
    line["last_seen_at"] = json!("2026-12-26T09:00:05.000Z");
    serde_json::from_value(line).unwrap()
}

/// A computer's connection, which stands from the store's opening on.
struct Wire {
    hosts: Hosts,
    line: watch::Sender<Line>,
}

impl Link for Wire {
    fn say(&self, facts: &HostFacts) {
        let mut inside = self.hosts.0.lock().unwrap();
        inside.there.insert(facts.host.clone(), facts.clone());
    }

    fn read(&self) -> Reading<'_> {
        let inside = self.hosts.0.lock().unwrap();
        let there = inside.there.iter();
        let there = there.filter(|(name, _)| !inside.left.contains(*name));
        let hosts = there.map(|(_, facts)| seen(facts));
        Box::pin(std::future::ready(Ok(Heard {
            asked: tokio::time::Instant::now(),
            hosts: hosts.collect(),
        })))
    }

    fn line(&self) -> watch::Receiver<Line> {
        self.line.subscribe()
    }
}

/// How long a lead may be away here.
const LEASE: Duration = Duration::from_secs(3);

/// A computer of the drive.
struct Computer {
    name: &'static str,
    /// The sync token by which the cloud knows it.
    token: &'static str,
    stores: Arc<Stores>,
    state: StoreState,
    _folder: tempfile::TempDir,
}

/// The link of each store of a computer, over `hosts`, whose list is asked for
/// often enough for a test on a real clock.
fn links(hosts: Hosts) -> Links {
    Links {
        of: Some(Box::new(move |_, _| {
            let line = watch::channel(Line::Up(1)).0;
            let hosts = hosts.clone();
            Some(Arc::new(Wire { hosts, line }) as Arc<dyn Link>)
        })),
        every: Duration::from_millis(50),
    }
}

/// How a computer knows who is connected.
struct Knows {
    links: Links,
    /// Its stores have its name, and say its facts.
    named: bool,
    /// No ask who is connected gets an answer.
    mute: Arc<AtomicBool>,
}

impl Knows {
    fn over(hosts: &Hosts) -> Knows {
        Knows {
            links: links(hosts.clone()),
            named: false,
            mute: Arc::default(),
        }
    }

    /// Over each store's own connection.
    fn itself() -> Knows {
        Knows {
            links: Links {
                of: None,
                every: Duration::from_millis(50),
            },
            named: true,
            mute: Arc::default(),
        }
    }
}

impl Computer {
    /// The computer `name`, attached to `cloud` for the one drive, which
    /// registers the repository, with a clone whose Git side is `git`.
    /// It is called in the runtime that its stores are to run on.
    fn new(name: &'static str, token: &'static str, cloud: &Cloud, git: FakeGit) -> Computer {
        Computer::saying(name, token, cloud, git, &Hosts::default(), |_| ())
    }

    /// [`Computer::new`], whose stores say each line of the host's log to
    /// `say`.
    fn saying(
        name: &'static str,
        token: &'static str,
        cloud: &Cloud,
        git: FakeGit,
        hosts: &Hosts,
        say: impl Fn(&str) + Send + Sync + 'static,
    ) -> Computer {
        Computer::knowing(name, token, cloud, git, Knows::over(hosts), say)
    }

    /// [`Computer::saying`], which knows who is connected by `knows`.
    fn knowing(
        name: &'static str,
        token: &'static str,
        cloud: &Cloud,
        git: FakeGit,
        knows: Knows,
        say: impl Fn(&str) + Send + Sync + 'static,
    ) -> Computer {
        let folder = tempfile::tempdir().unwrap();
        let accounts = folder.path().join("accounts");
        let host_toml = accounts.join(ACCOUNT).join(HOST_TOML);
        std::fs::create_dir_all(host_toml.parent().unwrap()).unwrap();
        let key = HostKey::make().unwrap();
        let attachment = Attachment {
            host_id: key.id(),
            account_id: ACCOUNT.into(),
            cloud_origin: Origin::of_address(&door(&cloud.origin, token, &knows.mute)).unwrap(),
            drives: vec![weir_attach::Drive {
                id: DRIVE.into(),
                name: None,
                stores: vec![STORE.into()],
            }],
            tools: Default::default(),
        };
        write_attachment(&host_toml, &attachment).unwrap();
        let mut written = std::fs::read_to_string(&host_toml).unwrap();
        written.push_str(&format!(
            "\n[registered_repositories]\n\"{DRIVE}\" = [\"{REPOSITORY}\"]\n"
        ));
        std::fs::write(&host_toml, written).unwrap();
        let keys = Arc::new(MemoryKeys::default());
        keys.keep(&KeyName::of(&host_toml).unwrap(), &key).unwrap();

        let (host, clone) = (folder.path().join("host"), folder.path().join("clone"));
        std::fs::create_dir_all(&host).unwrap();
        std::fs::create_dir_all(&clone).unwrap();
        let build = Build::new("a test", "a test");
        let stores = Stores::new(&host, &Tasks::new(), SPOKEN, build)
            .saying(say)
            .attached(Accounts {
                folder: accounts,
                keys,
                words: host_calls(),
            })
            .named(if knows.named {
                name.into()
            } else {
                String::new()
            })
            .linked(knows.links);
        let stores = Arc::new(stores);
        Computer {
            name,
            token,
            state: StoreState::new(stores.clone(), Arc::new(git), REPOSITORY, &clone, name),
            stores,
            _folder: folder,
        }
    }

    fn peer(&self) -> Peer {
        Peer {
            name: self.name.into(),
            repository: REPOSITORY.into(),
            lease: LEASE,
            alive: Duration::from_secs(120),
            signer: Some("box".into()),
            ..Peer::default()
        }
    }

    fn version(&self) -> u64 {
        self.state.read(BRANCH).unwrap().version
    }

    /// This computer takes the lead of `main` by itself, which no other
    /// computer leads.
    fn takes_the_lead(&self, fakes: &Fakes) {
        fakes.world.be_host(self.name);
        let sluice = sluice(fakes, &self.state, self.peer());
        until("the lead", || sluice.keeps(BRANCH).unwrap());
    }

    /// What it knows of the computer `name` now.
    fn knows(&self, name: &str) -> &'static str {
        match self.state.connected(BRANCH).unwrap().of(name) {
            Presence::Connected(_) => "there",
            Presence::NotConnected { .. } => "missed",
            _ => "not known",
        }
    }

    /// The ids of the events of `main` that its store holds, ordered or not.
    fn decisions(&self) -> Vec<String> {
        let events = self.stores.events(&Drive::named(DRIVE)).unwrap();
        let of_main = events
            .into_iter()
            .filter(|(_, e)| e["branch"] == json!(BRANCH));
        of_main
            .map(|(_, e)| e["event_id"].as_str().unwrap().to_string())
            .collect()
    }
}

/// Runs `test` with a cloud and the runtime on which the stores run. The test
/// itself is on a thread of its own, as sluice's core is, and reads the clock
/// of that runtime. The runtime has one thread, since tokio moves no other's
/// clock by hand.
fn with_cloud(test: impl FnOnce(&Arc<Cloud>, &tokio::runtime::Runtime)) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let cloud = Arc::new(runtime.block_on(Cloud::serve()));
    std::thread::scope(|threads| {
        // It goes at the test's end, and where the test panics.
        let (_runs, ended) = tokio::sync::oneshot::channel::<()>();
        threads.spawn(|| runtime.block_on(ended));
        let _entered = runtime.enter();
        test(&cloud, &runtime);
    });
}

/// Runs `test` with the two computers `a` and `b`, whose clones have the Git
/// side that `git` gives for each.
fn with_two(
    git: impl Fn(&'static str) -> FakeGit,
    test: impl FnOnce(&Cloud, &Arc<Computer>, &Arc<Computer>, &Hosts),
) {
    with_cloud(|cloud, runtime| {
        let hosts = Hosts::default();
        let [a, b] = [("a", "token-a"), ("b", "token-b")].map(|(name, token)| {
            let _entered = runtime.enter();
            Arc::new(Computer::saying(
                name,
                token,
                cloud,
                git(name),
                &hosts,
                |_| (),
            ))
        });
        test(cloud, &a, &b, &hosts);
        for computer in [&a, &b] {
            cloud.let_pushes_go(computer.token);
            runtime.block_on(computer.stores.shut());
        }
    });
}

/// One round of `computer` in the world, as its own process makes it.
fn round(fakes: &Fakes, computer: &Computer) -> Step {
    fakes.world.be_host(computer.name);
    sluice(fakes, &computer.state, computer.peer())
        .step(BRANCH)
        .expect("a round runs")
}

/// `a` leads the branch and falls asleep between a decision and its push.
/// `b` waits while `a` is there, and takes the lead by itself once it missed
/// `a` for the lease. The store orders `b`'s decisions
/// first, so `a`'s are passed over, and `a` acts on nothing of them when it
/// wakes.
#[test]
fn a_lead_that_slept_before_its_push_acts_on_nothing() {
    let fakes = world(SIGNED);
    fakes.world.signs_as("box");
    fakes.world.on_remote(BRANCH);
    // Each computer has the commits that it made or fetched, and no other.
    fakes.world.hosts_apart(true);
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    let of = |_: &str| git.moving(Fakes::of(fakes.world.clone()).state);
    with_two(of, |cloud, a, b, hosts| {
        a.takes_the_lead(&fakes);
        // Its rounds show how it signs.
        round(&fakes, a);
        until("a's lead at b", || b.version() == a.version());
        fakes.world.be_host("b");
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        let id = submit(&sluice(&fakes, &b.state, b.peer()), "unit/a", None);
        until("the submission at a", || a.version() == b.version());

        // a decides, and its decision reaches no other computer.
        cloud.hold_pushes_of(a.token);
        fakes.world.be_host("a");
        let before = a.decisions();
        let ordered = cloud.log().len();
        let asleep = {
            let (fakes, a) = (Fakes::of(fakes.world.clone()), a.clone());
            std::thread::spawn(move || {
                let round = sluice(&fakes, &a.state, a.peer()).step(BRANCH);
                round.expect("the round ends")
            })
        };
        until("a's decision", || a.decisions().len() > before.len());
        let decided: Vec<String> = a.decisions();
        let decided: Vec<&String> = decided.iter().filter(|id| !before.contains(id)).collect();
        assert_eq!(cloud.log().len(), ordered, "the cloud holds the push");
        std::thread::sleep(HELD);
        assert!(!asleep.is_finished(), "a waits for the store's order");
        assert!(fakes.world.requests().is_empty(), "a started no run");

        // b waits while a is there, and while it is missed for less than the
        // lease. Then it takes the branch by itself.
        until("a, as b sees it", || b.knows("a") == "there");
        assert_eq!(round(&fakes, b), Step::Led);
        skip(LEASE);
        assert_eq!(round(&fakes, b), Step::Led, "a quiet lead keeps it");
        hosts.leaves("a");
        until("that a is missed", || b.knows("a") == "missed");
        assert_eq!(round(&fakes, b), Step::Led);
        skip(LEASE);
        until("b's lead", || round(&fakes, b) == Step::Stepped);
        let lead = |computer: &Computer| {
            let read = computer.state.read(BRANCH).unwrap();
            let line = sluice_core::line::Line::load(BRANCH, read).unwrap();
            line.doc.lead
        };
        assert_eq!(lead(b).as_deref(), Some("b"));

        // a wakes, and its push finds that others were ordered before it.
        let world = &fakes.world;
        let acts = || (world.requests().len(), world.moves().len(), world.pushes());
        let done = acts();
        world.be_host("a");
        hosts.comes_back("a");
        cloud.let_pushes_go(a.token);
        until("the end of a's round", || asleep.is_finished());
        assert_eq!(asleep.join().unwrap(), Step::Contended);
        assert_eq!(acts(), done, "a acts on nothing");
        let passed = "select id, host from branch_events where applied = 0";
        let passed = a.stores.rows(&Drive::named(DRIVE), passed).unwrap();
        assert!(!passed.is_empty());
        for row in &passed {
            assert_eq!(row["host"], json!("a"));
            assert!(decided.iter().any(|id| row["id"] == json!(id)));
        }
        until("b's decisions at a", || a.version() == b.version());
        assert_eq!(lead(a).as_deref(), Some("b"));
        assert_eq!(round(&fakes, a), Step::Led);

        // The work lands once, by b.
        let stage = || {
            let read = sluice(&fakes, &b.state, b.peer()).state_on(BRANCH, id);
            read.unwrap().expect("its record").state
        };
        for _ in 0..16 {
            if stage() == Stage::Landed {
                break;
            }
            round(&fakes, b);
        }
        assert_eq!(stage(), Stage::Landed);
        assert_eq!(world.moves().len(), 1);
        let pushes = world.pushes();
        assert!(!pushes.is_empty());
        assert!(pushes.iter().all(|push| push.by.host == "b"), "{pushes:?}");
        assert_eq!(world.lead_ref(BRANCH).expect("a lead").host, "b");
    });
}

/// The computer that holds a run loses its only clone, and stays connected for
/// its other work: the lead waits for it as long as it is there. It ends the
/// run itself, with no clone and no lead, and the other makes the run again.
#[test]
fn a_run_ends_whose_connected_computer_lost_its_only_clone() {
    let fakes = world(SIGNED);
    fakes.world.signs_as("box");
    fakes.world.on_remote(BRANCH);
    fakes.world.hold_runs(true);
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    let of = |_: &str| git.moving(Fakes::of(fakes.world.clone()).state);
    with_two(of, |_, a, b, _| {
        b.takes_the_lead(&fakes);
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        submit(&sluice(&fakes, &b.state, b.peer()), "unit/a", None);
        let runs = |computer: &Computer| -> Vec<(Option<String>, bool)> {
            let read = computer.state.read(BRANCH).unwrap();
            let line = sluice_core::line::Line::load(BRANCH, read).unwrap();
            let runs = line.runs();
            runs.map(|(_, _, r)| (r.holder().map(Into::into), r.ended.is_some()))
                .collect()
        };
        fakes.world.be_host("b");
        fakes.world.no_room();
        until("the open run", || {
            round(&fakes, b);
            !runs(b).is_empty()
        });
        until("the run at a", || a.version() == b.version());
        until("a's claim", || {
            round(&fakes, a);
            runs(a) == [(Some("a".into()), false)]
        });
        until("a's claim at b", || runs(b) == runs(a));

        // While a has its clone, the run stays its own.
        let began = Instant::now();
        let ends = |unread: &[String], minutes: u64| {
            let at = began + Duration::from_secs(60 * minutes);
            let gone = |clone: &std::path::Path| !clone.is_dir();
            a.stores.end_with_no_clone(gone, unread, at).unwrap();
        };
        ends(&[], 0);
        std::thread::sleep(HELD);
        assert_eq!(runs(a), [(Some("a".into()), false)]);

        std::fs::remove_dir(a._folder.path().join("clone")).unwrap();
        round(&fakes, b);
        assert_eq!(runs(b), [(Some("a".into()), false)], "b waits for it");
        // One that is gone for less, or that does not read, ends nothing.
        ends(&[], 1);
        ends(&[], 10);
        ends(&[REPOSITORY.into()], 11);
        ends(&[], 12);
        ends(&[], 21);
        std::thread::sleep(HELD);
        assert_eq!(runs(a), [(Some("a".into()), false)]);
        ends(&[], 22);
        until("the end at b", || runs(b)[0].1);
        fakes.world.be_host("b");
        fakes.world.has_room();
        until("b's run", || {
            round(&fakes, b);
            runs(b).last() == Some(&(Some("b".into()), false))
        });
    });
}

/// A submit of `work` by `computer`, whose event no other computer has until
/// the cloud lets its pushes go. The number that it is told in the end.
fn submits_held(
    fakes: &Fakes,
    cloud: &Cloud,
    computer: &Arc<Computer>,
    work: &'static str,
) -> std::thread::JoinHandle<u64> {
    cloud.hold_pushes_of(computer.token);
    fakes.world.be_host(computer.name);
    let before = computer.decisions().len();
    let (of, by) = (Fakes::of(fakes.world.clone()), computer.clone());
    let submits =
        std::thread::spawn(move || submit(&sluice(&of, &by.state, by.peer()), work, None));
    until("its event", || computer.decisions().len() > before);
    submits
}

/// The first numbers of a repository's submissions that `computer` holds,
/// each with whether it counts.
fn starts_of(computer: &Computer) -> Vec<(serde_json::Value, serde_json::Value)> {
    let events = computer.stores.events(&Drive::named(DRIVE)).unwrap();
    let starts = events
        .into_iter()
        .filter(|(name, _)| name.ends_with(".SubmissionNumberingStarted"));
    let applied = |id: &serde_json::Value| {
        let id = id.as_str().unwrap();
        let rows = format!("select applied from branch_events where id = '{id}'");
        computer.stores.rows(&Drive::named(DRIVE), &rows).unwrap()[0]["applied"].clone()
    };
    starts
        .map(|(_, e)| {
            (
                e["first_submission_number"].clone(),
                applied(&e["event_id"]),
            )
        })
        .collect()
}

/// `sluice-host-decides-each-branchs-events-in-turn@bec4921f1302`: two
/// computers that submit the first work of a repository at once read the same
/// landings at the remote, so both start the numbers at one number. The first
/// start in the log counts, and each submission has a number of its own.
#[test]
fn two_first_submissions_at_once_have_two_numbers() {
    let fakes = world(SIGNED);
    fakes.world.on_remote(BRANCH);
    let git = FakeGit::on_a_remote();
    git.landed_at_the_remote(330);
    with_two(
        |_| git.clone(),
        |cloud, a, b, _| {
            work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
            work(&fakes, "unit/b", &[("a/other", Some("b"))]);
            let of_a = submits_held(&fakes, cloud, a, "unit/a");
            let of_b = submits_held(&fakes, cloud, b, "unit/b");
            cloud.let_pushes_go(a.token);
            until("a's submission", || of_a.is_finished());
            cloud.let_pushes_go(b.token);
            until("b's submission", || of_b.is_finished());
            assert_eq!((of_a.join().unwrap(), of_b.join().unwrap()), (331, 332));
            until("one log", || a.version() == b.version());
            for computer in [a, b] {
                let starts = [(json!(331), json!(1)), (json!(331), json!(0))];
                assert_eq!(starts_of(computer), starts);
                assert_eq!(computer.state.next_number(BRANCH).unwrap().number, 333);
            }
        },
    );
}

/// `sluice-host-decides-each-branchs-events-in-turn@bec4921f1302`: a start of
/// the numbers that a computer decided before it slept, and that the store
/// orders after others landed, changes no number.
#[test]
fn a_late_start_of_the_numbers_changes_none() {
    let fakes = world(SIGNED);
    fakes.world.signs_as("box");
    fakes.world.on_remote(BRANCH);
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    git.landed_at_the_remote(330);
    let of = |_: &str| git.moving(Fakes::of(fakes.world.clone()).state);
    with_two(of, |cloud, a, b, _| {
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        work(&fakes, "unit/b", &[("a/other", Some("b"))]);
        let of_a = submits_held(&fakes, cloud, a, "unit/a");
        b.takes_the_lead(&fakes);
        let first = submit(&sluice(&fakes, &b.state, b.peer()), "unit/b", None);
        assert_eq!(first, 331);
        let stage = |id| {
            let read = sluice(&fakes, &b.state, b.peer()).state_on(BRANCH, id);
            read.unwrap().expect("its record").state
        };
        for _ in 0..16 {
            if stage(first) == Stage::Landed {
                break;
            }
            round(&fakes, b);
        }
        assert_eq!(stage(first), Stage::Landed);

        cloud.let_pushes_go(a.token);
        until("a's submission", || of_a.is_finished());
        assert_eq!(of_a.join().unwrap(), 332);
        until("one log", || a.version() == b.version());
        let starts = [(json!(331), json!(1)), (json!(331), json!(0))];
        assert_eq!(starts_of(b), starts);
        assert_eq!(stage(first), Stage::Landed);
        assert_eq!(stage(332), Stage::Queued);
    });
}

/// A branch on a remote whose policy names no signer: a computer counts the
/// results that it recorded itself, and never what another says passed.
#[test]
fn an_unsigned_pass_of_another_computer_counts_for_nothing() {
    let git = FakeGit::on_a_remote();
    let of = |name: &'static str| git.signing_as(name);
    with_two(of, |_, a, b, _| {
        let begun = vec![
            lead(1, 1),
            submitted(2, "s1", "w"),
            formed(3, "c1", &["s1"]),
            planned(4, "c1/0", "c1", 2, &["a:test"]),
            planned(5, "c1/1", "c1", 2, &["a:test"]),
        ];
        let written = put(&a.state, 0, begun, Brought::default());
        assert_eq!(written, Written::Written(5));

        // One pass of one key, by the run `run`, which took `took` ms.
        let pass = |n: u32, run: &str, took: u64| {
            let mut result = passed("a:test", "k1");
            result["duration_ms"] = json!(took);
            vec![claimed(n, run), finished(n + 1, run, n, &[result])]
        };
        let counted = |computer: &Computer| -> Vec<Option<u64>> {
            let ask = ResultAsk::default().key("a:test", "k1");
            let found = computer.state.results_for(BRANCH, &ask).unwrap();
            let lines: Vec<ResultLine> = parse_lines(&found).unwrap();
            assert!(lines.iter().all(|line| line.signer.is_none()));
            lines.into_iter().map(|line| line.took_ms).collect()
        };
        let first = put(&a.state, 5, pass(6, "c1/0", 100), Brought::default());
        assert_eq!(first, Written::Written(7));
        until("a's pass at b", || b.version() == 7);
        assert_eq!(counted(a), [Some(100)]);
        assert_eq!(counted(b), []);

        let second = put(&b.state, 7, pass(8, "c1/1", 200), Brought::default());
        assert_eq!(second, Written::Written(9));
        until("b's pass at a", || a.version() == 9);
        assert_eq!(counted(a), [Some(100)]);
        assert_eq!(counted(b), [Some(200)]);

        // Nothing is signed for such a branch, and its lines count as given.
        let lines = b.state.results_for(BRANCH, &ResultAsk::every()).unwrap();
        let signed = b.state.signed(BRANCH, &lines).unwrap();
        assert!(signed.runs.is_empty());
        assert_eq!(signed.counted, lines);

        // Once the policy names signers, an unsigned pass counts on neither.
        git.trust(&["a", "b"]);
        assert_eq!((counted(a), counted(b)), (vec![], vec![]));
    });
}

/// A computer whose drive's store syncs, and two submissions of `unit/a`
/// that landed. The branch is in the fakes, so the store holds the outcomes
/// alone and their numbers are the test's.
struct Outcomes {
    fakes: Fakes,
    here: Arc<Computer>,
    kept: StoreDeliveries,
}

/// The key of the outcome of the submission `id`, as sluice prints it.
fn key(id: u64) -> String {
    format!("{id}:landed")
}

impl Outcomes {
    fn sluice(&self) -> Sluice<'_> {
        let seams = Seams {
            checkout: &self.fakes.checkout,
            tests: &self.fakes.tests,
            branch: &self.fakes.branch,
            driver: &self.fakes.driver,
            state: &self.fakes.state,
            deliveries: &self.kept,
            approvals: &self.fakes.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        Sluice::new(seams, &self.fakes.clock).as_peer(Peer {
            repository: REPOSITORY.into(),
            ..Peer::default()
        })
    }

    /// The agent that reads what `unit/a` is owed.
    fn reader(&self) -> Submitter {
        Submitter {
            agent: "agent-a".into(),
            worktree: "unit/a".into(),
            path: None,
            head: None,
            host: None,
            session: None,
        }
    }

    /// The outcome of the submission `id`, as the event of the store.
    fn outcome(&self, id: u64) -> StoreEvent {
        let now = self.fakes.world.now();
        let time = |at: chrono::DateTime<chrono::Utc>| {
            at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        };
        StoreEvent {
            name: "Delivery".into(),
            args: json!({
                "format": "weir-delivery/3",
                "key": format!("{REPOSITORY}:{BRANCH}:{}", key(id)),
                "readers": [format!("{REPOSITORY}:unit/a")],
                "message": format!("[sluice] #{id} landed on {BRANCH}."),
                "recorded_at": time(now),
                "expires_at": time(now + chrono::Duration::days(7)),
            }),
        }
    }

    /// The number and the writer of each outcome in the store, by its key.
    fn numbered(&self) -> Vec<(u64, String, bool)> {
        let events = self.kept.read(DRIVE).unwrap().into_iter();
        let outcomes = events.filter(|e| e.event.name == "Delivery");
        outcomes
            .map(|e| {
                let key = e.event.args["key"].as_str().unwrap();
                let key = key.rsplitn(3, ':').take(2).collect::<Vec<_>>();
                let ours = e.client != weir_resident::kit::cloud::CLIENT;
                (e.number, format!("{}:{}", key[1], key[0]), ours)
            })
            .collect()
    }

    fn settled(&self) -> Option<u64> {
        DriveStore::new(&self.kept, DRIVE).settled().unwrap()
    }

    /// The keys that the next inbox of `unit/a` shows.
    fn inbox(&self) -> Vec<String> {
        let sluice = self.sluice();
        let owed = sluice.owed(&self.reader(), Collect::All).unwrap();
        assert!(owed.unread.is_empty() && owed.unread_stores.is_empty());
        owed.outcomes.iter().map(|o| o.key.clone()).collect()
    }

    /// Where the outcome of the submission `id` stands, and whether it has
    /// a time at which its reader confirmed it.
    fn stands(&self, id: u64) -> (&'static str, bool) {
        let sluice = self.sluice();
        let sub = sluice.state_on(BRANCH, id).unwrap().expect("its record");
        let view = sluice.delivery_of(&sub).unwrap();
        let DeliveryView::Kept {
            state, confirmed, ..
        } = view.expect("its outcome is in the store");
        (state, confirmed.is_some())
    }
}

/// Runs `test` with the outcomes of one computer, and the cloud that writes
/// those of another.
fn with_outcomes(test: impl FnOnce(&Cloud, &Outcomes)) {
    const OPEN: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
        [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
        flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";
    with_cloud(|cloud, runtime| {
        let here = {
            let _entered = runtime.enter();
            Arc::new(Computer::new("a", "token-a", cloud, FakeGit::on_a_remote()))
        };
        let fakes = world(OPEN);
        // Their rounds tell the fakes' own deliveries of them.
        for (id, change) in [(1, "a2"), (2, "a3")] {
            let seams = Seams {
                checkout: &fakes.checkout,
                tests: &fakes.tests,
                branch: &fakes.branch,
                driver: &fakes.driver,
                state: &fakes.state,
                deliveries: &fakes.deliveries,
                approvals: &fakes.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            };
            let sluice = Sluice::new(seams, &fakes.clock);
            work(&fakes, "unit/a", &[("a/lib", Some(change))]);
            assert_eq!(submit(&sluice, "unit/a", Some(DRIVE)), id);
            for _ in 0..8 {
                sluice.step(BRANCH).expect("a round runs");
            }
            let landed = sluice.state_on(BRANCH, id).unwrap().unwrap();
            assert_eq!(landed.state, Stage::Landed);
        }
        let outcomes = Outcomes {
            kept: StoreDeliveries::new(here.stores.clone()),
            fakes,
            here,
        };
        // The store opens, and pulls what the cloud holds.
        outcomes.here.stores.backend(&Drive::named(DRIVE)).unwrap();
        test(cloud, &outcomes);
        cloud.let_pushes_go(outcomes.here.token);
        runtime.block_on(outcomes.here.stores.shut());
    });
}

/// An outcome of another computer and one of this computer, handed over
/// together with a confirmation: each is confirmed by itself, since the
/// confirmation of one says nothing of another computer's.
#[test]
fn outcomes_of_two_computers_handed_over_are_both_done() {
    with_outcomes(|cloud, outcomes| {
        assert_eq!(cloud.write("v4.Delivery", outcomes.outcome(1).args), 1);
        until("the other's outcome", || outcomes.numbered().len() == 1);
        outcomes.kept.add(DRIVE, &[outcomes.outcome(2)]).unwrap();
        until("the order of both", || outcomes.settled() == Some(2));
        assert_eq!(outcomes.numbered(), [(1, key(1), false), (2, key(2), true)]);
        assert_eq!(outcomes.inbox(), [key(1), key(2)]);
        for id in [1, 2] {
            assert_eq!(outcomes.stands(id), ("owed", false), "#{id}");
        }

        let sluice = outcomes.sluice();
        let owed = sluice.owed(&outcomes.reader(), Collect::All).unwrap();
        owed.hand("inbox", "unit/a", true).unwrap();
        for id in [1, 2] {
            assert_eq!(outcomes.stands(id), ("done", true), "#{id}");
        }
        assert!(outcomes.inbox().is_empty());
    });
}

/// This computer's outcome is confirmed before the store's order has it, and
/// one of another computer is ordered before it. The confirmation says
/// nothing of the other's, which stays owed until a reader has it.
#[test]
fn an_outcome_that_comes_in_before_a_confirmed_one_stays_owed() {
    with_outcomes(|cloud, outcomes| {
        cloud.hold_pushes_of(outcomes.here.token);
        outcomes.kept.add(DRIVE, &[outcomes.outcome(2)]).unwrap();
        assert_eq!(outcomes.numbered(), [(1, key(2), true)]);
        let sluice = outcomes.sluice();
        let confirm = |id: u64| {
            let who = ConfirmAs::Folder(outcomes.reader());
            let answers = sluice.confirm(&[key(id)], &who).unwrap().answers;
            assert!(
                matches!(&answers[..], [Confirmation::Confirmed { id: of, .. }] if *of == id),
                "{answers:?}"
            );
        };
        confirm(2);
        assert_eq!(outcomes.stands(2), ("done", true));
        // Its number may still be another's, so a reader that keeps its own
        // position is given none yet.
        let read = |after: u64| {
            let read = sluice.outcomes_after(DRIVE, after).unwrap();
            assert!(read.unread.is_empty() && read.unread_stores.is_empty());
            let ids: Vec<u64> = read.outcomes.iter().map(|o| o.submission.id).collect();
            (ids, read.position)
        };
        assert_eq!(read(0), (vec![], 0));

        cloud.write("v4.Delivery", outcomes.outcome(1).args);
        until("the other's outcome", || outcomes.numbered().len() == 2);
        assert_eq!(outcomes.numbered(), [(1, key(1), false), (2, key(2), true)]);
        until("the first's place", || outcomes.settled() == Some(1));
        assert_eq!(read(0), (vec![1], 1), "the first alone is settled");
        let both = || {
            assert_eq!(outcomes.stands(1), ("owed", false));
            assert_eq!(outcomes.stands(2), ("done", true));
            assert_eq!(outcomes.inbox(), [key(1)]);
        };
        both();

        // The order changes nothing of it.
        cloud.let_pushes_go(outcomes.here.token);
        // The two outcomes, the confirmation, and the name that it made known.
        until("the order of all", || outcomes.settled() == Some(4));
        both();
        assert_eq!(read(1), (vec![2], 4));
        confirm(1);
        assert_eq!(outcomes.stands(1), ("done", true));
        assert!(outcomes.inbox().is_empty());
    });
}

/// A landing of a branch with a remote stands once the store has ordered it,
/// which the cloud does. Until then it is shown as waiting, and never as made.
#[test]
fn a_branch_with_a_remote_waits_for_the_cloud_and_says_so_once() {
    with_cloud(|cloud, runtime| {
        let said = Arc::new(Mutex::new(Vec::<String>::new()));
        let here = {
            let _entered = runtime.enter();
            let lines = said.clone();
            let say = move |line: &str| lines.lock().unwrap().push(line.into());
            Computer::saying(
                "a",
                "token-a",
                cloud,
                FakeGit::on_a_remote(),
                &Hosts::default(),
                say,
            )
        };
        let fakes = world(POLICY);
        fakes.world.on_remote(BRANCH);
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        let id = submit(&sluice(&fakes, &here.state, here.peer()), "unit/a", None);
        here.takes_the_lead(&fakes);
        let before = here.state.read_held(BRANCH).unwrap();
        assert_eq!(here.state.waits(BRANCH).unwrap(), None);

        cloud.hold_pushes_of(here.token);
        std::thread::scope(|threads| {
            let round = threads.spawn(|| round(&fakes, &here));
            until("a decision that waits", || {
                here.state.waits(BRANCH).unwrap().is_some()
            });
            // Its own tables hold it already, and no reader is shown it.
            assert!(here.version() > before.version);
            assert_eq!(here.state.read_held(BRANCH).unwrap(), before);
            skip(SAID);
            until("the line of the wait", || !said.lock().unwrap().is_empty());
            skip(SAID);
            std::thread::sleep(HELD);
            let lines = said.lock().unwrap().clone();
            assert_eq!(lines.len(), 1, "{lines:?}");
            assert!(lines[0].contains("waits for the cloud"), "{lines:?}");
            assert!(!round.is_finished(), "it waits");
            // It goes on by itself.
            cloud.let_pushes_go(here.token);
            round.join().unwrap();
        });
        assert_eq!(here.state.waits(BRANCH).unwrap(), None);
        assert!(here.state.read_held(BRANCH).unwrap().version > before.version);
        for _ in 0..8 {
            round(&fakes, &here);
        }
        let sluice = sluice(&fakes, &here.state, here.peer());
        let landed = sluice.state_on(BRANCH, id).unwrap().expect("its record");
        assert_eq!(landed.state, Stage::Landed);
        runtime.block_on(here.stores.shut());
    });
}

/// A branch with no remote is its own store's, so it lands however long the
/// cloud is away.
#[test]
fn a_branch_with_no_remote_lands_with_the_cloud_away() {
    with_cloud(|cloud, runtime| {
        let here = {
            let _entered = runtime.enter();
            Computer::new("a", "token-a", cloud, FakeGit::alone())
        };
        here.stores.backend(&Drive::named(DRIVE)).unwrap();
        cloud.hold_pushes_of(here.token);
        let fakes = world(POLICY);
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        let id = submit(&sluice(&fakes, &here.state, here.peer()), "unit/a", None);
        // Its submission stands, though the cloud has it not.
        assert!(here.state.own(BRANCH).unwrap().waiting.is_empty());
        for _ in 0..8 {
            round(&fakes, &here);
        }
        let sluice = sluice(&fakes, &here.state, here.peer());
        let landed = sluice.state_on(BRANCH, id).unwrap().expect("its record");
        assert_eq!(landed.state, Stage::Landed);
        assert_eq!(here.state.waits(BRANCH).unwrap(), None);
        cloud.let_pushes_go(here.token);
        runtime.block_on(here.stores.shut());
    });
}

/// branch-reads' "A landing waits for the cloud": while a decision of a
/// landing waits for the store's order, before the branch moves and after, a
/// status names that landing as what waits, and since when. It never shows
/// the submission as landed before the order has it.
#[test]
fn a_decision_not_yet_ordered_reads_as_waiting() {
    with_cloud(|cloud, runtime| {
        let here = {
            let _entered = runtime.enter();
            Computer::new("a", "token-a", cloud, FakeGit::on_a_remote())
        };
        let fakes = world(POLICY);
        fakes.world.on_remote(BRANCH);
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        let id = submit(&sluice(&fakes, &here.state, here.peer()), "unit/a", None);
        here.takes_the_lead(&fakes);
        let landing = format!("#{id}'s landing");
        let stage = || {
            let sluice = sluice(&fakes, &here.state, here.peer()).holding();
            let read = sluice.state_on(BRANCH, id).unwrap();
            read.expect("its record").state
        };

        // How often the branch had moved, at each look at a landing that
        // waits; and all that waited, for a failure to say.
        let (mut looks, mut said) = (Vec::new(), Vec::new());
        for _ in 0..8 {
            if stage() == Stage::Landed {
                break;
            }
            cloud.hold_pushes_of(here.token);
            std::thread::scope(|threads| {
                let round = threads.spawn(|| round(&fakes, &here));
                let ends = Instant::now() + STEP;
                while !round.is_finished() {
                    assert!(Instant::now() < ends, "the round did not end");
                    let moves = fakes.world.moves().len();
                    let sluice = sluice(&fakes, &here.state, here.peer()).holding();
                    let status = sluice.status(BRANCH).unwrap();
                    if let Some(waits) = status.waits {
                        chrono::DateTime::parse_from_rfc3339(&waits.since).expect("a time");
                        if waits.what == landing {
                            let shown = status.submissions.iter().find(|s| s.id == id);
                            let shown = shown.expect("the submission").state;
                            assert_ne!(shown, Stage::Landed, "{waits:?}");
                            looks.push(moves);
                        }
                        said.push((moves, waits.what));
                        // The order takes what waits, and holds what comes
                        // after it.
                        cloud.let_pushes_go(here.token);
                        cloud.hold_pushes_of(here.token);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                round.join().unwrap();
            });
            cloud.let_pushes_go(here.token);
        }
        assert!(looks.contains(&0), "before the branch moved: {said:?}");
        assert!(looks.contains(&1), "after the branch moved: {said:?}");
        assert_eq!(stage(), Stage::Landed);
        let sluice = sluice(&fakes, &here.state, here.peer()).holding();
        assert_eq!(sluice.status(BRANCH).unwrap().waits, None);
        runtime.block_on(here.stores.shut());
    });
}

/// The list of quarantined tests is decided by the host that leads the default
/// branch: another one asks it, and what a host decided in a lead that another
/// has taken since counts on no computer.
#[test]
fn only_the_default_branchs_lead_decides_on_quarantined_tests() {
    with_two(
        |_| FakeGit::on_a_remote(),
        |cloud, a, b, _| {
            let [of_a, of_b] = [a, b].map(|computer| {
                let (stores, main) = (computer.stores.clone(), Some(BRANCH.into()));
                StoreQuarantine::new(stores, |_| Ok(true), REPOSITORY, computer.name, main)
            });
            let lead = |computer: &Computer, term: i64| {
                let led = json!({
                    "event_id": format!("0190b1c2-0054-7c3e-9e21-4f0d6b7c8a{term:02}"),
                    "repository": REPOSITORY, "branch": BRANCH, "branch_has_remote": true,
                    "host": computer.name, "cause": null, "at": "2026-12-25T09:20:00Z",
                    "lead_term": term,
                });
                let led = Event::LeadAcquired(serde_json::from_value(led).unwrap());
                let drive = Drive::named(DRIVE);
                computer.stores.commit(&drive, vec![led]).unwrap();
            };
            let (task, test) = ("app:test".to_string(), "cli::it_starts".to_string());
            let at = "2026-12-25T09:21:00Z".to_string();
            let state = |list: &StoreQuarantine| list.list().unwrap().first().map(|r| r.state);

            lead(a, 1);
            until("a's lead at b", || {
                let drive = Drive::named(DRIVE);
                !b.stores.events(&drive).unwrap().is_empty()
            });
            assert!(of_a.leads().unwrap() && !of_b.leads().unwrap());
            let asked = QuarantineEvent::Requested {
                task: task.clone(),
                test: test.clone(),
                branch: "bolt/x".into(),
                revision: "4b825dc642cb6eb9a060e54bf8d69288fbee4904".into(),
                combination: "c1".into(),
                requested_at: at.clone(),
                cause: None,
            };
            of_b.add(&[asked]).unwrap();
            until("b's ask at a", || state(&of_a).is_some());

            // a's decision reaches the store after b's take of the lead.
            cloud.hold_pushes_of(a.token);
            let quarantined = QuarantineEvent::Quarantined {
                task,
                test,
                approvals: Vec::new(),
                quarantined_at: at,
                cause: None,
            };
            of_a.add(std::slice::from_ref(&quarantined)).unwrap();
            assert_eq!(state(&of_a), Some(QuarantineState::Quarantined));
            lead(b, 2);
            until("b's lead at a", || !of_a.leads().unwrap());
            cloud.let_pushes_go(a.token);
            until("a's decision, passed over", || {
                state(&of_a) == Some(QuarantineState::Flaky)
            });
            of_b.add(&[quarantined]).unwrap();
            until("b's decision at a", || {
                state(&of_a) == Some(QuarantineState::Quarantined)
            });
        },
    );
}

/// A computer whose own `main` has no remote leads that branch alone, so what
/// it decides on quarantined tests is its own: the list of another computer of
/// the drive does not change, and a failure there counts.
#[test]
fn a_computer_with_no_remote_decides_on_its_own_list_alone() {
    with_two(
        |_| FakeGit::alone(),
        |_, a, b, _| {
            let drive = Drive::named(DRIVE);
            let list = |computer: &Computer, remote: bool| {
                let (stores, main) = (computer.stores.clone(), Some(BRANCH.into()));
                let name = computer.name;
                StoreQuarantine::new(stores, move |_| Ok(remote), REPOSITORY, name, main)
            };
            let led = json!({
                "event_id": "0190b1c2-0054-7c3e-9e21-4f0d6b7c8a01",
                "repository": REPOSITORY, "branch": BRANCH, "branch_has_remote": false,
                "host": a.name, "cause": null, "at": "2026-12-25T09:20:00Z", "lead_term": 1,
            });
            let led = Event::LeadAcquired(serde_json::from_value(led).unwrap());
            a.stores.commit(&drive, vec![led]).unwrap();
            let (task, test) = ("app:test".to_string(), "cli::it_starts".to_string());
            let at = "2026-12-25T09:21:00Z".to_string();
            let own = [
                QuarantineEvent::Flaky {
                    task: task.clone(),
                    test: test.clone(),
                    branch: BRANCH.into(),
                    revision: "4b825dc642cb6eb9a060e54bf8d69288fbee4904".into(),
                    combination: "c1".into(),
                    found_at: at.clone(),
                    cause: None,
                },
                QuarantineEvent::Quarantined {
                    task,
                    test,
                    approvals: Vec::new(),
                    quarantined_at: at,
                    cause: None,
                },
            ];
            list(a, false).add(&own).unwrap();
            let rows = list(a, false).list().unwrap();
            assert_eq!(rows[0].state, QuarantineState::Quarantined);
            until("a's events at b", || {
                b.stores.events(&drive).unwrap().len() == 3
            });
            assert!(list(b, false).list().unwrap().is_empty());
            assert!(list(b, true).list().unwrap().is_empty());
        },
    );
}

/// Runs `test` with one computer, `a`, that knows who is connected by
/// `knows`, in a drive whose events the cloud orders.
fn over_its_own_line(
    knows: Knows,
    before: impl FnOnce(&Cloud),
    test: impl FnOnce(&Cloud, &Computer, &Fakes),
) {
    with_cloud(|cloud, runtime| {
        before(cloud);
        let here = {
            let _entered = runtime.enter();
            let git = FakeGit::on_a_remote().signing_as("box");
            Computer::knowing("a", "token-a", cloud, git, knows, |_| ())
        };
        let fakes = world(POLICY);
        fakes.world.on_remote(BRANCH);
        here.stores.backend(&Drive::named(DRIVE)).unwrap();
        test(cloud, &here, &fakes);
        runtime.block_on(here.stores.shut());
    });
}

/// The facts of another computer, with 6 cores free.
fn facts_of(name: &str) -> HostFacts {
    HostFacts {
        host: name.into(),
        signer: Some("box".into()),
        signer_key_fingerprint: Some("box".into()),
        platforms: vec!["aarch64-darwin".into()],
        free_cpu_cores: 6.0,
        free_memory_bytes: 1 << 30,
        is_draining: false,
        unpushable_repositories: Vec::new(),
    }
}

/// `b` leads `main` by its own event, which this computer's store has, so
/// that who is there is the cloud's list alone.
fn led_by_b(here: &Computer) {
    let mut led = lead(0xffff, 1);
    if let sluice_events::Event::LeadAcquired(lead) = &mut led {
        lead.host = "b".into();
    }
    let took = put(&here.state, here.version(), vec![led], Brought::default());
    assert!(matches!(took, Written::Written(_)));
    // Work waits there, so the list is read.
    let waits = here.state.waits_for_a_lead(BRANCH, true);
    waits.unwrap();
}

/// Over the store's own connection: the first connect names the computer, what
/// it says of itself later goes with no new connect, it takes a branch that
/// nobody leads, and nothing that it says holds a key or a token.
#[test]
fn a_computer_says_what_it_is_and_leads_over_its_own_connection() {
    over_its_own_line(
        Knows::itself(),
        |_| (),
        |cloud, here, fakes| {
            until("the connect", || {
                !cloud.facts_carried_by("token-a").is_empty()
            });
            let first = cloud.facts_carried_by("token-a")[0].clone();
            assert_eq!(first.expect("facts").host, "a");
            here.takes_the_lead(fakes);
            let alive = sluice_seams::Alive {
                host: "a".into(),
                signer: Some("box".into()),
                system: Some("aarch64-darwin".into()),
                ..Default::default()
            };
            here.state.shows(alive).unwrap();
            let signs = |facts: &HostFacts| {
                facts.signer.as_deref() == Some("box")
                    && facts.signer_key_fingerprint.as_deref() == Some("box")
            };
            until("the change", || {
                cloud.changes_of("token-a").iter().any(signs)
            });
            assert_eq!(cloud.facts_carried_by("token-a").len(), 1, "no new connect");
            let said = format!("{:?}", cloud.changes_of("token-a"));
            assert!(
                !said.contains("token-a") && !said.contains("PRIVATE"),
                "{said}"
            );
            assert_eq!(here.state.waits(BRANCH).unwrap(), None);
        },
    );
}

/// The lead of a branch is there by the cloud's list. While the line is down
/// nobody knows, and the count of whom it misses begins again once it is up.
#[test]
fn a_line_that_goes_down_and_up_begins_every_count_again() {
    over_its_own_line(
        Knows::itself(),
        |cloud| cloud.say_connected(vec![seen(&facts_of("b"))]),
        |cloud, here, _| {
            led_by_b(here);
            until("b", || here.knows("b") == "there");
            let beats = here.state.beats().unwrap();
            assert_eq!(beats["b"].1.room().unwrap().free().cores, 6);
            cloud.say_connected(Vec::new());
            until("that b is missed", || here.knows("b") == "missed");
            skip(Duration::from_secs(2));
            let long = Duration::from_secs(1);
            // By the next list, which is asked for after that time.
            until("that b is gone", || {
                here.state.gone(BRANCH, "b", long).unwrap()
            });

            cloud.close_sockets_of("token-a");
            until("the break", || here.knows("b") == "not known");
            assert!(!here.state.gone(BRANCH, "b", Duration::ZERO).unwrap());
            until_skipping("the next connect", || here.knows("b") == "missed");
            let lately = Duration::from_secs(20);
            assert!(!here.state.gone(BRANCH, "b", lately).unwrap());
            cloud.say_connected(vec![seen(&facts_of("b"))]);
            until("b again", || here.knows("b") == "there");
        },
    );
}

/// An ask that gets no answer says of nobody that it is gone, on a line that
/// stands: neither while it goes on, nor once it was given up.
#[test]
fn an_ask_with_no_answer_is_never_read_as_nobody_there() {
    let knows = Knows::itself();
    knows.mute.store(true, Ordering::SeqCst);
    let mute = knows.mute.clone();
    over_its_own_line(
        knows,
        |_| (),
        |cloud, here, _| {
            until("the connect", || {
                !cloud.facts_carried_by("token-a").is_empty()
            });
            led_by_b(here);
            // An ask is given up after ten seconds.
            for _ in 0..24 {
                skip(Duration::from_millis(500));
                // What the skip woke has its turn.
                std::thread::sleep(Duration::from_millis(10));
                assert_eq!(here.knows("b"), "not known");
                assert!(!here.state.gone(BRANCH, "b", Duration::ZERO).unwrap());
            }
            assert_eq!(here.state.connected(BRANCH).unwrap(), Connected::Unknown);
            mute.store(false, Ordering::SeqCst);
            until_skipping("an answer", || here.knows("b") == "missed");
        },
    );
}

/// The cloud refuses the name that this computer gives: nobody is known to be
/// gone, and a status says why in the cloud's words, with the line that names
/// this computer as it attached. Once the cloud takes the facts the store
/// syncs by itself, and this computer leads.
#[test]
fn a_refused_name_is_told_with_the_line_to_write() {
    let words = "these facts name the host a, and the cloud holds this host as vega";
    let refusal = weir_attach::FactsRefusal {
        refused: "host".into(),
        words: words.into(),
    };
    over_its_own_line(
        Knows::itself(),
        move |cloud| cloud.refuse_facts_of("token-a", Some(refusal)),
        |cloud, here, fakes| {
            until_skipping("the refusal", || {
                matches!(here.state.connected(BRANCH).unwrap(),
                    Connected::Refused(said) if said.starts_with(words))
            });
            assert!(!here.state.gone(BRANCH, "b", Duration::ZERO).unwrap());
            let sluice = sluice(fakes, &here.state, here.peer());
            let waits = sluice.status(BRANCH).unwrap().waits.expect("why it waits");
            assert!(waits.what.contains(words), "{waits:?}");
            let line = "`name = \"vega\"` under [peers]";
            assert!(waits.what.contains(line), "{waits:?}");
            assert!(waits.what.starts_with("this computer's connection"));
            chrono::DateTime::parse_from_rfc3339(&waits.since).expect("a time");

            cloud.refuse_facts_of("token-a", None);
            until_skipping("the connect", || {
                matches!(here.state.connected(BRANCH).unwrap(), Connected::Here(_))
            });
            here.takes_the_lead(fakes);
            assert_eq!(here.state.waits(BRANCH).unwrap(), None);
        },
    );
}

/// A store of a computer with no name says no facts, connects as it did
/// before, and takes none later.
#[test]
fn a_store_with_no_facts_connects_as_before() {
    let knows = Knows {
        named: false,
        ..Knows::itself()
    };
    over_its_own_line(
        knows,
        |_| (),
        |cloud, here, _| {
            until("the connect", || {
                !cloud.facts_carried_by("token-a").is_empty()
            });
            assert_eq!(here.state.connected(BRANCH).unwrap(), Connected::Unknown);
            std::thread::sleep(HELD);
            assert_eq!(cloud.facts_carried_by("token-a"), [None]);
            assert!(cloud.changes_of("token-a").is_empty());
            assert_eq!(cloud.asks_who_is_connected("token-a"), 0);
        },
    );
}

/// The next news of `computer`, none where nothing came `within`.
fn news(
    runtime: &tokio::runtime::Runtime,
    computer: &Computer,
    within: Duration,
) -> Option<BTreeSet<std::path::PathBuf>> {
    let came = async { tokio::time::timeout(within, computer.stores.news()).await };
    runtime.block_on(came).ok()
}

/// The clone of `computer`, as its news names it.
fn clone_of(computer: &Computer) -> Option<BTreeSet<std::path::PathBuf>> {
    Some(BTreeSet::from([computer._folder.path().join("clone")]))
}

/// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`:
/// what one computer submits is news to the other, which has nothing in play,
/// as it comes in by the store: the clones of the repository that the event
/// names, and of no other. The one that wrote it hears nothing of it.
#[test]
fn work_submitted_on_one_computer_is_news_to_the_other_alone() {
    with_cloud(|cloud, runtime| {
        let [a, b] = [("a", "token-a"), ("b", "token-b")].map(|(name, token)| {
            let _entered = runtime.enter();
            // Nobody tells who is connected, so events alone are news.
            let mut knows = Knows::over(&Hosts::default());
            knows.links.of = Some(Box::new(|_, _| None));
            Computer::knowing(name, token, cloud, FakeGit::on_a_remote(), knows, |_| ())
        });
        for computer in [&a, &b] {
            computer
                .stores
                .knows_clone("o/another", Path::new("/another"));
            assert_eq!(computer.version(), 0);
        }
        // A clone at `b` whose origin has the repository's earlier name.
        let accounts = b._folder.path().join("accounts");
        let host_toml = accounts.join(ACCOUNT).join(HOST_TOML);
        let written = std::fs::read_to_string(&host_toml).unwrap();
        let renamed = format!("{{ \"{REPOSITORY}\" = {{ was = [\"o/earlier\"] }} }}");
        let written = written.replace(&format!("[\"{REPOSITORY}\"]"), &renamed);
        std::fs::write(&host_toml, written).unwrap();
        b.stores.knows_clone("o/earlier", Path::new("/earlier"));
        let mut of_b = clone_of(&b).unwrap();
        of_b.insert("/earlier".into());

        let fakes = world(POLICY);
        fakes.world.on_remote(BRANCH);
        fakes.world.be_host("a");
        work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
        submit(&sluice(&fakes, &a.state, a.peer()), "unit/a", None);

        assert_eq!(news(runtime, &b, STEP), Some(of_b));
        assert_eq!(news(runtime, &a, Duration::from_secs(1)), None);
        assert_eq!(news(runtime, &b, Duration::from_secs(1)), None);
        for computer in [&a, &b] {
            runtime.block_on(computer.stores.shut());
        }
    });
}

/// A lead that goes away while its work waits is news to the other computer
/// by the list of who is connected, with no event: each clone of a repository
/// that the drive registers, and of no other.
#[test]
fn a_lead_that_went_away_is_news_with_no_event() {
    let fakes = world(POLICY);
    fakes.world.on_remote(BRANCH);
    with_two(
        |_| FakeGit::on_a_remote(),
        |_, a, b, hosts| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            b.stores.knows_clone("o/another", Path::new("/another"));
            fakes.world.be_host("a");
            work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
            submit(&sluice(&fakes, &a.state, a.peer()), "unit/a", None);
            a.takes_the_lead(&fakes);
            until("the lead at b", || {
                let line = sluice(&fakes, &b.state, b.peer()).lead_of(BRANCH);
                line.unwrap().as_deref() == Some("a") && b.knows("a") == "there"
            });
            while news(&runtime, b, Duration::from_secs(1)).is_some() {}
            hosts.leaves("a");
            assert_eq!(news(&runtime, b, STEP), clone_of(b));
            assert_eq!(b.knows("a"), "missed");
        },
    );
}
