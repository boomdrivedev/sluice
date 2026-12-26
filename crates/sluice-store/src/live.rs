//! Who is connected to a drive's store in the cloud, as this computer counts
//! it ([`sluice_seams::connected`]), and what this computer says of itself
//! there. Nothing of it is an event or a file.
//!
//! Each open store has one [`Live`], whatever number of branches it holds. It
//! reads the cloud's list through [`Link`], which the store's own connection
//! gives ([`wire`]). Each read wakes the store's object in the cloud, so it
//! reads only while something that this computer decides waits on who is there
//! ([`Look::counts`]), and otherwise once for each connect, where this computer
//! is asked for a branch that no other host leads.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use sluice_seams::connected::{Connected, Facts, Here, Host, OLDEST};
use sluice_seams::{Alive, Cost};
use tokio::sync::{watch, Notify};
use tokio::time::{sleep_until, timeout, Instant};
use weir_attach::HOST_FACTS_BYTES;
pub use weir_attach::{ConnectedHost, HostFacts};
use weir_resident::tasks::Tasks;

use crate::state::locked;

/// How often the list is asked for while there is something to count.
pub const EVERY: Duration = Duration::from_secs(30);

/// How long one read may take. The last ask that can still keep the counts
/// goes out so long before the list grows past [`OLDEST`].
const WITHIN: Duration = Duration::from_secs(10);

/// How long the events of a branch may go on before what there is to count
/// is read of them again.
const SETTLES: Duration = Duration::from_secs(1);

/// The entry of a host's repositories that stands for every one of the drive.
const EVERY_REPOSITORY: &str = "*";

/// This computer's own connection to a store's object in the cloud.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Line {
    /// It is not connected.
    #[default]
    Down,
    /// It is connected, by its connect of this number: each connect of the
    /// open store has another.
    Up(u64),
    /// The cloud refused its facts, at a connect or as a change, in the
    /// cloud's words, and has taken none since.
    Refused(String),
}

/// The cloud's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// The moment before the ask went out, which its age counts from.
    pub asked: Instant,
    pub hosts: Vec<ConnectedHost>,
}

/// A read of the connected hosts, or in words why there is none: the cloud
/// was not reached, or does not know the question.
pub type Reading<'a> = Pin<Box<dyn Future<Output = Result<Heard, String>> + Send + 'a>>;

/// What the connection of one open store gives.
pub trait Link: Send + Sync {
    /// From here on this computer's facts are `facts`. Each connect carries
    /// them, and one that is open with other facts, or on its way with them,
    /// has them by the cloud's call for a change. It returns at once.
    fn say(&self, facts: &HostFacts);

    /// Asks the cloud now, once, who is connected.
    fn read(&self) -> Reading<'_>;

    /// This computer's connection, now and at each change.
    fn line(&self) -> watch::Receiver<Line>;
}

/// Gives a test's stand-in for the link of a drive's store at its opening, by
/// the drive's id. None where nobody is to be known to be there or gone.
pub type LinkOf =
    Box<dyn Fn(&str, &weir_resident::store::OpenStore) -> Option<Arc<dyn Link>> + Send + Sync>;

/// The links of the stores, for a test.
pub struct Links {
    /// The stand-in for each store's own connection; none where a test reads
    /// over that.
    pub of: Option<LinkOf>,
    /// How often each list is asked for while there is something to count:
    /// [`EVERY`], but for a test on a real clock.
    pub every: Duration,
}

/// Whoever is told of a change.
type Tell = Arc<dyn Fn() + Send + Sync>;

/// All who are told of a change, for every store of this process.
pub(crate) type Tells = Arc<Mutex<Vec<Tell>>>;

/// What the branches of the store ask of the list, and what this computer
/// says of itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Look {
    /// Work waits on a branch that this process does not lead, whoever does.
    /// Or, of a branch that it leads, a run that it gave out is with another
    /// host, or one is open that it has not claimed.
    pub counts: bool,
    /// The name of this computer; none before anything here was served.
    pub host: Option<String>,
    /// The fingerprint of the key that this computer signs with.
    pub signer_key: Option<String>,
    /// The repositories to which no clone of them here can push.
    pub unpushable: BTreeSet<String>,
}

