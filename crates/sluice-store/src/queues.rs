//! The queues of the branches of one drive's store: weir's, with sluice's one
//! function ([`Machine`]) on them. Each branch has its turns one at a time,
//! whoever asks, and no branch waits for another
//! (`weir-resident-gives-each-tool-its-queues-and-runs-its-acts`).
//!
//! An act of a branch runs beside its queue, by the hands of whoever wants
//! it made ([`BranchQueues::work`]): weir says when it is to be looked at or
//! made, how long it may take, and that its end is recorded.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use livestore_schema::EventInput;
use sluice_core::line::Line;
use sluice_core::machine::act::within;
use sluice_core::machine::landing::BranchRead;
use sluice_core::machine::lead::{Barred, Waited};
use sluice_core::machine::runs::ends_with_no_clone;
use sluice_core::machine::{
    log, new_id, Branch, BranchKey, Commit, Decided, Job, Machine, Outcome, Refusal, Request, Turn,
};
use sluice_core::records::RunState;
use sluice_events::Event;
use sluice_seams::event_refused::EventRefused;
use sluice_seams::{
    ActCame, Brought, Hand, Looked, OpenAct, Own, Pushing, RemoteSaid, RemoteWaits, Rev, Snapshot,
};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot, watch};
use weir_bounded::Halt;
use weir_resident::check::check;
use weir_resident::queues::{
    Act, Acts, Checked, Confirm, Queues, Records, Running, Stores, Tables, Unanswered,
};
use weir_resident::store::{Logged, OpenStore};
use weir_resident::tasks::Tasks;

use crate::branch::{branch_of, stands, written_by};
use crate::drive::{self, SPOKEN};
use crate::live::{Live, Look};
use crate::news::News;
use crate::read;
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
    owns: Owns,
}

/// What this process knows of its own lead of each branch.
type Owns = Arc<Mutex<BTreeMap<BranchKey, Own>>>;

/// What `owns` holds of `branch`, with none of its events that wait.
fn own_of(owns: &Owns, branch: &BranchKey) -> Own {
    let own = locked(owns).get(branch).cloned().unwrap_or_default();
    Own {
        on_remote: branch.owner.is_none(),
        ..own
    }
}

