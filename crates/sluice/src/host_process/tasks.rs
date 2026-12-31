//! A task for each repository the host process holds, so each
//! repository's queues move apart (`each-repositorys-queues-move-apart`).
//!
//! Each repository has a scheduler, a tokio task with an inbox and a
//! `watch` channel of its readings (`tokio-streams-before-rxrust@0b9fc11cda8b`).
//! A trigger marks a reading due. The scheduler starts a reading only where
//! none is in flight. When a reading ends, the scheduler sends it on the
//! channel, and starts one more reading where a trigger came during it.
//! Many triggers during one reading make one reading after it.
//!
//! A reading is a look or a pass. A look reads the repository as an idle
//! tick reads it, on tokio's pool for blocking work. A pass is a round of
//! the synchronous core on the repository's worker: a thread of the pool
//! for blocking work that holds the repository's binding for as long as
//! work is in play or something follows the repository. The binding holds
//! values that stay on one thread, so the worker keeps it, and the
//! scheduler asks the worker for each pass.
//!
//! Each change that a command told of has a read of its own, a state read,
//! which reads the state that the change wrote. It begins at once, in a
//! lane of its own beside the pass or the look in flight, and asks no
//! remote and no forge. It is no reading: it sets no tick and no backstop,
//! and says nothing of the work in play. One runs at a time for a
//! repository, and the changes told of during it make one more after it. A
//! one-shot read waits for the state reads of the changes before its ask
//! alone, and starts nothing
//! (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`,
//! `one-read-in-flight@46e5af6765be`).
//!
//! These start a reading of a repository: a file event, a command, a
//! follower's opening, the end of a part of the host's bound that the
//! repository is owed, and the minute's backstop. While work is in play,
//! the worker passes at its tick, a second while a watch follows the
//! repository and three seconds otherwise. Each wait is a timer on tokio's
//! clock. No wait sleeps and looks again.
//!
//! No reading asks the repository's remote: a pass and a look read every
//! branch and its records as the last ask of the remote left them, and
//! only an act asks, a round that forms or lands among them
//! (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
//! A look at a repository that no worker holds is taken once a minute at
//! most, at once after a command's change. The
//! worker is the repository's one reader on the host, and moves each
//! repository that the host process holds. After each reading that a
//! follower holds the repository for, the scheduler sends the repository's
//! overview document on a `watch` channel. A panic ends only the worker's
//! thread, and the worker starts again at its next tick.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use sluice_core::{Clock, SignOfLife, Sluice};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use weir_resident::tasks::Tasks as Resident;

use super::ask::Inside;
use super::clock::TokioClock;
use super::joined::Moment;
use super::pass::{self, Kept, Released, Report};
use super::protocol::{FollowKind, Named, Reading};
use super::room::Shared;
use super::{log, log_again};
use crate::exec::Host;
use crate::instance::Instance;
use crate::profiles::checks::RoomHandle;
use crate::profiles::{Bound, Stores, Tokens};
use crate::{Pause, Skipped};

/// How long a host process that ends gives its tasks to finish the round
/// each is in, and its looks to end.
pub const FINISH_FOR: Duration = Duration::from_secs(60);

/// What the host process's look found of a repository: whether it has
/// work in play, read as an idle tick reads it, and the words a remote
/// refused its ask with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Looked {
    pub in_play: bool,
    /// A branch holds a landing the forge refused, whose rounds come at
    /// the minute (`rounds-alone-push-a-held-landing-once-a-minute-at-most`).
    pub held: bool,
    pub refused: Option<String>,
    /// The branches it read as last fetched, each with the remote's refusal.
    pub stale: BTreeMap<String, sluice_seams::ReadRefused>,
    /// The repository is gone.
    pub gone: bool,
}

/// How the host process looks at a repository that no worker holds, as
/// the last ask of its remote left it, asking nothing
/// (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
/// It runs on tokio's pool for blocking work.
pub type InPlay = Arc<dyn Fn(&Path) -> Looked + Send + Sync>;

/// How the host process reads the state that a change to a repository
/// wrote, on the host alone, asking no remote and no forge, with its words
/// where it could not. It runs on tokio's pool for blocking work.
pub type StateRead = Arc<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// A repository's binding, as its worker holds it on one thread.
pub trait Worker: Send {
    /// Whether work is in play, read as an idle tick reads it.
    fn in_play(&mut self) -> bool;
    /// One pass, at its asker's time `at` where it names one, its tick
    /// `tick`. It asks the remote nothing but what a round that acts asks.
    fn pass(
        &mut self,
        at: Option<chrono::DateTime<chrono::Utc>>,
        tick: Duration,
    ) -> Result<Report, String>;
    /// One round of `branch`, as `sluice step --json` prints it, and
    /// whether work is in play after it.
    fn step(&mut self, branch: &str) -> (Result<serde_json::Value, String>, bool);
    /// Whether the repository is gone. A gone repository is held no
    /// longer.
    fn gone(&mut self) -> bool;
    /// What the binding does beside its worker's passes, on tasks of its
    /// own; `None` where it does nothing beside them.
    fn beside(&self) -> Option<Arc<dyn Beside>> {
        None
    }
}

/// What a repository's binding does beside its worker's passes, each on a
/// task of its own, so neither waits for a pass and no pass waits for
/// either (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`):
/// this host's sign of life, on its own clock while the worker holds the
/// binding, and the release of the places whose working copy is gone, one
/// at a time, begun at each pass
/// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`). Each
/// is a core call on tokio's pool for blocking work.
pub trait Beside: Send + Sync {
    /// How far apart its signs of life come: half the host's sign-of-life
    /// bound, so another host never sees one stand for the bound while
    /// this host lives.
    fn alive_every(&self) -> Duration;
    /// Show this host's sign of life again, where the work it keeps is
    /// in play.
    fn show_alive(&self);
    /// Whether a release begins now: none is under way. One that begins
    /// is under way until [`Beside::release`] ends.
    fn begin_release(&self) -> bool;
    /// The release begun, what it freed kept for the next pass to tell.
    fn release(&self);
}

/// How a worker binds its repository, on its own thread: the binding, or
/// the words that say why it could not start.
pub type Bind = Arc<dyn Fn(&Path) -> Result<Box<dyn Worker>, String> + Send + Sync>;

/// A repository's overview document, read after a reading that ended at a
/// moment, and the moment its read began, which orders the documents:
/// `None` where none could be made.
pub type DocumentRead = Arc<
    dyn Fn(
            PathBuf,
            Moment,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Option<(Moment, serde_json::Value)>> + Send>,
        > + Send
        + Sync,
>;

/// A repository's documents, as its subscribers receive them: `None`
/// before the first reading of a holding.
pub type Documents = watch::Receiver<Option<serde_json::Value>>;

/// How many times the schedulers woke, by what woke them: the measure of
/// the claim that the host process waits on events, not on a poll.
#[derive(Debug, Default)]
pub struct Wakes {
    /// A timer that fell due: a tick or the minute's backstop.
    pub timers: AtomicU64,
    /// A job came to the inbox.
    pub jobs: AtomicU64,
    /// Work in flight ended.
    pub landed: AtomicU64,
}

/// A moment of a reading: when, on tokio's clock, and its place in the
/// order of every moment marked, which tells two moments apart where a
/// paused clock gives both one time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    at: Instant,
    n: Moment,
}

impl Stamp {
    fn now() -> Stamp {
        Stamp {
            at: Instant::now(),
            n: Moment::now(),
        }
    }
}

/// One repository's reading, as the host process marks it: when its last
/// pass or look began and ended, whether the look made it, the refusal of
/// the last ask of a remote that stands, when a command last told of a
/// change to the repository, and whether work was in play.
/// It also says whether the scheduler is busy, a worker holds the
/// repository, or a look is in flight.
#[derive(Clone, Debug, Default)]
pub struct Marks {
    began: Option<Stamp>,
    ended: Option<Stamp>,
    /// When the reading that last ended began.
    ended_began: Option<Stamp>,
    ended_at: Option<String>,
    /// The words the remote refused the last ask with, while the refusal
    /// stands.
    refused: Option<String>,
    /// Whether the look made the last reading, which writes no reader's
    /// document.
    looked: bool,
    /// The branches read as last fetched, with the remote's refusal, while
    /// it stands.
    stale: BTreeMap<String, sluice_seams::ReadRefused>,
    /// When a command last told of a change, its `serve`.
    told: Option<Stamp>,
    /// When the last state read of a change began.
    state_began: Option<Stamp>,
    /// The last state read that ended well: when it began and ended.
    state: Option<StateMark>,
    /// When the last state read that failed began.
    state_failed: Option<Stamp>,
    /// Whether the last reading to end found work in play.
    in_play: bool,
    /// Work is in flight, or a worker holds the repository: what keeps the
    /// host process from ending.
    busy: bool,
    /// A worker holds the repository.
    held: bool,
    /// A look is in flight.
    looking: bool,
    /// A watch made the repository's task and no change noted it: its
    /// readings are looks, and it binds no worker
    /// (`a-read-of-sluice-changes-nothing`).
    unserved: bool,
    /// The number of the last pass whose report went to the followers,
    /// counted from one for each repository: a wait's step that ends the
    /// wait names it, so the wait says that report first.
    passes: u64,
}

/// A change's state read that ended well: when it began, when it ended, and
/// when it ended as an answer names it.
#[derive(Clone, Debug)]
struct StateMark {
    began: Stamp,
    ended: Stamp,
    ended_at: String,
}

impl Marks {
    /// Whether the host process's look at the repository is due at `now`:
    /// where none has read it yet, where the last reading found work in
    /// play, where the last reading began `every` ago or longer, and where
    /// a command told of a change since it began. A look reads the
    /// repository on the host and asks its remote nothing.
    fn looks(&self, now: Stamp, every: Duration) -> bool {
        let Some(at) = self.began else {
            return true;
        };
        self.in_play
            || now.at.saturating_duration_since(at.at) >= every
            || self.told.is_some_and(|t| t.n > at.n)
    }

    /// Whether the reading is current at `now` with `tick`: one that ended
    /// within its tick, or one under way that began within a tick of the
    /// last one's end, and in either case one that began after a command
    /// last told of a change, so a read after a submit, a withdrawal or a
    /// branch's removal reads what it changed.
    fn current(&self, now: Instant, tick: Duration) -> bool {
        if self
            .told
            .is_some_and(|t| self.began.is_none_or(|b| b.n < t.n))
        {
            return false;
        }
        match (self.began, self.ended) {
            (Some(b), Some(e)) if b.n > e.n => b.at.saturating_duration_since(e.at) < tick,
            (_, Some(e)) => now.saturating_duration_since(e.at) < tick,
            _ => false,
        }
    }

    /// Whether the change told of at `told` was read: the reading or the
    /// state read that last ended began after it. A read asked after it
    /// waits for nothing more
    /// (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`).
    fn covers(&self, told: Option<Stamp>) -> bool {
        told.is_none_or(|t| {
            self.ended_began.is_some_and(|b| b.n > t.n)
                || self.state.as_ref().is_some_and(|s| s.began.n > t.n)
        })
    }

    /// Whether the state read that would cover the change told of at `told`
    /// failed.
    fn failed(&self, told: Option<Stamp>) -> bool {
        told.is_some_and(|t| self.state_failed.is_some_and(|b| b.n > t.n))
    }

    /// Whether the state kept is current at `now` for a read asked once a
    /// command had told of a change at `told`: it covers that change, and
    /// the later of the last reading and the last state read ended `within`
    /// ago or later.
    fn kept_current(&self, told: Option<Stamp>, now: Instant, within: Duration) -> bool {
        let ended = self.ended.map(|e| e.at);
        let state_ended = self.state.as_ref().map(|s| s.ended.at);
        self.covers(told)
            && ended
                .max(state_ended)
                .is_some_and(|at| now.saturating_duration_since(at) < within)
    }

    /// Whether a state read is due: a command told of a change since the
    /// last one began.
    fn state_due(&self) -> bool {
        self.told
            .is_some_and(|t| self.state_began.is_none_or(|b| b.n < t.n))
    }

    /// What the minute's backstop of a repository with nothing in play
    /// runs from: its last reading. `None` where no reading began, which
    /// has the backstop fall at once.
    fn backstop_from(&self) -> Option<Stamp> {
        self.began
    }

    fn read_since(&self, asked: Stamp) -> bool {
        self.ended.is_some_and(|e| e.n > asked.n)
            && self
                .told
                .is_none_or(|t| self.ended_began.is_some_and(|b| b.n > t.n))
    }

    /// This as an answer, its end the later of the last reading's and the
    /// last state read's.
    fn answer(&self, current: bool) -> Reading {
        let state = self
            .state
            .as_ref()
            .filter(|s| self.ended.is_none_or(|e| s.ended.n > e.n));
        Reading {
            current,
            ended: state
                .map(|s| s.ended_at.clone())
                .or_else(|| self.ended_at.clone()),
            refused: self.refused.clone(),
            looked: self.looked,
            stale: self.stale.clone(),
        }
    }
}

/// What a scheduler is asked.
enum Job {
    /// A pass now, answered once it ends, at its asker's time where it
    /// names one.
    Pass(
        oneshot::Sender<Result<Report, String>>,
        Option<chrono::DateTime<chrono::Utc>>,
    ),
    /// One round of a branch, answered with the step's document.
    Step(String, oneshot::Sender<Result<serde_json::Value, String>>),
    /// A command holds the repository: a worker binds it.
    Hold,
    /// A command told of a change, or a freed part is owed to the
    /// repository: a worker binds it, and passes at once.
    Wake,
    /// A command told of a change, marked `told`: its state read begins at
    /// once.
    Told,
    /// A one-shot read: a reading, answered with whether one is made.
    Read(oneshot::Sender<bool>),
    /// A file event under the repository's refs or records.
    Event,
    /// The host process's look at a repository it serves.
    Look,
    /// A follower came.
    Follow(FollowKind),
    /// A follower went.
    Unfollowed,
    /// The host serves the repository no longer: the scheduler looks at
    /// whether it is done.
    Left,
}

struct Slot {
    id: u64,
    kind: FollowKind,
    /// Where its reports go; `None` for a follower that takes none.
    tx: Option<mpsc::UnboundedSender<Report>>,
    /// Whether a pass began since it came: it is told only of such passes,
    /// so its first report is of the pass it asked for.
    armed: bool,
}

type Followers = Arc<Mutex<Vec<Slot>>>;

/// A repository's scheduler, as the tasks hold it.
#[derive(Clone)]
struct Repo {
    /// The scheduler's own number, so a scheduler that ends removes only
    /// itself.
    id: u64,
    jobs: mpsc::UnboundedSender<Job>,
    marks: Arc<watch::Sender<Marks>>,
    followers: Followers,
    /// The repository's overview document.
    documents: Arc<watch::Sender<Option<serde_json::Value>>>,
}

impl Repo {
    /// Send `job` to the scheduler, its marks busy until the scheduler
    /// takes it, so the host process never reads itself idle between the
    /// two.
    fn send(&self, job: Job) -> Result<(), ()> {
        self.marks
            .send_if_modified(|m| !std::mem::replace(&mut m.busy, true));
        self.jobs.send(job).map_err(|_| ())
    }
}

struct Inner {
    repos: Mutex<BTreeMap<PathBuf, Repo>>,
    /// Repositories whose worker could not start, with the words it
    /// could not start with: events and the backstop pass them by until a
    /// command asks for them again.
    refused: Mutex<BTreeMap<PathBuf, String>>,
    /// The words last logged of each repository whose worker could not
    /// start, which a command's ask leaves as they are: a binding refused
    /// again for the same cause logs nothing more, until a worker binds
    /// the repository.
    said: Mutex<BTreeMap<PathBuf, String>>,
    /// The repositories the host serves, as its last scan listed them.
    listed: Mutex<BTreeSet<PathBuf>>,
    /// The repositories a scan listed and a later one did not, until the
    /// host serves them again: what is in play in each goes on to its end,
    /// and then nothing reads it but for a follower. Held after
    /// [`Inner::repos`] where both are.
    left: Mutex<BTreeSet<PathBuf>>,
    bind: Bind,
    look: InPlay,
    state: StateRead,
    /// Passes are taken only when asked: a freed part wakes nothing.
    asked_only: AtomicBool,
    /// How often a repository with nothing in play is read, at most: the
    /// minute's backstop.
    idle_read: Duration,
    next: AtomicU64,
    /// The host process's tasks, of which the schedulers that run now are
    /// a scope, each repository's scheduler a scope of it in turn
    /// (`a-resident-tracks-its-tasks-with-tokio-util-and-uses-no-actor-crate@c8571790c0d3`).
    host: Resident,
    running: Mutex<Resident>,
    /// Moved each time a scheduler's busy mark changes, so the host
    /// process looks at whether it is idle.
    activity: watch::Sender<u64>,
    wakes: Arc<Wakes>,
    runtime: tokio::runtime::Handle,
    /// How a repository's document is read.
    document: std::sync::OnceLock<DocumentRead>,
    /// Each repository's change in flight, which its worker's passes and
    /// steps wait out, and which waits out the one in flight.
    changing: Mutex<BTreeMap<PathBuf, Changing>>,
}

/// A repository's change in flight, against its worker's passes and
/// steps: a change holds it whole, and a pass or a step shares it.
pub type Changing = Arc<std::sync::RwLock<()>>;

/// Now, as an answer names when the repository was last read.
fn now_said() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The host process's tasks, one scheduler for each repository it holds.
#[derive(Clone)]
pub struct Tasks(Arc<Inner>);

impl Tasks {
    /// The tasks, their schedulers on the runtime that this is called in,
    /// each a scope of `host`, the host process's tasks.
    pub fn new(bind: Bind, look: InPlay, state: StateRead, host: &Resident) -> Tasks {
        Tasks(Arc::new(Inner {
            repos: Mutex::new(BTreeMap::new()),
            refused: Mutex::new(BTreeMap::new()),
            said: Mutex::new(BTreeMap::new()),
            listed: Mutex::default(),
            left: Mutex::default(),
            bind,
            look,
            state,
            asked_only: AtomicBool::new(false),
            idle_read: super::IDLE_READ,
            next: AtomicU64::new(1),
            host: host.clone(),
            running: Mutex::new(host.scope()),
            activity: watch::Sender::new(0),
            wakes: Arc::default(),
            runtime: tokio::runtime::Handle::current(),
            document: std::sync::OnceLock::new(),
            changing: Mutex::default(),
        }))
    }

    /// Read each repository's document with `read` after each reading
    /// that ends while a follower holds the repository.
    pub fn documenting(&self, read: DocumentRead) {
        let _ = self.0.document.set(read);
    }

    /// `repository`'s documents, its scheduler started where none runs;
    /// `None` while the tasks stop.
    pub fn documents(&self, repository: &Path) -> Option<Documents> {
        self.repo(repository).map(|r| r.documents.subscribe())
    }

    /// What a change to `repository` holds while it is made, which its
    /// worker's passes and steps share: a change waits out the pass in
    /// flight, and no pass begins until the change is made, so a pass
    /// never takes a lock the change reaches for.
    pub fn changing(&self, repository: &Path) -> Changing {
        locked(&self.0.changing)
            .entry(repository.to_path_buf())
            .or_default()
            .clone()
    }

    /// The same tasks, passing only when asked.
    pub fn passes_when_asked(self) -> Tasks {
        self.0.asked_only.store(true, Ordering::SeqCst);
        self
    }

    /// How many times the schedulers woke, by what woke them.
    pub fn wakes(&self) -> Arc<Wakes> {
        self.0.wakes.clone()
    }

    /// A receiver that changes each time a scheduler's busy mark changes.
    pub fn activity(&self) -> watch::Receiver<u64> {
        self.0.activity.subscribe()
    }

    fn asked_only(&self) -> bool {
        self.0.asked_only.load(Ordering::SeqCst)
    }

    /// `repository`'s scheduler, started where none runs; `None` while the
    /// tasks stop.
    fn repo(&self, repository: &Path) -> Option<Repo> {
        self.repo_as(repository, false)
    }

    /// [`Tasks::repo`], a task it makes marked `unserved` where it says so,
    /// and where the host serves the repository no longer.
    fn repo_as(&self, repository: &Path, unserved: bool) -> Option<Repo> {
        let mut repos = locked(&self.0.repos);
        if let Some(r) = repos.get(repository) {
            return Some(r.clone());
        }
        let running = locked(&self.0.running);
        if running.token().is_cancelled() {
            return None;
        }
        // The repository's own scope: its scheduler, its worker, its looks
        // and its reads of documents are its tasks, and its core calls run
        // through it, so what one repository's call does holds no round of
        // another (`each-repositorys-queues-move-apart@10fb57a9adb7`).
        let scope = running.scope();
        let (tx, rx) = mpsc::unbounded_channel();
        let unserved = unserved || self.left(repository);
        let repo = Repo {
            id: self.0.next.fetch_add(1, Ordering::SeqCst),
            jobs: tx,
            // Busy until its scheduler first says what it holds.
            marks: Arc::new(watch::Sender::new(Marks {
                busy: true,
                unserved,
                ..Marks::default()
            })),
            followers: Arc::default(),
            documents: Arc::new(watch::Sender::new(None)),
        };
        let scheduler = Scheduler {
            documents: repo.documents.clone(),
            sent: Arc::default(),
            documented: None,
            print: Arc::default(),
            changed: None,
            began_in_play: false,
            tasks: self.clone(),
            repository: repository.to_path_buf(),
            id: repo.id,
            jobs: rx,
            marks: repo.marks.clone(),
            followers: repo.followers.clone(),
            token: scope.token().clone(),
            scope: scope.clone(),
            worker: None,
            broken: false,
            ended: false,
            flight: None,
            looking: None,
            reading_state: None,
            commands: VecDeque::new(),
            wants_worker: false,
            reading_due: false,
            look_due: false,
            in_play: false,
            held: false,
            last_pass: None,
            stopping: false,
        };
        let _entered = self.0.runtime.enter();
        scope.spawn(move |_| scheduler.run());
        repos.insert(repository.to_path_buf(), repo.clone());
        Some(repo)
    }

    fn send(&self, repository: &Path, job: Job) {
        if let Some(r) = self.repo(repository) {
            let _ = r.send(job);
        }
    }

    /// Whether the host served `repository` and serves it no longer.
    pub fn left(&self, repository: &Path) -> bool {
        locked(&self.0.left).contains(repository)
    }

    /// The host process serves `listed`, as a scan lists them: each is
    /// looked at, and each that the scan before listed and this one does
    /// not is served no longer. What is in play there goes on to its end,
    /// its scheduler then ends once nothing follows it, and its followers
    /// are told nothing, since it is not gone.
    pub fn serve(&self, listed: &[PathBuf]) {
        for repository in listed {
            self.served(repository);
            self.look(repository);
        }
        let listed: BTreeSet<PathBuf> = listed.iter().cloned().collect();
        let left = {
            let mut was = locked(&self.0.listed);
            let mut left = locked(&self.0.left);
            left.extend(was.difference(&listed).cloned());
            *was = listed;
            left.clone()
        };
        // Sent with the schedulers held, so none finds a second way to its
        // inbox as it takes the job.
        let repos = locked(&self.0.repos);
        for repository in &left {
            if let Some(r) = repos.get(repository) {
                let _ = r.send(Job::Left);
            }
        }
    }

    /// A part of the host's bound freed that `repository` is owed: a worker
    /// binds it, where none does, and passes at once, as a `serve` has it,
    /// so the repository the part is owed to takes it within a moment
    /// (`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test`);
    /// under passes when asked, nothing passes by itself, nor in a
    /// repository the host serves no longer once nothing is in play there.
    pub fn owed(&self, repository: &Path) {
        if self.asked_only() {
            return;
        }
        if self.left(repository) {
            let repo = locked(&self.0.repos).get(repository).cloned();
            if repo.is_none_or(|r| r.marks.borrow().unserved) {
                return;
            }
        }
        self.send(repository, Job::Wake);
    }

    /// `repository`'s way for a command, a worker binding it where none
    /// does.
    pub fn handle(&self, repository: &Path) -> Handle {
        let repo = self.repo(repository);
        if let Some(r) = &repo {
            let _ = r.send(Job::Hold);
        }
        Handle {
            repo,
            tasks: self.clone(),
        }
    }

    /// The host process's look at `repository`, a repository it serves:
    /// a reading where no worker holds it and its remote is due to be
    /// asked, so an idle repository costs that one ask a minute alone
    /// (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute`). A
    /// repository whose worker could not start is passed by until a
    /// command asks for it again. The reading runs on tokio's pool for
    /// blocking work, so a remote that is slow to answer holds neither the
    /// loop that accepts commands' connections nor another repository's
    /// reading (`each-repositorys-queues-move-apart`).
    pub fn look(&self, repository: &Path) {
        self.send(repository, Job::Look);
    }

    /// A file event under `repository`'s refs or records: a reading where
    /// nothing is in play, so a change another process made is read once
    /// its events stop. A repository the host serves no longer has no
    /// scheduler started for it.
    pub fn event(&self, repository: &Path) {
        if self.left(repository) && !locked(&self.0.repos).contains_key(repository) {
            return;
        }
        self.send(repository, Job::Event);
    }

    /// A command told of a change to `repository`, its `serve`: no reading
    /// and no state read begun before now covers it, and the change's own
    /// state read begins at once, beside the pass in flight, which a
    /// one-shot read asked after this waits for.
    pub fn told(&self, repository: &Path) {
        if let Some(r) = self.repo(repository) {
            r.marks.send_modify(|m| {
                m.told = Some(Stamp::now());
                m.unserved = false;
            });
            let _ = r.send(Job::Told);
        }
    }

    /// `repository` as a watch follows it (`a-read-of-sluice-changes-nothing`):
    /// its scheduler, started where none runs, a task it makes marked
    /// unserved, so that it binds no worker for the watch, until a change
    /// notes it.
    pub fn watched(&self, repository: &Path) {
        drop(self.repo_as(repository, true));
    }

    /// A change noted `repository`: a follow or work in play binds its
    /// worker, as any repository's the host serves.
    pub fn served(&self, repository: &Path) {
        let repo = locked(&self.0.repos).get(repository).cloned();
        // Held over both, so its scheduler never marks it unserved after.
        let mut left = locked(&self.0.left);
        left.remove(repository);
        if let Some(r) = repo {
            r.marks
                .send_if_modified(|m| std::mem::replace(&mut m.unserved, false));
        }
    }