/// The connection of one open store, as this computer counts it.
pub(crate) struct Live {
    link: Option<Arc<dyn Link>>,
    every: Duration,
    state: Mutex<State>,
    tells: Tells,
    /// This computer's facts may have changed.
    woken: Notify,
    /// One read at a time.
    asking: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct State {
    line: Line,
    /// The last list of this connect.
    list: Option<List>,
    /// When the list was last asked for on this connect.
    asked: Option<Instant>,
    /// This computer's last sign of life, by the repository, and the last of
    /// them all.
    shown: BTreeMap<String, Alive>,
    last: Option<Alive>,
    said: Option<HostFacts>,
}

/// The cloud's list, and since when each thing in it holds. Each count begins
/// when a list came and ends when the last was asked for, so none is longer
/// than what this computer saw.
struct List {
    asked: Instant,
    since: Instant,
    hosts: BTreeMap<String, There>,
    left: BTreeMap<String, Instant>,
    /// Whoever listens was told that it grew too old.
    grew_old: bool,
}

struct There {
    since: Instant,
    last_seen_at: String,
    facts: Facts,
    barred: BTreeMap<String, Instant>,
}

impl Live {
    pub(crate) fn new(link: Option<Arc<dyn Link>>, every: Duration, tells: Tells) -> Live {
        let live = Live {
            link,
            every,
            state: Mutex::default(),
            tells,
            woken: Notify::new(),
            asking: tokio::sync::Mutex::default(),
        };
        live.heed();
        live
    }

    /// Who is connected, as the computer `host` sees it. For a branch that
    /// another host leads, `of_another`, that is the cloud's list or nothing.
    /// For any other the connection is enough, once the cloud has answered on
    /// it: nobody is asked about, and a list that this names nobody in lets
    /// no host be gone.
    pub(crate) fn connected(&self, host: &str, of_another: bool) -> Connected {
        self.heed();
        let state = locked(&self.state);
        match &state.line {
            Line::Down => return Connected::Unknown,
            Line::Refused(words) => return Connected::Refused(with_way_out(words)),
            Line::Up(_) => {}
        }
        let now = Instant::now();
        let mut here = match &state.list {
            Some(list) if !list.is_old(now) => list.at(now),
            Some(_) if !of_another => Here::default(),
            _ => return Connected::Unknown,
        };
        // It is connected itself, though the cloud may not have heard its
        // first ping yet.
        here.hosts.entry(host.into()).or_insert_with(|| Host {
            facts: state.said.clone().map(read).unwrap_or_default(),
            ..Host::default()
        });
        Connected::Here(here)
    }

    /// This computer shows `alive` for its runs of `repository`.
    pub(crate) fn shows(&self, repository: &str, alive: Alive) {
        let mut state = locked(&self.state);
        state.last = Some(alive.clone());
        state.shown.insert(repository.into(), alive);
        drop(state);
        self.woken.notify_one();
    }

    /// What this computer says of itself may have changed.
    pub(crate) fn wake(&self) {
        self.woken.notify_one();
    }

    /// Asks the cloud once for each connect, for a branch that no other host
    /// leads. A cloud that did not answer is asked again after a while.
    pub(crate) async fn greet(&self) {
        self.heed();
        let due = {
            let state = locked(&self.state);
            let again = |asked: Instant| asked.elapsed() >= self.every;
            matches!(state.line, Line::Up(_))
                && state.list.is_none()
                && state.asked.is_none_or(again)
        };
        if due {
            self.ask().await;
        }
    }