/// `event` as the queue holds one that the store has.
fn held(event: Event, client: &str, cause: Option<String>) -> Decided {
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
        let mut line = Line::load(&thing.branch, snapshot).map_err(|e| format!("{e:#}"))?;
        // The lead names the newer launch to work that came late. Whatever
        // else reads the leases or the launches is decided beside the queue,
        // on the branch whole.
        let mut newer = BTreeMap::new();
        for (number, _) in line.doc.named.waiting.iter().filter(|(_, w)| w.late) {
            if let Some(s) = line.subs.get(number) {
                newer.extend(read::launches(tables, thing, Some(&s.from.worktree))?);
            }
        }
        line.doc.named.launches = newer;
        line.own = own_of(&self.owns, thing);
        let host = self.host.get().cloned().unwrap_or_default();
        Ok(Branch {
            passed_over: read::last_passed_over(tables, thing)?,
            turn: Turn {
                at: now(&self.clock),
                id: new_id(&host, &thing.branch),
                host,
                client: self.client.clone(),
                repository: thing.repository.clone(),
                // No message of the queue's own says what a run printed.
                outputs: String::new(),
            },
            line,
        })
    }

    fn event(&self, event: &Decided) -> Result<EventInput, String> {
        event.event.clone().input().map_err(|e| e.to_string())
    }

    fn stored(&self, logged: &Logged) -> Option<(BranchKey, Decided)> {
        let event = Event::read(&logged.name, logged.args.clone()).ok()?;
        let (branch, _) = branch_of(&event, &self.client)?;
        Some((branch, held(event, &self.client, None)))
    }

    fn confirm(&self, thing: &BranchKey) -> Confirm {
        stands(thing)
    }

    fn applied(&self, tables: &Tables, _: &BranchKey, events: &[Decided]) -> Result<bool, String> {
        read::applied(tables, events.iter().filter_map(|d| log::id_of(&d.event)))
    }

    fn cause(&self, event: &Decided) -> Option<String> {
        event.cause.clone()
    }

    fn answered(
        &self,
        tables: &Tables,
        _: Option<&Tables>,
        thing: &BranchKey,
        id: &str,
    ) -> Result<Vec<Decided>, String> {
        let events = read::answered(tables, thing, id)?.into_iter();
        let events = events.map(|event| held(event, &self.client, Some(id.into())));
        Ok(events.collect())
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

/// A clone of a repository on this computer.
struct CloneHere {
    folder: PathBuf,
    git: Arc<dyn Git>,
    /// What its remote refused to it.
    barred: Barred,
}

/// The clones of each repository that this process served, the last served at
/// the end, by the name that the store has the repository under. One whose
/// folder went stays named, and does nothing.
type Clones = Arc<Mutex<BTreeMap<String, Vec<CloneHere>>>>;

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
        let git = {
            let clones = locked(&self.clones);
            let mut clones = clones.get(&branch.repository)?.iter().rev();
            clones.find(|c| c.folder.exists())?.git.clone()
        };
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

/// How long no clone of a repository is found here until its runs here end:
/// a disk that is away for a moment ends none.
const NO_CLONE_FOR: Duration = Duration::from_secs(600);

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
    owns: Owns,
    desks: Arc<Desks>,
    clones: Clones,
    /// When these queues opened, which the waits after a refusal count from.
    opened: tokio::time::Instant,
    /// The branches that another host leads and where the core found that
    /// something waits for a lead.
    waiting: Mutex<BTreeSet<BranchKey>>,
    /// Moved by each event that stands.
    stood: watch::Receiver<u64>,
    /// What each branch was before the first of its decisions that wait for
    /// the store's order, and how many of them this process waits for.
    settled: Mutex<BTreeMap<BranchKey, (usize, Snapshot)>>,
    clock: Clock,
    /// The ends of runs that no clone here reads any more are being written.
    ending: AtomicBool,
    /// Each repository of which no clone is here, with since when.
    missing: Mutex<BTreeMap<String, Instant>>,
}

/// What a thread that works at an act wakes for.
enum Woke {
    Asked(Asked),
    Stood,
    Late,
    Stops,
}