    /// The repositories that something follows now, whose files the host
    /// keeps watching.
    pub fn followed(&self) -> Vec<PathBuf> {
        locked(&self.0.repos)
            .iter()
            .filter(|(_, r)| !locked(&r.followers).is_empty())
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// `repository`'s state as a one-shot read takes it
    /// (`a-read-of-sluice-changes-nothing`): it makes no task and sends no
    /// job, so no reading and no state read begins for it. Where a change a
    /// command told of before this ask waits to be read, it waits, up to
    /// `within`, for the state read of that change, or a reading that began
    /// after it, and for no change told of later
    /// (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`).
    /// Otherwise it answers what is kept at once, current where it ended
    /// within the minute's backstop and `tick`. Where that state read
    /// failed, or none ended within the bound, it answers what is kept as
    /// not current. Where the repository has no task, it answers that the
    /// host has not read it.
    pub async fn kept(&self, repository: &Path, tick: Duration, within: Duration) -> Reading {
        let repo = locked(&self.0.repos).get(repository).cloned();
        let Some(repo) = repo else {
            return Marks::default().answer(false);
        };
        let fresh = self.0.idle_read + tick;
        let mut marks = repo.marks.subscribe();
        let told = marks.borrow().told;
        let until = Instant::now() + within;
        loop {
            {
                let m = marks.borrow_and_update();
                if m.covers(told) {
                    return m.answer(m.kept_current(told, Instant::now(), fresh));
                }
                if m.failed(told) {
                    return m.answer(false);
                }
            }
            match tokio::time::timeout_at(until, marks.changed()).await {
                Ok(Ok(())) => {}
                _ => return marks.borrow().answer(false),
            }
        }
    }

    /// When a command last told of a change to `repository`, in the order
    /// of the moments that a read joins by.
    pub fn told_at(&self, repository: &Path) -> Option<Moment> {
        self.marks(repository).told.map(|t| t.n)
    }

    /// `repository` read for a one-shot read: answered at once where a
    /// reading of it is current, one that ended within `tick`, or one
    /// under way that began within a tick of the last one's end. Where
    /// none is, the scheduler makes a reading, a look, which runs no round
    /// whether or not a worker holds the repository, and
    /// this answers when a reading that began after a command last told
    /// of a change ends after the ask, waiting `within` at most, then
    /// answering with the reading as it stands. A reading under way when a
    /// command told of a change is followed by one more, so a read after a
    /// submit reads what it changed. Where passes are taken only when
    /// asked, the reading is a look, which runs no round, so a test's
    /// rounds stay those its commands ask for. With `afresh`, no reading
    /// is current but one begun after the ask: a forecast's second ask,
    /// where the first reading lacked what it forms from. No reading made
    /// for a read asks the remote.
    pub async fn read(
        &self,
        repository: &Path,
        tick: Duration,
        within: Duration,
        afresh: bool,
    ) -> Reading {
        let Some(repo) = self.repo(repository) else {
            return Marks::default().answer(false);
        };
        let asked = Stamp::now();
        let mut marks = repo.marks.subscribe();
        let now = marks.borrow_and_update().clone();
        if !afresh && now.current(asked.at, tick) {
            return now.answer(true);
        }
        let (tx, made) = oneshot::channel();
        let _ = repo.send(Job::Read(tx));
        if !made.await.unwrap_or(false) {
            let m = marks.borrow().clone();
            return m.answer(m.current(Instant::now(), tick));
        }
        let until = asked.at + within;
        loop {
            {
                let m = marks.borrow_and_update();
                if m.read_since(asked) {
                    return m.answer(true);
                }
            }
            match tokio::time::timeout_at(until, marks.changed()).await {
                Ok(Ok(())) => {}
                _ => return marks.borrow().answer(false),
            }
        }
    }

    fn marks(&self, repository: &Path) -> Marks {
        locked(&self.0.repos)
            .get(repository)
            .map(|r| r.marks.borrow().clone())
            .unwrap_or_default()
    }

    /// `repository`'s last reading, as a read that it answers takes it.
    pub fn last_reading(&self, repository: &Path) -> Reading {
        self.marks(repository).answer(true)
    }

    /// The number of `repository`'s last pass whose report went to its
    /// followers, once no reading of it is in flight, waited for up to
    /// `within`: a pass in flight as a wait's step read the records has
    /// sent its report by then. `None` where the repository has no task.
    pub async fn settled(&self, repository: &Path, within: Duration) -> Option<u64> {
        let repo = self.repo(repository)?;
        let mut marks = repo.marks.subscribe();
        let until = tokio::time::Instant::now() + within;
        loop {
            {
                let m = marks.borrow_and_update();
                let going = match (m.began, m.ended_began) {
                    (Some(b), Some(e)) => b.n > e.n,
                    (Some(_), None) => true,
                    _ => false,
                };
                if !going {
                    return Some(m.passes);
                }
            }
            if tokio::time::timeout_at(until, marks.changed())
                .await
                .is_err()
            {
                return Some(marks.borrow().passes);
            }
        }
    }

    /// Whether a look at `repository` is in flight.
    pub fn looking(&self, repository: &Path) -> bool {
        self.marks(repository).looking
    }

    /// Whether a worker holds `repository`.
    pub fn holds(&self, repository: &Path) -> bool {
        self.marks(repository).held
    }

    /// The repositories a worker holds.
    pub fn held(&self) -> Vec<PathBuf> {
        locked(&self.0.repos)
            .iter()
            .filter(|(_, r)| r.marks.borrow().held)
            .map(|(p, _)| p.clone())
            .collect()
    }

    /// Whether any scheduler is busy: a worker holds its repository, or
    /// work is in flight.
    pub fn any(&self) -> bool {
        locked(&self.0.repos)
            .values()
            .any(|r| r.marks.borrow().busy)
    }

    /// `repository`, gone, left the host process's index: its followers
    /// get the document that says so, on the channel they follow, before
    /// its scheduler is let go; its scheduler ends once its work in flight
    /// ends. A look after this starts a scheduler of its own,
    /// on a channel of its own, which none of them follows.
    pub fn forget(&self, repository: &Path) {
        locked(&self.0.listed).remove(repository);
        let repo = locked(&self.0.repos).remove(repository);
        if let Some(repo) = &repo {
            send_gone(&repo.documents, &Mutex::default(), repository);
        }
        drop(repo);
    }

    /// Every scheduler finishes the reading it is in, lets its worker go
    /// and ends, starting nothing: a newer sluice's hand-over, a signal,
    /// or a state folder gone. It waits [`FINISH_FOR`] at most.
    pub async fn stop_all(&self) {
        let running = locked(&self.0.running).clone();
        let _ = running.stop(FINISH_FOR).await;
        locked(&self.0.repos).clear();
    }

    /// Start schedulers again after [`Tasks::stop_all`]: a hand-over whose
    /// successor did not start.
    pub fn resume(&self) {
        *locked(&self.0.running) = self.0.host.scope();
    }
}

/// A command's way to a repository's scheduler.
pub struct Handle {
    repo: Option<Repo>,
    tasks: Tasks,
}

impl Handle {
    fn send(&self, job: Job) -> Result<(), String> {
        self.repo
            .as_ref()
            .ok_or(())
            .and_then(|r| r.send(job))
            .map_err(|()| "the repository's task ended".to_string())
    }

    /// A pass now, once it ends, at its asker's time `at` where it names one.
    pub async fn pass(&self, at: Option<chrono::DateTime<chrono::Utc>>) -> Result<Report, String> {
        let (tx, rx) = oneshot::channel();
        self.send(Job::Pass(tx, at))?;
        rx.await
            .map_err(|_| "the repository's task ended before its pass".to_string())?
    }

    /// One round of `branch`, as `sluice step --json` prints it.
    pub async fn step(&self, branch: &str) -> Result<serde_json::Value, String> {
        let (tx, rx) = oneshot::channel();
        self.send(Job::Step(branch.to_string(), tx))?;
        rx.await
            .map_err(|_| "the repository's task ended before its round".to_string())?
    }

    /// A pass at once.
    pub fn wake(&self) {
        let _ = self.send(Job::Wake);
    }

    /// Follow the repository's passes while the follower lives, told only
    /// of passes begun after it came. A wait's or a watch's follow asks a
    /// pass at once, so its first report is the host process's pass of
    /// the repository as it stands when it began to follow, whatever its
    /// timeout, and a wait's opening has that pass ask the remote at once,
    /// whatever is in play; a watch's calls for no ask, and a watch of an
    /// unserved repository has it looked at alone
    /// (`a-read-of-sluice-changes-nothing`); `sluice run` follows the
    /// passes as they come.
    pub fn follow(&self, kind: FollowKind) -> Follower {
        self.following(kind, true)
    }

    /// Follow the repository as [`Handle::follow`] does; where not
    /// `reports`, no report is kept for the follower.
    pub fn following(&self, kind: FollowKind, reports: bool) -> Follower {
        let (tx, rx) = mpsc::unbounded_channel();
        let tx = reports.then_some(tx);
        let id = self.tasks.0.next.fetch_add(1, Ordering::SeqCst);
        let Some(repo) = &self.repo else {
            // The tasks stop: a follower whose task ended at once.
            return Follower {
                rx,
                followers: Arc::default(),
                id,
                jobs: None,
            };
        };
        locked(&repo.followers).push(Slot {
            id,
            kind,
            tx,
            armed: false,
        });
        let _ = repo.send(Job::Follow(kind));
        Follower {
            rx,
            followers: repo.followers.clone(),
            id,
            jobs: Some(repo.jobs.clone()),
        }
    }
}

/// A follower of a repository's passes, counted while it lives.
pub struct Follower {
    rx: mpsc::UnboundedReceiver<Report>,
    followers: Followers,
    id: u64,
    jobs: Option<mpsc::UnboundedSender<Job>>,
}

impl Follower {
    /// The next pass's report; `None` where the repository's task ended
    /// under it.
    pub async fn next(&mut self) -> Option<Report> {
        self.rx.recv().await
    }

    /// Its reports, and the follower that keeps the repository followed
    /// while it lives.
    pub fn reports(&mut self) -> mpsc::UnboundedReceiver<Report> {
        let (_, empty) = mpsc::unbounded_channel();
        std::mem::replace(&mut self.rx, empty)
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        locked(&self.followers).retain(|s| s.id != self.id);
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job::Unfollowed);
        }
    }
}

/// What a scheduler asks its worker.
enum Work {
    Pass {
        at: Option<chrono::DateTime<chrono::Utc>>,
        tick: Duration,
        reply: oneshot::Sender<Result<Report, String>>,
    },
    Step {
        branch: String,
        reply: oneshot::Sender<(Result<serde_json::Value, String>, bool)>,
    },
}

/// How a worker's thread ended.
#[derive(Debug, PartialEq, Eq)]
enum WorkerEnd {
    /// Its scheduler let it go.
    LetGo,
    /// Its repository is gone.
    Gone,
}

/// A scheduler's worker: the way to its task, and the task.
struct WorkerLink {
    work: mpsc::UnboundedSender<Work>,
    /// How its task ended: its end, or the panic of one of its core calls.
    join: JoinHandle<WorkerEnd>,
}

/// Work in flight.
enum Flight {
    /// A worker binds the repository: whether work is in play, or why it
    /// could not start.
    Bind(oneshot::Receiver<Result<bool, String>>, WorkerLink),
    /// A pass, its reply to each command that asked for it.
    Pass {
        rx: oneshot::Receiver<Result<Report, String>>,
        replies: Vec<oneshot::Sender<Result<Report, String>>>,
    },
    Step {
        rx: oneshot::Receiver<(Result<serde_json::Value, String>, bool)>,
        reply: oneshot::Sender<Result<serde_json::Value, String>>,
    },
    /// The worker is let go: its task's end.
    Unbind(JoinHandle<WorkerEnd>),
}

/// How work in flight ended.
enum Landed {
    Bound(Result<bool, String>, WorkerLink),
    Passed(
        Option<Result<Report, String>>,
        Vec<oneshot::Sender<Result<Report, String>>>,
    ),
    Stepped(
        Option<(Result<serde_json::Value, String>, bool)>,
        oneshot::Sender<Result<serde_json::Value, String>>,
    ),
    Looked(Looked),
    Unbound(Result<WorkerEnd, String>),
}

/// Wait for the work in `flight` to end, and take it out.
async fn land(flight: &mut Option<Flight>) -> Landed {
    let landed = match flight.as_mut().expect("work in flight") {
        Flight::Bind(rx, _) => {
            let bound = rx
                .await
                .unwrap_or_else(|_| Err("its worker ended as it started".to_string()));
            let Some(Flight::Bind(_, link)) = flight.take() else {
                unreachable!()
            };
            return Landed::Bound(bound, link);
        }
        Flight::Pass { rx, .. } => rx.await.ok(),
        Flight::Step { rx, .. } => {
            let stepped = rx.await.ok();
            let Some(Flight::Step { reply, .. }) = flight.take() else {
                unreachable!()
            };
            return Landed::Stepped(stepped, reply);
        }
        Flight::Unbind(join) => {
            let ended = join.await.map_err(|error| match error.try_into_panic() {
                Ok(panic) => panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default(),
                Err(error) => error.to_string(),
            });
            flight.take();
            return Landed::Unbound(ended);
        }
    };
    let Some(Flight::Pass { replies, .. }) = flight.take() else {
        unreachable!()
    };
    Landed::Passed(landed, replies)
}

/// A command that waits for the worker.
enum Command {
    Pass(
        oneshot::Sender<Result<Report, String>>,
        Option<chrono::DateTime<chrono::Utc>>,
    ),
    Step(String, oneshot::Sender<Result<serde_json::Value, String>>),
}

/// One repository's scheduler.
struct Scheduler {
    /// The repository's overview document.
    documents: Arc<watch::Sender<Option<serde_json::Value>>>,
    /// When the read of the newest document sent began: a read that began
    /// before it sends nothing, whenever it ends.
    sent: Arc<Mutex<Option<Moment>>>,
    /// When the scheduler last began a read of the document.
    documented: Option<Moment>,
    /// The mark of the repository's files as the last document was read
    /// ([`super::watch::print`]); `None` before the first, and where work
    /// was in play, whose next reading has the document read by itself.
    print: Arc<Mutex<Option<u64>>>,
    /// When something last told of a change that a document can show: a
    /// file event, a command's pass or step, a follower's opening, a wake
    /// or a binding. A command's change is in the marks, `told`.
    changed: Option<Moment>,
    /// Whether work was in play as the reading in flight began.
    began_in_play: bool,
    tasks: Tasks,
    repository: PathBuf,
    id: u64,
    jobs: mpsc::UnboundedReceiver<Job>,
    marks: Arc<watch::Sender<Marks>>,
    followers: Followers,
    token: CancellationToken,
    /// The repository's scope of the host process's tasks.
    scope: Resident,
    worker: Option<WorkerLink>,
    /// The worker's thread ended under a pass: it is let go, and bound
    /// again at its next tick.
    broken: bool,
    /// The repository is gone.
    ended: bool,
    /// The worker's lane: a binding, a pass, a step or a worker let go.
    flight: Option<Flight>,
    /// The look's lane: a look, and whether it asks the remote. A look runs
    /// beside work of the worker's lane that is no reading, a step among
    /// it, so a one-shot read during a long step is answered at once. A
    /// pass and a look never run at once: one reading is in flight.
    looking: Option<JoinHandle<Looked>>,
    /// The state read's lane: the read of the state that a change wrote,
    /// beside whatever the other two hold, which waits for neither and
    /// holds back neither, nor any timer.
    reading_state: Option<JoinHandle<Result<(), String>>>,
    commands: VecDeque<Command>,
    wants_worker: bool,
    reading_due: bool,
    /// A read or a follower asked for a reading, which is a look: it runs
    /// no round, so it asks no remote and pushes nothing
    /// (`a-read-of-sluice-changes-nothing@0da3064ddbf7`). Any reading that
    /// begins answers it.
    look_due: bool,
    in_play: bool,
    /// The last reading found a landing the forge refused held, whose
    /// rounds come at the minute's backstop, which binds the worker for
    /// them, and keep the host process
    /// (`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
    held: bool,
    last_pass: Option<Instant>,
    stopping: bool,
}

impl Scheduler {
    async fn run(mut self) {
        let wakes = self.tasks.0.wakes.clone();
        loop {
            self.retire();
            if self.flight.is_none() {
                self.start_next();
            }
            self.look_beside();
            self.read_state();
            self.publish();
            let idle = self.flight.is_none() && self.looking.is_none();
            if idle
                && self.reading_state.is_none()
                && (self.stopping || self.ended || self.leaves())
            {
                break;
            }
            let ready = idle && !self.stopping && !self.ended;
            let tick = self.tick_at().filter(|_| ready);
            let backstop = self.backstop_at().filter(|_| ready);
            let far = Instant::now() + Duration::from_secs(86_400);
            tokio::select! {
                biased;
                landed = land(&mut self.flight), if self.flight.is_some() => {
                    wakes.landed.fetch_add(1, Ordering::SeqCst);
                    self.landed(landed);
                }
                looked = async {
                    match self.looking.as_mut() {
                        Some(join) => join.await,
                        None => std::future::pending().await,
                    }
                }, if self.looking.is_some() => {
                    wakes.landed.fetch_add(1, Ordering::SeqCst);
                    self.looking.take().expect("a look");
                    let looked = looked.unwrap_or(Looked {
                        in_play: true,
                        refused: None,
                        ..Looked::default()
                    });
                    self.landed(Landed::Looked(looked));
                }
                read = async {
                    match self.reading_state.as_mut() {
                        Some(join) => join.await,
                        None => std::future::pending().await,
                    }
                }, if self.reading_state.is_some() => {
                    wakes.landed.fetch_add(1, Ordering::SeqCst);
                    self.reading_state = None;
                    self.state_ended(read.unwrap_or_else(|e| Err(format!("it ended: {e}"))));
                }
                () = self.token.cancelled(), if !self.stopping => {
                    self.stopping = true;
                }
                job = self.jobs.recv(), if !self.stopping => {
                    wakes.jobs.fetch_add(1, Ordering::SeqCst);
                    match job {
                        Some(job) => self.take(job),
                        None => self.stopping = true,
                    }
                }
                () = tokio::time::sleep_until(tick.unwrap_or(far)), if tick.is_some() => {
                    wakes.timers.fetch_add(1, Ordering::SeqCst);
                    self.reading_due = true;
                }
                () = tokio::time::sleep_until(backstop.unwrap_or(far)), if backstop.is_some() => {
                    wakes.timers.fetch_add(1, Ordering::SeqCst);
                    self.reading_due = true;
                    // A held landing's round comes at the backstop: it binds
                    // the worker, whose pass rounds the branch, since no
                    // look pushes it
                    // (`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
                    if self.held && self.worker.is_none() && !self.refused() && !self.unserved() {
                        self.wants_worker = true;
                    }
                }
            }
        }
        for command in self.commands.drain(..) {
            let ended = "the repository's task ended".to_string();
            match command {
                Command::Pass(reply, _) => drop(reply.send(Err(ended))),
                Command::Step(_, reply) => drop(reply.send(Err(ended))),
            }
        }
        // A repository gone, whatever ended its scheduler: its followers
        // get the document that says so.
        if crate::profiles::repository_gone(&self.repository) {
            self.gone();
        }
        locked(&self.followers).clear();
        self.marks.send_modify(|m| {
            m.busy = false;
            m.held = false;
            m.looking = false;
        });
        {
            let mut repos = locked(&self.tasks.0.repos);
            if repos.get(&self.repository).is_some_and(|r| r.id == self.id) {
                repos.remove(&self.repository);
            }
        }
        self.tasks.0.activity.send_modify(|n| *n += 1);
    }

    fn asked_only(&self) -> bool {
        self.tasks.asked_only()
    }

    fn refused(&self) -> bool {
        locked(&self.tasks.0.refused).contains_key(&self.repository)
    }

    /// Whether a worker holds the repository, or binds it now: the host
    /// process's look and a file event read neither, as the worker reads
    /// it (`an_event_during_a_binding_starts_no_reading_where_passes_are_asked`).
    fn holds_or_binds(&self) -> bool {
        self.worker.is_some() || matches!(self.flight, Some(Flight::Bind(..)))
    }

    /// Whether a watch made the repository's task and no change noted it.
    fn unserved(&self) -> bool {
        self.marks.borrow().unserved
    }

    /// Whether nothing is to read the repository any more: the host serves
    /// it no longer, what was in play there ended, and nothing follows it.
    fn let_go(&self) -> bool {
        self.unserved() && !self.followed() && self.tasks.left(&self.repository)
    }

    /// Where the host serves the repository no longer and nothing is in
    /// play or due there, mark it unserved: a follower's readings of it are
    /// looks from now, and no worker binds it for new work.
    fn retire(&mut self) {
        let over = self.flight.is_none()
            && self.looking.is_none()
            && self.reading_state.is_none()
            && !self.marks.borrow().state_due()
            && self.jobs.is_empty()
            && self.commands.is_empty()
            && !self.wants_worker
            && !self.reading_due
            && !self.in_play
            && !self.held;
        if !over {
            return;
        }
        let left = locked(&self.tasks.0.left);
        if left.contains(&self.repository) {
            self.marks
                .send_if_modified(|m| !std::mem::replace(&mut m.unserved, true));
        }
    }

    /// Whether the scheduler ends as its repository is let go, taken out of
    /// the tasks where it does. It ends only where nothing else holds a way
    /// to it, a handle or a read among them, so no ask is lost; one that
    /// holds a way now is asked about again at the next scan.
    fn leaves(&self) -> bool {
        let mut repos = locked(&self.tasks.0.repos);
        let ends = self.let_go()
            && self.commands.is_empty()
            && self.jobs.is_empty()
            && self.jobs.sender_strong_count() == 1
            && self.documents.receiver_count() == 0
            && repos.get(&self.repository).is_some_and(|r| r.id == self.id);
        if ends {
            repos.remove(&self.repository);
        }
        ends
    }

    fn watched(&self) -> bool {
        locked(&self.followers)
            .iter()
            .any(|s| s.kind == FollowKind::Watch)
    }

    fn followed(&self) -> bool {
        !locked(&self.followers).is_empty()
    }

    /// When the next pass falls due while work is in play: at once where
    /// none has passed, else a tick after the last; for an unserved
    /// repository, the next look, a tick after the last reading's end.
    fn tick_at(&self) -> Option<Instant> {
        if self.asked_only()
            || !self.in_play
            || (self.worker.is_none() && self.refused())
            || self.let_go()
        {
            return None;
        }
        let every = tick(self.watched());
        // An unserved repository takes no pass: its tick runs from its last
        // look's end.
        let last = match self.unserved() {
            true => self.marks.borrow().ended.map(|e| e.at),
            false => self.last_pass,
        };
        Some(last.map_or_else(Instant::now, |at| at + every))
    }

    /// The minute's backstop, where nothing is in play: a reading a minute
    /// after the last, for a change no event told of; at once where none
    /// has begun yet.
    fn backstop_at(&self) -> Option<Instant> {
        if self.in_play
            || (self.worker.is_none() && self.refused())
            || (self.worker.is_some() && self.asked_only())
            || self.let_go()
        {
            return None;
        }
        let from = self.marks.borrow().backstop_from();
        Some(from.map_or_else(Instant::now, |at| at.at + self.tasks.0.idle_read))
    }

    /// Show what the scheduler holds and does in its marks, and move the
    /// tasks' activity where whether it is busy changed.
    fn publish(&mut self) {
        let busy = self.worker.is_some()
            || self.flight.is_some()
            || self.looking.is_some()
            || self.reading_state.is_some()
            || self.held
            || !self.jobs.is_empty();
        let held = self.worker.is_some()
            && !matches!(
                self.flight,
                Some(Flight::Unbind(_)) | Some(Flight::Bind(..))
            );
        let looking = self.looking.is_some();
        let mut moved = false;
        self.marks.send_if_modified(|m| {
            let changed = m.busy != busy || m.held != held || m.looking != looking;
            moved = m.busy != busy;
            m.busy = busy;
            m.held = held;
            m.looking = looking;
            changed
        });
        if moved {
            self.tasks.0.activity.send_modify(|n| *n += 1);
        }
    }

    /// Take a job from the inbox.
    fn take(&mut self, job: Job) {
        let started = |s: &Self| {
            locked(&s.tasks.0.refused).remove(&s.repository);
        };
        // A job that can come of a change, or make one, has the document
        // read after the next reading.
        if matches!(
            job,
            Job::Pass(..) | Job::Step(..) | Job::Wake | Job::Event | Job::Follow(_)
        ) {
            self.changed = Some(Moment::now());
        }
        match job {
            Job::Pass(reply, at) => {
                started(self);
                self.commands.push_back(Command::Pass(reply, at));
            }
            Job::Step(branch, reply) => {
                started(self);
                self.commands.push_back(Command::Step(branch, reply));
            }
            Job::Hold => {
                started(self);
                // A handle of an unserved repository, a watch's, binds no
                // worker; a change notes the repository before it asks.
                if !self.unserved() {
                    self.wants_worker = true;
                }
            }
            Job::Wake => {
                started(self);
                self.wants_worker = true;
                if !self.asked_only() {
                    self.reading_due = true;
                }
            }
            // The marks say the change's state read is due.
            Job::Told => {}
            Job::Read(reply) => {
                // A reading in flight that began after a command last told
                // of a change answers the read as it ends.
                let m = self.marks.borrow().clone();
                let in_flight =
                    self.looking.is_some() || matches!(self.flight, Some(Flight::Pass { .. }));
                let answers =
                    in_flight && m.told.is_none_or(|t| m.began.is_some_and(|b| b.n > t.n));
                // Its reading is a look; where passes are taken only when
                // asked, it is the reading it was.
                if !answers {
                    match self.asked_only() {
                        true => self.reading_due = true,
                        false => self.look_due = true,
                    }
                }
                let _ = reply.send(true);
            }
            Job::Event => {
                // While work is in play the worker passes at its tick, and
                // where passes are taken only when asked, a worker's
                // repository is read only at an ask. A worker that binds
                // holds it so too: its binding reads it where work is in play.
                let held = self.holds_or_binds() && (self.in_play || self.asked_only());
                if !held && !(self.worker.is_none() && self.refused()) && !self.let_go() {
                    self.reading_due = true;
                }
            }
            Job::Look => {
                let due = self.asked_only()
                    || self
                        .marks
                        .borrow()
                        .looks(Stamp::now(), self.tasks.0.idle_read);
                if !self.holds_or_binds() && !self.refused() && due {
                    self.reading_due = true;
                }
            }
            Job::Follow(kind) => {
                // A watch of an unserved repository binds no worker: its
                // readings are looks.
                if !(kind == FollowKind::Watch && self.unserved()) {
                    self.wants_worker = true;
                }
                // Its opening's reading is a look.
                if !self.asked_only() && matches!(kind, FollowKind::Wait | FollowKind::Watch) {
                    self.look_due = true;
                }
            }
            Job::Unfollowed => {
                // A repository held again is read afresh: no document of
                // this holding is sent to the next follower.
                if !self.followed() {
                    self.documents.send_replace(None);
                }
            }
            // The loop looks at whether it is done as it comes round.
            Job::Left => {}
        }
    }