    /// Asks the cloud who is connected, and gives whether it answered an ask
    /// that went out after this call.
    pub(crate) async fn ask(&self) -> bool {
        let Some(link) = &self.link else {
            return false;
        };
        let called = Instant::now();
        let _one = self.asking.lock().await;
        self.heed();
        let line = {
            let mut state = locked(&self.state);
            if state.list.as_ref().is_some_and(|list| list.asked > called) {
                return true;
            }
            if !matches!(state.line, Line::Up(_)) {
                return false;
            }
            state.asked = Some(Instant::now());
            state.line.clone()
        };
        let read = timeout(WITHIN, link.read()).await;
        self.heed();
        let Heard { asked, hosts } = match read {
            Ok(Ok(heard)) => heard,
            Ok(Err(why)) => {
                tracing::debug!("who is connected was not read: {why}");
                return false;
            }
            Err(_) => return false,
        };
        let changed = {
            let mut state = locked(&self.state);
            // The answer came over a connect that is gone.
            if state.line != line {
                return false;
            }
            let (list, changed) = List::hear(state.list.take(), hosts, asked, Instant::now());
            state.list = Some(list);
            changed
        };
        if changed {
            self.tell();
        }
        true
    }

    /// Keeps the list while `look` finds something to count, says what this
    /// computer is, and tells of each change, until the stop of `tasks`. It
    /// looks again after each move of `stood`, the store's events.
    pub(crate) fn serve(
        self: &Arc<Self>,
        tasks: &Tasks,
        look: impl Fn() -> Result<Look> + Send + Sync + 'static,
        stood: watch::Receiver<u64>,
    ) {
        let Some(link) = self.link.clone() else {
            return;
        };
        let (live, calls) = (self.clone(), tasks.clone());
        tasks.spawn(move |stop| async move {
            tokio::select! {
                () = stop.cancelled() => {}
                () = live.keep(&*link, &calls, Arc::new(look), stood) => {}
            }
        });
    }

    async fn keep(
        &self,
        link: &dyn Link,
        tasks: &Tasks,
        look: Arc<dyn Fn() -> Result<Look> + Send + Sync>,
        mut stood: watch::Receiver<u64>,
    ) {
        let mut line = link.line();
        let mut told = line.borrow().clone();
        let mut looked = Look::default();
        loop {
            stood.borrow_and_update();
            // Whatever woke this, a change of the connection is told.
            let now = line.borrow_and_update().clone();
            if told != now {
                told = now;
                self.heed();
                self.tell();
            }
            let look = look.clone();
            match tasks.core_caught(move |_| look()).await {
                Ok(Ok(now)) => looked = now,
                Ok(Err(why)) => tracing::warn!("what there is to count was not read: {why:#}"),
                Err(panicked) => tracing::warn!("what there is to count was not read: {panicked}"),
            }
            self.say(link, &looked);
            let (asks, grows_old) = self.next(&looked);
            tokio::select! {
                moved = line.changed() => {
                    // The store's connection is gone for good.
                    if moved.is_err() {
                        return;
                    }
                }
                () = at(asks) => {
                    self.ask().await;
                }
                () = at(grows_old) => {
                    if let Some(list) = &mut locked(&self.state).list {
                        list.grew_old = true;
                    }
                    self.tell();
                }
                () = self.woken.notified() => {}
                Ok(()) = settled(&mut stood) => {}
            }
        }
    }

    /// When the list is to be asked for next, and when it grows too old.
    fn next(&self, look: &Look) -> (Option<Instant>, Option<Instant>) {
        let state = locked(&self.state);
        let list = state.list.as_ref();
        let grows_old = list.filter(|list| !list.grew_old);
        let grows_old = grows_old.map(|list| list.asked + OLDEST + Duration::from_millis(1));
        if !look.counts || !matches!(state.line, Line::Up(_)) {
            return (None, grows_old);
        }
        let now = Instant::now();
        let asks = state.asked.map_or(now, |asked| {
            let last = list.map(|list| list.asked + OLDEST - WITHIN);
            let next = asked + self.every;
            last.filter(|last| asked < *last)
                .map_or(next, |last| next.min(last))
        });
        (Some(asks), grows_old)
    }

