//! The queues of the branches of one drive's store: weir's, with sluice's one
//! function ([`Machine`]) on them. Each branch has its turns one at a time,
//! whoever asks, and no branch waits for another
//! (`weir-resident-gives-each-tool-its-queues-and-runs-its-acts`).
//!
//! An act of a branch runs beside its queue, by the hands of whoever wants
//! it made ([`BranchQueues::work`]): weir says when it is to be looked at or
//! made, how long it may take, and that its end is recorded.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use livestore_schema::EventInput;
use sluice_core::line::Line;
use sluice_core::machine::act::within;
use sluice_core::machine::landing::BranchRead;
use sluice_core::machine::things::Thing;
use sluice_core::machine::{
    new_id, Branch, Commit, Decided, Job, Machine, Outcome, Refusal, Request, Stood, Turn,
};
use sluice_events::{v8, Event};
use sluice_seams::{ActCame, Brought, Hand, Looked, OpenAct, Rev, Snapshot};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use weir_bounded::Halt;
use weir_resident::queues::{
    Act, Acts, Checked, Confirm, Queues, Records, Running, Stores, Tables, Unanswered,
};
use weir_resident::store::{Logged, OpenStore};
use weir_resident::tasks::Tasks;

use crate::decided::{read, stands, write, BranchKey};
use crate::state::{locked, Git};

/// The name of this computer, which whoever first asks of its branches gives.
type Host = Arc<OnceLock<String>>;

/// The stores' clock.
pub(crate) type Clock = Arc<dyn Fn() -> chrono::DateTime<chrono::Utc> + Send + Sync>;