    /// Whether the reading that ended now, having found work in play where
    /// `in_play`, can show the followers what their document does not:
    /// none was read for this holding yet, work was in play as the reading
    /// began or as it ended, or something told of a change since the last
    /// document's read began. A reading a timer alone started with nothing
    /// in play shows something new only where a file event was lost, which
    /// the repository's files tell ([`Scheduler::document`]).
    fn shows_change(&self, in_play: bool) -> bool {
        let told = self.marks.borrow().told.map(|t| t.n);
        let since =
            |at: Option<Moment>| at.is_some_and(|at| self.documented.is_none_or(|d| at > d));
        self.documents.borrow().is_none()
            || in_play
            || self.began_in_play
            || since(self.changed)
            || since(told)
    }

    /// Read the repository's document after a reading that ended now, once
    /// for all of its followers, where a follower holds the repository, a
    /// receiver takes its documents and the reading can show a change
    /// ([`Scheduler::shows_change`]), and send it where it changed in a
    /// part other than its time. It names its tick.
    ///
    /// Where nothing told of a change, the document is read all the same
    /// once the repository's files are not as they were at its last read: so
    /// the minute's backstop makes up for a file event that was lost, from
    /// the host's own files alone
    /// (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`).
    fn document(&mut self, in_play: bool) {
        if !self.followed() || self.documents.receiver_count() == 0 {
            return;
        }
        let Some(read) = self.tasks.0.document.get().cloned() else {
            return;
        };
        let documents = self.documents.clone();
        let sent = self.sent.clone();
        let repository = self.repository.clone();
        let every = tick(self.watched());
        let shows = self.shows_change(in_play);
        let after = Moment::now();
        if shows {
            self.documented = Some(after);
        }
        let (scope, print) = (self.scope.clone(), self.print.clone());
        let documented = async move {
            let mut after = after;
            if in_play {
                *locked(&print) = None;
            } else {
                let files = repository.clone();
                let now = scope
                    .core_caught(move |_| super::watch::print(&files))
                    .await
                    .ok();
                let last = std::mem::replace(&mut *locked(&print), now);
                if now.is_none() || last != now {
                    // Read after the files were, so it holds what they say.
                    after = Moment::now();
                } else if !shows {
                    return None;
                }
            }
            let doc = read(repository, after).await;
            if doc.is_none() {
                // The next reading reads it again.
                *locked(&print) = None;
            }
            doc
        };
        // A stop ends the read: no follower reads its document after it.
        self.scope.spawn(move |token| async move {
            let doc = tokio::select! {
                doc = documented => doc,
                () = token.cancelled() => None,
            };
            let Some((began, doc)) = doc else {
                return;
            };
            let doc = crate::overview::ticked(doc, every);
            send_document(&documents, &sent, Some(began), doc);
        });
    }

    /// The repository is gone: its followers get the document that says
    /// so, in the words its last read failed with where it failed, and it
    /// is held no longer.
    fn gone(&self) {
        send_gone(&self.documents, &self.sent, &self.repository);
    }

    /// Start the next work, where none is in flight.
    fn start_next(&mut self) {
        if self.stopping || self.ended || self.broken {
            if let Some(link) = self.worker.take() {
                drop(link.work);
                self.flight = Some(Flight::Unbind(link.join));
            }
            self.broken = false;
            return;
        }
        if let Some(command) = self.commands.pop_front() {
            // A pass is a reading: it waits for the look in flight.
            if matches!(command, Command::Pass(..)) && self.looking.is_some() {
                self.commands.push_front(command);
                return;
            }
            if self.worker.is_none() {
                self.commands.push_front(command);
                self.bind();
                return;
            }
            match command {
                Command::Pass(reply, at) => self.pass(at, vec![reply]),
                Command::Step(branch, reply) => {
                    let (tx, rx) = oneshot::channel();
                    let sent = self
                        .worker
                        .as_ref()
                        .map(|w| w.work.send(Work::Step { branch, reply: tx }));
                    if !matches!(sent, Some(Ok(()))) {
                        self.broken = true;
                    }
                    self.flight = Some(Flight::Step { rx, reply });
                }
            }
            return;
        }
        if self.wants_worker && self.worker.is_none() {
            self.bind();
            return;
        }
        self.wants_worker = false;
        if self.reading_due {
            let asked_only = self.asked_only();
            if self.worker.is_some() && !asked_only {
                if self.looking.is_some() {
                    return;
                }
                self.pass(None, Vec::new());
            } else if self.worker.is_none()
                && self.in_play
                && !asked_only
                && !self.refused()
                && !self.unserved()
            {
                self.bind();
            } else if self.looking.is_none() {
                self.reading_due = false;
                self.look();
            }
            return;
        }
        if self.worker.is_some() && !self.in_play && (!self.followed() || self.unserved()) {
            let link = self.worker.take().expect("a worker");
            drop(link.work);
            self.flight = Some(Flight::Unbind(link.join));
        }
    }

    /// A worker binds the repository, as a task of the repository's
    /// scope whose core calls run on the host's pool for blocking work
    /// through [`Resident::core`]: a panic of a call reaches the worker's
    /// task, and its scheduler hears it as the task's end.
    fn bind(&mut self) {
        let (work, inbox) = mpsc::unbounded_channel();
        let (tx, rx) = oneshot::channel();
        let bind = self.tasks.0.bind.clone();
        let repository = self.repository.clone();
        let asked_only = self.asked_only();
        let changing = self.tasks.changing(&self.repository);
        let scope = self.scope.clone();
        let join = self
            .scope
            .spawn(move |_| worker(scope, bind, repository, asked_only, inbox, tx, changing));
        self.flight = Some(Flight::Bind(rx, WorkerLink { work, join }));
    }

    /// Its reading begins now, marked so, with whether work is in play as
    /// it begins.
    fn begin_reading(&mut self) {
        self.look_due = false;
        self.began_in_play = self.in_play || self.held;
        self.marks.send_modify(|m| m.began = Some(Stamp::now()));
    }

    /// Its reading ends now, having found work in play where `in_play`,
    /// a look having made it where `looked`, with the remote's refusal of
    /// the last ask that stands, `refused`, and the branches it leaves read
    /// as last fetched, `stale`.
    fn end_reading(
        &self,
        refused: Option<String>,
        stale: BTreeMap<String, sluice_seams::ReadRefused>,
        in_play: bool,
        looked: bool,
    ) {
        self.marks.send_modify(|m| {
            m.ended = Some(Stamp::now());
            m.ended_began = m.began;
            m.ended_at = Some(now_said());
            m.refused = refused;
            m.stale = stale;
            m.in_play = in_play;
            m.looked = looked;
        });
    }

    /// A pass by the worker, its followers armed. A pass that begins is
    /// the reading due, whoever asked it: a command's pass after a binding
    /// is the binding's reading, and only a trigger that comes while it is
    /// in flight makes one more due (`one-read-in-flight`).
    fn pass(
        &mut self,
        at: Option<chrono::DateTime<chrono::Utc>>,
        replies: Vec<oneshot::Sender<Result<Report, String>>>,
    ) {
        for s in locked(&self.followers).iter_mut() {
            s.armed = true;
        }
        self.reading_due = false;
        self.begin_reading();
        let (tx, rx) = oneshot::channel();
        let sent = self.worker.as_ref().map(|w| {
            w.work.send(Work::Pass {
                at,
                tick: tick(self.watched()),
                reply: tx,
            })
        });
        if !matches!(sent, Some(Ok(()))) {
            self.broken = true;
        }
        self.flight = Some(Flight::Pass { rx, replies });
    }

    /// A reading due during a step is a look made beside the step, so a
    /// read during a long step is answered once the look ends; where
    /// passes are taken only when asked, so is one due during any work of
    /// the worker's lane that is no reading. A read's or a follower's
    /// reading is a look, made where no pass or binding is in flight,
    /// whether or not a worker holds the repository.
    fn look_beside(&mut self) {
        if self.looking.is_some() || self.stopping || self.ended {
            return;
        }
        let beside = match &self.flight {
            Some(Flight::Step { .. }) => true,
            Some(Flight::Pass { .. }) | None => false,
            Some(_) => self.asked_only(),
        };
        if self.reading_due && beside {
            self.reading_due = false;
            self.look();
            return;
        }
        // A read's or a follower's look, in the look's lane, where no pass
        // or binding is in flight.
        if self.look_due && matches!(self.flight, None | Some(Flight::Step { .. })) {
            self.look();
        }
    }

    /// A look, a core call on the host's pool for blocking work, as a
    /// task of the repository's scope.
    fn look(&mut self) {
        self.begin_reading();
        let look = self.tasks.0.look.clone();
        let repository = self.repository.clone();
        let scope = self.scope.clone();
        let join = self
            .scope
            .spawn(move |_| async move { scope.core(move |_| look(&repository)).await });
        self.looking = Some(join);
    }

    /// Begin the state read of the changes a command told of since the last
    /// one began, a core call on the host's pool for blocking work, as a
    /// task of the repository's scope: at once, whatever the other lanes
    /// hold, with one in flight, so the changes told of during one make one
    /// more after it (`one-read-in-flight@46e5af6765be`).
    fn read_state(&mut self) {
        if self.reading_state.is_some()
            || self.stopping
            || self.ended
            || !self.marks.borrow().state_due()
        {
            return;
        }
        self.marks
            .send_modify(|m| m.state_began = Some(Stamp::now()));
        let state = self.tasks.0.state.clone();
        let repository = self.repository.clone();
        let scope = self.scope.clone();
        self.reading_state = Some(
            self.scope
                .spawn(move |_| async move { scope.core(move |_| state(&repository)).await }),
        );
    }

    /// The state read in flight ended as `read` says. One that failed is
    /// logged, and ends the wait of each read it would have answered; the
    /// next change, look or pass covers the change.
    fn state_ended(&self, read: Result<(), String>) {
        if let Err(words) = &read {
            log_again(&format!(
                "sluice host: {}: reading its state after a change failed: {words}",
                self.repository.display()
            ));
        }
        self.marks.send_modify(|m| {
            let Some(began) = m.state_began else {
                return;
            };
            match read {
                Ok(()) => {
                    m.state = Some(StateMark {
                        began,
                        ended: Stamp::now(),
                        ended_at: now_said(),
                    })
                }
                Err(_) => m.state_failed = Some(began),
            }
        });
    }

    /// Take in work that ended.
    fn landed(&mut self, landed: Landed) {
        match landed {
            Landed::Bound(Ok(in_play), link) => {
                self.worker = Some(link);
                locked(&self.tasks.0.refused).remove(&self.repository);
                locked(&self.tasks.0.said).remove(&self.repository);
                self.changed = Some(Moment::now());
                if self.asked_only() {
                    self.in_play = in_play;
                } else {
                    self.in_play = true;
                    self.reading_due = true;
                }
            }
            Landed::Bound(Err(_), _)
                if self.followed() && crate::profiles::repository_gone(&self.repository) =>
            {
                // The repository is gone: held no longer.
                self.wants_worker = false;
                self.ended = true;
                self.gone();
            }
            Landed::Bound(Err(words), _) => {
                self.wants_worker = false;
                {
                    let mut said = locked(&self.tasks.0.said);
                    if said.get(&self.repository) != Some(&words) {
                        log(&words);
                        said.insert(self.repository.clone(), words.clone());
                    }
                }
                locked(&self.tasks.0.refused).insert(self.repository.clone(), words);
                for command in self.commands.drain(..) {
                    let ended = "the repository's task ended".to_string();
                    match command {
                        Command::Pass(reply, _) => drop(reply.send(Err(ended))),
                        Command::Step(_, reply) => drop(reply.send(Err(ended))),
                    }
                }
            }
            Landed::Passed(report, replies) => {
                let report = match report {
                    Some(r) => r,
                    None => {
                        self.broken = true;
                        Err("the repository's task ended before its pass".to_string())
                    }
                };
                let mut report = report;
                self.in_play = report.as_ref().map_or(true, |r| r.in_play && !r.no_sluice);
                self.held = report.as_ref().is_ok_and(|r| r.held);
                // The report, numbered, goes to the followers before the
                // reading's end is marked, so a step that waits for the
                // reading's end finds the report sent.
                let mut sent = None;
                if let Ok(r) = report.as_mut() {
                    let n = self.marks.borrow().passes + 1;
                    r.pass = n;
                    locked(&self.followers).retain(|s| {
                        !s.armed || s.tx.as_ref().is_none_or(|tx| tx.send(r.clone()).is_ok())
                    });
                    sent = Some(n);
                }
                if let Some(n) = sent {
                    self.marks.send_modify(|m| m.passes = n);
                }
                self.end_reading(
                    report.as_ref().ok().and_then(|r| r.refused.clone()),
                    report.as_ref().map(|r| r.stale.clone()).unwrap_or_default(),
                    self.in_play,
                    false,
                );
                self.last_pass = Some(Instant::now());
                for reply in replies {
                    let _ = reply.send(report.clone());
                }
                self.document(self.in_play || self.held);
            }
            Landed::Stepped(stepped, reply) => match stepped {
                Some((answer, in_play)) => {
                    self.in_play = in_play;
                    let _ = reply.send(answer);
                }
                None => {
                    self.broken = true;
                    let _ = reply.send(Err(
                        "the repository's task ended before its round".to_string()
                    ));
                }
            },
            Landed::Looked(looked) if looked.gone => {
                // A look that found the repository gone: held no longer,
                // whatever reading went before it.
                self.wants_worker = false;
                self.ended = true;
                self.gone();
            }
            Landed::Looked(looked) => {
                self.end_reading(
                    looked.refused.clone(),
                    looked.stale.clone(),
                    looked.in_play,
                    true,
                );
                self.document(looked.in_play || looked.held);
                self.in_play = looked.in_play;
                self.held = looked.held;
                // An unserved repository's work binds no worker: it is
                // looked at again at its tick.
                if looked.in_play && !self.refused() && !self.stopping && !self.unserved() {
                    self.wants_worker = true;
                }
            }
            Landed::Unbound(ended) => match ended {
                Ok(WorkerEnd::LetGo) => {}
                Ok(WorkerEnd::Gone) => {
                    self.ended = true;
                    self.gone();
                }
                Err(words) => {
                    log_again(&format!(
                        "sluice host: {}: its task panicked, and starts again at its next tick: {words}",
                        self.repository.display()
                    ));
                    // Its next tick binds a worker again.
                    self.in_play = true;
                    self.last_pass = Some(Instant::now());
                }
            },
        }
    }
}

/// Send `doc` to a repository's followers, where any follows and it
/// changed in a part other than its time. A document whose
/// read `began` before the read of the newest document `sent` is older
/// than it, and is not sent: the reads of one repository's documents end
/// in any order, and its followers get them in the order of the state
/// each read. A document with no read, the one that says the repository
/// is gone, is always the newest.
/// Send `repository`'s followers on `documents` the document that says it
/// is gone: the error its last read sent, where one did, else words of its
/// own, marked `gone`.
fn send_gone(
    documents: &watch::Sender<Option<serde_json::Value>>,
    sent: &Mutex<Option<Moment>>,
    repository: &Path,
) {
    let failed = documents
        .borrow()
        .clone()
        .filter(|d| d.get("error").is_some());
    let mut doc = failed.unwrap_or_else(|| {
        let words = format!("the repository at {} is gone", repository.display());
        crate::told::document(crate::told::Kind::Internal, &words, &[])
    });
    doc["gone"] = true.into();
    send_document(documents, sent, None, doc);
}

fn send_document(
    documents: &watch::Sender<Option<serde_json::Value>>,
    sent: &Mutex<Option<Moment>>,
    began: Option<Moment>,
    doc: serde_json::Value,
) {
    if documents.receiver_count() == 0 {
        return;
    }
    let mut sent = locked(sent);
    if let Some(began) = began {
        if sent.is_some_and(|s| began < s) {
            return;
        }
        *sent = Some(began);
    }
    let now = crate::overview::untimed(&doc);
    documents.send_if_modified(|d| {
        // A repository gone stays gone: a read in flight as it went sends
        // nothing after it.
        if d.as_ref().is_some_and(|d| d["gone"] == true) {
            return false;
        }
        let changed = d.as_ref().map(crate::overview::untimed).as_ref() != Some(&now);
        if changed {
            *d = Some(doc);
        }
        changed
    });
}

/// A worker's task: its binding of `repository`, then each work its
/// scheduler asks, until the scheduler lets it go or the repository is
/// gone. Each is a core call on the host's pool for blocking work, given
/// the bound repository and giving it back, so the core never runs on the
/// runtime's own threads, and the binding is let go there too.
async fn worker(
    scope: Resident,
    bind: Bind,
    repository: PathBuf,
    asked_only: bool,
    mut inbox: mpsc::UnboundedReceiver<Work>,
    bound: oneshot::Sender<Result<bool, String>>,
    changing: Changing,
) -> WorkerEnd {
    let binding = scope
        .core(move |_| {
            let mut held = bind(&repository)?;
            let in_play = asked_only && held.in_play();
            Ok::<_, String>((held, in_play))
        })
        .await;
    let mut held = match binding {
        Ok((held, in_play)) => {
            let _ = bound.send(Ok(in_play));
            held
        }
        Err(words) => {
            let _ = bound.send(Err(words));
            return WorkerEnd::LetGo;
        }
    };
    // The binding's sign of life, on its own clock for as long as the
    // worker holds the binding, whatever a pass takes, so no claim of this
    // host lapses while it lives
    // (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`).
    let beside = held.beside();
    let keeping = CancellationToken::new();
    // A worker that panics ends its keeper too.
    let _keeping = keeping.clone().drop_guard();
    let keeper = beside.clone().map(|alive| {
        let (tasks, stop) = (scope.clone(), keeping.clone());
        scope.spawn(move |_| keep_alive(tasks, alive, stop))
    });
    let mut releasing: Option<JoinHandle<()>> = None;
    let end = loop {
        let Some(work) = inbox.recv().await else {
            break WorkerEnd::LetGo;
        };
        // Each pass begins a release of the places whose working copy is
        // gone apart from it, where none is under way, which the pass waits
        // for in no way
        // (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
        if let (Work::Pass { .. }, Some(apart)) = (&work, &beside) {
            if apart.begin_release() {
                let (tasks, apart) = (scope.clone(), apart.clone());
                releasing = Some(scope.spawn(move |_| async move {
                    if let Err(p) = tasks.core_caught(move |_| apart.release()).await {
                        log_again(&format!("sluice host: a release panicked: {p}"));
                    }
                }));
            }
        }
        let changing = changing.clone();
        let (back, gone) = scope
            .core(move |_| {
                if held.gone() {
                    return (held, true);
                }
                let _sharing = changing.read().unwrap_or_else(|e| e.into_inner());
                match work {
                    Work::Pass { at, tick, reply } => {
                        let _ = reply.send(held.pass(at, tick));
                    }
                    Work::Step { branch, reply } => {
                        let _ = reply.send(held.step(&branch));
                    }
                }
                (held, false)
            })
            .await;
        held = back;
        if gone {
            break WorkerEnd::Gone;
        }
    };
    // The binding is let go once nothing beside it runs.
    keeping.cancel();
    drop(beside);
    for task in keeper.into_iter().chain(releasing) {
        let _ = task.await;
    }
    scope.core(move |_| drop(held)).await;
    end
}

/// Show this host's sign of life through `alive` at each of its own
/// intervals, half the bound apart from one start to the next, on tokio's
/// clock, until `stop`, so no claim of this host lapses while it lives
/// (`a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`). A show
/// that panics is logged, and the next comes at its time.
async fn keep_alive(tasks: Resident, alive: Arc<dyn Beside>, stop: CancellationToken) {
    let mut next = Instant::now() + alive.alive_every();
    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            () = tokio::time::sleep_until(next) => {}
        }
        next = Instant::now() + alive.alive_every();
        let shows = alive.clone();
        if let Err(p) = tasks.core_caught(move |_| shows.show_alive()).await {
            log_again(&format!(
                "sluice host: showing this host alive panicked: {p}"
            ));
        }
    }
    // The binding it holds is let go on the pool for blocking work.
    let _ = tasks.core_caught(move |_| drop(alive)).await;
}

/// The host's settings as the host process holds them, and how many
/// changes of them it took up: each repository's worker binds afresh at
/// the start of its next pass once the count moves, so no pass runs under
/// two settings (`host-settings-apply-from-the-next-round`).
pub struct Settings {
    taken: AtomicU64,
    instance: Mutex<Instance>,
    /// The count of changes taken up, told to each timer that reads the
    /// settings at its interval's start, so it starts its next interval
    /// from a change ([`super::refresh`], [`super::conflicts`]).
    told: tokio::sync::watch::Sender<u64>,
}

impl Settings {
    pub fn new(instance: Instance) -> Arc<Settings> {
        Arc::new(Settings {
            taken: AtomicU64::new(0),
            instance: Mutex::new(instance),
            told: tokio::sync::watch::Sender::new(0),
        })
    }

    /// Told of each change taken up from now on.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.told.subscribe()
    }

    /// How many changes were taken up, and the settings held now.
    pub fn current(&self) -> (u64, Instance) {
        let instance = locked(&self.instance);
        (self.taken.load(Ordering::SeqCst), instance.clone())
    }

    /// The settings held now.
    pub fn instance(&self) -> Instance {
        locked(&self.instance).clone()
    }

    /// Hold `instance`, a change taken up, which every worker binds at the
    /// start of its next pass.
    pub fn take_up(&self, instance: Instance) {
        let mut held = locked(&self.instance);
        *held = instance;
        let taken = self.taken.fetch_add(1, Ordering::SeqCst) + 1;
        drop(held);
        self.told.send_replace(taken);
    }
}

/// How a repository's worker binds it in the host process: its own
/// binding, of the host's settings as `settings` holds them, its
/// identity's tokens held in the host process's `tokens`, holding its
/// parts of `room`, passing at each ask of its scheduler.
pub fn repository_bind(
    room: Shared,
    asked_only: bool,
    named: Named,
    settings: Arc<Settings>,
    tokens: Tokens,
    stores: Arc<Stores>,
    programs: crate::programs::Programs,
    asks: Option<Arc<super::asks::Asks>>,
    claims: Option<super::claims::Claims>,
) -> Bind {
    Arc::new(move |common: &Path| -> Result<Box<dyn Worker>, String> {
        RepositoryWorker::open(
            common,
            room.clone(),
            asked_only,
            named.clone(),
            settings.clone(),
            tokens.clone(),
            stores.clone(),
            programs.clone(),
            asks.clone(),
            claims.clone(),
        )
        .map(|w| Box::new(w) as Box<dyn Worker>)
    })
}

/// The folder a repository is bound from: its main worktree where its
/// common git directory is one's `.git`, else the git directory itself.
pub fn open_dir(common: &Path) -> PathBuf {
    match common.parent() {
        Some(top) if common.file_name() == Some(".git".as_ref()) && top.join(".git") == common => {
            top.to_path_buf()
        }
        _ => common.to_path_buf(),
    }
}

/// How long a worker waits between its passes while work is in play.
fn tick(watched: bool) -> Duration {
    Duration::from_secs(if watched { 1 } else { 3 })
}

/// A repository's worker in the host process.
struct RepositoryWorker {
    common: PathBuf,
    room: Shared,
    named: Named,
    tokens: Tokens,
    stores: Arc<Stores>,
    /// The host's child call and name, which its bindings run each program
    /// through.
    programs: crate::programs::Programs,
    /// The cloud's asks of the host's previews, read from each served
    /// drive's store; none in a host that serves none.
    asks: Option<Arc<super::asks::Asks>>,
    /// The host's claims of worktrees, whose worktree's removal its release
    /// drops; none in a test's binding.
    claims: Option<super::claims::Claims>,
    settings: Arc<Settings>,
    /// The changes of the settings taken up when this binding was made.
    taken: u64,
    asked_only: bool,
    bound: Arc<Bound>,
    /// What the worker does beside its passes, sharing its binding.
    apart: Arc<Apart>,
    /// Each policy read, by revision, kept across the worker's passes, and
    /// read once more under a binding made afresh.
    policies: sluice_core::Policies,
    /// In a test's host process, a pass's time moves on by its tick as a
    /// waiting command's does.
    skipped: Skipped,
    clock: TokioClock,
    task: Task,
}

impl RepositoryWorker {
    fn open(
        common: &Path,
        room: Shared,
        asked_only: bool,
        named: Named,
        settings: Arc<Settings>,
        tokens: Tokens,
        stores: Arc<Stores>,
        programs: crate::programs::Programs,
        asks: Option<Arc<super::asks::Asks>>,
        claims: Option<super::claims::Claims>,
    ) -> Result<RepositoryWorker, String> {
        let (taken, instance) = settings.current();
        let bound =
            bind(common, &room, &named, &tokens, &stores, instance, &programs).map_err(|e| {
                format!(
                    "sluice host: {}: could not be opened: {e:#}",
                    common.display()
                )
            })?;
        let bound = Arc::new(bound);
        let worker = RepositoryWorker {
            apart: Arc::new(Apart::new(common, bound.clone(), claims.clone())),
            common: common.to_path_buf(),
            room,
            named,
            tokens,
            stores,
            programs,
            asks,
            claims,
            settings,
            taken,
            asked_only,
            task: Task {
                kept: Kept::default(),
                repository: common.to_string_lossy().into_owned(),
                in_play: true,
            },
            bound,
            policies: sluice_core::Policies::default(),
            skipped: Skipped::new(tick(false)),
            clock: TokioClock::new(),
        };
        // A host whose config names a system it is not claims no run here
        // (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
        if let Err(e) =
            sluice_of(&worker.bound, &worker.policies, &worker.clock).check_host_systems()
        {
            return Err(format!(
                "sluice host: {}: {e:#}; this host claims no run of it",
                common.display()
            ));
        }
        Ok(worker)
    }