impl BranchQueues {
    /// The queues of the branches of `store`, on a scope of `tasks`. Each
    /// event of another computer that comes in is told to `news`.
    pub(crate) async fn open(
        store: Arc<OpenStore>,
        clock: Clock,
        news: Arc<News>,
        tasks: &Tasks,
    ) -> Result<BranchQueues> {
        let tasks = tasks.scope();
        let (host, desks) = (Host::default(), Arc::<Desks>::default());
        let owns = Owns::default();
        let records = BranchRecords {
            client: store.client_id().into(),
            host: host.clone(),
            clock: clock.clone(),
            owns: owns.clone(),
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
        let here = host.clone();
        tasks.spawn(move |_| async move {
            while let Some(stood) = feed.next().await {
                // This computer wrote nothing before it had its name here.
                let by = written_by(&stood.event.event);
                if by != here.get().map(String::as_str) {
                    news.tell(&stood.thing.repository);
                }
                moved.send_modify(|count| *count += 1);
            }
        });
        Ok(BranchQueues {
            queues,
            store,
            tasks,
            runtime: Handle::current(),
            host,
            owns,
            desks,
            clones,
            opened: tokio::time::Instant::now(),
            waiting: Mutex::default(),
            stood,
            settled: Mutex::default(),
            clock,
            ending: AtomicBool::new(false),
            missing: Mutex::default(),
        })
    }

    /// This process works at the branches of `repository` on `host` from here
    /// on, and reads them through `git`, the clone in `folder`, beside each
    /// other clone of it. The first time, each of `branches` gets the acts
    /// that a stopped process left, and news. Whether the clone is a new one.
    pub(crate) fn serve(
        &self,
        host: &str,
        repository: &str,
        (folder, git): (&Path, &Arc<dyn Git>),
        branches: impl FnOnce() -> Result<Vec<BranchKey>>,
    ) -> Result<bool> {
        self.host.get_or_init(|| host.into());
        let (first, new) = {
            let mut clones = locked(&self.clones);
            let first = !clones.contains_key(repository);
            let clones = clones.entry(repository.into()).or_default();
            let known = clones.iter().position(|c| c.folder == folder);
            let barred = known.map(|at| clones.remove(at).barred);
            clones.push(CloneHere {
                folder: folder.into(),
                git: git.clone(),
                barred: barred.unwrap_or_default(),
            });
            (first, known.is_none())
        };
        if first {
            // Whoever reads the state first can be off the runtime.
            let _entered = self.runtime.enter();
            for branch in branches()? {
                self.queues.recover(branch.clone());
                self.queues.news(branch);
            }
        }
        Ok(new)
    }

    /// Something waits for a lead on `branch`, or nothing does. Whether that
    /// is news.
    pub(crate) fn waits_for_a_lead(&self, branch: &BranchKey, waits: bool) -> bool {
        let mut waiting = locked(&self.waiting);
        match waits {
            true => waiting.insert(branch.clone()),
            false => waiting.remove(branch),
        }
    }

    /// The folder of each clone of `repository` that this process served.
    pub(crate) fn folders(&self, repository: &str) -> BTreeSet<String> {
        let clones = locked(&self.clones);
        let clones = clones.get(repository).into_iter().flatten();
        clones
            .map(|c| c.folder.to_string_lossy().into_owned())
            .collect()
    }

    /// The remote of `branch` said `said` to a push from the clone in `folder`.
    pub(crate) fn remote_said(&self, branch: &BranchKey, folder: &Path, said: RemoteSaid) {
        let now = self.opened.elapsed();
        let (repository, name) = (&branch.repository, &branch.branch);
        let mut clones = locked(&self.clones);
        let mut clones = clones.get_mut(repository).into_iter().flatten();
        let Some(clone) = clones.find(|c| c.folder == folder) else {
            return;
        };
        match said {
            RemoteSaid::Unreached => clone.barred.unreached(repository, now),
            RemoteSaid::LeadRefused => clone.barred.refused(repository, name, now),
            RemoteSaid::Answered => clone.barred.answered(repository),
            RemoteSaid::LeadMoved => clone.barred.moved(repository, name),
        }
    }

    /// What the clone in `folder` waits for before it asks the remote of
    /// `branch` again.
    pub(crate) fn remote_waits(
        &self,
        branch: &BranchKey,
        folder: &Path,
        lease: Duration,
    ) -> RemoteWaits {
        let now = self.opened.elapsed();
        let (repository, name) = (&branch.repository, &branch.branch);
        let clones = locked(&self.clones);
        let mut clones = clones.get(repository).into_iter().flatten();
        let clone = clones.find(|c| c.folder == folder);
        clone.map_or_else(RemoteWaits::default, |clone| {
            let of_ref = clone.barred.of_ref(repository, name, lease, now);
            RemoteWaits {
                remote: !clone.barred.may_ask(repository, lease, now),
                lead_ref: of_ref.map(|waited| waited == Waited::Ended),
            }
        })
    }

    /// Has `live` follow these branches until the queues shut.
    pub(crate) fn follow(self: &Arc<Self>, live: &Arc<Live>) {
        // The scope that [`BranchQueues::shut`] stops ends what holds these.
        let queues = self.clone();
        live.serve(&self.tasks, move || queues.look(), self.stood.clone());
    }

    /// What the branches here ask of the list of the connected hosts, and
    /// what this computer can not push to.
    fn look(&self) -> Result<Look> {
        let Some(host) = self.host.get() else {
            return Ok(Look::default());
        };
        let unread = |why: String| anyhow!("{why}");
        let tables = self.store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store is shut"))?;
        let mut counts = false;
        // Those that this computer leads by the store's events.
        let mut led = BTreeSet::new();
        for repository in read::repositories(&tables).map_err(unread)? {
            for branch in read::branches(&tables, &repository).map_err(unread)? {
                if branch.owner.is_some() {
                    continue;
                }
                let files = read::live_files(&tables, &branch).map_err(unread)?;
                let line = Line::load(&branch.branch, Snapshot { version: 0, files })?;
                let lead = line.doc.lead.as_deref();
                if lead == Some(host) {
                    led.insert(repository.clone());
                }
                let term = self.own(&branch).term;
                let leads = term.is_some_and(|t| {
                    line.doc.named.leads(self.store.client_id(), t) && lead == Some(host)
                });
                counts |= match leads {
                    true => run_waits(&line, host),
                    false => {
                        let another = lead.is_some_and(|lead| lead != host);
                        work_waits(&line) || (another && locked(&self.waiting).contains(&branch))
                    }
                };
            }
        }
        let clones = locked(&self.clones);
        let pushes = |repository: &String| {
            let clones = clones.get(repository).into_iter().flatten();
            let mut there = clones.filter(|c| c.folder.exists());
            there.any(|c| !c.barred.repositories().contains(&repository.as_str()))
        };
        let of_all = led.iter().chain(clones.keys());
        let unpushable = of_all.filter(|r| !pushes(r)).cloned().collect();
        let mut gits = clones.values().flatten().rev();
        Ok(Look {
            counts,
            host: Some(host.clone()),
            signer_key: gits.find_map(|c| c.git.key_fingerprint()),
            unpushable,
        })
    }

    /// Ends each run that `host` holds on a branch with a remote, of each
    /// repository of the store that no call named among `served` for
    /// [`NO_CLONE_FOR`] until `at`. It returns at
    /// once: an end waits for the store's order on a task of its own, and
    /// nothing begins while one does.
    pub(crate) fn end_with_no_clone(
        self: &Arc<Self>,
        host: &str,
        served: &BTreeSet<String>,
        at: Instant,
    ) -> Result<()> {
        locked(&self.missing).retain(|repository, _| !served.contains(repository));
        if self.ending.load(Ordering::SeqCst) {
            return Ok(());
        }
        // A clone that this process served gave its name.
        let host = self.host.get().map_or(host, String::as_str);
        let unread = |why: String| anyhow!("{why}");
        let tables = self.store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store is shut"))?;
        let mut ends = Vec::new();
        for repository in read::repositories(&tables).map_err(unread)? {
            if served.contains(&repository) {
                continue;
            }
            let since = *locked(&self.missing)
                .entry(repository.clone())
                .or_insert(at);
            if at.saturating_duration_since(since) < NO_CLONE_FOR {
                continue;
            }
            for branch in read::branches(&tables, &repository).map_err(unread)? {
                if branch.owner.is_some() {
                    continue;
                }
                let files = read::live_files(&tables, &branch).map_err(unread)?;
                let line = Line::load(&branch.branch, Snapshot { version: 0, files })?;
                let turn = Turn {
                    at: now(&self.clock),
                    id: new_id(host, &branch.branch),
                    host: host.into(),
                    client: self.store.client_id().into(),
                    repository: repository.clone(),
                    outputs: String::new(),
                };
                let events = ends_with_no_clone(&line, &turn);
                let events = events.map_err(|why| anyhow!("{branch}: {why}"))?;
                if !events.is_empty() {
                    ends.push((branch, events));
                }
            }
        }
        if ends.is_empty() || self.ending.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let queues = self.clone();
        let _entered = self.runtime.enter();
        self.tasks.spawn(move |stop| async move {
            let all = async {
                for (branch, events) in ends {
                    let commit = Commit {
                        read_at: None,
                        events,
                        brought: Brought::default(),
                        push_out: false,
                    };
                    if let Err(why) = queues.commit(&branch, commit).await {
                        tracing::warn!(
                            "{branch}: the end of its runs here is not written: {why:#}"
                        );
                    }
                }
            };
            tokio::select! {
                () = stop.cancelled() => {}
                () = all => {}
            }
            queues.ending.store(false, Ordering::SeqCst);
        });
        Ok(())
    }

    /// Whether each clone here is there is not known now, so the time that a
    /// repository has none begins again.
    pub(crate) fn clones_unread(&self) {
        locked(&self.missing).clear();
    }

    /// Writes `commit` to `branch` in a turn of its own, all or none. False
    /// where the branch moved since the version that it was decided on, and
    /// where another's event came first, so that not each of its events
    /// counts: what is left of it is decided anew.
    pub(crate) async fn commit(&self, branch: &BranchKey, commit: Commit) -> Result<bool> {
        let last = commit.events.last().and_then(log::id_of);
        let Some(id) = last.map(str::to_string) else {
            return Ok(true);
        };
        let events = commit.events.clone();
        let request = Request::Commit(commit);
        match self.queues.request(branch.clone(), id, request).await {
            // The answer is of the last event alone.
            Ok(_) => {
                let tables = self.store.tables();
                let tables = tables.ok_or_else(|| anyhow!("the store is shut"))?;
                let ids = events.iter().filter_map(log::id_of);
                read::applied(&tables, ids).map_err(|why| anyhow!("{branch}: {why}"))
            }
            Err(Unanswered::Refused(Refusal::ReadAgain)) => Ok(false),
            // An event that its store never takes is told apart from a turn
            // that can succeed the next time.
            Err(why) => Err(match self.unfit(&events) {
                Some(refused) => refused.into(),
                None => anyhow!("{branch}: {why}"),
            }),
        }
    }

    /// The first of `events` that does not pass the check of their store.
    fn unfit(&self, events: &[Event]) -> Option<EventRefused> {
        let (fields, client) = (drive::fields(), self.store.client_id());
        events.iter().enumerate().find_map(|(at, event)| {
            let (name, args) = (event.name(), event.args());
            let checked = check(&SPOKEN, &fields, None, client, None, name, &args);
            let words = checked.err()?.to_string();
            Some(EventRefused { at, words })
        })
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

    /// What this process knows of its own lead of `branch`, with none of the
    /// events that wait.
    pub(crate) fn own(&self, branch: &BranchKey) -> Own {
        own_of(&self.owns, branch)
    }

    /// Changes what this process knows of its lead of `branch`. Whether a push
    /// goes out by it.
    pub(crate) fn change_own(&self, branch: &BranchKey, change: &mut dyn FnMut(&mut Own)) -> bool {
        let mut owns = locked(&self.owns);
        let own = owns.entry(branch.clone()).or_insert_with(|| Own {
            on_remote: branch.owner.is_none(),
            ..Own::default()
        });
        let was = own.push;
        change(own);
        own.waiting.clear();
        own.push == Pushing::Out && was != Pushing::Out
    }

    /// Waits until each decision of `branch` that began before this is
    /// written or refused: a turn of its own, which writes nothing.
    pub(crate) async fn settle(&self, branch: &BranchKey) -> Result<()> {
        let commit = Commit {
            read_at: None,
            events: Vec::new(),
            brought: Brought::default(),
            push_out: true,
        };
        let id = new_id("settle", &branch.branch);
        let turn = self
            .queues
            .request(branch.clone(), id, Request::Commit(commit));
        turn.await
            .map(|_| ())
            .map_err(|why| anyhow!("{branch}: {why}"))
    }

    /// Whether the act `act` of `branch` has no end yet, and this process still
    /// leads the branch, whose lead alone says how an act ended.
    fn is_open(&self, branch: &BranchKey, act: &str) -> Result<bool> {
        let tables = self.store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store is shut"))?;
        let doc = read::doc(&tables, branch).map_err(|why| anyhow!("{why}"))?;
        let term = self.own(branch).term;
        let leads = term.is_some_and(|term| doc.named.leads(self.store.client_id(), term));
        Ok(leads && doc.open_acts.iter().any(|open| open.id == act))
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

/// Work waits on the branch of `line`: a submission, a combination under test,
/// a landing or checks that somebody asked for.
fn work_waits(line: &Line) -> bool {
    line.subs.values().any(|s| !s.state.is_out())
        || line.doc.candidates.iter().any(|c| c.state.under_test())
        || line.doc.landing.is_some()
        || line.doc.asked.iter().any(|a| !a.ended())
}

/// A run of the branch of `line` is with a host other than `host`, a pool's
/// job being no host, or is open with nobody's claim.
fn run_waits(line: &Line, host: &str) -> bool {
    let doc = &line.doc;
    let runs = doc.candidates.iter().flat_map(|c| &c.runs);
    let mut runs = runs.chain(doc.asked.iter().flat_map(|a| &a.runs));
    runs.any(|run| match run.holder() {
        Some(by) => !run.state.done() && by != host && !by.starts_with("pool/"),
        None => run.state == RunState::Open,
    })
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