/// `clock` now, as a store's time.
pub(crate) fn now(clock: &Clock) -> String {
    clock().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// What reads the branches of the store for their queues.
struct BranchRecords {
    client: String,
    host: Host,
    clock: Clock,
}

/// `event` as the queue holds one that the store has.
fn held(event: v8::Decided, client: &str, cause: Option<String>) -> Decided {
    Decided {
        event,
        client: client.into(),
        changes: Vec::new(),
        brought: Brought::default(),
        cause,
    }
}

impl Records<Machine> for BranchRecords {
    fn things(&self, tables: &Tables) -> Result<Vec<BranchKey>, String> {
        let mut found = Vec::new();
        for repository in read::repositories(tables)? {
            found.extend(read::branches(tables, &repository)?);
        }
        Ok(found)
    }

    fn state(&self, tables: &Tables, thing: &BranchKey) -> Result<Branch, String> {
        let snapshot = Snapshot {
            version: read::version(tables, thing)?,
            files: read::live_files(tables, thing)?,
        };
        let line = Line::load(&thing.branch, snapshot).map_err(|e| format!("{e:#}"))?;
        let acts = line.doc.open_acts.iter();
        let acts = acts.map(|act| Thing::Act(act.id.clone()));
        // What a decision made here can rest on.
        let things: Vec<Thing> = [Thing::Lead, Thing::Queue]
            .into_iter()
            .chain(acts)
            .collect();
        let reads = read::reads(tables, thing, &things)?;
        let last = things.into_iter().zip(&reads);
        let last = last.filter_map(|(on, read)| Some((on, Thing::of(read).1?.to_string())));
        let host = self.host.get().cloned().unwrap_or_default();
        Ok(Branch {
            stood: Stood {
                owner: thing.owner.clone(),
                last: last.collect(),
                last_number: read::last_number(tables, thing)?,
                passed_over: read::last_passed_over(tables, thing)?,
                waiting: None,
                ..Stood::default()
            },
            turn: Turn {
                at: now(&self.clock),
                id: new_id(&host, &thing.branch),
                host,
                client: self.client.clone(),
                term: None,
                repository: thing.repository.clone(),
                // No message of the queue's own says what a run printed.
                outputs: String::new(),
            },
            line,
        })
    }

    fn event(&self, event: &Decided) -> Result<EventInput, String> {
        write::input(event.event.clone(), &self.client).map_err(|refused| refused.to_string())
    }

    fn stored(&self, logged: &Logged) -> Option<(BranchKey, Decided)> {
        match Event::read(&logged.name, logged.args.clone()) {
            Ok(Event::Decided(event)) => {
                let branch = BranchKey::of(&event)?;
                Some((branch, held(event, &self.client, None)))
            }
            _ => None,
        }
    }

    fn confirm(&self, thing: &BranchKey) -> Confirm {
        stands(thing)
    }

    fn applied(&self, tables: &Tables, _: &BranchKey, events: &[Decided]) -> Result<bool, String> {
        read::applied(tables, events.iter().map(|event| event.event.id.0.as_str()))
    }

    fn cause(&self, event: &Decided) -> Option<String> {
        event.cause.clone()
    }

    /// A request has the id of its last event, so it stands where that does.
    /// The answer names the event alone: whoever asked holds what it says.
    fn answered(
        &self,
        tables: &Tables,
        _: Option<&Tables>,
        thing: &BranchKey,
        id: &str,
    ) -> Result<Vec<Decided>, String> {
        let became = read::became(tables, id)?.filter(read::Became::applied);
        let event = became.map(|became| v8::Decided {
            at: v8::Time(became.at),
            branch: v8::BranchOrNone(Some(thing.branch.clone())),
            changes: Vec::new(),
            computer: v8::Name(became.computer),
            id: v8::EventId(became.id),
            owner: v8::IdOrNone(thing.owner.clone()),
            read: Vec::new(),
            repository: v8::Repository(thing.repository.clone()),
        });
        let event = event.map(|event| held(event, &self.client, Some(id.into())));
        Ok(event.into_iter().collect())
    }
}

/// What weir asks of the thread that works at an act.
enum Asked {
    /// Whether it happened.
    Look(oneshot::Sender<Looked>),
    /// To make it.
    Run(oneshot::Sender<ActCame>),
}

/// The threads that work at acts, by the act's id.
#[derive(Default)]
struct Desks {
    by_act: Mutex<BTreeMap<String, mpsc::UnboundedSender<Asked>>>,
    /// Moved when a thread begins to work at an act.
    came: watch::Sender<u64>,
}

impl Desks {
    /// The thread that calls works at the act `id` from here on, unless
    /// another does.
    fn take(self: &Arc<Self>, id: &str) -> Option<Desk> {
        let mut desks = locked(&self.by_act);
        if desks.contains_key(id) {
            return None;
        }
        let (sender, asked) = mpsc::unbounded_channel();
        desks.insert(id.into(), sender);
        drop(desks);
        self.came.send_modify(|count| *count += 1);
        Some(Desk {
            desks: self.clone(),
            id: id.into(),
            asked,
        })
    }

    /// Asks the thread that works at the act `id`, once there is one. None
    /// where the queues stop, or that thread went.
    async fn ask<T>(
        &self,
        id: &str,
        running: &Running,
        asked: impl Fn(oneshot::Sender<T>) -> Asked,
    ) -> Option<T> {
        let mut came = self.came.subscribe();
        let answer = async {
            loop {
                came.borrow_and_update();
                let desk = locked(&self.by_act).get(id).cloned();
                if let Some(desk) = desk {
                    let (reply, answer) = oneshot::channel();
                    desk.send(asked(reply)).ok()?;
                    return answer.await.ok();
                }
                came.changed().await.ok()?;
            }
        };
        tokio::select! {
            answer = answer => answer,
            () = running.tasks().token().cancelled() => None,
        }
    }
}

/// The place of a thread that works at an act, given up when dropped.
struct Desk {
    desks: Arc<Desks>,
    id: String,
    asked: mpsc::UnboundedReceiver<Asked>,
}

impl Drop for Desk {
    fn drop(&mut self) {
        locked(&self.desks.by_act).remove(&self.id);
    }
}

/// What reads the branches of each repository on this computer, by the name
/// that the store has it under.
type Clones = Arc<Mutex<BTreeMap<String, Arc<dyn Git>>>>;

/// What makes the acts of the branches: the threads that work at them, and
/// for a read of a branch its clone.
struct BranchActs {
    desks: Arc<Desks>,
    clones: Clones,
}

impl BranchActs {
    /// `branch` as its clone here holds it, with whether it holds `landed`.
    async fn read(
        &self,
        branch: &BranchKey,
        landed: Option<Rev>,
        running: &Running,
    ) -> Option<BranchRead> {
        let git = locked(&self.clones).get(&branch.repository).cloned()?;
        let name = branch.branch.clone();
        let read = move |_: &Halt| -> Result<Option<BranchRead>> {
            let Some(tip) = git.tip(&name)? else {
                return Ok(None);
            };
            let holds_last = match &landed {
                Some(landed) if *landed != tip => git.contains(&tip, landed)?,
                _ => true,
            };
            Ok(Some(BranchRead { tip, holds_last }))
        };
        // The next round reads the branch too, and says why it cannot.
        running.tasks().core(read).await.ok().flatten()
    }
}

/// Why an act's end is not known where whoever worked at it went.
const WENT: &str = "what worked at it stopped before it ended";

impl Acts<Machine> for BranchActs {
    async fn run(&self, branch: &BranchKey, act: &Act<Job>, running: Running) -> Outcome {
        if let Job::Read(landed) = act.job() {
            return Outcome::Read(self.read(branch, landed.clone(), &running).await);
        }
        let came = self.desks.ask(act.id(), &running, Asked::Run).await;
        Outcome::Came(came.unwrap_or_else(|| ActCame::unknown(WENT)))
    }

    async fn check(&self, _: &BranchKey, act: &Act<Job>, running: Running) -> Checked<Outcome> {
        match self.desks.ask(act.id(), &running, Asked::Look).await {
            Some(Looked::Happened(came)) => Checked::Happened(Outcome::Came(came)),
            Some(Looked::NotDone) => Checked::NotDone,
            Some(Looked::Unknown(why)) => Checked::Unknown(why),
            None => Checked::Unknown(WENT.into()),
        }
    }
}

/// The queues of the branches of one open store.
pub(crate) struct BranchQueues {
    queues: Queues<Machine>,
    store: Arc<OpenStore>,
    tasks: Tasks,
    runtime: Handle,
    host: Host,
    desks: Arc<Desks>,
    clones: Clones,
    /// Moved by each event that stands.
    stood: watch::Receiver<u64>,
    /// What each branch was before the first of its decisions that wait for
    /// the store's order, and how many of them this process waits for.
    settled: Mutex<BTreeMap<BranchKey, (usize, Snapshot)>>,
}

/// What a thread that works at an act wakes for.
enum Woke {
    Asked(Asked),
    Stood,
    Late,
    Stops,
}

impl BranchQueues {
    /// The queues of the branches of `store`, on a scope of `tasks`.
    pub(crate) async fn open(
        store: Arc<OpenStore>,
        clock: Clock,
        tasks: &Tasks,
    ) -> Result<BranchQueues> {
        let tasks = tasks.scope();
        let (host, desks) = (Host::default(), Arc::<Desks>::default());
        let records = BranchRecords {
            client: store.client_id().into(),
            host: host.clone(),
            clock,
        };
        let stores = Stores {
            store: store.clone(),
            host: None,
        };
        let clones = Clones::default();
        let acts = BranchActs {
            desks: desks.clone(),
            clones: clones.clone(),
        };
        let queues = Queues::open(stores, Machine, records, acts, vec![], &tasks).await;
        let queues = queues.map_err(|why| anyhow!("the queues of the branches: {why}"))?;
        let (moved, stood) = watch::channel(0);
        let mut feed = queues.feed();
        tasks.spawn(move |_| async move {
            while feed.next().await.is_some() {
                moved.send_modify(|count| *count += 1);
            }
        });
        Ok(BranchQueues {
            queues,
            store,
            tasks,
            runtime: Handle::current(),
            host,
            desks,
            clones,
            stood,
            settled: Mutex::default(),
        })
    }

    /// This process works at the branches of `repository` on `host` from here
    /// on, and reads them through `git`. The first time, each of `branches`
    /// gets the acts that a stopped process left, and news.
    pub(crate) fn serve(
        &self,
        host: &str,
        repository: &str,
        git: &Arc<dyn Git>,
        branches: impl FnOnce() -> Result<Vec<BranchKey>>,
    ) -> Result<()> {
        self.host.get_or_init(|| host.into());
        let before = locked(&self.clones).insert(repository.into(), git.clone());
        if before.is_none() {
            // Whoever reads the state first can be off the runtime.
            let _entered = self.runtime.enter();
            for branch in branches()? {
                self.queues.recover(branch.clone());
                self.queues.news(branch);
            }
        }
        Ok(())
    }

    /// Writes `commit` to `branch` in a turn of its own, all or none. False
    /// where the branch moved since the version that it was decided on.
    pub(crate) async fn commit(&self, branch: &BranchKey, commit: Commit) -> Result<bool> {
        let Some(id) = commit.decided.last().map(|event| event.id.0.clone()) else {
            return Ok(true);
        };
        let request = Request::Commit(commit);
        match self.queues.request(branch.clone(), id, request).await {
            Ok(_) => Ok(true),
            Err(Unanswered::Refused(Refusal::ReadAgain)) => Ok(false),
            Err(why) => Err(anyhow!("{branch}: {why}")),
        }
    }

    /// What `branch` is without the decisions that wait for the store's
    /// order, `now` what the store's tables hold of it.
    pub(crate) fn settled(
        &self,
        branch: &BranchKey,
        now: impl FnOnce() -> Result<Snapshot, String>,
    ) -> Result<Snapshot, String> {
        let settled = locked(&self.settled);
        match settled.get(branch) {
            Some((_, before)) => Ok(before.clone()),
            None => now(),
        }
    }

    /// Has whoever reads `branch` be shown `before` while the decision that
    /// is about to be made waits for the store's order.
    pub(crate) fn waits_on(&self, branch: &BranchKey, before: Snapshot) -> Waiting<'_> {
        let mut settled = locked(&self.settled);
        settled.entry(branch.clone()).or_insert((0, before)).0 += 1;
        Waiting {
            queues: self,
            branch: branch.clone(),
        }
    }

    fn is_open(&self, branch: &BranchKey, act: &str) -> Result<bool> {
        let tables = self.store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store is shut"))?;
        let open = read::open_acts(&tables, branch).map_err(|why| anyhow!("{why}"))?;
        Ok(open.iter().any(|open| open.act == act))
    }

    /// [`sluice_seams::State::work`], from a thread that is not one of the
    /// runtime's.
    pub(crate) fn work(&self, branch: &BranchKey, act: &OpenAct, hand: &dyn Hand) -> Result<()> {
        let Some(mut desk) = self.desks.take(&act.id) else {
            return Ok(());
        };
        let mut stood = self.stood.clone();
        // Where a stopped process or another host began it, weir has it
        // looked at from now on. It passes over one that runs here.
        {
            let _entered = self.runtime.enter();
            self.queues.recover(branch.clone());
        }
        // A look and a run have the act's limit each.
        let most = within(act.kind) * 2 + Duration::from_secs(60);
        let mut failed = None;
        loop {
            stood.borrow_and_update();
            if !self.is_open(branch, &act.id)? {
                return failed.map_or(Ok(()), Err);
            }
            let woke = self.runtime.block_on(async {
                tokio::select! {
                    biased;
                    () = self.tasks.token().cancelled() => Woke::Stops,
                    Some(asked) = desk.asked.recv() => Woke::Asked(asked),
                    moved = stood.changed() => match moved {
                        Ok(()) => Woke::Stood,
                        Err(_) => Woke::Stops,
                    },
                    () = tokio::time::sleep(most) => Woke::Late,
                }
            });
            match woke {
                Woke::Asked(Asked::Look(reply)) => {
                    let looked = hand.look(act).unwrap_or_else(|e| {
                        let why = format!("{e:#}");
                        failed = Some(e);
                        Looked::Unknown(why)
                    });
                    // An act past its limit has its end already.
                    let _ = reply.send(looked);
                }
                Woke::Asked(Asked::Run(reply)) => {
                    let came = hand.run(act).unwrap_or_else(|e| {
                        let why = format!("{e:#}");
                        failed = Some(e);
                        ActCame::unknown(why)
                    });
                    let _ = reply.send(came);
                }
                Woke::Stood => {}
                Woke::Late => bail!("{branch}: the act {} on {} got no end", act.id, act.target),
                Woke::Stops => bail!("{branch}: the store shuts before the end of {}", act.target),
            }
        }
    }

    /// Ends the queues. Their store shuts after them.
    pub(crate) async fn shut(&self) {
        if let Err(running) = self.tasks.stop(crate::drive::STOPS_WITHIN).await {
            tracing::warn!("{running}");
        }
    }
}

/// A decision of a branch that waits for the store's order.
pub(crate) struct Waiting<'q> {
    queues: &'q BranchQueues,
    branch: BranchKey,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut settled = locked(&self.queues.settled);
        if let Some((waiting, _)) = settled.get_mut(&self.branch) {
            *waiting -= 1;
            if *waiting == 0 {
                settled.remove(&self.branch);
            }
        }
    }
}

#[cfg(test)]
mod tests;