    /// A pass, or a step, under settings the host process took up since
    /// this binding was made binds afresh first, its reader's lock,
    /// followers and parts kept, as `Task` and the room hold them
    /// (`host-settings-apply-from-the-next-round`).
    /// Settings that do not bind here leave it on its binding.
    fn bind_afresh(&mut self) {
        let (now, instance) = self.settings.current();
        if now == self.taken {
            return;
        }
        self.taken = now;
        let fresh = bind(
            &self.common,
            &self.room,
            &self.named,
            &self.tokens,
            &self.stores,
            instance,
            &self.programs,
        )
        .and_then(|b| {
            sluice_of(&b, &sluice_core::Policies::default(), &self.clock).check_host_systems()?;
            Ok(b)
        });
        match fresh {
            Ok(b) => {
                self.bound = Arc::new(b);
                self.apart.bind(self.bound.clone());
                self.policies = sluice_core::Policies::default();
            }
            Err(e) => log_again(&format!(
                "sluice host: {}: the host's settings taken up do not bind here, so it keeps \
                 the settings it held: {e:#}",
                self.common.display()
            )),
        }
    }
}

impl Drop for RepositoryWorker {
    /// No round of the repository asks for room once its worker is let go.
    fn drop(&mut self) {
        self.room.task_ended(&self.common);
    }
}

impl Worker for RepositoryWorker {
    fn in_play(&mut self) -> bool {
        let clock: &dyn Clock = match self.asked_only {
            true => &self.skipped,
            false => &self.clock,
        };
        let asks = self
            .asks
            .as_deref()
            .map(|asks| (asks, self.common.as_path()));
        pass::in_play(&sluice_of(&self.bound, &self.policies, clock), asks)
    }

    fn pass(
        &mut self,
        at: Option<chrono::DateTime<chrono::Utc>>,
        tick: Duration,
    ) -> Result<Report, String> {
        let _passing = self.room.passing(&self.common);
        self.bind_afresh();
        // The pass's time is its asker's where it names one, so two
        // waits asking passes move it no faster than one; else it moves on
        // by its tick after the pass.
        if let (true, Some(at)) = (self.asked_only, at) {
            self.skipped.set(at);
        }
        let clock: &dyn Clock = match self.asked_only {
            true => &self.skipped,
            false => &self.clock,
        };
        // Its rounds keep the sign of life they show, and release nothing
        // the release apart from them releases.
        let s = sluice_of(&self.bound, &self.policies, clock)
            .showing(&self.apart.alive)
            .releasing_apart();
        let _ = tick;
        // What the release apart freed since the last pass; where passes
        // are taken only when asked, the pass releases first itself, the
        // host having no clock of its own beside its passes.
        let released = match self.asked_only {
            true => {
                let _one = locked(&self.apart.one_release);
                pass::release(&s, None, self.claims.as_ref())
            }
            false => self.apart.told(),
        };
        let report = self.task.pass(&s, &self.bound, clock, &released);
        // The cloud's asks of the repository's previews are acted on after
        // the pass, where no refusal of the repository's remote holds an
        // ask of it back, one release at a time.
        if let (Some(held), Ok(_)) = (&self.asks, &report) {
            let _one = locked(&self.apart.one_release);
            pass::release_asks(
                &s,
                pass::Answered {
                    asks: held,
                    repository: &self.common,
                    answered: self.bound.branch.holds_back().is_none(),
                },
            );
        }
        let report = match (&self.asks, report) {
            (Some(held), Ok(r)) => Ok(Report {
                in_play: r.in_play || held.in_play(&s, &self.common),
                ..r
            }),
            (_, report) => report,
        };
        drop(s);
        self.apart.ended(self.task.in_play);
        // A release whose words no pass has told yet keeps the worker, so
        // the next pass tells them.
        let report = report.map(|r| {
            let stale = self.bound.stale_all();
            crate::host_process::pass::Report {
                refused: r
                    .refused
                    .or_else(|| stale.values().next().map(ToString::to_string)),
                stale,
                in_play: r.in_play || self.apart.untold(),
                ..r
            }
        });
        if self.asked_only && at.is_none() {
            self.skipped.pause();
        }
        report
    }

    fn step(&mut self, branch: &str) -> (Result<serde_json::Value, String>, bool) {
        let _stepping = self.room.stepping(&self.common);
        self.bind_afresh();
        let clock: &dyn Clock = match self.asked_only {
            true => &self.skipped,
            false => &self.clock,
        };
        // A step's round releases what it finds, as `sluice step` says, one
        // release at a time with the release apart from the passes.
        let _one = locked(&self.apart.one_release);
        let s = sluice_of(&self.bound, &self.policies, clock).showing(&self.apart.alive);
        // Each pool run that ended signed is recorded before the step's
        // round reads its claim, as a pass records it
        // (`the-leading-host-records-a-pools-signed-result`).
        for line in crate::exec::Host::record_pool_ends(&*self.bound, &s, branch) {
            crate::telemetry::warn(&format!("sluice: {line}"));
        }
        let answer =
            pass::step(&s, &*self.bound.pulls, clock, branch).map_err(|e| format!("{e:#}"));
        let asks = self
            .asks
            .as_deref()
            .map(|asks| (asks, self.common.as_path()));
        let in_play = pass::in_play(&s, asks);
        self.apart.ended(in_play);
        (answer, in_play)
    }

    fn gone(&mut self) -> bool {
        let gone = self.bound.repository_gone(&self.task.repository);
        if gone {
            log(&format!(
                "sluice host: {}: gone; held no longer",
                self.common.display()
            ));
        }
        gone
    }

    /// Where passes are taken only when asked, nothing: the host has no
    /// clock of its own beside its passes there.
    fn beside(&self) -> Option<Arc<dyn Beside>> {
        match self.asked_only {
            true => None,
            false => Some(self.apart.clone()),
        }
    }
}

/// What a repository's worker in the host process does beside its passes
/// ([`Beside`]; `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`),
/// on the worker's binding, which two threads may read at once.
struct Apart {
    /// The repository, as its log lines name it.
    repository: String,
    /// The binding as the worker holds it now: one made afresh replaces it.
    bound: Mutex<Arc<Bound>>,
    /// Half the sign-of-life bound of the binding's settings.
    every: Mutex<Duration>,
    /// The sign of life the worker's rounds last showed.
    alive: SignOfLife,
    /// Whether the last pass or step ended with work in play, and how many
    /// times a round had shown the sign of life by then.
    ended: Mutex<(bool, u64)>,
    /// A release apart from the passes is under way.
    releasing: AtomicBool,
    /// One release at a time: the one apart from the passes, or a step's
    /// round's.
    one_release: Mutex<()>,
    /// What the releases freed since a pass last told it.
    released: Mutex<Released>,
    /// The host's claims of worktrees, whose worktree's removal the release
    /// drops.
    claims: Option<super::claims::Claims>,
}

impl Apart {
    fn new(common: &Path, bound: Arc<Bound>, claims: Option<super::claims::Claims>) -> Apart {
        let every = Apart::half(&bound);
        Apart {
            repository: common.to_string_lossy().into_owned(),
            bound: Mutex::new(bound),
            every: Mutex::new(every),
            alive: SignOfLife::default(),
            ended: Mutex::new((false, 0)),
            releasing: AtomicBool::new(false),
            one_release: Mutex::new(()),
            released: Mutex::default(),
            claims,
        }
    }

    /// Half the sign-of-life bound of `bound`'s settings.
    fn half(bound: &Bound) -> Duration {
        bound.peer().alive / 2
    }

    /// The worker's binding made afresh.
    fn bind(&self, bound: Arc<Bound>) {
        *locked(&self.every) = Apart::half(&bound);
        *locked(&self.bound) = bound;
    }

    /// A pass or a step ended, with work in play where `in_play`.
    fn ended(&self, in_play: bool) {
        *locked(&self.ended) = (in_play, self.alive.rounds());
    }

    /// Whether the work the sign of life keeps is in play: the last pass
    /// or step ended with work in play, or a round has shown it since.
    fn live(&self) -> bool {
        let (in_play, rounds) = *locked(&self.ended);
        in_play || self.alive.rounds() != rounds
    }

    /// What the releases freed since a pass last told it, for this pass to
    /// tell.
    fn told(&self) -> Released {
        std::mem::take(&mut *locked(&self.released))
    }

    /// Whether a release freed something no pass has told.
    fn untold(&self) -> bool {
        !locked(&self.released).is_empty()
    }
}

impl Beside for Apart {
    fn alive_every(&self) -> Duration {
        *locked(&self.every)
    }

    /// The sign of life its rounds last showed, shown again while the work
    /// it keeps is in play; a show that fails is logged, and the next comes
    /// at its time.
    fn show_alive(&self) {
        if !self.live() {
            return;
        }
        let bound = locked(&self.bound).clone();
        let (policies, clock) = (sluice_core::Policies::default(), TokioClock::new());
        let s = sluice_of(&bound, &policies, &clock).showing(&self.alive);
        if let Err(e) = s.show_alive_again() {
            log_again(&format!(
                "{}: showing this host alive failed: {e:#}",
                self.repository
            ));
        }
    }

    fn begin_release(&self) -> bool {
        self.releasing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// The places whose worktree is gone and the previews nobody can use,
    /// released apart from the passes
    /// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
    fn release(&self) {
        struct Ends<'a>(&'a AtomicBool);
        impl Drop for Ends<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _ends = Ends(&self.releasing);
        let _one = locked(&self.one_release);
        let bound = locked(&self.bound).clone();
        let (policies, clock) = (sluice_core::Policies::default(), TokioClock::new());
        let released = pass::release(
            &sluice_of(&bound, &policies, &clock),
            None,
            self.claims.as_ref(),
        );
        locked(&self.released).and(released);
    }
}

impl Drop for Apart {
    /// What a release freed that no pass told is logged as the binding is
    /// let go.
    fn drop(&mut self) {
        let released = self.told();
        let mut said: Vec<u8> = Vec::new();
        let _ = crate::exec::tell_abandoned(&mut said, false, &released.abandoned);
        let _ = crate::preview::tell_dropped(&mut said, false, &released.previews);
        let said = String::from_utf8_lossy(&said);
        for line in said
            .lines()
            .chain(released.refused.iter().map(String::as_str))
        {
            log(&format!("{}: {line}", self.repository));
        }
    }
}

/// `common`'s binding, of the settings `instance`: its parts held of the
/// host's room, its results from the host process's index, its tokens the
/// host process's, and each write of its records committed to its drive's
/// store among `stores` (`each-tool-keeps-its-own-store-for-each-drive`).
fn bind(
    common: &Path,
    room: &Shared,
    named: &Named,
    tokens: &Tokens,
    stores: &Arc<Stores>,
    instance: Instance,
    programs: &crate::programs::Programs,
) -> anyhow::Result<Bound> {
    let bound = Bound::open_holding(
        &open_dir(common),
        std::env::current_exe()?,
        instance,
        Arc::new(crate::retry::Policy::round().recording_where_set()),
        tokens,
        Some(stores),
        programs,
    )?;
    Ok(Bound {
        tests: bound.tests.with_room(RoomHandle::Here(room.clone())),
        host_process: Box::new(Inside {
            room: room.clone(),
            named: named.clone(),
        }),
        ..bound
    })
}

/// A sluice over `bound`, as this host's peer, keeping `policies`.
fn sluice_of<'a>(
    bound: &'a Bound,
    policies: &'a sluice_core::Policies,
    clock: &'a dyn Clock,
) -> Sluice<'a> {
    Sluice::new(bound.seams(), clock)
        .as_peer(bound.peer())
        .keeping(policies)
}

/// What a repository's worker holds between its passes.
struct Task {
    kept: Kept,
    in_play: bool,
    repository: String,
}