    /// Says what this computer is, where that changed.
    fn say(&self, link: &dyn Link, look: &Look) {
        let mut state = locked(&self.state);
        // The cloud lists no host that gave no facts, so they are given
        // before the first sign of life, and also where none ever comes.
        let Some(host) = look.host.as_ref() else {
            return;
        };
        let last = state.last.clone().unwrap_or_default();
        // The others judge the signer with its key, as this computer does.
        let signs = last.signer.clone().zip(look.signer_key.clone());
        let (signer, signer_key) = signs.unzip();
        let systems = state.shown.values();
        let systems = systems.flat_map(|alive| alive.system.iter().chain(&alive.systems));
        let free = match (last.drained, last.allocation, last.holds) {
            (false, Some(allocation), Some(holds)) => allocation.less(&holds),
            _ => Cost::default(),
        };
        let facts = fitted(HostFacts {
            host: host.clone(),
            signer,
            signer_key_fingerprint: signer_key,
            platforms: systems
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            free_cpu_cores: free.cores as f64,
            free_memory_bytes: free.memory,
            is_draining: last.drained,
            unpushable_repositories: look.unpushable.iter().cloned().collect(),
        });
        if state.said.as_ref() != Some(&facts) {
            link.say(&facts);
            state.said = Some(facts);
        }
    }

    /// Takes in this computer's connection as it is now. What another connect
    /// saw counts no more.
    fn heed(&self) {
        let Some(link) = &self.link else {
            return;
        };
        let line = link.line().borrow().clone();
        let mut state = locked(&self.state);
        if state.line != line {
            (state.line, state.list, state.asked) = (line, None, None);
        }
    }

    /// Tells with no lock held, so that whoever is told can read again.
    fn tell(&self) {
        let told = locked(&self.tells).clone();
        told.iter().for_each(|tell| tell());
    }
}

impl List {
    fn is_old(&self, now: Instant) -> bool {
        now - self.asked > OLDEST
    }

    /// The list that was asked for at `asked` and came at `now`, after
    /// `before`, and whether anything changed but the times and the room that
    /// a host has free. After one that had grown too old each count begins again.
    fn hear(
        before: Option<List>,
        hosts: Vec<ConnectedHost>,
        asked: Instant,
        now: Instant,
    ) -> (List, bool) {
        let before = before.filter(|before| !before.is_old(now));
        let mut changed = before.is_none();
        let mut list = before.unwrap_or_else(|| List {
            asked,
            since: now,
            hosts: BTreeMap::new(),
            left: BTreeMap::new(),
            grew_old: false,
        });
        list.asked = asked;
        let mut were = std::mem::take(&mut list.hosts);
        for host in hosts {
            let last_seen_at = seen(&host);
            let name = host.facts.host.clone();
            let facts = read(host.facts);
            let was = were.remove(&name);
            changed |= was.as_ref().is_none_or(|was| !may_as(&was.facts, &facts));
            let (since, was) = was.map_or((now, BTreeMap::new()), |was| (was.since, was.barred));
            list.left.remove(&name);
            let there = There {
                since,
                last_seen_at,
                barred: barred(was, &facts.unpushable, now),
                facts,
            };
            list.hosts.insert(name, there);
        }
        changed |= !were.is_empty();
        list.left.extend(were.into_keys().map(|name| (name, now)));
        (list, changed)
    }