impl Task {
    /// One pass, as the repository's driver on the host.
    fn pass(
        &mut self,
        s: &Sluice<'_>,
        bound: &Bound,
        clock: &dyn Clock,
        released: &Released,
    ) -> Result<Report, String> {
        let report = pass::pass(s, bound, &*bound.pulls, clock, &mut self.kept, released)
            .map_err(|e| format!("{e:#}"));
        match &report {
            Ok(r) => {
                for line in r.logged(&self.repository) {
                    log(&line);
                }
                self.in_play = r.in_play && !r.no_sluice;
            }
            Err(e) => {
                log_again(&format!("{}: {e}", self.repository));
                self.in_play = true;
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use weir_resident::kit::{self, Kit};

    /// What the fakes saw: each binding, each pass with whether it asked
    /// the remote, each look with whether it asked, and each read of a
    /// change's state as it begins; `moved` moves at each of them.
    #[derive(Clone, Default)]
    struct Seen {
        binds: Arc<Mutex<Vec<PathBuf>>>,
        passes: Arc<Mutex<Vec<PathBuf>>>,
        looks: Arc<Mutex<Vec<PathBuf>>>,
        states: Arc<Mutex<Vec<PathBuf>>>,
        moved: Moved,
    }

    /// What a test waits on: it moves at each record a fake makes, a
    /// binding, a pass, a look or a document read, on whatever thread the
    /// fake runs.
    #[derive(Clone)]
    struct Moved(Arc<watch::Sender<u64>>);

    impl Default for Moved {
        fn default() -> Moved {
            Moved(Arc::new(watch::Sender::new(0)))
        }
    }

    impl Moved {
        fn mark(&self) {
            self.0.send_modify(|n| *n += 1);
        }
    }

    /// tokio's paused clock held still while it lives: a task on the pool
    /// for blocking work that waits until it is let go. tokio moves a
    /// paused clock by itself only while no blocking task runs, so no
    /// timer of a scheduler fires while a test waits on a worker's thread,
    /// which is no task of that pool.
    struct Still(Option<std::sync::mpsc::Sender<()>>);

    impl Still {
        fn hold() -> Still {
            let (go, held) = std::sync::mpsc::channel::<()>();
            drop(tokio::task::spawn_blocking(move || {
                let _ = held.recv();
            }));
            Still(Some(go))
        }
    }

    impl Drop for Still {
        fn drop(&mut self) {
            self.0.take();
        }
    }

    /// Wait until `check` holds, the paused clock held still: woken at each
    /// record of the fakes that `moved` moves for, and at each move of the
    /// marks of each repository `marks` names. The wait is on those facts
    /// and has no bound of its own: one that never ends is a hung test,
    /// which the gate ends.
    async fn until(moved: &Moved, marks: &[(&Tasks, &Path)], check: impl Fn() -> bool) {
        let _still = Still::hold();
        let mut fakes = moved.0.subscribe();
        let forwards: Vec<JoinHandle<()>> = marks
            .iter()
            .filter_map(|(tasks, r)| {
                let mut m = locked(&tasks.0.repos).get(*r)?.marks.subscribe();
                let moved = moved.clone();
                Some(tokio::spawn(async move {
                    while m.changed().await.is_ok() {
                        moved.mark();
                    }
                }))
            })
            .collect();
        while !check() {
            fakes.changed().await.expect("the fakes live");
        }
        for f in forwards {
            f.abort();
        }
    }

    impl Seen {
        fn binds(&self, r: &Path) -> usize {
            locked(&self.binds).iter().filter(|b| *b == r).count()
        }

        fn passes(&self, r: &Path) -> usize {
            locked(&self.passes).iter().filter(|p| *p == r).count()
        }

        fn looks(&self, r: &Path) -> usize {
            locked(&self.looks).iter().filter(|p| *p == r).count()
        }

        fn states(&self, r: &Path) -> usize {
            locked(&self.states).iter().filter(|p| *p == r).count()
        }
    }

    /// A gate that a fake's pass or look waits at while the test holds it
    /// shut: the pass or look is under way for as long as the test needs,
    /// on no clock.
    #[derive(Clone, Default)]
    struct Hold(Arc<(Mutex<bool>, std::sync::Condvar)>);

    impl Hold {
        fn shut(&self) {
            *locked(&self.0 .0) = true;
        }

        fn open(&self) {
            *locked(&self.0 .0) = false;
            self.0 .1.notify_all();
        }

        fn wait(&self) {
            let (shut, opened) = &*self.0;
            let mut s = locked(shut);
            while *s {
                s = opened.wait(s).unwrap_or_else(|e| e.into_inner());
            }
        }
    }

    /// A worker that records its passes, finding work in play where
    /// `work` says, each pass waiting at `held`; the first binding of
    /// `panics` panics in its first pass; each pass passes `main` by with
    /// the words `failed` where it holds some.
    struct Fake {
        repository: PathBuf,
        seen: Seen,
        work: Arc<AtomicBool>,
        held: Hold,
        panics: bool,
        refused: Option<String>,
        failed: Option<String>,
        gone: Arc<AtomicBool>,
        beside: Option<Arc<dyn Beside>>,
    }

    impl Worker for Fake {
        fn in_play(&mut self) -> bool {
            self.work.load(Ordering::SeqCst)
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: Duration,
        ) -> Result<Report, String> {
            if self.panics {
                panic!("a fault in one repository's pass");
            }
            self.held.wait();
            locked(&self.seen.passes).push(self.repository.clone());
            self.seen.moved.mark();
            Ok(Report {
                in_play: self.work.load(Ordering::SeqCst),
                refused: self.refused.clone(),
                failed: self
                    .failed
                    .iter()
                    .map(|words| ("main".to_string(), words.clone()))
                    .collect(),
                ..Report::default()
            })
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            (
                Ok(serde_json::Value::Null),
                self.work.load(Ordering::SeqCst),
            )
        }

        fn gone(&mut self) -> bool {
            self.gone.load(Ordering::SeqCst)
        }

        fn beside(&self) -> Option<Arc<dyn Beside>> {
            self.beside.clone()
        }
    }

    /// What a fake binding does beside its passes: each sign of life it
    /// shows and each release begun counted, each release waiting at
    /// `held`, half a two-minute bound apart.
    #[derive(Clone)]
    struct Apart {
        shows: Arc<AtomicUsize>,
        releases: Arc<AtomicUsize>,
        releasing: Arc<AtomicBool>,
        held: Hold,
        moved: Moved,
    }

    impl Apart {
        fn new(moved: &Moved) -> Apart {
            Apart {
                shows: Arc::default(),
                releases: Arc::default(),
                releasing: Arc::default(),
                held: Hold::default(),
                moved: moved.clone(),
            }
        }

        fn shows(&self) -> usize {
            self.shows.load(Ordering::SeqCst)
        }

        fn releases(&self) -> usize {
            self.releases.load(Ordering::SeqCst)
        }
    }

    impl Beside for Apart {
        fn alive_every(&self) -> Duration {
            Duration::from_secs(60)
        }

        fn show_alive(&self) {
            self.shows.fetch_add(1, Ordering::SeqCst);
            self.moved.mark();
        }

        fn begin_release(&self) -> bool {
            self.releasing
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        }

        fn release(&self) {
            self.releases.fetch_add(1, Ordering::SeqCst);
            self.moved.mark();
            self.held.wait();
            self.releasing.store(false, Ordering::SeqCst);
            self.moved.mark();
        }
    }

    /// The fakes' binding: work in play where `work` says; a repository
    /// named in `refused` refuses to start; `panics` panics in its first
    /// binding's pass; the repository `failed` names passes its `main` by
    /// with its words.
    #[derive(Default)]
    struct Fakes {
        seen: Seen,
        work: Arc<AtomicBool>,
        held: Hold,
        refused: Option<PathBuf>,
        panics: Option<PathBuf>,
        failed: Option<(PathBuf, String)>,
        /// The words the remote refuses each ask with.
        remote: Option<String>,
        /// The repositories' workers find them gone.
        gone: Arc<AtomicBool>,
        /// What each binding does beside its passes.
        apart: Option<Apart>,
        /// Where each read of a change's state waits.
        state_held: Hold,
        /// Each read of a change's state fails.
        state_fails: Arc<AtomicBool>,
    }

    impl Fakes {
        fn bind(&self) -> Bind {
            let (seen, work, held) = (self.seen.clone(), self.work.clone(), self.held.clone());
            let (refused, panics) = (self.refused.clone(), self.panics.clone());
            let (remote, gone) = (self.remote.clone(), self.gone.clone());
            let failed = self.failed.clone();
            let apart = self.apart.clone();
            Arc::new(move |r: &Path| {
                locked(&seen.binds).push(r.to_path_buf());
                seen.moved.mark();
                if refused.as_deref() == Some(r) {
                    return Err("its host's systems are not this host's".to_string());
                }
                let first = locked(&seen.binds).iter().filter(|b| *b == r).count() == 1;
                Ok(Box::new(Fake {
                    repository: r.to_path_buf(),
                    seen: seen.clone(),
                    work: work.clone(),
                    held: held.clone(),
                    panics: first && panics.as_deref() == Some(r),
                    refused: remote.clone(),
                    failed: failed
                        .as_ref()
                        .filter(|(f, _)| f == r)
                        .map(|(_, words)| words.clone()),
                    gone: gone.clone(),
                    beside: apart.clone().map(|a| Arc::new(a) as Arc<dyn Beside>),
                }) as Box<dyn Worker>)
            })
        }

        /// A look that finds work in play where `work` says, the refusal
        /// of its remote's last ask that stands `refused`, waiting at
        /// `held`.
        fn look(&self, refused: Option<&str>) -> InPlay {
            let (seen, work, held) = (self.seen.clone(), self.work.clone(), self.held.clone());
            let refused = refused.map(str::to_string);
            Arc::new(move |r: &Path| {
                held.wait();
                locked(&seen.looks).push(r.to_path_buf());
                seen.moved.mark();
                Looked {
                    in_play: work.load(Ordering::SeqCst),
                    refused: refused.clone(),
                    ..Looked::default()
                }
            })
        }

        /// The read of a change's state, recorded as it begins, waiting at
        /// `state_held`, failing where `state_fails` says.
        fn state(&self) -> StateRead {
            let (seen, held) = (self.seen.clone(), self.state_held.clone());
            let fails = self.state_fails.clone();
            Arc::new(move |r: &Path| {
                locked(&seen.states).push(r.to_path_buf());
                seen.moved.mark();
                held.wait();
                match fails.load(Ordering::SeqCst) {
                    true => Err("the records could not be read".to_string()),
                    false => Ok(()),
                }
            })
        }

        /// The scheduler of the fakes' binding, look and state read, on the
        /// kit's tasks.
        fn tasks(&self, kit: &Kit) -> Tasks {
            Tasks::new(self.bind(), self.look(None), self.state(), kit.tasks())
        }
    }

    /// Whether a reading of `repository` is under way: one began after the
    /// last ended. A fake worker counts its pass before its scheduler marks
    /// the pass's end.
    fn reading(tasks: &Tasks, repository: &Path) -> bool {
        let m = tasks.marks(repository);
        m.began.map(|b| b.n) > m.ended.map(|e| e.n)
    }

    /// Let every task run that can, and every blocking call end, on a
    /// paused clock, the clock not moved.
    async fn settle() {
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        let blocking = tokio::task::spawn_blocking(|| ());
        let _ = blocking.await;
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
    }

    /// [`settle`] twenty times: what a minute of an idle scheduler starts
    /// on a paused clock, run to its end.
    async fn settled() {
        for _ in 0..20 {
            settle().await;
        }
    }

    /// `tokio-streams-before-rxrust@0b9fc11cda8b`: a scheduler with
    /// nothing in play, its clock paused and moved ten minutes, woke once a
    /// minute for the backstop's timer and once for the end of the reading
    /// it started, and for no poll and no job.
    #[test]
    fn an_idle_host_process_wakes_only_for_its_timers() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/idle.git");
            tasks.look(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.looks(&repo) == 1).await;
            settled().await;
            let wakes = tasks.wakes();
            let load = |n: &AtomicU64| n.load(Ordering::SeqCst);
            let (timers, jobs, landed) =
                (load(&wakes.timers), load(&wakes.jobs), load(&wakes.landed));
            for minute in 1..=10u64 {
                tokio::time::advance(Duration::from_secs(60)).await;
                settled().await;
                assert_eq!(load(&wakes.timers) - timers, minute, "its timers");
                assert_eq!(load(&wakes.landed) - landed, minute, "its readings");
                assert_eq!(load(&wakes.jobs) - jobs, 0, "no job came");
            }
            assert_eq!(fakes.seen.looks(&repo), 11);
            assert!(!tasks.any(), "nothing keeps the host process");
        });
    }

    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`:
    /// with no event and no command, each of three idle repositories the
    /// host process holds is read once in the minute after its start, at
    /// the minute's backstop.
    #[test]
    fn three_idle_repositories_are_read_once_a_minute() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let repos: Vec<PathBuf> = ["a", "b", "c"]
                .iter()
                .map(|n| PathBuf::from(format!("/host/{n}.git")))
                .collect();
            for r in &repos {
                tasks.look(r);
            }
            until(&fakes.seen.moved, &[], || {
                repos.iter().all(|r| fakes.seen.looks(r) == 1)
            })
            .await;
            settled().await;
            for second in 0..60 {
                tokio::time::advance(Duration::from_secs(1)).await;
                settled().await;
                let want = if second < 59 { 1 } else { 2 };
                for r in &repos {
                    let looks = fakes.seen.looks(r);
                    assert_eq!(looks, want, "{} at {}s", r.display(), second + 1);
                }
            }
            assert!(locked(&fakes.seen.passes).is_empty(), "no pass");
        });
    }

    /// `each-repositorys-queues-move-apart`: a worker that panics ends its
    /// own thread alone, and is bound again at its next tick; another
    /// repository's worker passes meanwhile.
    #[test]
    fn a_worker_that_panics_is_bound_again_at_its_next_tick() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/a.git");
            let fakes = Fakes {
                panics: Some(repo.clone()),
                ..Fakes::default()
            };
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            tasks.handle(&repo).wake();
            // Its scheduler took the panic once it is bound no longer and idle
            // until its tick.
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.binds(&repo) == 1 && !tasks.marks(&repo).busy
            })
            .await;
            assert!(!tasks.holds(&repo));
            assert!(fakes.seen.passes(&repo) == 0);
            // Another repository's worker passes meanwhile.
            let other = PathBuf::from("/host/b.git");
            assert!(tasks.handle(&other).pass(None).await.is_ok());
            // Its next tick, three seconds on, binds it again, and it passes.
            tokio::time::advance(tick(false)).await;
            until(&fakes.seen.moved, &[], || fakes.seen.passes(&repo) > 0).await;
            assert_eq!(fakes.seen.binds(&repo), 2);
        });
    }

    /// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: while a
    /// pass waits ten minutes on a release or a round, the worker shows
    /// this host's sign of life on its own clock, half the bound apart,
    /// once a minute; once the worker lets its binding go, it shows none.
    #[test]
    fn a_long_pass_keeps_the_hosts_sign_of_life_on_its_own_clock() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/a.git");
            let mut fakes = Fakes::default();
            let apart = Apart::new(&fakes.seen.moved);
            fakes.apart = Some(apart.clone());
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            fakes.held.shut();
            tasks.handle(&repo).wake();
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                reading(&tasks, &repo)
            })
            .await;
            assert_eq!(apart.shows(), 0);
            for minute in 1..=10 {
                tokio::time::advance(Duration::from_secs(60)).await;
                until(&fakes.seen.moved, &[], || apart.shows() == minute).await;
            }
            assert!(fakes.seen.passes(&repo) == 0, "the pass waits still");
            // The pass ends with nothing in play, and the worker lets its
            // binding go.
            fakes.work.store(false, Ordering::SeqCst);
            fakes.held.open();
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) == 1 && !tasks.holds(&repo)
            })
            .await;
            settled().await;
            let shown = apart.shows();
            for _ in 0..5 {
                tokio::time::advance(Duration::from_secs(60)).await;
                settled().await;
            }
            assert_eq!(apart.shows(), shown, "none once the binding is let go");
        });
    }

    /// Each pass begins a release of the places whose working copy is gone
    /// apart from it, one at a time; a release that waits holds no pass,
    /// and the pass after it ends begins the next.
    #[test]
    fn a_release_apart_from_the_passes_holds_none_of_them() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/a.git");
            let mut fakes = Fakes::default();
            let apart = Apart::new(&fakes.seen.moved);
            apart.held.shut();
            fakes.apart = Some(apart.clone());
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            // Each pass counted and ended, its next tick set from its end.
            let passed = |n: usize| fakes.seen.passes(&repo) == n && !reading(&tasks, &repo);
            tasks.handle(&repo).wake();
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                passed(1) && apart.releases() == 1
            })
            .await;
            for passes in 2..=4 {
                tokio::time::advance(tick(false)).await;
                until(&fakes.seen.moved, &[(&tasks, &repo)], || passed(passes)).await;
            }
            assert_eq!(apart.releases(), 1, "one release at a time");
            apart.held.open();
            until(&fakes.seen.moved, &[], || {
                !apart.releasing.load(Ordering::SeqCst)
            })
            .await;
            tokio::time::advance(tick(false)).await;
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                passed(5) && apart.releases() == 2
            })
            .await;
        });
    }

    /// `each-repositorys-queues-move-apart@10fb57a9adb7`,
    /// `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`: a
    /// repository whose `main` has a policy sluice refuses holds no round
    /// of another repository. Its pass passes `main` by in the refusal's
    /// words and keeps its work in play; the other's pass and a round of
    /// its `main` are answered while the refusal stands; and at each tick
    /// after, each is passed again, both held.
    #[test]
    fn a_refused_policy_in_one_repository_holds_no_others_round() {
        kit::run(crate::kit_setup(), |kit| async move {
            let (refused, other) = (
                PathBuf::from("/host/refused.git"),
                PathBuf::from("/host/other.git"),
            );
            let words = "reading .config/sluice.toml: unknown field `bogus`";
            let fakes = Fakes {
                failed: Some((refused.clone(), words.to_string())),
                ..Fakes::default()
            };
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            let passed = tasks.handle(&refused).pass(None).await.expect("a pass");
            assert_eq!(passed.failed.get("main").map(String::as_str), Some(words));
            assert!(passed.in_play, "its submission stays in play");
            let passed = tasks.handle(&other).pass(None).await.expect("a pass");
            assert!(passed.failed.is_empty(), "{:?}", passed.failed);
            assert!(tasks.handle(&other).step("main").await.is_ok());
            for _ in 0..3 {
                let before = (fakes.seen.passes(&refused), fakes.seen.passes(&other));
                // The paused clock runs through the tick, each pass due in it
                // run as it falls due.
                tokio::time::sleep(tick(false) + Duration::from_millis(1)).await;
                until(&fakes.seen.moved, &[], || {
                    fakes.seen.passes(&refused) > before.0 && fakes.seen.passes(&other) > before.1
                })
                .await;
            }
            assert!(tasks.holds(&refused) && tasks.holds(&other));
        });
    }

    /// A repository's worker bound with the host's room, as
    /// [`repository_bind`]'s is: each pass, with work in play, asks the room
    /// for a part for the check it would start, as a round does, and holds
    /// the part while the check runs; where none is free it starts none and
    /// waits for none.
    struct Checking {
        room: super::super::room::Shared,
        repository: PathBuf,
        passes: Arc<AtomicUsize>,
        checks: Vec<sluice_seams::Part>,
    }

    impl Worker for Checking {
        fn in_play(&mut self) -> bool {
            true
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: Duration,
        ) -> Result<Report, String> {
            self.passes.fetch_add(1, Ordering::SeqCst);
            let part = self
                .room
                .hold(
                    sluice_seams::RunKind::Queue,
                    &self.repository,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE,
                )
                .map_err(|e| e.to_string())?;
            self.checks.extend(part);
            Ok(Report {
                in_play: true,
                ..Report::default()
            })
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            (Ok(serde_json::Value::Null), true)
        }

        fn gone(&mut self) -> bool {
            false
        }
    }

    /// `runs-max-counts-checks-only@2409f7ec2f4f`: with the host's bound
    /// at one and a session's check holding it, a read of the repository
    /// is answered at once, current, with no wait on the clock, while the
    /// repository's worker, bound with the room, holds the repository. The
    /// read takes no part of the room and waits for none: the room is as it
    /// was, and the check still holds the one part.
    #[test]
    fn a_read_takes_no_room() {
        kit::run(crate::kit_setup(), |kit| async move {
            use super::super::room::{Room, Shared};
            use sluice_seams::RunKind;
            let repo = PathBuf::from("/host/held.git");
            let room = Shared::new(Room::new(
                sluice_seams::Cost {
                    cores: 4,
                    memory: 0,
                },
                1,
                0,
            ));
            let check = room
                .hold(
                    RunKind::Session,
                    &repo,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE,
                )
                .unwrap()
                .expect("the one part");
            let passes = Arc::new(AtomicUsize::new(0));
            let bind: Bind = {
                let (room, passes) = (room.clone(), passes.clone());
                Arc::new(move |r: &Path| {
                    Ok(Box::new(Checking {
                        room: room.clone(),
                        repository: r.to_path_buf(),
                        passes: passes.clone(),
                        checks: Vec::new(),
                    }) as Box<dyn Worker>)
                })
            };
            let look: InPlay = Arc::new(|_: &Path| Looked {
                in_play: true,
                ..Looked::default()
            });
            let tasks = Tasks::new(bind, look, Arc::new(|_: &Path| Ok(())), kit.tasks());
            let told = tasks.clone();
            room.on_free(move |r| told.owed(r));
            tasks
                .handle(&repo)
                .pass(None)
                .await
                .expect("a pass, by the repository's worker");
            assert!(passes.load(Ordering::SeqCst) > 0, "its worker passed");
            let before = super::super::view_of(&room).unwrap();
            let began = tokio::time::Instant::now();
            let read = tasks
                .read(
                    &repo,
                    Duration::from_millis(500),
                    Duration::from_secs(5),
                    true,
                )
                .await;
            assert!(read.current && read.ended.is_some(), "{read:?}");
            assert_eq!(began.elapsed(), Duration::ZERO, "no wait on the clock");
            assert_eq!(super::super::view_of(&room).unwrap(), before);
            assert!(
                room.hold(
                    RunKind::Queue,
                    &repo,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE
                )
                .unwrap()
                .is_none(),
                "the check holds the one part"
            );
            drop(check);
        });
    }

    /// A repository's worker marks each of its passes and steps in the
    /// host's room, and its own end: with nothing in play, a step leaves the
    /// wait of a branch, a pass, which asks for no room, ends it, and so
    /// does the worker let go.
    #[test]
    fn a_repositorys_worker_ends_its_waits_with_its_pass_and_its_end() {
        use super::super::room::Room;
        use sluice_seams::{DeclaredCost, RunKind};
        crate::in_kit(|kit, programs| {
            let policy = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\n";
            let repo = crate::scratch_repo::ScratchRepo::new(kit.state(), "worker-waits");
            let head = repo.commit(&[], &[(".config/sluice.toml", policy)]);
            repo.set_ref("refs/heads/main", &head);
            let process = kit.state().join("worker-waits-process");
            std::fs::create_dir_all(&process).unwrap();
            let stores = Arc::new(Stores::new(
                &process,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            ));
            let instance = Instance::from_file(None, 8).unwrap();
            let named: Named = serde_json::from_value(
                serde_json::json!({"version": "1.0.0", "pid": 1, "since": "now"}),
            )
            .unwrap();
            let one = sluice_seams::Cost {
                cores: 4,
                memory: 0,
            };
            let room = Shared::new(Room::new(one, 1, 0));
            let common = repo.git_dir();
            let ask = |repository: &Path| {
                room.hold(
                    RunKind::Queue,
                    repository,
                    "main",
                    &DeclaredCost::EVEN_SHARE,
                )
                .unwrap()
            };
            let _held = ask(Path::new("/host/other.git")).expect("room");
            let mut worker = RepositoryWorker::open(
                &common,
                room.clone(),
                true,
                named,
                Settings::new(instance),
                Tokens::default(),
                stores,
                programs.clone(),
                None,
                None,
            )
            .unwrap();
            assert!(ask(&common).is_none());
            let _ = worker.step("main");
            assert!(room.lock().busy() && room.lock().waiting().queue == 1);
            worker.pass(None, tick(false)).unwrap();
            assert_eq!(room.lock().waiting().queue, 0, "its pass asked nothing");
            assert!(ask(&common).is_none());
            drop(worker);
            assert_eq!(room.lock().waiting().queue, 0, "its worker is let go");
        })
    }

    /// `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test`:
    /// a part of the host's bound that frees has the repository it is owed
    /// to, one waiting with none under test, pass at once; under passes
    /// when asked, nothing passes by itself.
    #[test]
    fn a_freed_part_wakes_the_repository_it_is_owed_to() {
        kit::run(crate::kit_setup(), |kit| async move {
            use super::super::room::{Room, Shared};
            use sluice_seams::RunKind;
            let (busy, idle) = (
                PathBuf::from("/host/busy.git"),
                PathBuf::from("/host/idle.git"),
            );
            for asked_only in [false, true] {
                let fakes = Fakes::default();
                let tasks = match asked_only {
                    true => fakes.tasks(&kit).passes_when_asked(),
                    false => fakes.tasks(&kit),
                };
                let room = Shared::new(Room::new(
                    sluice_seams::Cost {
                        cores: 4,
                        memory: 0,
                    },
                    1,
                    0,
                ));
                let told = tasks.clone();
                room.on_free(move |r| told.owed(r));
                let part = room
                    .hold(
                        RunKind::Queue,
                        &busy,
                        "main",
                        &sluice_seams::DeclaredCost::EVEN_SHARE,
                    )
                    .unwrap()
                    .expect("room");
                assert!(
                    room.hold(
                        RunKind::Queue,
                        &idle,
                        "main",
                        &sluice_seams::DeclaredCost::EVEN_SHARE
                    )
                    .unwrap()
                    .is_none(),
                    "the idle repository waits"
                );
                drop(part);
                tokio::time::sleep(Duration::from_millis(300)).await;
                if asked_only {
                    assert!(fakes.seen.passes(&idle) == 0);
                } else {
                    until(&fakes.seen.moved, &[], || fakes.seen.passes(&idle) > 0).await;
                }
                assert!(fakes.seen.passes(&busy) == 0);
            }
        });
    }

    /// A read is answered once a reading of its repository is current: one
    /// ended within its tick at once; with none, a look's, its refusal
    /// named, though a worker holds the repository
    /// (`a-read-of-sluice-changes-nothing@0da3064ddbf7`); under passes when
    /// asked, from a look too.
    #[test]
    fn a_read_is_answered_once_a_reading_is_current() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/read.git");
            let fakes = Fakes {
                remote: Some("origin: 503 Service Unavailable".to_string()),
                ..Fakes::default()
            };
            let tasks = Tasks::new(
                fakes.bind(),
                fakes.look(Some("origin: 503 Service Unavailable")),
                fakes.state(),
                kit.tasks(),
            );
            let (tick, within) = (Duration::from_millis(500), Duration::from_secs(5));

            // No reading: a look reads now, and its refusal is named.
            let read = tasks.read(&repo, tick, within, false).await;
            assert!(read.current && read.ended.is_some(), "{read:?}");
            assert_eq!(
                read.refused.as_deref(),
                Some("origin: 503 Service Unavailable")
            );
            assert_eq!(fakes.seen.looks(&repo), 1);
            // One ended within its tick: at once, nothing read again.
            let began = Instant::now();
            assert!(tasks.read(&repo, tick, within, false).await.current);
            assert!(began.elapsed() < Duration::from_millis(50));
            assert_eq!(fakes.seen.looks(&repo), 1);
            // Past its tick: read again.
            tokio::time::sleep(tick).await;
            assert!(tasks.read(&repo, tick, within, false).await.current);
            assert_eq!(fakes.seen.looks(&repo), 2);

            // With a worker holding it, a read's reading is a look all the
            // same. A wait's follow binds the worker, whose binding passes,
            // and that pass is the follow's reading.
            let _held = tasks.handle(&repo).follow(FollowKind::Wait);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) > 0 && !reading(&tasks, &repo)
            })
            .await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(!reading(&tasks, &repo));
            let passed = fakes.seen.passes(&repo);
            tokio::time::sleep(tick).await;
            let read = tasks.read(&repo, tick, within, false).await;
            assert!(read.current, "{read:?}");
            // The refusal of the remote's last ask stands, and the look says
            // it (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
            assert_eq!(
                read.refused.as_deref(),
                Some("origin: 503 Service Unavailable")
            );
            assert_eq!(fakes.seen.passes(&repo), passed, "no pass was run");
            assert_eq!(fakes.seen.looks(&repo), 3);

            // Under passes when asked, a look reads, running no pass, though a
            // worker holds the repository.
            let asked = Tasks::new(fakes.bind(), fakes.look(None), fakes.state(), kit.tasks())
                .passes_when_asked();
            let _task = asked.handle(&repo).follow(FollowKind::Wait);
            let read = asked.read(&repo, tick, within, false).await;
            assert!(read.current && read.ended.is_some(), "{read:?}");
            assert_eq!(fakes.seen.passes(&repo), passed, "no pass was run");
            assert_eq!(fakes.seen.looks(&repo), 4);
            // Asked afresh, it reads again though its reading is current.
            assert!(asked.read(&repo, tick, within, false).await.current);
            assert_eq!(fakes.seen.looks(&repo), 4);
            assert!(asked.read(&repo, tick, within, true).await.current);
            assert_eq!(fakes.seen.looks(&repo), 5);
        });
    }

    /// Where passes are taken only when asked, a file event or the host's
    /// look at its index while a worker binds the repository starts no
    /// reading, as none starts while a worker holds it: the repository is
    /// read only at an ask. A look that such an event started, held up,
    /// was under way and had begun within a tick of the last reading's end,
    /// so it counted as current, and a read after it was answered at once
    /// from the reading before
    /// (`a_status_beside_a_slow_look_reads_as_held_and_says_so`, #187 on
    /// main, 2026-11-27: answered in 35 ms).
    #[test]
    fn an_event_during_a_binding_starts_no_reading_where_passes_are_asked() {
        kit::run(crate::kit_setup(), |kit| async move {
            type Gate = Arc<(Mutex<bool>, std::sync::Condvar)>;
            fn wait(gate: &Gate) {
                let (shut, opened) = &**gate;
                let mut s = locked(shut);
                while *s {
                    s = opened.wait(s).unwrap_or_else(|e| e.into_inner());
                }
            }
            fn set(gate: &Gate, shut: bool) {
                *locked(&gate.0) = shut;
                gate.1.notify_all();
            }
            let repo = PathBuf::from("/host/binding.git");
            let fakes = Fakes::default();
            let binding: Gate = Arc::new((Mutex::new(true), std::sync::Condvar::new()));
            let looks: Gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
            let (bind, gate) = (fakes.bind(), binding.clone());
            let bind: Bind = Arc::new(move |r: &Path| {
                wait(&gate);
                bind(r)
            });
            let (look, gate) = (fakes.look(None), looks.clone());
            let look: InPlay = Arc::new(move |r: &Path| {
                wait(&gate);
                look(r)
            });
            let tasks = Tasks::new(bind, look, fakes.state(), kit.tasks()).passes_when_asked();
            let (tick, within) = (Duration::from_millis(300), Duration::from_secs(1));
            let _follow = tasks.handle(&repo).follow(FollowKind::Wait);
            let first = tasks.read(&repo, tick, within, false).await;
            assert!(first.current, "{first:?}");
            assert_eq!(fakes.seen.binds(&repo), 0, "the binding is held");

            set(&looks, true);
            tasks.event(&repo);
            tasks.look(&repo);
            tokio::time::advance(Duration::from_millis(100)).await;
            let started = tasks.looking(&repo);
            tokio::time::advance(tick).await;
            // The read's look waits at the shut gate on the blocking pool, so
            // the test moves the clock past the read's bound itself.
            let began = Instant::now();
            let second = {
                let (tasks, repo) = (tasks.clone(), repo.clone());
                tokio::spawn(async move { tasks.read(&repo, tick, within, false).await })
            };
            settle().await;
            tokio::time::advance(within).await;
            let second = second.await.unwrap();
            let took = began.elapsed();
            set(&looks, false);
            set(&binding, false);
            assert!(!started, "a look started while the worker binds");
            assert!(
                !second.current && took >= within,
                "answered in {took:?}: {second:?}"
            );
        });
    }

    /// A reading begun before a command told of a change, its `serve`, is
    /// not current, so the next read reads the change, by a look under
    /// passes when asked; the look's answer says the look made it, which
    /// wrote no reader's document.
    #[test]
    fn a_read_after_a_change_reads_it() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/told.git");
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit).passes_when_asked();
            let (tick, within) = (Duration::from_secs(60), Duration::from_secs(5));
            let _task = tasks.handle(&repo).follow(FollowKind::Wait);
            tokio::time::sleep(Duration::from_millis(300)).await;
            let looked = fakes.seen.looks(&repo);
            // A pass's reading: current, and no look's.
            tasks.handle(&repo).pass(None).await.unwrap();
            let read = tasks.read(&repo, tick, within, false).await;
            assert!(read.current && !read.looked, "{read:?}");
            assert_eq!(fakes.seen.looks(&repo), looked);
            // Told of a change: read again, by a look, though within its tick.
            tasks.told(&repo);
            let read = tasks.read(&repo, tick, within, false).await;
            assert!(read.current && read.looked, "{read:?}");
            assert_eq!(fakes.seen.looks(&repo), looked + 1);
            // The look's reading began after the change: current, read once.
            assert!(tasks.read(&repo, tick, within, false).await.current);
            assert_eq!(fakes.seen.looks(&repo), looked + 1);
        });
    }

    /// A look under way when a command told of a change, the look a host
    /// process makes of its index as it starts, that ends after a read was
    /// asked, is not that read's answer: the read's trigger during it makes
    /// one more look, and the read answers from the look begun after the
    /// change, so the next read is answered at once.
    #[test]
    fn a_reading_under_way_when_told_is_read_again() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/under-way.git");
            let fakes = Fakes::default();
            fakes.held.shut();
            let tasks = fakes.tasks(&kit).passes_when_asked();
            let (tick, within) = (Duration::from_secs(60), Duration::from_secs(5));
            tasks.look(&repo);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                tasks.looking(&repo)
            })
            .await;
            tasks.told(&repo);
            fakes.held.open();
            let read = tasks.read(&repo, tick, within, false).await;
            assert!(read.current && read.looked, "{read:?}");
            assert_eq!(fakes.seen.looks(&repo), 2, "looked again once told");
            let began = Instant::now();
            assert!(tasks.read(&repo, tick, within, false).await.current);
            assert!(began.elapsed() < Duration::from_millis(50));
            assert_eq!(fakes.seen.looks(&repo), 2);
        });
    }

    /// `an-idle-tick-starts-no-process`: the host process's look binds no
    /// worker for a repository with nothing in play, binds one for a
    /// repository with work, and passes by one whose worker could not start,
    /// saying why once for each cause, until a command asks for it, which
    /// binds it again and says nothing more where the cause is the same.
    #[test]
    fn a_look_binds_a_worker_only_where_work_is_in_play() {
        kit::run(crate::kit_setup(), |kit| async move {
            let (idle, busy, refused) = (
                PathBuf::from("/host/idle.git"),
                PathBuf::from("/host/busy.git"),
                PathBuf::from("/host/refused.git"),
            );
            let fakes = Fakes {
                refused: Some(refused.clone()),
                ..Fakes::default()
            };
            let busy_work = Arc::new(AtomicBool::new(true));
            let work = busy_work.clone();
            let busy_too = busy.clone();
            let idle_look = fakes.look(None);
            let looks: InPlay = Arc::new(move |r: &Path| {
                let looked = idle_look(r);
                Looked {
                    in_play: r != Path::new("/host/idle.git")
                        && (r != busy_too.as_path() || work.load(Ordering::SeqCst)),
                    ..looked
                }
            });
            let tasks = Tasks::new(fakes.bind(), looks, fakes.state(), kit.tasks());

            tasks.look(&idle);
            until(&fakes.seen.moved, &[], || fakes.seen.looks(&idle) == 1).await;
            settle().await;
            assert_eq!(
                fakes.seen.binds(&idle),
                0,
                "no worker for an idle repository"
            );

            tasks.look(&busy);
            until(&fakes.seen.moved, &[], || fakes.seen.binds(&busy) == 1).await;

            tasks.look(&refused);
            until(&fakes.seen.moved, &[], || fakes.seen.binds(&refused) == 1).await;
            settle().await;
            assert!(!tasks.holds(&refused));
            tasks.look(&refused);
            tasks.event(&refused);
            tokio::time::advance(IDLE_ASK_TEST).await;
            settle().await;
            assert_eq!(fakes.seen.binds(&refused), 1, "the look passes it by");
            assert_eq!(
                locked(&tasks.0.refused).get(&refused).map(String::as_str),
                Some("its host's systems are not this host's")
            );
            // A command's ask binds it again; the words said stay said.
            tasks.handle(&refused);
            until(&fakes.seen.moved, &[], || fakes.seen.binds(&refused) == 2).await;
            settle().await;
            assert_eq!(
                locked(&tasks.0.said).get(&refused).map(String::as_str),
                Some("its host's systems are not this host's")
            );
            // A step asked of it binds it again, refused for the same cause:
            // the step is answered with an error once the binding is refused,
            // and nothing more is said.
            let step = tasks.handle(&refused).step("main").await;
            assert!(step.is_err(), "{step:?}");
            assert!(fakes.seen.binds(&refused) > 2, "bound again for the step");
            assert_eq!(
                locked(&tasks.0.said).get(&refused).map(String::as_str),
                Some("its host's systems are not this host's")
            );
            assert_eq!(fakes.seen.binds(&idle), 0);
            busy_work.store(false, Ordering::SeqCst);
        });
    }

    const IDLE_ASK_TEST: Duration = Duration::from_secs(61);

    /// Tasks that pass only when asked, each document read giving the
    /// next of `docs` with the moment it began, how many documents were
    /// read, and what moves at each read.
    fn documented(kit: &Kit, docs: Vec<serde_json::Value>) -> (Tasks, Arc<AtomicUsize>, Moved) {
        let tasks = Fakes::default().tasks(kit).passes_when_asked();
        let read = Arc::new(AtomicUsize::new(0));
        let moved = Moved::default();
        let (n, marked) = (read.clone(), moved.clone());
        let docs = Arc::new(docs);
        let order = Arc::new(Mutex::new(()));
        tasks.documenting(Arc::new(move |_, _| {
            // A later read begins later, as the host's reads of one
            // repository do.
            let (i, began) = {
                let _order = locked(&order);
                (n.fetch_add(1, Ordering::SeqCst), Moment::now())
            };
            marked.mark();
            let doc = docs.get(i).or(docs.last()).cloned();
            Box::pin(async move { doc.map(|d| (began, d)) })
        }));
        (tasks, read, moved)
    }

    /// Wait until the newest document `documents` holds meets `newest`,
    /// the paused clock held still.
    async fn sent(documents: &Documents, newest: impl FnMut(&Option<serde_json::Value>) -> bool) {
        let _still = Still::hold();
        documents
            .clone()
            .wait_for(newest)
            .await
            .expect("the repository's documents");
    }

    /// A document that changed only in its time, `at`, is not sent: a
    /// subscriber's receiver does not wake for it.
    #[test]
    fn a_document_that_changed_only_its_time_wakes_no_receiver() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/documented.git");
            let (tasks, read, moved) = documented(
                &kit,
                vec![
                    serde_json::json!({"at": "1", "branches": ["main"]}),
                    serde_json::json!({"at": "2", "branches": ["main"]}),
                    serde_json::json!({"at": "3", "branches": ["main", "bolt/x"]}),
                ],
            );
            let mut documents = tasks.documents(&repo).expect("its channel");
            let handle = tasks.handle(&repo);
            let _follower = handle.following(FollowKind::Watch, false);
            handle.pass(None).await.expect("a pass");
            documents.changed().await.expect("the first document");
            assert_eq!(documents.borrow_and_update().as_ref().unwrap()["at"], "1");
            handle.pass(None).await.expect("a pass");
            until(&moved, &[], || read.load(Ordering::SeqCst) == 2).await;
            settle().await;
            assert!(
                !documents.has_changed().unwrap(),
                "woken for its time alone"
            );
            handle.pass(None).await.expect("a pass");
            documents.changed().await.expect("the third document");
            let doc = documents.borrow_and_update().clone().unwrap();
            assert_eq!(doc["branches"], serde_json::json!(["main", "bolt/x"]));
            assert_eq!(doc["tick"], 1, "a watch follows: its tick is a second");
        });
    }

    /// No worker holds a repository, and its look finds it gone: its
    /// documents say it is gone, and nothing binds it.
    #[test]
    fn a_look_that_finds_the_repository_gone_says_so() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/looked-gone.git");
            let fakes = Fakes::default();
            let tasks = Tasks::new(
                fakes.bind(),
                Arc::new(|_: &Path| Looked {
                    gone: true,
                    ..Looked::default()
                }),
                fakes.state(),
                kit.tasks(),
            );
            let mut documents = tasks.documents(&repo).expect("its channel");
            tasks.look(&repo);
            tokio::time::timeout(Duration::from_secs(30), async {
                loop {
                    documents.changed().await.expect("a document");
                    if documents
                        .borrow_and_update()
                        .as_ref()
                        .is_some_and(|d| d["gone"] == true)
                    {
                        break;
                    }
                }
            })
            .await
            .expect("the document that says it is gone");
            assert!(locked(&fakes.seen.binds).is_empty(), "nothing bound it");
        });
    }

    /// `one-read-in-flight`: three passes each change the document while a
    /// subscriber reads nothing; the next document it reads is the newest,
    /// and the two older ones never reach it.
    #[test]
    fn a_slow_subscriber_gets_the_newest_overview() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/slow-subscriber.git");
            let (tasks, read, moved) = documented(
                &kit,
                (1..=3)
                    .map(|n| serde_json::json!({"at": n.to_string(), "n": n}))
                    .collect(),
            );
            let documents = tasks.documents(&repo).expect("its channel");
            let handle = tasks.handle(&repo);
            let _follower = handle.following(FollowKind::Wait, false);
            for _ in 0..3 {
                handle.pass(None).await.expect("a pass");
            }
            until(&moved, &[], || read.load(Ordering::SeqCst) == 3).await;
            sent(&documents, |d| d.as_ref().is_some_and(|d| d["n"] == 3)).await;
            let mut stream = tokio_stream::wrappers::WatchStream::new(documents.clone());
            use tokio_stream::StreamExt;
            let first = stream.next().await.flatten().expect("a document");
            assert_eq!(first["n"], 3, "the newest, alone");
            assert!(documents.has_changed().is_ok());
        });
    }

    /// Three passes each read the document, and the first read ends last,
    /// as a read does on a host under load. Its older document is not sent
    /// after the newer ones, and a subscriber gets the documents in the
    /// order of their state.
    #[test]
    fn a_document_read_that_ends_late_is_not_sent_after_a_newer_one() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/late-read.git");
            let tasks = Fakes::default().tasks(&kit).passes_when_asked();
            let order = Arc::new(Mutex::new(0u64));
            let ended = Arc::new(AtomicUsize::new(0));
            let moved = Moved::default();
            let first = Arc::new(tokio::sync::Notify::new());
            {
                let (order, ended, first) = (order.clone(), ended.clone(), first.clone());
                let moved = moved.clone();
                tasks.documenting(Arc::new(move |_, _| {
                    let (n, began) = {
                        let mut n = locked(&order);
                        *n += 1;
                        (*n, Moment::now())
                    };
                    let (ended, first, moved) = (ended.clone(), first.clone(), moved.clone());
                    Box::pin(async move {
                        if n == 1 {
                            first.notified().await;
                        }
                        ended.fetch_add(1, Ordering::SeqCst);
                        moved.mark();
                        Some((began, serde_json::json!({"at": n.to_string(), "n": n})))
                    })
                }));
            }
            let documents = tasks.documents(&repo).expect("its channel");
            let seen = Arc::new(Mutex::new(Vec::new()));
            let subscriber = {
                let (seen, mut documents) = (seen.clone(), documents.clone());
                tokio::spawn(async move {
                    while documents.changed().await.is_ok() {
                        let n = documents
                            .borrow_and_update()
                            .as_ref()
                            .map(|d| d["n"].clone());
                        locked(&seen).extend(n.and_then(|n| n.as_u64()));
                    }
                })
            };
            let handle = tasks.handle(&repo);
            let _follower = handle.following(FollowKind::Watch, false);
            for _ in 0..3 {
                handle.pass(None).await.expect("a pass");
            }
            until(&moved, &[], || ended.load(Ordering::SeqCst) == 2).await;
            sent(&documents, |d| d.as_ref().is_some_and(|d| d["n"] == 3)).await;
            first.notify_one();
            until(&moved, &[], || ended.load(Ordering::SeqCst) == 3).await;
            settle().await;
            assert_eq!(
                documents.borrow().as_ref().map(|d| d["n"].clone()),
                Some(3.into()),
                "the newest stays"
            );
            let seen = locked(&seen).clone();
            assert!(
                seen.is_sorted() && seen.last() == Some(&3),
                "in order: {seen:?}"
            );
            subscriber.abort();
        });
    }

    /// A read past its bound is answered from the last state: a read whose
    /// reading does not end within `read_for()` is answered as not current,
    /// with when the last reading ended, so `sluice host` answers from the
    /// state it last kept. So is a kept read after a change whose state
    /// read does not end. The look and the state read hold the paused clock
    /// while they run; the test moves the clock past the bound.
    #[test]
    fn a_read_past_its_bound_answers_from_the_held_state() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/slow-reading.git");
            let held = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
            let gate = held.clone();
            let look: InPlay = Arc::new(move |_: &Path| {
                let (blocked, ended) = &*gate;
                let mut b = locked(blocked);
                while *b {
                    b = ended.wait(b).unwrap_or_else(|e| e.into_inner());
                }
                Looked::default()
            });
            let fakes = Fakes::default();
            let tasks =
                Tasks::new(fakes.bind(), look, fakes.state(), kit.tasks()).passes_when_asked();
            let tick = super::super::READ_TICK;
            let first = tasks
                .read(&repo, tick, super::super::read_for(), false)
                .await;
            assert!(first.current, "{first:?}");
            assert!(first.ended.is_some(), "{first:?}");

            tokio::time::advance(tick + Duration::from_secs(1)).await;
            *locked(&held.0) = true;
            let asked = {
                let tasks = tasks.clone();
                let repo = repo.clone();
                tokio::spawn(async move {
                    tasks
                        .read(&repo, tick, super::super::read_for(), false)
                        .await
                })
            };
            settle().await;
            assert!(reading(&tasks, &repo), "a reading is in flight");
            tokio::time::advance(super::super::read_for() + Duration::from_secs(1)).await;
            let answered = asked.await.unwrap();
            assert!(!answered.current, "{answered:?}");
            assert_eq!(answered.ended, first.ended, "the state last kept");
            *locked(&held.0) = false;
            held.1.notify_all();
            // That look ended, read afresh, so that the minute's backstop
            // falls past the bound.
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                !reading(&tasks, &repo)
            })
            .await;
            let fresh = tasks
                .read(&repo, tick, super::super::read_for(), true)
                .await;
            assert!(fresh.current, "{fresh:?}");

            // A change whose state read does not end.
            fakes.state_held.shut();
            tasks.told(&repo);
            let asked = {
                let (tasks, repo) = (tasks.clone(), repo.clone());
                tokio::spawn(async move { tasks.kept(&repo, tick, super::super::read_for()).await })
            };
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 1).await;
            settle().await;
            tokio::time::advance(super::super::read_for() - Duration::from_secs(1)).await;
            settle().await;
            assert!(!asked.is_finished(), "answered within its bound");
            tokio::time::advance(Duration::from_secs(2)).await;
            let answered = asked.await.unwrap();
            assert!(!answered.current, "{answered:?}");
            assert_eq!(answered.ended, fresh.ended, "when it was last read");
            fakes.state_held.open();
        });
    }

    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`:
    /// the host process looks at an idle repository once a minute at most,
    /// and a look asks no remote; a one-shot read past its tick reads by a
    /// look that keeps the refusal of the remote's last ask that stands; a
    /// command's change, a forecast's second ask and the minute's end each
    /// have it looked at again. Under passes when asked, every look is
    /// taken.
    #[test]
    fn an_idle_repository_is_looked_at_once_a_minute() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/idle-looks.git");
            let fakes = Fakes::default();
            let tasks = Tasks::new(
                fakes.bind(),
                fakes.look(Some("origin: 503 Service Unavailable")),
                fakes.state(),
                kit.tasks(),
            );
            let (tick, within) = (Duration::from_millis(50), Duration::from_secs(5));
            let looks = || fakes.seen.looks(&repo);

            tasks.look(&repo);
            until(&fakes.seen.moved, &[], || looks() == 1).await;
            // Within the minute, the host process's look passes it by.
            tasks.look(&repo);
            settle().await;
            assert_eq!(looks(), 1, "no look within the minute");
            // A one-shot read past its tick reads by a look, which keeps the
            // refusal that stands.
            tokio::time::advance(tick).await;
            let read = tasks.read(&repo, tick, within, false).await;
            assert!(read.current, "{read:?}");
            assert_eq!(
                read.refused.as_deref(),
                Some("origin: 503 Service Unavailable")
            );
            assert_eq!(looks(), 2);
            // A command's change has the next reading read it.
            tasks.told(&repo);
            tasks.read(&repo, tick, within, false).await;
            assert_eq!(looks(), 3);
            // So does a forecast's second ask.
            tasks.read(&repo, tick, within, true).await;
            assert_eq!(looks(), 4);
            // A minute after the last reading, the backstop reads it again,
            // with no look of the host process's.
            tokio::time::advance(Duration::from_secs(59)).await;
            settle().await;
            assert_eq!(looks(), 4, "not yet due");
            tokio::time::advance(Duration::from_secs(1)).await;
            until(&fakes.seen.moved, &[], || looks() == 5).await;

            // Under passes when asked, every look is taken.
            let repo = PathBuf::from("/host/idle-looks-asked.git");
            let asked_only = Tasks::new(fakes.bind(), fakes.look(None), fakes.state(), kit.tasks())
                .passes_when_asked();
            asked_only.look(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.looks(&repo) == 1).await;
            asked_only.look(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.looks(&repo) == 2).await;
        });
    }

    /// `rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`:
    /// a look that finds a landing the forge refused held, with nothing
    /// else in play, binds no worker and takes no pass; the minute's
    /// backstop binds the worker, whose pass rounds the branch.
    #[test]
    fn a_held_landing_has_the_backstop_take_a_pass() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/held-landing.git");
            let fakes = Fakes::default();
            let seen = fakes.seen.clone();
            let look: InPlay = Arc::new(move |r: &Path| {
                locked(&seen.looks).push(r.to_path_buf());
                seen.moved.mark();
                Looked {
                    held: true,
                    ..Looked::default()
                }
            });
            let tasks = Tasks::new(fakes.bind(), look, fakes.state(), kit.tasks());
            tasks.look(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.looks(&repo) == 1).await;
            settle().await;
            assert_eq!(fakes.seen.binds(&repo), 0, "the look binds no worker");
            assert_eq!(fakes.seen.passes(&repo), 0, "nor takes a pass");
            tokio::time::advance(Duration::from_secs(59)).await;
            settle().await;
            assert_eq!(fakes.seen.passes(&repo), 0, "within the minute");
            tokio::time::advance(Duration::from_secs(1)).await;
            until(&fakes.seen.moved, &[], || fakes.seen.passes(&repo) == 1).await;
            assert_eq!(fakes.seen.binds(&repo), 1, "the backstop binds it");
            assert_eq!(fakes.seen.looks(&repo), 1, "its reading is the pass");
        });
    }

    /// `each-repositorys-queues-move-apart`: a look whose read of one
    /// repository waits on its remote holds no other repository's look or
    /// worker and no command, and counts as the process busy until it ends,
    /// when it binds that repository's worker where work is in play. A
    /// second look while the first reads joins one reading after it.
    #[test]
    fn a_slow_look_holds_no_command_and_no_other_look() {
        kit::run(crate::kit_setup(), |kit| async move {
            let (slow, quick, other) = (
                PathBuf::from("/host/slow.git"),
                PathBuf::from("/host/quick.git"),
                PathBuf::from("/host/other.git"),
            );
            let fakes = Fakes::default();
            fakes.work.store(true, Ordering::SeqCst);
            let answer = Hold::default();
            answer.shut();
            let reads = Arc::new(AtomicUsize::new(0));
            let (waiting, counted) = (answer.clone(), reads.clone());
            let tasks = Tasks::new(
                fakes.bind(),
                Arc::new(move |r: &Path| {
                    if r == Path::new("/host/slow.git") {
                        counted.fetch_add(1, Ordering::SeqCst);
                        // A remote that does not answer until the test lets it.
                        waiting.wait();
                    }
                    Looked {
                        in_play: true,
                        refused: None,
                        ..Looked::default()
                    }
                }),
                fakes.state(),
                kit.tasks(),
            );
            tasks.look(&slow);
            tasks.look(&quick);
            until(&fakes.seen.moved, &[], || fakes.seen.binds(&quick) == 1).await;
            // A command's ask is answered meanwhile.
            assert!(tasks.handle(&other).pass(None).await.is_ok());
            // A second look while the first still reads reads nothing yet.
            tasks.event(&slow);
            tokio::time::advance(Duration::from_millis(50)).await;
            assert_eq!(reads.load(Ordering::SeqCst), 1);
            assert!(tasks.looking(&slow) && fakes.seen.binds(&slow) == 0);
            assert!(tasks.any(), "a look under way keeps the process");
            answer.open();
            until(&fakes.seen.moved, &[], || fakes.seen.binds(&slow) == 1).await;
            assert!(reads.load(Ordering::SeqCst) <= 2);
            fakes.work.store(false, Ordering::SeqCst);
        });
    }

    /// `one-read-in-flight`: many triggers while a reading is in flight make
    /// one more reading after it, and no third.
    #[test]
    fn triggers_during_a_reading_make_one_more() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/joined.git");
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let _watch = tasks.handle(&repo).follow(FollowKind::Run);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || tasks.holds(&repo)).await;
            fakes.held.shut();
            tasks.handle(&repo).wake();
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                reading(&tasks, &repo)
            })
            .await;
            let before = fakes.seen.passes(&repo);
            for _ in 0..5 {
                tasks.handle(&repo).wake();
                tasks.event(&repo);
            }
            // The scheduler takes each trigger while the pass is in flight.
            settle().await;
            fakes.held.open();
            until(&fakes.seen.moved, &[], || {
                fakes.seen.passes(&repo) == before + 2
            })
            .await;
            tokio::time::sleep(Duration::from_millis(500)).await;
            assert_eq!(fakes.seen.passes(&repo), before + 2, "no third");
        });
    }

    /// `one-read-in-flight`: a binding makes a reading due, and a
    /// command's pass asked while the worker binds is that reading, so no
    /// second pass follows it. The binding waits at a gate until the
    /// scheduler took the command's pass, so the pass is queued as the
    /// binding lands, as a round's command is in
    /// `a_refresh_is_answered_while_a_pass_is_in_flight`.
    #[test]
    fn a_pass_asked_as_its_worker_binds_is_the_bindings_reading() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/bound.git");
            let fakes = Fakes::default();
            let gate = Hold::default();
            gate.shut();
            let bind: Bind = {
                let (bind, gate) = (fakes.bind(), gate.clone());
                Arc::new(move |r: &Path| {
                    gate.wait();
                    bind(r)
                })
            };
            let tasks = Tasks::new(bind, fakes.look(None), fakes.state(), kit.tasks());
            let wakes = tasks.wakes();
            let handle = tasks.handle(&repo);
            let round = tokio::spawn(async move { handle.pass(None).await });
            // The scheduler takes the hold and the pass while the binding
            // waits at its gate.
            settle().await;
            assert_eq!(
                wakes.jobs.load(Ordering::SeqCst),
                2,
                "the hold and the pass"
            );
            assert_eq!(fakes.seen.binds(&repo), 0, "the binding waits");
            gate.open();
            round.await.unwrap().expect("the pass asked");
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                !tasks.holds(&repo) && !reading(&tasks, &repo)
            })
            .await;
            assert_eq!(fakes.seen.passes(&repo), 1, "the one pass asked");
        });
    }

    /// A follower is told of each pass begun after it came, each report
    /// kept for it while it reads none, so a command that followed before
    /// it submitted hears of the pass its submit started however late it
    /// reads; a pass that ended before it came is not told. The pass's
    /// number is the one its report carries, which a wait's step that ends
    /// the wait names once no reading is in flight.
    #[test]
    fn a_follower_is_told_of_each_pass_begun_after_it_came() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/followed.git");
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit).passes_when_asked();
            let handle = tasks.handle(&repo);
            let first = handle.pass(None).await.expect("a pass");
            let mut follower = handle.follow(FollowKind::Run);
            let second = handle.pass(None).await.expect("a pass");
            let third = handle.pass(None).await.expect("a pass");
            assert_eq!((first.pass, second.pass, third.pass), (1, 2, 3), "numbered");
            let told = (follower.next().await, follower.next().await);
            assert_eq!(
                (told.0.map(|r| r.pass), told.1.map(|r| r.pass)),
                (Some(2), Some(3)),
                "each pass after it came, and not the one before"
            );
            assert_eq!(tasks.settled(&repo, Duration::from_secs(1)).await, Some(3));
        });
    }

    /// A worker that finds its repository gone at its next work is held no
    /// longer, and its followers get the document that says the repository
    /// is gone. A git folder made again at the repository's path by a round
    /// that writes its records there holds no repository.
    #[test]
    fn a_worker_that_finds_its_repository_gone_says_so() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/worker-gone.git");
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit).passes_when_asked();
            let mut documents = tasks.documents(&repo).expect("its channel");
            let handle = tasks.handle(&repo);
            let _follower = handle.following(FollowKind::Watch, false);
            handle.pass(None).await.expect("a pass");
            fakes.gone.store(true, Ordering::SeqCst);
            assert!(
                handle.pass(None).await.is_err(),
                "no pass of a gone repository"
            );
            let still = Still::hold();
            documents
                .wait_for(|d| d.as_ref().is_some_and(|d| d["gone"] == true))
                .await
                .expect("the document that says it is gone");
            drop(still);
            assert!(!tasks.holds(&repo));

            let git = kit.state().join("repo/.git");
            std::fs::create_dir_all(git.join("objects")).unwrap();
            std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            assert!(!crate::profiles::repository_gone(&git));
            std::fs::remove_dir_all(&git).unwrap();
            std::fs::create_dir_all(git.join("sluice/main")).unwrap();
            std::fs::write(git.join("sluice/main/branch.lock"), "").unwrap();
            assert!(
                crate::profiles::repository_gone(&git),
                "a folder made again"
            );
        });
    }

    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`:
    /// another process writes the records, and a file event under a
    /// repository that no worker holds has it read; its followers get the
    /// document read after that reading, with no command and no timer.
    #[test]
    fn an_event_has_the_repository_read_for_its_followers() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = PathBuf::from("/host/evented.git");
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let read = Arc::new(AtomicUsize::new(0));
            let (n, moved) = (read.clone(), fakes.seen.moved.clone());
            tasks.documenting(Arc::new(move |_, _| {
                let (i, began) = (n.fetch_add(1, Ordering::SeqCst) + 1, Moment::now());
                moved.mark();
                Box::pin(
                    async move { Some((began, serde_json::json!({"at": i.to_string(), "n": i}))) },
                )
            }));
            let documents = tasks.documents(&repo).expect("its channel");
            let _follower = tasks.handle(&repo).following(FollowKind::Watch, false);
            // The watch's opening reads it: once no reading is in flight and
            // each reading's document is read, nothing more is due.
            let settled = || {
                let passes = fakes.seen.passes(&repo);
                passes > 0 && !reading(&tasks, &repo) && read.load(Ordering::SeqCst) == passes
            };
            until(&fakes.seen.moved, &[(&tasks, &repo)], settled).await;
            let before = fakes.seen.passes(&repo);
            tasks.event(&repo);
            until(&fakes.seen.moved, &[], || {
                read.load(Ordering::SeqCst) == before + 1
            })
            .await;
            assert_eq!(fakes.seen.passes(&repo), before + 1, "the event's reading");
            let newest = serde_json::Value::from(before + 1);
            sent(&documents, |d| d.as_ref().is_some_and(|d| d["n"] == newest)).await;
        });
    }

    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`:
    /// a branch moves on disk and its one report is withheld: the
    /// repository's followers get the document read at the minute, with no
    /// event and no command, and no sooner. In the minutes after, where
    /// nothing moved, each look reads no document. The files are real ones,
    /// which nothing watches here.
    #[test]
    fn a_lost_report_of_a_moved_branch_is_made_up_for_at_the_minute() {
        kit::run(crate::kit_setup(), |kit| async move {
            let repo = kit.state().join("lost.git");
            std::fs::create_dir_all(repo.join("refs/heads")).unwrap();
            // As git writes a ref: whole, in the place of the one before.
            let moves = |to: &str| {
                let lock = repo.join("refs/heads/main.lock");
                std::fs::write(&lock, format!("{}\n", to.repeat(40))).unwrap();
                std::fs::rename(&lock, repo.join("refs/heads/main")).unwrap();
            };
            moves("a");
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let read = Arc::new(AtomicUsize::new(0));
            let (n, moved) = (read.clone(), fakes.seen.moved.clone());
            tasks.documenting(Arc::new(move |repository, _| {
                let main = std::fs::read_to_string(repository.join("refs/heads/main")).unwrap();
                n.fetch_add(1, Ordering::SeqCst);
                let began = Moment::now();
                moved.mark();
                Box::pin(async move { Some((began, serde_json::json!({"main": main.trim()}))) })
            }));
            tasks.watched(&repo);
            let documents = tasks.documents(&repo).expect("its channel");
            let _watch = tasks.handle(&repo).follow(FollowKind::Watch);
            let main_is = |to: &str| {
                let main = serde_json::Value::from(to.repeat(40));
                let documents = documents.clone();
                async move {
                    sent(&documents, |d| {
                        d.as_ref().is_some_and(|d| d["main"] == main)
                    })
                    .await
                }
            };
            main_is("a").await;
            settled().await;
            let (looks, documented) = (fakes.seen.looks(&repo), read.load(Ordering::SeqCst));

            moves("b");
            tokio::time::advance(super::super::IDLE_READ - Duration::from_secs(1)).await;
            settled().await;
            assert_eq!(
                fakes.seen.looks(&repo),
                looks,
                "looked at within the minute"
            );
            assert_eq!(read.load(Ordering::SeqCst), documented);
            tokio::time::advance(Duration::from_secs(1)).await;
            main_is("b").await;
            settled().await;
            assert_eq!(read.load(Ordering::SeqCst), documented + 1);

            for minute in 2..=4 {
                tokio::time::advance(super::super::IDLE_READ).await;
                settled().await;
                assert_eq!(fakes.seen.looks(&repo), looks + minute, "the minute's look");
                assert_eq!(
                    read.load(Ordering::SeqCst),
                    documented + 1,
                    "a look read the document where nothing moved"
                );
            }
            assert_eq!(fakes.seen.binds(&repo), 0);
        });
    }

    /// `a-read-of-sluice-changes-nothing`: a one-shot read of a repository
    /// the host holds no task of makes none, and says the host has not read
    /// it; one of a repository whose last reading covers every change is
    /// answered from that reading at once, current, and no reading begins
    /// for it.
    #[test]
    fn a_kept_reading_makes_no_reading_and_no_task() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let (tick, within) = (Duration::from_millis(300), Duration::from_secs(1));
            let unheld = PathBuf::from("/host/unheld.git");
            let read = tasks.kept(&unheld, tick, within).await;
            assert!(!read.current && read.ended.is_none(), "{read:?}");
            assert!(
                !locked(&tasks.0.repos).contains_key(&unheld),
                "a read made a task"
            );
            settled().await;
            assert!(fakes.seen.looks(&unheld) == 0, "a read made a look");

            let repo = PathBuf::from("/host/held.git");
            tasks.look(&repo);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.looks(&repo) == 1 && !reading(&tasks, &repo)
            })
            .await;
            let read = tasks.kept(&repo, tick, within).await;
            assert!(read.current && read.ended.is_some(), "{read:?}");
            settle().await;
            assert_eq!(fakes.seen.looks(&repo), 1, "a read made a look");
            assert!(!reading(&tasks, &repo), "a read began a reading");
            assert_eq!(fakes.seen.binds(&repo), 0);
        });
    }

    /// `repo` looked at once, with nothing in play, and that look ended.
    async fn looked_at(fakes: &Fakes, tasks: &Tasks, repo: &Path) {
        tasks.look(repo);
        until(&fakes.seen.moved, &[(tasks, repo)], || {
            fakes.seen.looks(repo) == 1 && !reading(tasks, repo)
        })
        .await;
    }

    /// A one-shot read of `repo` asked now, within `read_for()`, asked by
    /// the time this returns.
    async fn asked(tasks: &Tasks, repo: &Path) -> JoinHandle<Reading> {
        let (tasks, repo) = (tasks.clone(), repo.to_path_buf());
        let read = tokio::spawn(async move {
            tasks
                .kept(&repo, super::super::READ_TICK, super::super::read_for())
                .await
        });
        settle().await;
        read
    }

    /// A state read that records each of its reads as it begins and ends
    /// each at one permit sent on the channel.
    fn permitted(seen: &Seen) -> (std::sync::mpsc::Sender<()>, StateRead) {
        let (permit, permits) = std::sync::mpsc::channel::<()>();
        let (seen, permits) = (seen.clone(), Mutex::new(permits));
        let state: StateRead = Arc::new(move |r: &Path| {
            locked(&seen.states).push(r.to_path_buf());
            seen.moved.mark();
            let _ = locked(&permits).recv();
            Ok(())
        });
        (permit, state)
    }

    /// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`:
    /// a read that comes after a command told of a change waits for the
    /// state read of that change, starts no look, and is answered as
    /// current once the state read ends.
    #[test]
    fn a_kept_reading_waits_for_a_changes_state_read() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/changed.git");
            looked_at(&fakes, &tasks, &repo).await;
            fakes.state_held.shut();
            tasks.told(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 1).await;
            let waiting = asked(&tasks, &repo).await;
            assert!(!waiting.is_finished(), "the read did not wait");
            fakes.state_held.open();
            let read = waiting.await.unwrap();
            assert!(read.current && read.ended.is_some(), "{read:?}");
            settled().await;
            assert_eq!(fakes.seen.looks(&repo), 1, "a look for the read");
            assert_eq!(fakes.seen.states(&repo), 1, "a state read for the read");
        });
    }

    /// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`:
    /// a read asked after one change, with a second told of before the
    /// first's state read ends, is answered when that state read ends, and
    /// before the second one does.
    #[test]
    fn a_read_waits_for_no_change_after_its_ask() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let (permit, state) = permitted(&fakes.seen);
            let tasks = Tasks::new(fakes.bind(), fakes.look(None), state, kit.tasks());
            let repo = PathBuf::from("/host/changing.git");
            looked_at(&fakes, &tasks, &repo).await;
            tasks.told(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 1).await;
            let first = asked(&tasks, &repo).await;
            tasks.told(&repo);
            let second = asked(&tasks, &repo).await;
            assert!(!first.is_finished() && !second.is_finished());

            permit.send(()).unwrap();
            let read = first.await.unwrap();
            assert!(read.current, "{read:?}");
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 2).await;
            settle().await;
            assert!(!second.is_finished(), "it waits for its own change");
            permit.send(()).unwrap();
            assert!(second.await.unwrap().current);
        });
    }

    /// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`:
    /// with a pass in flight that does not end, a change told of has its
    /// state read once, beside the pass, and a read after it is answered as
    /// current while the pass is still in flight.
    #[test]
    fn a_changes_state_is_read_beside_the_pass_in_flight() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            fakes.held.shut();
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/passing.git");
            tasks.handle(&repo).wake();
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                tasks.holds(&repo) && reading(&tasks, &repo)
            })
            .await;
            tasks.told(&repo);
            let read = tasks
                .kept(&repo, super::super::READ_TICK, super::super::read_for())
                .await;
            assert!(read.current && read.ended.is_some(), "{read:?}");
            assert_eq!(fakes.seen.states(&repo), 1);
            assert!(reading(&tasks, &repo), "the pass is still in flight");
            assert_eq!(fakes.seen.passes(&repo), 0);
            assert_eq!(fakes.seen.looks(&repo), 0);
            fakes.held.open();
        });
    }

    /// `one-read-in-flight@46e5af6765be`: with the read of one change's
    /// state in flight, five more changes told of make one more state read
    /// after it, and no third; a read asked after the last is answered once
    /// the second ends.
    #[test]
    fn changes_during_a_state_read_make_one_more() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let (permit, state) = permitted(&fakes.seen);
            let tasks = Tasks::new(fakes.bind(), fakes.look(None), state, kit.tasks());
            let repo = PathBuf::from("/host/changes.git");
            looked_at(&fakes, &tasks, &repo).await;
            tasks.told(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 1).await;
            for _ in 0..5 {
                tasks.told(&repo);
            }
            let read = asked(&tasks, &repo).await;
            assert_eq!(fakes.seen.states(&repo), 1, "one in flight");
            permit.send(()).unwrap();
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 2).await;
            settle().await;
            assert!(!read.is_finished(), "answered from the first");
            permit.send(()).unwrap();
            assert!(read.await.unwrap().current);
            settled().await;
            assert_eq!(fakes.seen.states(&repo), 2, "no third");
        });
    }

    /// A state read that fails ends the wait of the read it would have
    /// answered at once, not at its bound, as not current and with when the
    /// repository was last read; the next change's state read answers as
    /// current again.
    #[test]
    fn a_failed_state_read_ends_the_reads_wait() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/unread.git");
            looked_at(&fakes, &tasks, &repo).await;
            let last = tasks.last_reading(&repo).ended;
            fakes.state_fails.store(true, Ordering::SeqCst);
            fakes.state_held.shut();
            tasks.told(&repo);
            let began = Instant::now();
            let waiting = asked(&tasks, &repo).await;
            assert!(!waiting.is_finished(), "the read did not wait");
            fakes.state_held.open();
            let read = waiting.await.unwrap();
            assert!(!read.current, "{read:?}");
            assert_eq!(read.ended, last, "when it was last read");
            assert!(
                began.elapsed() < super::super::read_for(),
                "answered at its bound"
            );

            fakes.state_fails.store(false, Ordering::SeqCst);
            tasks.told(&repo);
            assert!(asked(&tasks, &repo).await.await.unwrap().current);
            assert_eq!(fakes.seen.states(&repo), 2);
        });
    }

    /// `a-read-of-sluice-changes-nothing@0da3064ddbf7`: a worker holds a
    /// repository with work in play. Between two of its ticks a watch
    /// opens, and a wait takes a step and then ends: each reading they make
    /// is a look, and no pass begins until the worker's next tick.
    #[test]
    fn a_reads_reading_is_a_look_and_runs_no_round() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/read-in-play.git");
            tasks.handle(&repo).wake();
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) == 1 && !reading(&tasks, &repo)
            })
            .await;
            let (passes, looks) = (fakes.seen.passes(&repo), fakes.seen.looks(&repo));
            let still = Still::hold();
            let watch = tasks.handle(&repo).follow(FollowKind::Watch);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.looks(&repo) == looks + 1 && !reading(&tasks, &repo)
            })
            .await;
            let within = Duration::from_secs(1);
            // A wait's step, and its end.
            for n in 2..=3 {
                let read = tasks.read(&repo, Duration::ZERO, within, false).await;
                assert!(read.current, "{read:?}");
                assert_eq!(fakes.seen.looks(&repo), looks + n, "a look");
            }
            assert_eq!(fakes.seen.passes(&repo), passes, "a pass before the tick");
            drop(still);
            tokio::time::advance(tick(true)).await;
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) == passes + 1
            })
            .await;
            drop(watch);
        });
    }

    /// `a-read-of-sluice-changes-nothing`: a watch of a repository that a
    /// watch made the task of, with work in play, has it looked at alone,
    /// and binds no worker; once a change notes it, its work binds the
    /// worker, which passes.
    #[test]
    fn a_watch_of_an_unserved_repository_takes_looks_alone() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/watched.git");
            tasks.watched(&repo);
            let _watch = tasks.handle(&repo).follow(FollowKind::Watch);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.looks(&repo) > 0 && !reading(&tasks, &repo)
            })
            .await;
            for _ in 0..5 {
                tokio::time::advance(tick(true)).await;
                settled().await;
            }
            assert_eq!(fakes.seen.binds(&repo), 0, "a watch bound a worker");
            assert!(fakes.seen.passes(&repo) == 0, "a watch took a pass");
            let looks = fakes.seen.looks(&repo);
            assert!(looks >= 2, "{looks} looks");

            tasks.served(&repo);
            tokio::time::advance(tick(true)).await;
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) > 0
            })
            .await;
            assert_eq!(fakes.seen.binds(&repo), 1);
        });
    }

    /// `one-sluice-serves-every-repository-on-a-host@c122dfd48228`: a
    /// repository that a scan lists no more goes on to the end of what is
    /// in play there, on the worker that held it. Its scheduler then ends:
    /// ten minutes of scans, file events and freed parts, with new work
    /// submitted there, look at it, bind it and pass it no more. Listed
    /// again, it is served again.
    #[test]
    fn a_repository_served_no_longer_ends_what_is_in_play_and_is_read_no_more() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/taken-off.git");
            tasks.serve(std::slice::from_ref(&repo));
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) > 0 && !reading(&tasks, &repo)
            })
            .await;

            tasks.serve(&[]);
            for _ in 0..3 {
                let passes = fakes.seen.passes(&repo);
                tokio::time::advance(tick(false)).await;
                settled().await;
                assert!(fakes.seen.passes(&repo) > passes, "its work stopped");
            }
            assert_eq!(fakes.seen.binds(&repo), 1);
            assert!(tasks.holds(&repo));

            fakes.work.store(false, Ordering::SeqCst);
            tokio::time::advance(tick(false)).await;
            settled().await;
            assert!(!tasks.holds(&repo));
            assert!(locked(&tasks.0.repos).is_empty(), "its scheduler lives");
            assert!(!tasks.any());

            let read = |f: &Fakes| {
                (
                    f.seen.looks(&repo),
                    f.seen.binds(&repo),
                    f.seen.passes(&repo),
                )
            };
            let before = read(&fakes);
            fakes.work.store(true, Ordering::SeqCst);
            for _ in 0..10 {
                tasks.serve(&[]);
                tasks.event(&repo);
                tasks.owed(&repo);
                tokio::time::advance(Duration::from_secs(60)).await;
                settled().await;
            }
            assert_eq!(read(&fakes), before, "read once it was let go");

            tasks.serve(std::slice::from_ref(&repo));
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) > before.2
            })
            .await;
        });
    }

    /// A repository that a scan lists no more while a change's state is
    /// read there keeps its scheduler until that read ends, so a read that
    /// waits for the change is answered from it
    /// (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`).
    /// The scheduler then ends.
    #[test]
    fn a_repository_served_no_longer_ends_its_state_read_first() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/told-then-off.git");
            tasks.serve(std::slice::from_ref(&repo));
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.looks(&repo) > 0 && !reading(&tasks, &repo)
            })
            .await;
            fakes.state_held.shut();
            tasks.told(&repo);
            until(&fakes.seen.moved, &[], || fakes.seen.states(&repo) == 1).await;

            tasks.serve(&[]);
            settle().await;
            assert!(
                locked(&tasks.0.repos).contains_key(&repo),
                "its scheduler ended during the state read"
            );
            let waiting = asked(&tasks, &repo).await;
            assert!(!waiting.is_finished(), "the read did not wait");
            fakes.state_held.open();
            assert!(waiting.await.unwrap().current);

            tasks.serve(&[]);
            settled().await;
            assert!(locked(&tasks.0.repos).is_empty(), "its scheduler lives");
        });
    }

    /// A watch of a repository that the host serves no longer goes on,
    /// told nothing of a repository gone: once nothing is in play its
    /// worker is let go, and new work there is looked at and binds none.
    /// The scheduler ends once the watch does.
    #[test]
    fn a_watch_of_a_repository_served_no_longer_goes_on_by_looks() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            fakes.work.store(true, Ordering::SeqCst);
            let tasks = fakes.tasks(&kit);
            let repo = PathBuf::from("/host/watched-off.git");
            tasks.serve(std::slice::from_ref(&repo));
            let documents = tasks.documents(&repo).expect("its channel");
            let watch = tasks.handle(&repo).follow(FollowKind::Watch);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                fakes.seen.passes(&repo) > 0 && !reading(&tasks, &repo)
            })
            .await;

            tasks.serve(&[]);
            fakes.work.store(false, Ordering::SeqCst);
            tokio::time::advance(tick(true)).await;
            settled().await;
            assert!(!tasks.holds(&repo), "the watch kept its worker");

            let (binds, passes) = (fakes.seen.binds(&repo), fakes.seen.passes(&repo));
            let looks = fakes.seen.looks(&repo);
            fakes.work.store(true, Ordering::SeqCst);
            tasks.event(&repo);
            for _ in 0..5 {
                tasks.serve(&[]);
                tokio::time::advance(tick(true)).await;
                settled().await;
            }
            assert!(fakes.seen.looks(&repo) > looks, "the watch saw nothing");
            assert_eq!(fakes.seen.binds(&repo), binds, "new work bound a worker");
            assert_eq!(fakes.seen.passes(&repo), passes, "new work was passed");
            assert!(
                documents
                    .borrow()
                    .as_ref()
                    .is_none_or(|d| d["gone"] != true),
                "told it is gone"
            );
            assert!(documents.has_changed().is_ok(), "its channel closed");

            drop(watch);
            drop(documents);
            tasks.serve(&[]);
            settled().await;
            assert!(locked(&tasks.0.repos).is_empty(), "its scheduler lives");
        });
    }

    /// A watch's folder is read each second only while work is in play
    /// (`an-idle-tick-starts-no-process@a6aea1a5c1c6`,
    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`):
    /// a watch of a repository no change noted, with nothing in play, has
    /// it looked at as the watch opens, then once at the minute's
    /// backstop, and at each file event; its document is read at the
    /// opening and after the event alone. On 2026-12-04, chuck-herdr-alpha's
    /// `sluice host` looked at each of four repositories herdr's plugin
    /// watched again the moment its last look ended, and read each one's
    /// overview after each look: about seven cores, with nothing queued.
    #[test]
    fn a_watched_idle_repository_is_read_at_its_opening_and_its_events_alone() {
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let read = Arc::new(AtomicUsize::new(0));
            let (n, moved) = (read.clone(), fakes.seen.moved.clone());
            tasks.documenting(Arc::new(move |_, _| {
                let (i, began) = (n.fetch_add(1, Ordering::SeqCst) + 1, Moment::now());
                moved.mark();
                Box::pin(async move { Some((began, serde_json::json!({"at": i.to_string()}))) })
            }));
            let repo = PathBuf::from("/host/idle-watched.git");
            tasks.watched(&repo);
            let _documents = tasks.documents(&repo).expect("its channel");
            let _watch = tasks.handle(&repo).follow(FollowKind::Watch);
            until(&fakes.seen.moved, &[], || read.load(Ordering::SeqCst) > 0).await;
            settled().await;
            let looks = fakes.seen.looks(&repo);
            let documents = read.load(Ordering::SeqCst);

            for _ in 0..10 {
                tokio::time::advance(tick(true)).await;
                settled().await;
            }
            assert_eq!(
                fakes.seen.looks(&repo),
                looks,
                "looked at again within the minute, nothing in play"
            );
            assert_eq!(read.load(Ordering::SeqCst), documents);

            tokio::time::advance(IDLE_ASK_TEST).await;
            settled().await;
            assert_eq!(fakes.seen.looks(&repo), looks + 1, "the minute's backstop");
            assert_eq!(
                read.load(Ordering::SeqCst),
                documents,
                "the backstop's look read the document"
            );

            tasks.event(&repo);
            until(&fakes.seen.moved, &[(&tasks, &repo)], || {
                read.load(Ordering::SeqCst) == documents + 1 && !reading(&tasks, &repo)
            })
            .await;
            settled().await;
            assert_eq!(fakes.seen.looks(&repo), looks + 2, "the event's look");
            assert_eq!(read.load(Ordering::SeqCst), documents + 1);
            assert_eq!(fakes.seen.binds(&repo), 0);
        });
    }

    /// A repository's worker whose passes are the core's rounds of `main`
    /// over the fakes `f`, on `clock`, as the host `peer`: work is in play while
    /// the branch has any; each pass marks `moved`.
    struct Rounds {
        f: Arc<sluice_fakes::Fakes>,
        moved: Moved,
        clock: Box<dyn Clock + Send>,
        peer: sluice_core::Peer,
    }

    impl Rounds {
        fn sluice(&self) -> Sluice<'_> {
            Sluice::new(self.f.seams(), &*self.clock).as_peer(self.peer.clone())
        }
    }

    impl Worker for Rounds {
        fn in_play(&mut self) -> bool {
            self.sluice().in_play("main").unwrap_or(true)
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: Duration,
        ) -> Result<Report, String> {
            let s = self.sluice();
            let round = s.round("main").map_err(|e| format!("{e:#}"));
            self.moved.mark();
            round?;
            Ok(Report {
                in_play: s.in_play("main").unwrap_or(true),
                ..Report::default()
            })
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            (Ok(serde_json::Value::Null), self.in_play())
        }

        fn gone(&mut self) -> bool {
            false
        }
    }

    use sluice_seams::Rev;

    /// The count's GitHub, over the fakes' world: the file standing for its
    /// API, and its git as the pull request driver reaches it, which holds
    /// each open pull request's branch and `refs/pull/<n>/head` at its
    /// head and serves each head by its id. Each fetch of one of its refs
    /// is a call to the remote, counted.
    struct GitHub {
        world: sluice_fakes::World,
        forge: Arc<crate::profiles::github::fake::FileForge>,
        /// The host's own refs the driver fetched into.
        own: Mutex<BTreeMap<String, Rev>>,
        calls: AtomicUsize,
    }

    /// The address of the count's repository on GitHub.
    const GITHUB: &str = "https://github.com/o/r.git";

    impl GitHub {
        /// What GitHub's git holds at `name`: an open pull request's
        /// branch, or a pull request's `refs/pull/<n>/head`.
        fn on_github(&self, name: &str) -> anyhow::Result<Option<Rev>> {
            let pulls = self.forge.held()?.pulls;
            let pull = match name.strip_prefix("refs/heads/") {
                Some(branch) => pulls.iter().find(|p| p.open && p.head_ref == branch),
                None => {
                    let n = name
                        .strip_prefix("refs/pull/")
                        .and_then(|s| s.strip_suffix("/head"))
                        .and_then(|n| n.parse::<u64>().ok());
                    pulls.iter().find(|p| Some(p.number) == n)
                }
            };
            Ok(pull.map(|p| Rev::new(&p.head)))
        }
    }

    impl crate::profiles::github::request_refs::RequestRefs for GitHub {
        fn held_by_branch(&self, _: &str, _: &Rev) -> anyhow::Result<bool> {
            Ok(false)
        }

        fn remote_url(&self, remote: &str) -> anyhow::Result<String> {
            match remote {
                "origin" => Ok(GITHUB.into()),
                other => anyhow::bail!("no remote {other}"),
            }
        }

        fn default_branch(&self) -> anyhow::Result<Option<String>> {
            Ok(self.world.head().map(|(name, _)| name))
        }

        fn branch_names(&self) -> anyhow::Result<Vec<String>> {
            Ok(self.world.branches())
        }

        fn messages(&self, tip: &Rev, head: &Rev) -> anyhow::Result<Vec<String>> {
            let mut out = Vec::new();
            let mut at = Some(head.clone());
            while let Some(rev) = at.filter(|r| r != tip) {
                out.push(self.world.message(&rev));
                at = self.world.parents(&rev).first().cloned();
            }
            out.reverse();
            Ok(out)
        }

        fn remote(
            &self,
            remote: &str,
        ) -> anyhow::Result<Box<dyn crate::profiles::github::request_refs::ForgeRefs + '_>>
        {
            self.remote_url(remote)?;
            Ok(Box::new(GitHubsGit(self)))
        }
    }

    /// GitHub's git as the pull request driver fetches from it.
    struct GitHubsGit<'a>(&'a GitHub);

    impl crate::profiles::github::request_refs::ForgeRefs for GitHubsGit<'_> {
        fn name(&self) -> &str {
            "origin"
        }

        fn read_ref(&self, name: &str) -> anyhow::Result<Option<Rev>> {
            Ok(locked(&self.0.own).get(name).cloned())
        }

        fn fetch_ref(&self, src: &str, dst: &str) -> anyhow::Result<Option<Rev>> {
            self.0.calls.fetch_add(1, Ordering::SeqCst);
            let got = self.0.on_github(src)?;
            if let Some(rev) = &got {
                locked(&self.0.own).insert(dst.into(), rev.clone());
            }
            Ok(got)
        }

        fn fetch_commit(&self, rev: &Rev, dst: &str) -> anyhow::Result<Option<Rev>> {
            self.0.calls.fetch_add(1, Ordering::SeqCst);
            if !self.0.forge.held()?.pulls.iter().any(|p| p.head == rev.0) {
                return Ok(None);
            }
            locked(&self.0.own).insert(dst.into(), rev.clone());
            Ok(Some(rev.clone()))
        }

        fn push_branch(&self, _: &Rev, _: &str, _: Option<&Rev>) -> anyhow::Result<()> {
            unreachable!("the count pushes no session's branch")
        }
    }

    /// The driver seam as the host binds it: a pull request's place,
    /// `pull/<n>`, to the pull request driver, and every other to the
    /// fakes'.
    struct Drivers<'a> {
        sessions: &'a dyn sluice_seams::Driver,
        pulls: &'a crate::profiles::github::pulls::Pulls,
    }

    impl sluice_seams::Driver for Drivers<'_> {
        fn session(&self, worktree: &str) -> anyhow::Result<sluice_seams::Session> {
            match crate::profiles::github::pulls::number(worktree) {
                Some(_) => self.pulls.session(worktree),
                None => self.sessions.session(worktree),
            }
        }

        fn recipient(&self, folder: &str) -> anyhow::Result<Option<sluice_seams::Submitter>> {
            self.sessions.recipient(folder)
        }

        fn named(&self, branch: &str) -> anyhow::Result<sluice_seams::Submitter> {
            self.sessions.named(branch)
        }

        fn notify(&self, n: &sluice_seams::Notification) -> anyhow::Result<sluice_seams::Delivery> {
            match crate::profiles::github::pulls::number(&n.to.worktree) {
                Some(_) => self.pulls.notify(n),
                None => self.sessions.notify(n),
            }
        }
    }

    /// The host the count's passes and waits run on, over the fakes: what
    /// a pass and a wait read of it, and nothing else.
    struct Here(sluice_fakes::World);

    impl crate::exec::Host for Here {
        fn reserved(&self) -> usize {
            0
        }
        fn programs(&self) -> anyhow::Result<crate::programs::Programs> {
            unreachable!("the count runs no program")
        }
        fn host_process(&self) -> &dyn crate::host_process::HostProcess {
            unreachable!("the count's host process is its scheduler")
        }
        fn worktree(&self, dir: &str) -> anyhow::Result<String> {
            Ok(dir.into())
        }
        fn lock_sessions(&self) -> anyhow::Result<Box<dyn std::any::Any>> {
            unreachable!("the count begins no session")
        }
        fn begin_session(
            &self,
            _: &dyn std::any::Any,
            _: &crate::sessions::SessionRun,
        ) -> anyhow::Result<()> {
            unreachable!("the count begins no session")
        }
        fn end_session(&self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn session_tasks(&self, _: &str, _: &[sluice_seams::TaskProgress]) -> anyhow::Result<()> {
            Ok(())
        }
        fn run_dir(&self, _: &sluice_seams::RunHandle) -> Option<PathBuf> {
            None
        }
        fn end_run(&self, _: &sluice_seams::RunHandle) -> anyhow::Result<()> {
            Ok(())
        }
        fn revision(&self, _: &str) -> anyhow::Result<Option<String>> {
            Ok(None)
        }
        fn name(&self) -> String {
            "a".into()
        }
        fn repository(&self) -> anyhow::Result<String> {
            Ok(UNDER_LOAD.into())
        }
        fn repository_gone(&self, _: &str) -> bool {
            false
        }
        fn tips(&self) -> anyhow::Result<Vec<Rev>> {
            Ok(vec![self.0.tip("main")])
        }
        fn holds_policy(&self, _: &[Rev]) -> anyhow::Result<bool> {
            Ok(true)
        }
        fn default_branch(&self) -> anyhow::Result<Option<sluice_core::overview::OrderFrom>> {
            Ok(None)
        }
    }

    /// The repository the count loads.
    const UNDER_LOAD: &str = "/host/under-load.git";

    /// The count's remote as the fakes reach it through the host's own
    /// fetcher: each call it made, when it began and ended, and, where a
    /// test sets them, how long each call takes and the words each is
    /// refused with.
    #[derive(Default)]
    struct Remote {
        calls: Mutex<Vec<(tokio::time::Instant, tokio::time::Instant)>>,
        takes: Mutex<Duration>,
        refusing: Mutex<Option<String>>,
    }

    impl Remote {
        /// One call, `call` the fakes' own: it takes its time on tokio's
        /// clock, on the thread of the pass that made it, and is refused
        /// where the remote refuses.
        fn call(&self, call: &mut dyn FnMut() -> anyhow::Result<()>) -> anyhow::Result<()> {
            let began = tokio::time::Instant::now();
            let takes = *locked(&self.takes);
            if !takes.is_zero() {
                tokio::runtime::Handle::current().block_on(tokio::time::sleep(takes));
            }
            let refused = locked(&self.refusing).clone();
            let answer = match refused {
                Some(said) => Err(sluice_seams::ReadRefused {
                    remote: "origin".into(),
                    asked: "every branch and sluice's records".into(),
                    said,
                    note: None,
                }
                .into()),
                None => call(),
            };
            locked(&self.calls).push((began, tokio::time::Instant::now()));
            answer
        }

        fn made(&self) -> usize {
            locked(&self.calls).len()
        }
    }

    /// The repository under load as the host process holds it over the
    /// fakes: the fakes, each call to their remote made through a fetcher
    /// of the host's own; its pull request driver over the fakes' GitHub;
    /// the host its passes and waits run on; this host as its peers name
    /// it; and what its passes keep. `moved` moves at each pass.
    struct UnderLoad {
        f: sluice_fakes::Fakes,
        remote: Arc<Remote>,
        github: Arc<GitHub>,
        pulls: crate::profiles::github::pulls::Pulls,
        here: Here,
        peer: sluice_core::Peer,
        kept: Mutex<pass::Kept>,
        passes: AtomicUsize,
        moved: Moved,
    }

    impl UnderLoad {
        /// `body` given a sluice over the repository, as this host's peer,
        /// its driver the host's, reading every branch as the host holds
        /// it where `held`.
        fn with<T>(&self, held: bool, body: impl FnOnce(&Sluice<'_>) -> T) -> T {
            let seams = self.f.seams();
            let drivers = Drivers {
                sessions: seams.driver,
                pulls: &self.pulls,
            };
            let s = Sluice::new(
                sluice_core::Seams {
                    driver: &drivers,
                    ..seams
                },
                &self.f.clock,
            )
            .as_peer(self.peer.clone());
            match held {
                true => body(&s.holding()),
                false => body(&s),
            }
        }

        /// The host's own pass of the repository.
        fn pass(&self) -> Result<Report, String> {
            let report = self.with(false, |s| {
                pass::pass(
                    s,
                    &self.here,
                    &self.pulls,
                    &self.f.clock,
                    &mut locked(&self.kept),
                    &pass::Released::default(),
                )
            });
            self.passes.fetch_add(1, Ordering::SeqCst);
            self.moved.mark();
            report.map_err(|e| format!("{e:#}"))
        }

        /// The host's own look at the repository.
        fn look(&self) -> Looked {
            self.with(false, |s| pass::look(s, &self.pulls, &self.f.clock, None))
        }

        /// One step of a wait on submission `id` to `main`, as the host
        /// answers it: what it says.
        fn wait_step(&self, id: u64) -> anyhow::Result<crate::WaitStepped> {
            let ask = super::super::protocol::WaitAsk {
                target: id.to_string(),
                own: Some(super::super::protocol::Followed {
                    id,
                    branch: "main".into(),
                }),
                at: self.f.world.now(),
                ..Default::default()
            };
            self.with(true, |s| {
                crate::wait_step(
                    s,
                    &self.here,
                    &self.pulls,
                    &self.f.clock,
                    &ask,
                    &mut Vec::new(),
                )
            })
        }

        /// Every call to a remote so far: the fakes' remote's, through the
        /// host's fetcher, and GitHub's git's.
        fn calls(&self) -> usize {
            self.remote.made() + self.github.calls.load(Ordering::SeqCst)
        }
    }

    /// The host process's worker of the repository under load: each pass
    /// the host's own.
    struct LoadedWorker(Arc<UnderLoad>);

    impl Worker for LoadedWorker {
        fn in_play(&mut self) -> bool {
            self.0.with(false, |s| pass::in_play(s, None))
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: Duration,
        ) -> Result<Report, String> {
            self.0.pass()
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            unreachable!("the count asks for no step")
        }

        fn gone(&mut self) -> bool {
            false
        }
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@19964faff924`, as
    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`
    /// item 13 counts it: the host process's scheduler drives the host's
    /// own pass, look, wait and pull request intake over the fakes, each
    /// call to their remote made through a fetcher of the host's own, on
    /// tokio's paused clock. The load is `main` on the remote, its records
    /// there, with two submissions under test in runs this host holds, as
    /// its `parallel = 2` lets it, one queued behind them and a pull
    /// request the intake took in; a watch and a wait that follow the
    /// repository; a branch whose records cannot be read; a file event
    /// every 100 milliseconds; and each second a read, a look, a status, a
    /// forecast as a settle asks for a bolt's work, and a wait's step on
    /// each queued submission. Ten minutes of it call no remote. Then the
    /// runs end, and the round that lands asks: the remote refuses each
    /// call, and each takes twenty seconds, for three minutes, through
    /// which no two calls overlap and each begins a floor or more after
    /// the last began; once the remote answers, the landing is made. The
    /// load holds `bolt/x` too, on the remote, made from `main` with
    /// `make_branch` and landed on once before it, so it follows `main`:
    /// once the landing on `main` is made, `bolt/x`'s take of it is formed,
    /// tested and landed with no call of the remote beyond the landing's
    /// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
    #[test]
    fn under_load_a_repository_asks_its_remote_only_for_an_act() {
        use crate::profiles::fetches::{Fetcher, FLOOR};
        use crate::profiles::github::fake::FileForge;
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        kit::run(crate::kit_setup(), |kit| async move {
            let f = sluice_fakes::Fakes::new();
            let policy = "[signers.a]\nssh = \"a ssh-ed25519 AAAA\"\n\n\
                          [signers.b]\nssh = \"b ssh-ed25519 BBBB\"\n\n\
                          [branches.main]\nrequired = [\"#gate\"]\ntrust = [\"a\", \"b\"]\n\
                          remote = \"origin\"\nparallel = 2\n\n\
                          [branches.main.pull_requests]\nreviews = 0\n\n\
                          [branches.\"bolt/*\"]\nrequired = [\"#gate\"]\ntrust = [\"a\", \"b\"]\n\
                          remote = \"origin\"\n\n\
                          [branches.broken]\nrequired = [\"#gate\"]\n";
            let projects = ["p0", "p1", "p2", "p3", "p4"];
            let mut files = vec![(
                sluice_core::policy::POLICY_PATH.to_string(),
                policy.to_string(),
            )];
            files.extend(
                projects
                    .iter()
                    .map(|p| (format!("{p}/lib"), "1".to_string())),
            );
            let files: Vec<(&str, &str)> = files
                .iter()
                .map(|(p, c)| (p.as_str(), c.as_str()))
                .collect();
            let tip = f.world.init("main", &files);
            for p in projects {
                f.world.task(&format!("{p}:test"), &format!("{p}/"));
            }
            f.world.set_branch("broken", &tip);
            f.world.on_remote("main");
            f.world.be_host("a");
            f.world.signs_as("a");
            f.world.hold_runs(true);

            // Each call to the remote is made through the host's own
            // fetcher.
            let remote = Arc::new(Remote::default());
            let fetcher = Arc::new(Fetcher::new(FLOOR));
            f.world.fetch_through({
                let (remote, fetcher) = (remote.clone(), fetcher.clone());
                Arc::new(move |call: &mut dyn FnMut() -> anyhow::Result<()>| {
                    fetcher.ask(None, || remote.call(call))
                })
            });
            let dir = kit.state().join("under-load");
            std::fs::create_dir_all(&dir).unwrap();
            let repo = crate::profiles::github::Repo::from_url(GITHUB).unwrap();
            let forge = Arc::new(FileForge::new(&dir.join("github.json"), &repo));
            forge.stamp_at(f.world.now());
            let github = Arc::new(GitHub {
                world: f.world.clone(),
                forge: forge.clone(),
                own: Mutex::default(),
                calls: AtomicUsize::new(0),
            });
            let peer = sluice_core::Peer {
                name: "a".into(),
                repository: "this-repository".into(),
                signer: Some("a".into()),
                ..sluice_core::Peer::default()
            };
            let pulls = crate::profiles::github::pulls::Pulls::new(
                github.clone(),
                &dir,
                Some(forge.clone()),
                crate::profiles::github::kept::Kept::new(&dir.join("state")),
                crate::instance::DISCOVERY,
                peer.clone(),
            );
            let world = f.world.clone();
            let load = Arc::new(UnderLoad {
                here: Here(world.clone()),
                f,
                remote,
                github,
                pulls,
                peer,
                kept: Mutex::default(),
                passes: AtomicUsize::new(0),
                moved: Moved::default(),
            });

            // This host keeps main; three sessions submit, two to `main`
            // and one to `broken`, and a third to `main` after a round put
            // two under test; a person opens a pull request into `main`,
            // and another approves it.
            load.with(false, |s| s.step("main")).unwrap();
            let submit = |branch: &str, n: usize| -> u64 {
                let head = world.work(&tip, &[(&format!("p{n}/lib"), Some("2"))]);
                let worktree = format!("unit/{branch}/{n}");
                world.session(&worktree, "agent", &head);
                let asked = SubmitRequest {
                    head: SubmitHead::Worktree(worktree),
                    branch: branch.into(),
                    after: Vec::new(),
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                };
                load.with(false, |s| s.submit(&asked)).unwrap().unwrap().id
            };
            // A bolt on the remote, made from `main` and landed on once, so
            // it follows `main`.
            assert_eq!(
                load.with(false, |s| s.make_branch("bolt/x", "main"))
                    .unwrap(),
                Ok(tip.clone())
            );
            world.on_remote("bolt/x");
            let own = submit("bolt/x", 4);
            let landed = |l: &UnderLoad, id: u64| {
                l.with(false, |s| s.state_on("bolt/x", id))
                    .unwrap()
                    .is_some_and(|s| s.state == sluice_core::records::State::Landed)
            };
            for _ in 0..10 {
                if landed(&load, own) {
                    break;
                }
                world.complete_all();
                load.with(false, |s| s.step("bolt/x")).unwrap();
            }
            assert!(landed(&load, own), "bolt/x's own landing");
            let bolt = world.tip("bolt/x");
            submit("main", 0);
            submit("main", 1);
            submit("broken", 0);
            load.with(false, |s| s.step("main")).unwrap();
            assert_eq!(world.live_places().len(), 2, "two under test");
            let queued = submit("main", 2);
            let pr = world.work(&tip, &[("p3/lib", Some("2"))]);
            let n = forge
                .open_by("person", "main", "unit/pr", &pr.0, false, None)
                .unwrap();
            forge.review(n, "reviewer", "APPROVED", &pr.0).unwrap();
            world.fail_state_reads("broken", Some("broken's records cannot be read"));

            let bind: Bind = {
                let load = load.clone();
                Arc::new(
                    move |_: &Path| Ok(Box::new(LoadedWorker(load.clone())) as Box<dyn Worker>),
                )
            };
            let look: InPlay = {
                let load = load.clone();
                Arc::new(move |_: &Path| load.look())
            };
            let tasks = Tasks::new(bind, look, Arc::new(|_: &Path| Ok(())), kit.tasks());
            let repo = PathBuf::from(UNDER_LOAD);
            let watch = tasks.handle(&repo).follow(FollowKind::Watch);
            let wait = tasks.handle(&repo).follow(FollowKind::Wait);
            // The intake's pass takes the pull request in: an act, which
            // fetches its head.
            let from_pr = |l: &UnderLoad| {
                l.with(true, |s| s.status("main")).ok().and_then(|st| {
                    st.submissions
                        .iter()
                        .find(|s| s.from.worktree == format!("pull/{n}"))
                        .map(|s| s.id)
                })
            };
            until(&load.moved, &[], || {
                tasks.handle(&repo).wake();
                from_pr(&load).is_some()
            })
            .await;
            let taken = from_pr(&load).expect("the pull request taken in");
            tasks.settled(&repo, Duration::from_secs(30)).await;
            let calls = load.calls();
            assert!(calls > 0, "the acts asked");

            // Ten minutes under load: no call.
            let head = world.work(&tip, &[("p4/lib", Some("3"))]);
            world.session("unit/forecast", "agent", &head);
            let passed = load.passes.load(Ordering::SeqCst);
            for second in 0..600 {
                for _ in 0..10 {
                    tasks.event(&repo);
                    tokio::time::advance(Duration::from_millis(100)).await;
                }
                world.advance(chrono::Duration::seconds(1));
                let _ = tasks
                    .kept(&repo, super::super::READ_TICK, Duration::ZERO)
                    .await;
                assert!(!load.look().gone, "the look");
                load.with(true, |s| {
                    let _ = s.forecast("unit/forecast", "main", &[]);
                    let _ = s.status("main");
                });
                for id in [queued, taken] {
                    assert!(load.wait_step(id).is_ok(), "the wait's step on {id}");
                }
                tasks.settled(&repo, Duration::from_secs(30)).await;
                assert_eq!(
                    load.calls(),
                    calls,
                    "a remote called at second {second}, with no act"
                );
            }
            let passes = load.passes.load(Ordering::SeqCst) - passed;
            assert!(passes >= 300, "the passes went on: {passes}");

            // The runs end, and the round that lands asks: the remote
            // refuses each call, and each takes twenty seconds.
            *locked(&load.remote.refusing) = Some(
                "fatal: unable to access 'https://github.com/o/r.git/': \
                 The requested URL returned error: 503"
                    .into(),
            );
            *locked(&load.remote.takes) = Duration::from_secs(20);
            let refused_from = load.remote.made();
            world.complete_all();
            tasks.handle(&repo).wake();
            for _ in 0..180 {
                settle().await;
                tokio::time::advance(Duration::from_secs(1)).await;
                let read = tasks
                    .kept(&repo, super::super::READ_TICK, Duration::ZERO)
                    .await;
                assert!(read.ended.is_some(), "a read answered meanwhile");
            }
            let refused: Vec<_> = locked(&load.remote.calls)[refused_from..].to_vec();
            assert!(!refused.is_empty(), "the landing asked");
            for pair in refused.windows(2) {
                let ((began, ended), (next, _)) = (pair[0], pair[1]);
                assert!(next >= ended, "two calls at once: {refused:?}");
                assert!(
                    next - began >= FLOOR,
                    "a call within the floor: {refused:?}"
                );
            }
            assert_eq!(world.tip("main"), tip, "nothing landed while refused");

            // The remote answers: once the wait after the last refusal
            // passes, the landing is made.
            *locked(&load.remote.refusing) = None;
            *locked(&load.remote.takes) = Duration::ZERO;
            settle().await;
            tokio::time::advance(crate::profiles::fetches::LONGEST_WAIT).await;
            until(&load.moved, &[], || {
                tasks.handle(&repo).wake();
                world.tip("main") != tip
            })
            .await;
            assert!(
                load.remote.made() > refused_from + refused.len(),
                "the landing's call"
            );

            // The landing is taken into `bolt/x`, which follows `main`: its
            // take is formed, tested and landed, and calls no remote beyond
            // the landing's.
            let calls = load.calls();
            let landing = world.tip("main");
            until(&load.moved, &[], || {
                world.complete_all();
                tasks.handle(&repo).wake();
                world.tip("bolt/x") != bolt
            })
            .await;
            assert!(
                world.is_ancestor(&landing, &world.tip("bolt/x")),
                "bolt/x took main's landing"
            );
            assert_eq!(load.calls(), calls, "the take called the remote");
            drop((watch, wait));
        });
    }

    /// Six submissions under test on the fakes' `main`, each changing a
    /// project of its own, every run held: each combination of the chain
    /// under test in a place of its own. Their numbers.
    fn six_under_test(f: &sluice_fakes::Fakes) -> Vec<u64> {
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        let mut files = vec![(
            sluice_core::policy::POLICY_PATH.to_string(),
            "[branches.main]\nrequire = [\"#gate\"]\nparallel = 6\n".to_string(),
        )];
        files.extend((0..6).map(|n| (format!("p{n}/lib"), "1".to_string())));
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let tip = f.world.init("main", &files);
        f.world.hold_runs(true);
        let s = Sluice::new(f.seams(), &f.clock);
        let ids = (0..6)
            .map(|n| {
                f.world.task(&format!("p{n}:test"), &format!("p{n}/"));
                let head = f.world.work(&tip, &[(&format!("p{n}/lib"), Some("2"))]);
                f.world.session(&format!("unit/{n}"), "agent", &head);
                let asked = SubmitRequest {
                    head: SubmitHead::Worktree(format!("unit/{n}")),
                    branch: "main".into(),
                    after: Vec::new(),
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                };
                s.submit(&asked).unwrap().unwrap().id
            })
            .collect();
        s.step("main").unwrap();
        assert_eq!(f.world.live_places().len(), 6, "six places under test");
        ids
    }

    /// A status read after a withdrawal that left many places is answered
    /// while the round that releases them is under way, held in its first
    /// release: as current, from the change's own state read, and with the
    /// withdrawn submission out of the chain; each release takes four
    /// seconds, and the repository's next passes release the rest. A read
    /// that waited for the round waited for the release (atlas-kit's host,
    /// 2026-12-11: 605 places, reads unanswered for half a minute, submits
    /// lost).
    #[test]
    fn a_status_read_is_answered_while_a_withdrawals_places_are_released() {
        kit::run(crate::kit_setup(), |kit| async move {
            let f = Arc::new(sluice_fakes::Fakes::new());
            let ids = six_under_test(&f);
            let places = f.world.live_places();
            f.world.release_takes(chrono::Duration::seconds(4));
            Sluice::new(f.seams(), &f.clock)
                .withdraw(ids[0], &sluice_core::Requester::Operator)
                .unwrap()
                .unwrap();
            let moved = Moved::default();
            let bind: Bind = {
                let (f, moved) = (f.clone(), moved.clone());
                Arc::new(move |_: &Path| {
                    Ok(Box::new(Rounds {
                        f: f.clone(),
                        moved: moved.clone(),
                        clock: Box::new(f.clock.clone()),
                        peer: sluice_core::Peer::default(),
                    }) as Box<dyn Worker>)
                })
            };
            let look: InPlay = Arc::new(|_: &Path| Looked {
                in_play: true,
                ..Looked::default()
            });
            let state: StateRead = {
                let f = f.clone();
                Arc::new(move |_: &Path| {
                    let s = Sluice::new(f.seams(), &f.clock);
                    s.status("main").map(|_| ()).map_err(|e| format!("{e:#}"))
                })
            };
            let tasks = Tasks::new(bind, look, state, kit.tasks());
            let repo = PathBuf::from("/host/withdrawn.git");
            // The withdrawal as `sluice host` makes a change: the repository
            // told of it, and passed at once.
            // Its round waits in its first release until the read is answered.
            let (releasing, held) = (Arc::new(AtomicBool::new(false)), Hold::default());
            held.shut();
            f.world.before_each_release({
                let (releasing, held, moved) = (releasing.clone(), held.clone(), moved.clone());
                Arc::new(move || {
                    releasing.store(true, Ordering::SeqCst);
                    moved.mark();
                    held.wait();
                })
            });
            let task = tasks.handle(&repo);
            tasks.told(&repo);
            task.wake();
            until(&moved, &[], || releasing.load(Ordering::SeqCst)).await;
            let read = tasks
                .kept(&repo, super::super::READ_TICK, super::super::read_for())
                .await;
            assert!(read.current, "{read:?}");
            assert!(reading(&tasks, &repo), "the round is still under way");
            assert!(f.world.released_places().is_empty());
            // What the read answers from: the round took the withdrawal in,
            // and the chain is the five behind it.
            let status = Sluice::new(f.seams(), &f.clock).status("main").unwrap();
            assert_eq!(status.chain, ids[1..], "{status:?}");
            held.open();
            let mut passes = 0;
            while f.world.released_places().len() < 6 {
                task.pass(None).await.expect("a pass");
                passes += 1;
                assert!(passes < 6, "six places released in {passes} more passes");
            }
            assert_eq!(f.world.released_places(), places);
        });
    }
    /// Two hosts of one branch on a remote, whose clones are apart, over the
    /// fakes: `a` and `b`, of which `b` is this one, with its tasks.
    struct Pair {
        f: Arc<sluice_fakes::Fakes>,
        /// The calls to the remote, through `b`'s fetcher.
        remote: Arc<Remote>,
        tasks: Tasks,
        repo: PathBuf,
    }

    /// The world's time, which only the test moves.
    struct WorldClock(sluice_fakes::World);

    impl Clock for WorldClock {
        fn now(&self) -> chrono::DateTime<chrono::Utc> {
            self.0.now()
        }
    }

    /// How long a host of [`Pair`] may be away while it leads.
    const LEASE: Duration = Duration::from_secs(300);

    impl Pair {
        fn new(kit: &Kit) -> Pair {
            let f = Arc::new(sluice_fakes::Fakes::new());
            let policy = "[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n\
                          [branches.main]\nrequired = [\"#gate\"]\ntrust = [\"box\"]\n\
                          remote = \"origin\"\n";
            let policy_path = sluice_core::policy::POLICY_PATH;
            f.world
                .init("main", &[(policy_path, policy), ("a/lib", "1")]);
            f.world.task("a:test", "a/");
            f.world.on_remote("main");
            f.world.signs_as("box");
            f.world.hosts_apart(true);
            let remote = Arc::new(Remote::default());
            let fetcher = crate::profiles::fetches::Fetcher::new(crate::profiles::fetches::FLOOR);
            f.world.fetch_through({
                let remote = remote.clone();
                Arc::new(move |call: &mut dyn FnMut() -> anyhow::Result<()>| {
                    fetcher.ask(None, || remote.call(call))
                })
            });
            let bind: Bind = {
                let f = f.clone();
                Arc::new(move |_: &Path| {
                    Ok(Box::new(Rounds {
                        f: f.clone(),
                        moved: Moved::default(),
                        clock: Box::new(WorldClock(f.world.clone())),
                        peer: peer("b"),
                    }) as Box<dyn Worker>)
                })
            };
            let look: InPlay = {
                let f = f.clone();
                Arc::new(move |_: &Path| {
                    let clock = WorldClock(f.world.clone());
                    let s = Sluice::new(f.seams(), &clock).as_peer(peer("b"));
                    Looked {
                        in_play: s.in_play("main").unwrap_or(true),
                        ..Looked::default()
                    }
                })
            };
            Pair {
                f,
                remote,
                tasks: Tasks::new(bind, look, Arc::new(|_: &Path| Ok(())), kit.tasks()),
                repo: PathBuf::from("/host/shared.git"),
            }
        }

        /// `act` done on the host `name`, and then this host is `b` again.
        fn on<T>(&self, name: &str, act: impl FnOnce(&Sluice<'_>) -> T) -> T {
            self.f.world.be_host(name);
            let clock = WorldClock(self.f.world.clone());
            let done = act(&Sluice::new(self.f.seams(), &clock).as_peer(peer(name)));
            self.f.world.be_host("b");
            done
        }

        /// The head of work that `a` submits.
        fn submitted_on_a(&self) -> Rev {
            use sluice_core::ops::{SubmitHead, SubmitRequest};
            let world = &self.f.world;
            world.be_host("a");
            let head = world.work(&world.tip("main"), &[("a/lib", Some("2"))]);
            world.session("unit/a", "agent", &head);
            let asked = SubmitRequest {
                head: SubmitHead::Worktree("unit/a".into()),
                branch: "main".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            self.on("a", |s| s.submit(&asked)).unwrap().unwrap();
            head
        }

        /// The seconds until `done`, both clocks moved one at a time.
        async fn seconds_until(&self, done: impl Fn(&Pair) -> bool) -> u64 {
            for second in 0..1000 {
                self.tasks
                    .settled(&self.repo, Duration::from_secs(30))
                    .await;
                settled().await;
                if done(self) {
                    return second;
                }
                self.f.world.advance(chrono::Duration::seconds(1));
                tokio::time::advance(Duration::from_secs(1)).await;
            }
            panic!("it never came");
        }
    }

    fn peer(name: &str) -> sluice_core::Peer {
        sluice_core::Peer {
            name: name.into(),
            repository: "this-repository".into(),
            signer: Some("box".into()),
            lease: LEASE,
            ..sluice_core::Peer::default()
        }
    }

    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`:
    /// what another host writes of an idle repository is acted on as its
    /// store brings it, long before the minute, and hundreds of events that
    /// come together have it read once. A repository that no event names is
    /// left alone.
    #[test]
    fn an_event_of_another_host_has_its_idle_repository_read_at_once() {
        use sluice_events::{v8, Event};
        use sluice_store::drive::{Drive, SPOKEN};
        kit::run(crate::kit_setup(), |kit| async move {
            let fakes = Fakes::default();
            let tasks = fakes.tasks(&kit);
            let (named, other) = (PathBuf::from("/host/r.git"), PathBuf::from("/host/s.git"));
            let host = kit.state().join("host");
            std::fs::create_dir_all(&host).unwrap();
            let stores = Stores::new(&host, kit.tasks(), SPOKEN, crate::store_build());
            let stores = Arc::new(stores.clocked(crate::kit_clock(&kit)));
            stores.knows_clone("o/r", &named);
            stores.knows_clone("o/s", &other);
            super::super::read_at_news(&stores, &tasks, kit.tasks());
            for r in [&named, &other] {
                tasks.look(r);
            }
            until(&fakes.seen.moved, &[], || {
                fakes.seen.looks(&named) == 1 && fakes.seen.looks(&other) == 1
            })
            .await;
            settled().await;

            let began = tokio::time::Instant::now();
            let events = (0..300).map(|n| {
                Event::SubmissionNumberingStarted(v8::SubmissionNumberingStarted {
                    at: "2026-12-26T15:34:01Z".into(),
                    branch: format!("bolt/{n}"),
                    branch_has_remote: true,
                    cause: None,
                    event_id: format!("0190b1c2-{n:04}-7c3e-9e21-4f0d6b7c8a91"),
                    first_submission_number: 1,
                    host: "mac-studio".into(),
                    repository: "o/r".into(),
                })
            });
            let (of, events) = (stores.clone(), events.collect::<Vec<_>>());
            kit.tasks()
                .core(move |_| of.commit(&Drive::named("d1"), events))
                .await
                .unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
            settled().await;
            assert!(began.elapsed() < Duration::from_secs(10), "no minute");
            assert_eq!(fakes.seen.looks(&named), 2, "read once for all of them");
            assert_eq!(fakes.seen.looks(&other), 1);
            stores.shut().await;
        });
    }

    /// A head that another host pushed within the floor of the last fetch is
    /// not in that fetch's answer. The rounds go on while its submission
    /// waits, and the first ask past the floor, one call, brings it.
    #[test]
    fn a_head_that_comes_within_the_floor_is_fetched_at_the_floors_end() {
        use crate::profiles::fetches::FLOOR;
        kit::run(crate::kit_setup(), |kit| async move {
            let pair = Pair::new(&kit);
            pair.on("b", |s| s.step("main")).unwrap();
            // The last fetch begins now.
            tokio::time::advance(FLOOR).await;
            pair.on("b", |_| pair.f.seams().branch.ask("main")).unwrap();
            let calls = pair.remote.made();
            let head = pair.submitted_on_a();
            pair.tasks.event(&pair.repo);
            pair.tasks
                .settled(&pair.repo, Duration::from_secs(30))
                .await;
            settled().await;
            assert!(!pair.f.world.held_on("b", &head), "not in that answer");
            assert_eq!(pair.remote.made(), calls);

            let waited = pair
                .seconds_until(|pair| pair.f.world.held_on("b", &head))
                .await;
            let most = (FLOOR + tick(false)).as_secs();
            assert!((FLOOR.as_secs()..=most).contains(&waited), "{waited}");
            assert_eq!(pair.remote.made(), calls + 1);
        });
    }

    /// A lead that went away while its branch has work is followed by this
    /// host once the lease is over by who is connected, a tick later at most,
    /// and not at the next minute.
    #[test]
    fn a_lead_that_left_is_followed_as_its_lease_ends() {
        kit::run(crate::kit_setup(), |kit| async move {
            let pair = Pair::new(&kit);
            pair.f.world.hold_runs(true);
            pair.submitted_on_a();
            pair.on("a", |s| s.step("main")).unwrap();
            let lead = |pair: &Pair| pair.on("b", |s| s.lead_of("main")).unwrap();
            assert_eq!(lead(&pair).as_deref(), Some("a"));
            pair.tasks.event(&pair.repo);
            // `a` is heard of no more.
            let waited = pair
                .seconds_until(|pair| lead(pair).as_deref() == Some("b"))
                .await;
            let most = (LEASE + tick(false)).as_secs();
            assert!((LEASE.as_secs()..=most).contains(&waited), "{waited}");
        });
    }
}