    fn at(&self, now: Instant) -> Here {
        // A count that began with the list itself is 0 long.
        let long = |since: &Instant| self.asked.saturating_duration_since(*since);
        let host = |(name, there): (&String, &There)| {
            let barred = there.barred.iter();
            let host = Host {
                connected_for: long(&there.since),
                last_seen_at: there.last_seen_at.clone(),
                facts: there.facts.clone(),
                barred: barred.map(|(r, since)| (r.clone(), long(since))).collect(),
            };
            (name.clone(), host)
        };
        let left = self.left.iter();
        Here {
            age: now - self.asked,
            connected_for: long(&self.since),
            hosts: self.hosts.iter().map(host).collect(),
            left: left.map(|(n, since)| (n.clone(), long(since))).collect(),
        }
    }
}

/// The cloud's `words` for why it refuses what this computer says of itself,
/// with what to do where it holds the computer under another name: the file of
/// this computer has to give the name that it attached under.
pub(crate) fn with_way_out(words: &str) -> String {
    let after = words.split_once("the cloud holds this host as ");
    let name = after.and_then(|(_, after)| after.split([';', ' ']).next());
    match name.filter(|name| !name.is_empty()) {
        Some(name) => format!(
            "{words}. Write `name = \"{name}\"` under [peers] in this host's own file, then run \
             `sluice host --stop`: the next command starts it again"
        ),
        None => words.into(),
    }
}

/// Since when a host says that it can not push to each repository, where it
/// was `was` before and now names `now`. The one entry for all of them goes on
/// with the count of each that it named before, and the other way round.
fn barred(
    was: BTreeMap<String, Instant>,
    now: &BTreeSet<String>,
    at: Instant,
) -> BTreeMap<String, Instant> {
    let every = now.contains(EVERY_REPOSITORY);
    let of_every = was.get(EVERY_REPOSITORY).copied();
    let mut barred = was;
    barred.retain(|name, _| every || now.contains(name));
    for name in now {
        barred.entry(name.clone()).or_insert(of_every.unwrap_or(at));
    }
    barred
}

/// How long `there` has said that it can not push to `repository`; none where
/// it can.
pub(crate) fn barred_from(there: &Host, repository: &str) -> Option<Duration> {
    let named = there.barred.get(repository);
    named.or(there.barred.get(EVERY_REPOSITORY)).copied()
}

/// `facts` as the cloud takes them: where the names of the repositories make
/// them too long, one entry stands for all.
fn fitted(facts: HostFacts) -> HostFacts {
    if facts.json().len() <= HOST_FACTS_BYTES || facts.unpushable_repositories.is_empty() {
        return facts;
    }
    HostFacts {
        unpushable_repositories: vec![EVERY_REPOSITORY.into()],
        ..facts
    }
}

/// `facts` as the core reads them.
fn read(facts: HostFacts) -> Facts {
    Facts {
        signer: facts.signer,
        signer_key: facts.signer_key_fingerprint,
        systems: facts.platforms.into_iter().collect(),
        free_cores: facts.free_cpu_cores,
        free_memory: facts.free_memory_bytes,
        draining: facts.is_draining,
        unpushable: facts.unpushable_repositories.into_iter().collect(),
    }
}

/// When the cloud last saw a host, as a store's time.
fn seen(host: &ConnectedHost) -> String {
    let at = host.last_seen_at;
    let at = chrono::DateTime::from_timestamp(at.unix_timestamp(), at.nanosecond());
    let at = at.unwrap_or_default();
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Whether `now` may lead, run and push all that `was` may: its free cores and
/// memory change with each run, and are no news to a repository with no work.
fn may_as(was: &Facts, now: &Facts) -> bool {
    let room = Facts {
        free_cores: was.free_cores,
        free_memory: was.free_memory,
        ..now.clone()
    };
    room == *was
}

/// The sign of life of the connected host `name`, by its facts: its free cores
/// and memory are all that it has, and it holds none of them.
pub(crate) fn alive(name: &str, there: &Host) -> Alive {
    let facts = &there.facts;
    // Whole cores, rounded down.
    let cores = facts.free_cores.max(0.0) as usize;
    let open = !facts.draining;
    let mut systems = facts.systems.iter();
    Alive {
        host: name.into(),
        signer: facts.signer.clone(),
        system: systems.next().filter(|_| facts.systems.len() == 1).cloned(),
        systems: facts.systems.iter().cloned().collect(),
        allocation: open.then_some(Cost {
            cores,
            memory: facts.free_memory,
        }),
        holds: open.then(Cost::default),
        share: open.then_some(cores.max(1)),
        drained: facts.draining,
        at: Some(there.last_seen_at.clone()),
        ..Alive::default()
    }
}

/// Waits until `time`, or for ever where there is none.
async fn at(time: Option<Instant>) {
    match time {
        Some(time) => sleep_until(time).await,
        None => std::future::pending().await,
    }
}

/// Returns once `stood` moved and had time to go on. Where nothing moves it
/// any more it never returns.
async fn settled(stood: &mut watch::Receiver<u64>) -> Result<()> {
    if stood.changed().await.is_err() {
        std::future::pending::<()>().await;
    }
    tokio::time::sleep(SETTLES).await;
    Ok(())
}

pub(crate) mod wire;

#[cfg(test)]
pub(crate) mod tests;
