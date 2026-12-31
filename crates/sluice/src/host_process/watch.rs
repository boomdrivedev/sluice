//! The file events of the host process
//! (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`;
//! `tokio-streams-before-rxrust@0b9fc11cda8b`).
//!
//! One debouncer of notify-debouncer-full watches:
//!
//! - for each repository the host process holds: the git common folder,
//!   for `packed-refs`, and its own `HEAD` and `config`, which a followed
//!   worktree's line reads; its `refs`; and each worktree's `HEAD` under
//!   its `worktrees`. A change of a branch's records is news of the store;
//! - the host's registry of running checks, where a run's supervisor says
//!   that it let go, so the end of a run frees its part of the bound. No
//!   run's own folder is watched: a watch that came and went with each run
//!   had macOS stop and start its stream twice a run;
//! - the host process's own folder and the state folder that holds it;
//! - the folder of the host's settings file.
//!
//! The debounce time is 200 ms: many events in one burst are one event.
//! The watch reads no working copy. Where the system refuses a watch, the
//! host process says so once in its log. A report can be lost with no word
//! too. The minute's backstop makes up for either: it reads what moved in
//! the files of a repository since its followers were last told ([`print`]).
//!
//! On macOS each start and stop of an FSEvents stream is work for the
//! system's one file service, fseventsd, which every tool that watches
//! files shares. notify keeps one stream for all of a watcher's paths, and
//! stops it and starts another at a change of its roots. [`Roots`] so gives
//! each root a stream of its own, which stays as it started until its root
//! is watched no longer; a path under a root needs none. A stream starts
//! when a repository comes and stops when it goes, and nothing else the
//! host does makes one. notify before 9 also purged the service's events
//! at each stop, which the service answers slowest of all.
//!
//! What a path newly watched may have missed before is read as if an event
//! came for it; and a stream the system would not start is started again a
//! second later, then after twice as long each time, and read so too.
//!
//! A stream that a run loop of its own thread serves, as notify's do, hears
//! nothing more once fseventsd was restarted, with no error, and a restart
//! is what a person does for a service that leaks. The upkeep so asks once
//! a minute which process serves ([`service`]), and each stream is opened
//! again where it is another ([`Watch::serves`]).
//!
//! The watch is synchronous: a change of its paths waits for the system,
//! which on macOS can take minutes where fseventsd is in trouble. The host
//! process's upkeep ([`super::upkeep`]) makes each change on a thread that
//! nothing waits for as the process ends. A watch let go asks the system
//! nothing: it leaves its streams, which the system closes with the process.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "macos", test))]
use std::sync::{Arc, Mutex};
use std::time::Duration;

use notify_debouncer_full::notify::{
    self, Config, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher,
};
#[cfg(any(target_os = "macos", test))]
use notify_debouncer_full::notify::{Event, EventHandler, WatcherKind};
use notify_debouncer_full::{new_debouncer_opt, DebounceEventResult, Debouncer, NoCache};
use tokio::sync::mpsc;

use super::{log, log_again};

/// How long the events of one burst are joined.
pub const DEBOUNCE: Duration = Duration::from_millis(200);

/// How long [`Bursts`] waits for a further flush of the debouncer before
/// it gives what it joined. The debouncer gives each path's events once
/// that path is quiet, at its tick, a quarter of [`DEBOUNCE`], so the
/// paths of one burst can come in flushes a tick or two apart.
pub const JOIN: Duration = Duration::from_millis(120);

/// The debouncer's flushes, joined into one burst while they come less
/// than [`JOIN`] apart.
pub struct Bursts {
    flushes: mpsc::UnboundedReceiver<DebounceEventResult>,
    /// What it joined so far, and when it gives it unless a further flush
    /// comes first. Both are kept across a cancelled call, so a `select!`
    /// that drops [`Bursts::next`] loses no event and waits no longer.
    joined: Option<(DebounceEventResult, tokio::time::Instant)>,
}

impl Bursts {
    /// The next burst; `None` once the watch is gone.
    pub async fn next(&mut self) -> Option<DebounceEventResult> {
        if self.joined.is_none() {
            let first = self.flushes.recv().await?;
            self.joined = Some((first, tokio::time::Instant::now() + JOIN));
        }
        loop {
            let until = self.joined.as_ref().expect("a flush").1;
            match tokio::time::timeout_at(until, self.flushes.recv()).await {
                Ok(Some(more)) => {
                    let (joined, _) = self.joined.take().expect("a flush");
                    let joined = match (joined, more) {
                        (Ok(mut a), Ok(b)) => {
                            a.extend(b);
                            Ok(a)
                        }
                        (Err(mut a), Err(b)) => {
                            a.extend(b);
                            Err(a)
                        }
                        (Err(a), Ok(_)) | (Ok(_), Err(a)) => Err(a),
                    };
                    self.joined = Some((joined, tokio::time::Instant::now() + JOIN));
                }
                _ => return self.joined.take().map(|(joined, _)| joined),
            }
        }
    }
}

/// What a burst of events touched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// The repositories whose refs changed.
    pub repositories: BTreeSet<PathBuf>,
    /// The repositories whose refs, `packed-refs`, `config`, own `HEAD`
    /// or a linked worktree's `HEAD` changed: what a followed worktree's
    /// line reads.
    pub worktrees: BTreeSet<PathBuf>,
    /// A run ended or began, or the registry changed.
    pub runs: bool,
    /// The host process's folder, or the state folder, changed.
    pub state: bool,
    /// The settings file, or a folder on its way, changed.
    pub settings: bool,
    /// A file of flume's accounts folder, or a folder on its way, changed:
    /// a `host.toml` that attaches the host to its drives.
    pub accounts: bool,
}

impl Seen {
    pub fn is_empty(&self) -> bool {
        self == &Seen::default()
    }

    /// What `other` touched, with what this touched.
    pub fn join(&mut self, other: Seen) {
        self.repositories.extend(other.repositories);
        self.worktrees.extend(other.worktrees);
        self.runs |= other.runs;
        self.state |= other.state;
        self.settings |= other.settings;
        self.accounts |= other.accounts;
    }
}

/// What one repository is watched by: each path and how.
fn repository_paths(common: &Path) -> Vec<(PathBuf, RecursiveMode)> {
    let mut paths = vec![
        (common.to_path_buf(), RecursiveMode::NonRecursive),
        (common.join("refs"), RecursiveMode::Recursive),
    ];
    let worktrees = common.join("worktrees");
    if worktrees.is_dir() {
        paths.push((worktrees, RecursiveMode::Recursive));
    }
    paths.retain(|(p, _)| p.exists());
    paths
}

/// Whether an event at `path` under the repository `common` tells of a
/// change to its refs: a ref, `packed-refs` or a worktree's `HEAD`.
fn tells(common: &Path, path: &Path) -> bool {
    let Ok(rest) = path.strip_prefix(common) else {
        return false;
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut parts = rest.components().map(|c| c.as_os_str().to_string_lossy());
    match parts.next().as_deref() {
        Some("refs") => !name.ends_with(".lock"),
        Some("packed-refs") => rest.components().count() == 1,
        Some("worktrees") => name == "HEAD",
        _ => false,
    }
}

/// A mark of the files under the repository `common` whose events tell of
/// its refs ([`tells`]), as they stand now: another once one of them came,
/// went or was written, whether an event told of it or not. It reads the
/// folders and what the system keeps of each file, and opens none, so it is
/// cheap for a repository where nothing moved. A file that goes as it is
/// read is one that is not there.
pub fn print(common: &Path) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::os::unix::fs::MetadataExt;
    let entries = |folder: &Path| {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect::<Vec<PathBuf>>()
    };
    let mut files = vec![common.join("packed-refs")];
    files.extend(
        entries(&common.join("worktrees"))
            .iter()
            .map(|w| w.join("HEAD")),
    );
    let mut folders = vec![common.join("refs")];
    while let Some(folder) = folders.pop() {
        for path in entries(&folder) {
            // A link is itself, so none leads round.
            match std::fs::symlink_metadata(&path) {
                Ok(m) if m.is_dir() => folders.push(path),
                _ => files.push(path),
            }
        }
    }
    files.retain(|f| tells(common, f));
    files.sort();
    let mut mark = DefaultHasher::new();
    for file in files {
        if let Ok(m) = std::fs::symlink_metadata(&file) {
            (file, m.ino(), m.len(), m.mtime(), m.mtime_nsec()).hash(&mut mark);
        }
    }
    mark.finish()
}

/// Whether an event at `path` under the repository `common` can change a
/// followed worktree's line: a ref, `packed-refs`, the common folder's own
/// `HEAD` or `config`, or a linked worktree's `HEAD`.
fn tells_worktrees(common: &Path, path: &Path) -> bool {
    let Ok(rest) = path.strip_prefix(common) else {
        return false;
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let top = rest.components().count() == 1;
    let mut parts = rest.components().map(|c| c.as_os_str().to_string_lossy());
    match parts.next().as_deref() {
        Some("refs") => !name.ends_with(".lock"),
        Some("packed-refs" | "HEAD" | "config") => top,
        Some("worktrees") => name == "HEAD",
        _ => false,
    }
}

/// `path` and its real path, through every link: an event names either,
/// as the system reports it (macOS's FSEvents names the real path).
fn aliases(path: &Path) -> Vec<PathBuf> {
    let mut out = vec![path.to_path_buf()];
    if let Ok(real) = std::fs::canonicalize(path) {
        if real != path {
            out.push(real);
        }
    }
    out
}

/// Whether `path` is `at`, or under it, by either of its names.
fn under(path: &Path, at: &[PathBuf]) -> bool {
    at.iter().any(|a| path.starts_with(a))
}

/// Whether what a path newly watched may have missed is read: on macOS, a
/// stream sees nothing from before its start, nor of a path under its root
/// from before the path was wanted.
const MISSES: bool = cfg!(target_os = "macos");

/// How long a stream the system would not start waits before it is first
/// started again.
pub const STALLED_FOR: Duration = Duration::from_secs(1);

/// The longest it waits: the minute's backstop reads what it would tell.
const STALLED_AT_MOST: Duration = Duration::from_secs(60);

/// How long a stream waits that the system would not start `tries` times
/// since it was first started again: twice as long each time, so a file
/// service in trouble is asked less and less.
pub fn stalled_for(tries: u32) -> Duration {
    STALLED_FOR
        .saturating_mul(2u32.saturating_pow(tries))
        .min(STALLED_AT_MOST)
}

/// Whether `e` says the system would not start a stream: what it would
/// watch is not seen until [`Watch::revive`] starts it.
fn stalls(e: &notify::Error) -> bool {
    use notify::ErrorKind::{Generic, WatchStartFailed};
    matches!(e.kind, Generic(_) | WatchStartFailed)
}

/// Whether an event of `kind` only says that a file was opened, read or
/// closed after a read, which changes nothing. On Linux, inotify reports
/// each open and read, and `sluice host`'s own read of a repository opens
/// its refs: such an event read as a change has the host read
/// the repository again, which opens them again, with no end (macOS's
/// FSEvents reports no read). A close after a write is a change.
fn reads_only(kind: &notify::EventKind) -> bool {
    use notify_debouncer_full::notify::event::{AccessKind, AccessMode, EventKind};
    matches!(kind, EventKind::Access(a) if *a != AccessKind::Close(AccessMode::Write))
}

/// The process id of macOS's file service, `last` where that one still
/// serves, so a look costs one call of the system while nothing changed;
/// `None` where it is not found, or the system has no such service.
#[cfg(target_os = "macos")]
pub fn service(last: Option<u32>) -> Option<u32> {
    let serves = |pid: libc::c_int| {
        let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the call writes at most the length given into `path`.
        let n = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
        usize::try_from(n).is_ok_and(|n| path[..n].ends_with(b"/fseventsd"))
    };
    if let Some(pid) = last {
        if serves(pid as libc::c_int) {
            return Some(pid);
        }
    }
    // SAFETY: with no buffer, the call answers how many processes there are.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    // Some start between the two calls.
    let mut pids = vec![0 as libc::c_int; usize::try_from(count).ok()? + 256];
    let size = libc::c_int::try_from(std::mem::size_of_val(pids.as_slice())).ok()?;
    // SAFETY: the call writes at most `size` bytes into `pids`.
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
    pids.truncate(usize::try_from(count).ok()?);
    let pid = pids.into_iter().find(|pid| serves(*pid))?;
    u32::try_from(pid).ok()
}
#[cfg(not(target_os = "macos"))]
pub fn service(_: Option<u32>) -> Option<u32> {
    None
}

/// The system's watcher of files: on macOS, a stream for each root.
#[cfg(target_os = "macos")]
type System = Roots<RecommendedWatcher>;
#[cfg(not(target_os = "macos"))]
type System = RecommendedWatcher;

/// A path [`Roots`] watches.
#[cfg(any(target_os = "macos", test))]
struct Wanted {
    /// Its real path, which FSEvents names.
    real: PathBuf,
    /// Whether it is watched at any depth, or it and its entries alone.
    deep: bool,
}

#[cfg(any(target_os = "macos", test))]
impl Wanted {
    fn takes(&self, path: &Path) -> bool {
        match path.strip_prefix(&self.real) {
            Ok(rest) => self.deep || rest.components().count() <= 1,
            Err(_) => false,
        }
    }
}

/// The paths wanted, each by the name it was asked by.
#[cfg(any(target_os = "macos", test))]
type AllWanted = Arc<Mutex<BTreeMap<PathBuf, Wanted>>>;

/// Watchers of `W`, one for each root, for a system whose stream takes in
/// everything under its path, as FSEvents does. A path under a root needs
/// no stream, only its events let through; and each root's watcher has the
/// one path from its start to its stop, so notify never starts its stream
/// afresh.
///
/// Dropped, it asks the system nothing and leaves its streams running: a
/// stop waits for the file service, with no bound, and the system closes
/// the streams of a process that ended.
#[cfg(any(target_os = "macos", test))]
struct Roots<W: Watcher> {
    told: Arc<Mutex<dyn EventHandler>>,
    config: Config,
    /// Never held across a call of the system, whose events' thread takes
    /// it.
    wanted: AllWanted,
    streams: BTreeMap<PathBuf, W>,
}

#[cfg(any(target_os = "macos", test))]
impl<W: Watcher> Roots<W> {
    /// A stream for each path wanted that is under no root. A path the
    /// system refuses is wanted no more. Each real path that failed.
    fn open(&mut self) -> Vec<(PathBuf, notify::Error)> {
        // In order, so a folder comes before what is under it.
        let reals: BTreeSet<PathBuf> = held(&self.wanted)
            .values()
            .map(|w| w.real.clone())
            .collect();
        let mut failed = Vec::new();
        for real in reals {
            if self.streams.keys().any(|root| real.starts_with(root)) {
                continue;
            }
            match self.stream(&real) {
                Ok(stream) => {
                    self.streams.insert(real, stream);
                }
                Err(e) => {
                    if !stalls(&e) {
                        held(&self.wanted).retain(|_, w| w.real != real);
                    }
                    failed.push((real, e));
                }
            }
        }
        failed
    }

    fn stream(&self, root: &Path) -> notify::Result<W> {
        let (told, wanted) = (self.told.clone(), self.wanted.clone());
        let mut stream = W::new(
            move |event: notify::Result<Event>| {
                if let Ok(e) = &event {
                    let wanted = held(&wanted);
                    let takes = |p: &PathBuf| wanted.values().any(|w| w.takes(p));
                    if !e.paths.iter().any(takes) {
                        return;
                    }
                }
                held(&told).handle_event(event);
            },
            self.config.clone(),
        )?;
        stream.watch(root, RecursiveMode::Recursive)?;
        Ok(stream)
    }
}

/// `mutex` held, though a thread panicked holding it.
#[cfg(any(target_os = "macos", test))]
fn held<T: ?Sized>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(any(target_os = "macos", test))]
impl<W: Watcher> Watcher for Roots<W> {
    fn new<F: EventHandler>(told: F, config: Config) -> notify::Result<Self> {
        Ok(Roots {
            told: Arc::new(Mutex::new(told)),
            config,
            wanted: Arc::default(),
            streams: BTreeMap::new(),
        })
    }

    /// An error of `path`'s own, or one that says a stream of any path
    /// would not start: each call tries every such stream again.
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()> {
        let real = path
            .canonicalize()
            .map_err(|e| notify::Error::io(e).add_path(path.to_path_buf()))?;
        held(&self.wanted).insert(
            path.to_path_buf(),
            Wanted {
                real: real.clone(),
                deep: mode == RecursiveMode::Recursive,
            },
        );
        let mut failed = self.open();
        match failed
            .iter()
            .position(|(p, _)| *p == real)
            .or_else(|| failed.iter().position(|(_, e)| stalls(e)))
        {
            Some(i) => Err(failed.swap_remove(i).1),
            None => Ok(()),
        }
    }

    /// The stream of a root stops, once each path under it that is still
    /// wanted has one of its own, so those miss nothing.
    fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
        let real = {
            let mut wanted = held(&self.wanted);
            let Some(gone) = wanted.remove(path) else {
                return Err(notify::Error::watch_not_found().add_path(path.to_path_buf()));
            };
            if wanted.values().any(|w| w.real == gone.real) {
                return Ok(());
            }
            gone.real
        };
        let Some(stream) = self.streams.remove(&real) else {
            return Ok(());
        };
        let failed = self.open();
        drop(stream);
        match failed.into_iter().find(|(_, e)| stalls(e)) {
            Some((_, e)) => Err(e),
            None => Ok(()),
        }
    }

    /// Every stream is opened again, each before the one it replaces stops:
    /// the one call of a debouncer that reaches its watcher and names no
    /// path. The configuration stays.
    fn configure(&mut self, _: Config) -> notify::Result<bool> {
        let old = std::mem::take(&mut self.streams);
        let failed = self.open();
        drop(old);
        match failed.into_iter().find(|(_, e)| stalls(e)) {
            Some((_, e)) => Err(e),
            None => Ok(true),
        }
    }

    fn kind() -> WatcherKind {
        W::kind()
    }
}

#[cfg(any(target_os = "macos", test))]
impl<W: Watcher> Drop for Roots<W> {
    fn drop(&mut self) {
        // What still comes is let through to no one.
        held(&self.wanted).clear();
        for stream in std::mem::take(&mut self.streams).into_values() {
            std::mem::forget(stream);
        }
    }
}

/// A debouncer over a watcher of any kind: the system's, or a test's.
trait Files: Send {
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()>;
    fn unwatch(&mut self, path: &Path) -> notify::Result<()>;
    /// Opens every stream again.
    fn reopen(&mut self) -> notify::Result<()>;
}

impl<W: Watcher + Send> Files for Debouncer<W, NoCache> {
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()> {
        Debouncer::watch(self, path, mode)
    }

    fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
        Debouncer::unwatch(self, path)
    }

    fn reopen(&mut self) -> notify::Result<()> {
        self.configure(Config::default()).map(drop)
    }
}

/// The host process's watch of its files. Dropped, it waits for nothing.
pub struct Watch {
    files: Box<dyn Files>,
    /// Each path watched, and how.
    paths: BTreeMap<PathBuf, RecursiveMode>,
    /// The system would not start a stream: what it would tell is
    /// `unseen` until [`Watch::revive`] starts it.
    stalled: bool,
    unseen: Seen,
    /// The process of the system's file service that its streams are of,
    /// where it is known.
    service: Option<u32>,
    /// What it may have missed since [`Watch::missed`] last asked.
    missed: Seen,
    /// Each repository watched, and the paths it is watched by.
    repositories: BTreeMap<PathBuf, Vec<PathBuf>>,
    /// Each repository's names, its own and its real path.
    names: BTreeMap<PathBuf, Vec<PathBuf>>,
    /// The registry of running checks, and each of its names.
    registry: Option<PathBuf>,
    registry_names: Vec<PathBuf>,
    /// The state folder and the host process's folder, by each of their
    /// names.
    state: Vec<PathBuf>,
    /// The settings file, and the folder watched for it, by each of their
    /// names.
    settings: Option<(PathBuf, PathBuf)>,
    settings_names: Vec<PathBuf>,
    /// flume's accounts folder, and the folder watched for it, itself
    /// where it is there, else the nearest folder on its way; and the
    /// accounts folder by each of its names.
    accounts: Option<(PathBuf, PathBuf)>,
    accounts_names: Vec<PathBuf>,
    /// The watches the system refused, said once each.
    refused: BTreeSet<PathBuf>,
}

impl Watch {
    /// A watch, and its bursts of events.
    pub fn new() -> anyhow::Result<(Watch, Bursts)> {
        Watch::over::<System>()
    }

    /// A watch over watchers of `W`, and its bursts of events.
    fn over<W: Watcher + Send + 'static>() -> anyhow::Result<(Watch, Bursts)> {
        let (seen, flushes) = mpsc::unbounded_channel();
        let bursts = Bursts {
            flushes,
            joined: None,
        };
        let debouncer = new_debouncer_opt::<_, W, NoCache>(
            // No event of an open or a read, which changes nothing.
            notify_debouncer_full::Config::default()
                .with_timeout(DEBOUNCE)
                .with_notify_config(
                    Config::default()
                        .with_event_kinds(EventKindMask::CORE | EventKindMask::ACCESS_CLOSE),
                ),
            move |result: DebounceEventResult| {
                let result = result.map(|events| {
                    events
                        .into_iter()
                        .filter(|e| !reads_only(&e.event.kind))
                        .collect::<Vec<_>>()
                });
                if result.as_ref().is_ok_and(Vec::is_empty) {
                    return;
                }
                let _ = seen.send(result);
            },
            NoCache,
        )?;
        Ok((
            Watch {
                files: Box::new(debouncer),
                paths: BTreeMap::new(),
                stalled: false,
                unseen: Seen::default(),
                service: None,
                missed: Seen::default(),
                repositories: BTreeMap::new(),
                names: BTreeMap::new(),
                registry: None,
                registry_names: Vec::new(),
                state: Vec::new(),
                settings: None,
                settings_names: Vec::new(),
                accounts: None,
                accounts_names: Vec::new(),
                refused: BTreeSet::new(),
            },
            bursts,
        ))
    }

    /// Watch `path`, whose events tell of `tells`: whether the system did
    /// not refuse the path itself. A path whose stream would not start is
    /// watched once the stream starts.
    fn add(&mut self, path: &Path, mode: RecursiveMode, tells: Seen) -> bool {
        match self.files.watch(path, mode) {
            Ok(()) => {
                self.runs_again();
                if MISSES {
                    self.missed.join(tells);
                }
            }
            Err(e) if stalls(&e) => {
                self.stalls(&e);
                self.unseen.join(tells);
            }
            Err(e) => {
                if self.refused.insert(path.to_path_buf()) {
                    log_again(&format!(
                        "sluice host: watching {}: {e}; the minute's backstop reads it",
                        path.display()
                    ));
                }
                return false;
            }
        }
        self.refused.remove(path);
        self.paths.insert(path.to_path_buf(), mode);
        true
    }

    fn remove(&mut self, path: &Path) {
        self.paths.remove(path);
        if let Err(e) = self.files.unwatch(path) {
            if stalls(&e) {
                self.stalls(&e);
                let all = self.all();
                self.unseen.join(all);
            }
        }
    }

    /// The system would not start a stream, said once until each runs.
    fn stalls(&mut self, e: &notify::Error) {
        if !self.stalled {
            log_again(&format!(
                "sluice host: the system would not start its watch of files ({e}); \
                 it starts it again in a second, then after twice as long each time"
            ));
        }
        self.stalled = true;
    }

    /// Every stream runs.
    fn runs_again(&mut self) {
        if self.stalled {
            log("sluice host: its watch of files runs again; it reads what it may have missed");
            self.stalled = false;
            let unseen = std::mem::take(&mut self.unseen);
            self.missed.join(unseen);
        }
    }

    /// Whether the system would not start a stream of the watch, which
    /// [`Watch::revive`] starts again after [`stalled_for`].
    pub fn stalled(&self) -> bool {
        self.stalled
    }

    /// Start again each stream the system would not start: a path watched
    /// again tries each.
    pub fn revive(&mut self) {
        if !self.stalled {
            return;
        }
        let Some((path, mode)) = self.paths.iter().next().map(|(p, m)| (p.clone(), *m)) else {
            self.stalled = false;
            return;
        };
        match self.files.watch(&path, mode) {
            Ok(()) => self.runs_again(),
            Err(e) if stalls(&e) => {}
            // It is gone: the next try is by another.
            Err(_) => {
                self.paths.remove(&path);
            }
        }
    }

    /// What the watch may have missed since it was last asked: what each
    /// path it took in since tells of, and what a stream that would not
    /// start did not see.
    pub fn missed(&mut self) -> Seen {
        std::mem::take(&mut self.missed)
    }

    /// The process of the file service its streams are of.
    pub fn service(&self) -> Option<u32> {
        self.service
    }

    /// The file service is the process `now`: where it was another, each
    /// stream is opened again, as none hears of the new one, and all that
    /// the watch tells of is read as missed.
    pub fn serves(&mut self, now: Option<u32>) {
        let Some(now) = now else {
            return;
        };
        if self.service.replace(now).is_none_or(|was| was == now) {
            return;
        }
        log("sluice host: the system's file service was restarted; it opens its watch of files again");
        let all = self.all();
        match self.files.reopen() {
            Ok(()) => {
                self.runs_again();
                self.missed.join(all);
            }
            Err(e) => {
                if stalls(&e) {
                    self.stalls(&e);
                }
                self.unseen.join(all);
            }
        }
    }

    /// Everything the watch tells of.
    fn all(&self) -> Seen {
        let repositories: BTreeSet<PathBuf> = self.repositories.keys().cloned().collect();
        Seen {
            worktrees: repositories.clone(),
            repositories,
            runs: self.registry.is_some(),
            state: !self.state.is_empty(),
            settings: self.settings.is_some(),
            accounts: self.accounts.is_some(),
        }
    }

    /// Watch `state`, the state folder, and `dir`, the host process's
    /// folder in it.
    pub fn state(&mut self, state: &Path, dir: &Path) {
        for p in [state, dir] {
            let tells = Seen {
                state: true,
                ..Seen::default()
            };
            if self.add(p, RecursiveMode::NonRecursive, tells) {
                self.state.extend(aliases(p));
            }
        }
    }

    /// Watch the folder of the settings file `file`: its own where it is
    /// there, else the nearest folder on its way that is.
    pub fn settings(&mut self, file: Option<&Path>) {
        let Some(file) = file else {
            return;
        };
        let folder = file
            .ancestors()
            .skip(1)
            .find(|a| a.is_dir())
            .map(Path::to_path_buf);
        let Some(folder) = folder else {
            return;
        };
        if let Some((_, watched)) = &self.settings {
            if *watched == folder {
                return;
            }
            let watched = watched.clone();
            self.remove(&watched);
        }
        let tells = Seen {
            settings: true,
            ..Seen::default()
        };
        if self.add(&folder, RecursiveMode::NonRecursive, tells) {
            self.settings_names = aliases(&folder);
            self.settings_names.extend(aliases(file));
            if let Some(name) = file.file_name() {
                for f in aliases(&folder) {
                    self.settings_names.push(f.join(name));
                }
            }
            self.settings = Some((file.to_path_buf(), folder));
        }
    }

    /// Watch flume's accounts folder `folder`, each `host.toml` in it at any
    /// depth, where it is there; else the nearest folder on its way, alone,
    /// until it is made. Watched again where what it watches for it moved.
    pub fn accounts(&mut self, folder: &Path) {
        let (watched, mode) = match folder.is_dir() {
            true => (folder.to_path_buf(), RecursiveMode::Recursive),
            false => {
                let Some(on_its_way) = folder.ancestors().skip(1).find(|a| a.is_dir()) else {
                    return;
                };
                (on_its_way.to_path_buf(), RecursiveMode::NonRecursive)
            }
        };
        if let Some((_, held)) = &self.accounts {
            if *held == watched {
                return;
            }
            let held = held.clone();
            self.remove(&held);
        }
        let tells = Seen {
            accounts: true,
            ..Seen::default()
        };
        if self.add(&watched, mode, tells) {
            self.accounts_names = aliases(folder);
            self.accounts = Some((folder.to_path_buf(), watched));
        }
    }

    /// Watch each of `repositories`, and no other: a repository the index
    /// adds is watched at once, and one it drops is watched no longer. A
    /// repository already watched is watched again where its first worktree
    /// was made. Each repository it watched afresh.
    pub fn repositories(&mut self, repositories: &[PathBuf]) -> Vec<PathBuf> {
        let keep: BTreeSet<&PathBuf> = repositories.iter().collect();
        let gone: Vec<PathBuf> = self
            .repositories
            .keys()
            .filter(|r| !keep.contains(r))
            .cloned()
            .collect();
        for r in gone {
            // The common folder last: what is under it needs its stream.
            let paths = self.repositories.remove(&r).unwrap_or_default();
            for p in paths.iter().rev() {
                self.remove(p);
            }
            self.names.remove(&r);
        }
        repositories
            .iter()
            .filter(|r| self.repository(r))
            .cloned()
            .collect()
    }

    /// Watch `common`'s refs, and its worktrees where it has any now:
    /// whether it was watched by none of them before.
    pub fn repository(&mut self, common: &Path) -> bool {
        let new = !self.repositories.contains_key(common);
        let wanted = repository_paths(common);
        let had = self.repositories.get(common).cloned().unwrap_or_default();
        let wanted_paths: Vec<PathBuf> = wanted.iter().map(|(p, _)| p.clone()).collect();
        if had == wanted_paths && !new {
            return false;
        }
        for p in had.iter().filter(|p| !wanted_paths.contains(p)) {
            self.remove(p);
        }
        let one = BTreeSet::from([common.to_path_buf()]);
        let tells = Seen {
            repositories: one.clone(),
            worktrees: one,
            ..Seen::default()
        };
        let mut watched = Vec::new();
        for (p, mode) in wanted {
            if had.contains(&p) || self.add(&p, mode, tells.clone()) {
                watched.push(p);
            }
        }
        // A repository watched afresh is read by whatever asked for it: it is
        // no part of what the watch missed.
        if new {
            self.missed.repositories.remove(common);
            self.missed.worktrees.remove(common);
        }
        self.repositories.insert(common.to_path_buf(), watched);
        self.names.insert(common.to_path_buf(), aliases(common));
        new
    }

    /// Watch `registry`, the host's registry of running checks.
    pub fn runs(&mut self, registry: &Path) {
        let tells = Seen {
            runs: true,
            ..Seen::default()
        };
        if self.registry.as_deref() != Some(registry)
            && std::fs::create_dir_all(registry).is_ok()
            && self.add(registry, RecursiveMode::NonRecursive, tells)
        {
            self.registry = Some(registry.to_path_buf());
            self.registry_names = aliases(registry);
        }
    }

    /// What a burst of events at `paths` touched.
    pub fn seen<'a>(&self, paths: impl IntoIterator<Item = &'a Path>) -> Seen {
        let mut seen = Seen::default();
        for path in paths {
            if self
                .settings_names
                .iter()
                .any(|n| n == path || n.starts_with(path))
            {
                seen.settings = true;
            }
            if self
                .state
                .iter()
                .any(|s| path == s || path.parent() == Some(s.as_path()))
            {
                seen.state = true;
            }
            if under(path, &self.accounts_names)
                || self.accounts_names.iter().any(|n| n.starts_with(path))
            {
                seen.accounts = true;
            }
            if under(path, &self.registry_names) {
                seen.runs = true;
            }
            for (common, names) in &self.names {
                if names.iter().any(|n| tells(n, path)) {
                    seen.repositories.insert(common.clone());
                }
                if names.iter().any(|n| tells_worktrees(n, path)) {
                    seen.worktrees.insert(common.clone());
                }
            }
        }
        seen
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// How long a test waits for the system's reports of changed files
    /// before it fails, naming this computer as the cause.
    const LOST_AFTER: Duration = Duration::from_secs(120);

    /// What `told` answers, a wait on a report of the system: `each` runs
    /// at once and then each second until it does, and the test fails where
    /// `told` has not answered within [`LOST_AFTER`], saying that `what` had no
    /// report. The seconds are the computer's own, counted by a thread: the
    /// kit's clock is paused, and moves past any time while the system is
    /// yet to report.
    pub(crate) async fn reported<T>(
        what: &str,
        told: impl std::future::Future<Output = T>,
        mut each: impl FnMut(),
    ) -> T {
        let (tick, mut seconds) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            while tick.send(()).is_ok() {
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        let since = std::time::Instant::now();
        let mut told = std::pin::pin!(told);
        loop {
            tokio::select! {
                biased;
                answer = &mut told => return answer,
                _ = seconds.recv() => {
                    assert!(
                        since.elapsed() < LOST_AFTER,
                        "this computer lost its reports of changed files, so this is no \
                         fault of the change: no report of {what} came within {LOST_AFTER:?}"
                    );
                    each();
                }
            }
        }
    }

    /// Starts again each stream of `watch` that the system would not start,
    /// under load, until each runs: each try is the system's answer to a
    /// watch made afresh, and no try waits on a clock. The test fails where
    /// one still does not run after [`LOST_AFTER`].
    fn running(watch: &mut Watch) {
        let since = std::time::Instant::now();
        while watch.stalled() {
            assert!(
                since.elapsed() < LOST_AFTER,
                "this computer lost its reports of changed files, so this is no fault of the \
                 change: the system started no watch of files within {LOST_AFTER:?}"
            );
            watch.revive();
        }
    }

    /// An open, a read and a close after a read change nothing; a close
    /// after a write, a write, a create and a rename do.
    #[test]
    fn a_read_is_no_change() {
        use notify_debouncer_full::notify::event::{
            AccessKind, AccessMode, CreateKind, DataChange, EventKind, ModifyKind, RenameMode,
        };
        for kind in [
            EventKind::Access(AccessKind::Open(AccessMode::Any)),
            EventKind::Access(AccessKind::Read),
            EventKind::Access(AccessKind::Close(AccessMode::Read)),
        ] {
            assert!(reads_only(&kind), "{kind:?}");
        }
        for kind in [
            EventKind::Access(AccessKind::Close(AccessMode::Write)),
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            EventKind::Create(CreateKind::File),
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
        ] {
            assert!(!reads_only(&kind), "{kind:?}");
        }
    }

    /// A folder of the test's own under the kit's state folder.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(state: &Path, name: &str) -> Scratch {
            let dir = state.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(std::fs::canonicalize(&dir).unwrap())
        }
    }

    /// What a path newly watched tells of is read as missed on macOS, once,
    /// and nothing of the paths watched before it.
    #[test]
    fn a_path_newly_watched_is_read_as_missed() {
        crate::in_kit(|kit, _| {
            let scratch = Scratch::new(kit.state(), "missed");
            let (state, dir) = (scratch.0.join("state"), scratch.0.join("state/host"));
            let common = scratch.0.join("repo.git");
            let registry = scratch.0.join("runs");
            for p in [&dir, &common.join("refs")] {
                std::fs::create_dir_all(p).unwrap();
            }
            let (mut watch, _bursts) = Watch::new().unwrap();
            watch.state(&state, &dir);
            watch.repositories(std::slice::from_ref(&common));
            running(&mut watch);
            let missed = watch.missed();
            assert_eq!(missed.state, MISSES);
            assert!(!missed.runs);
            assert!(watch.missed().is_empty(), "read as missed once");

            // Its first worktree made: the repository is read again, and
            // nothing else is.
            std::fs::create_dir_all(common.join("worktrees/a")).unwrap();
            assert!(!watch.repository(&common), "watched already");
            running(&mut watch);
            let missed = watch.missed();
            assert_eq!(missed.repositories.contains(&common), MISSES);
            assert!(!missed.state && !missed.settings && !missed.runs);

            watch.runs(&registry);
            running(&mut watch);
            let missed = watch.missed();
            assert_eq!(missed.runs, MISSES);
            assert!(!missed.state && !missed.settings && missed.repositories.is_empty());
        })
    }

    /// Stand-ins for the system's file service, which count what they are
    /// asked by the real path of each stream, as tests of one process share
    /// them.
    pub(crate) mod service {
        use super::*;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Asked {
            Start,
            Stop,
        }

        static ASKED: Mutex<Vec<(Asked, PathBuf)>> = Mutex::new(Vec::new());

        fn ask(what: Asked, root: &Path) {
            held(&ASKED).push((what, root.to_path_buf()));
        }

        /// How often the service was asked `what` of a stream under `under`.
        pub(crate) fn asked(what: Asked, under: &Path) -> usize {
            held(&ASKED)
                .iter()
                .filter(|(w, root)| *w == what && root.starts_with(under))
                .count()
        }

        /// A watcher as notify's FSEvents one is at its worst: each change of its paths
        /// stops its stream, where one runs, and starts another, and its
        /// drop stops it.
        pub(crate) struct Counted {
            paths: Vec<PathBuf>,
        }

        impl Counted {
            fn stop(&self) {
                if let Some(root) = self.paths.first() {
                    ask(Asked::Stop, root);
                }
            }

            fn start(&self) {
                if let Some(root) = self.paths.first() {
                    ask(Asked::Start, root);
                }
            }
        }

        impl Watcher for Counted {
            fn new<F: EventHandler>(_: F, _: Config) -> notify::Result<Self> {
                Ok(Counted { paths: Vec::new() })
            }

            fn watch(&mut self, path: &Path, _: RecursiveMode) -> notify::Result<()> {
                self.stop();
                self.paths.push(path.to_path_buf());
                self.start();
                Ok(())
            }

            fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
                self.stop();
                self.paths.retain(|p| p != path);
                self.start();
                Ok(())
            }

            fn kind() -> WatcherKind {
                WatcherKind::NullWatcher
            }
        }

        impl Drop for Counted {
            fn drop(&mut self) {
                self.stop();
            }
        }

        /// A watcher whose service takes each question and never answers.
        pub(crate) struct Silent;

        /// The thread that asks waits for as long as the process runs.
        fn never(what: Asked, root: &Path) -> ! {
            ask(what, root);
            loop {
                std::thread::park();
            }
        }

        impl Watcher for Silent {
            fn new<F: EventHandler>(_: F, _: Config) -> notify::Result<Self> {
                Ok(Silent)
            }

            fn watch(&mut self, path: &Path, _: RecursiveMode) -> notify::Result<()> {
                never(Asked::Start, path)
            }

            fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
                never(Asked::Stop, path)
            }

            fn kind() -> WatcherKind {
                WatcherKind::NullWatcher
            }
        }

        /// A watch over a stream of `W` for each root, on any system.
        pub(crate) fn watch<W: Watcher + Send + 'static>() -> (Watch, Bursts) {
            Watch::over::<Roots<W>>().unwrap()
        }
    }

    /// A host of 15 repositories asks the file service for one stream for
    /// each and one for its state folder, whatever its polls, its runs and
    /// its worktrees do; a repository that comes starts one more, one that
    /// goes stops its own, and the watch's end asks nothing.
    #[test]
    fn only_a_repository_that_comes_or_goes_asks_the_file_service() {
        use service::{asked, Asked};
        let folder = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(folder.path()).unwrap();
        let (state, dir) = (root.join("state"), root.join("state/host"));
        let registry = state.join("running");
        std::fs::create_dir_all(&dir).unwrap();
        let mut repositories: Vec<PathBuf> =
            (0..15).map(|n| root.join(format!("{n}.git"))).collect();
        for r in &repositories {
            std::fs::create_dir_all(r.join("refs/heads")).unwrap();
        }
        let count = || (asked(Asked::Start, &root), asked(Asked::Stop, &root));
        let (mut watch, _bursts) = service::watch::<service::Counted>();
        watch.state(&state, &dir);
        watch.repositories(&repositories);
        watch.runs(&registry);
        assert_eq!(count(), (16, 0));

        // An hour of polls, in which 60 worktrees come and go twice, each
        // repository's first and last among them, and each poll finds
        // another run.
        for minute in 0..60 {
            let r = &repositories[minute % 15];
            let worktrees = r.join("worktrees");
            match minute / 15 % 2 {
                0 => {
                    for w in 0..4 {
                        std::fs::create_dir_all(worktrees.join(w.to_string())).unwrap();
                    }
                }
                _ => std::fs::remove_dir_all(&worktrees).unwrap(),
            }
            std::fs::create_dir_all(r.join(format!("sluice/.runs/{minute}"))).unwrap();
            watch.repository(r);
            watch.repositories(&repositories);
            watch.runs(&registry);
        }
        assert_eq!(count(), (16, 0));

        let gone = repositories.pop().unwrap();
        watch.repositories(&repositories);
        assert_eq!(count(), (16, 1));
        assert_eq!(asked(Asked::Stop, &gone), 1);
        repositories.push(gone);
        watch.repositories(&repositories);
        assert_eq!(count(), (17, 1));

        drop(watch);
        assert_eq!(count(), (17, 1), "its end asks nothing");
    }

    /// Once the file service was restarted, each stream is opened again and
    /// the old one let go, once, and all it tells of is read as missed;
    /// while the same process serves, or none is found, nothing is asked.
    #[test]
    fn a_restart_of_the_file_service_opens_each_stream_again() {
        use service::{asked, Asked};
        let folder = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(folder.path()).unwrap();
        let (state, common) = (root.join("state"), root.join("repo.git"));
        for p in [&state, &common.join("refs")] {
            std::fs::create_dir_all(p).unwrap();
        }
        let count = || (asked(Asked::Start, &root), asked(Asked::Stop, &root));
        let (mut watch, _bursts) = service::watch::<service::Counted>();
        watch.state(&state, &state);
        watch.repositories(std::slice::from_ref(&common));
        for now in [Some(1), Some(1), None, Some(1)] {
            watch.serves(now);
        }
        watch.missed();
        assert_eq!(count(), (2, 0));
        watch.serves(Some(2));
        assert_eq!(count(), (4, 2));
        let missed = watch.missed();
        assert!(missed.state && missed.repositories.contains(&common));
        watch.serves(Some(2));
        assert_eq!(count(), (4, 2));
        assert!(watch.missed().is_empty());
    }

    /// The file service of this Mac is found, and found again by its id.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_file_service_is_found() {
        let pid = super::service(None);
        assert!(pid.is_some());
        assert_eq!(super::service(pid), pid);
    }

    /// A folder still wanted under a root no longer watched gets a stream of
    /// its own, and the root's stops.
    #[test]
    fn a_folder_under_one_let_go_keeps_a_stream() {
        use service::{asked, Asked, Counted};
        let folder = tempfile::tempdir().unwrap();
        let outer = std::fs::canonicalize(folder.path()).unwrap();
        let inner = outer.join("inner");
        std::fs::create_dir_all(&inner).unwrap();
        let mut roots = Roots::<Counted>::new(|_| {}, Config::default()).unwrap();
        roots.watch(&outer, RecursiveMode::NonRecursive).unwrap();
        roots.watch(&inner, RecursiveMode::Recursive).unwrap();
        assert_eq!(asked(Asked::Start, &outer), 1);
        roots.unwatch(&outer).unwrap();
        assert_eq!(asked(Asked::Start, &inner), 1);
        assert_eq!(asked(Asked::Stop, &outer), 1);
        assert_eq!(roots.streams.keys().collect::<Vec<_>>(), [&inner]);
    }

    /// Of what a root's stream reports, a folder watched alone takes itself
    /// and its entries, and one watched at any depth all that is under it.
    #[test]
    fn a_folder_watched_alone_takes_its_entries_alone() {
        let wanted = |deep| Wanted {
            real: PathBuf::from("/r"),
            deep,
        };
        for (path, alone, deep) in [
            ("/r", true, true),
            ("/r/a", true, true),
            ("/r/a/b", false, true),
            ("/other", false, false),
        ] {
            assert_eq!(wanted(false).takes(Path::new(path)), alone, "{path}");
            assert_eq!(wanted(true).takes(Path::new(path)), deep, "{path}");
        }
    }

    /// A stream the system will not start is asked for less and less, and
    /// once a minute at the least.
    #[test]
    fn a_stalled_stream_is_asked_for_less_and_less() {
        let waits = [0, 1, 2, 5, 6, 40].map(|n| stalled_for(n).as_secs());
        assert_eq!(waits, [1, 2, 4, 32, 60, 60]);
    }

    /// A write to a repository's refs that another process makes, with
    /// no command telling the host process, comes as a burst of the
    /// system's file events that the watch reads as that repository's
    /// change. The ref is written anew each second until a burst tells of
    /// it, as any of the writes read as the change proves the same, so one
    /// report lost or late does not hold the test; where none comes within
    /// [`LOST_AFTER`], it fails and names this computer as the cause. The
    /// host process learns of change from such events
    /// (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop`).
    #[test]
    fn a_write_to_a_repositorys_refs_is_read_as_its_change() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let scratch = Scratch::new(kit.state(), "refs-write");
            let common = scratch.0.join("repo.git");
            std::fs::create_dir_all(common.join("refs/heads")).unwrap();
            let (mut watch, mut bursts) = Watch::new().unwrap();
            watch.repositories(std::slice::from_ref(&common));
            running(&mut watch);
            let told = async {
                loop {
                    let burst = bursts.next().await.expect("the watch lives");
                    let Ok(events) = burst else { continue };
                    let seen = watch.seen(
                        events
                            .iter()
                            .flat_map(|e| e.paths.iter().map(PathBuf::as_path)),
                    );
                    if seen.repositories.contains(&common) {
                        break;
                    }
                }
            };
            let mut writes = 0;
            reported("a write to a repository's refs", told, || {
                std::fs::write(common.join("refs/heads/main"), format!("b{writes}\n")).unwrap();
                writes += 1;
            })
            .await;
        });
    }

    /// The mark of a repository's files is another once a branch moves, is
    /// made or is packed, or a worktree's `HEAD` moves; and the same where
    /// what no event tells of its refs was written: a lock, the index of a
    /// worktree, an object.
    #[test]
    fn a_repositorys_print_moves_with_its_refs_alone() {
        let folder = tempfile::tempdir().unwrap();
        let common = folder.path();
        let write = |at: &str, text: &str| {
            let at = common.join(at);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            let new = at.with_extension("new");
            std::fs::write(&new, text).unwrap();
            std::fs::rename(new, at).unwrap();
        };
        assert_eq!(print(common), print(common), "a folder with nothing in it");
        write("refs/heads/main", "a");
        write("worktrees/w/HEAD", "ref: refs/heads/main");
        let mut last = print(common);
        assert_eq!(print(common), last);
        for at in ["refs/heads/main.lock", "worktrees/w/index", "objects/aa/bb"] {
            write(at, "x");
            assert_eq!(print(common), last, "{at}");
        }
        for at in [
            "refs/heads/main",
            "refs/heads/unit/a",
            "packed-refs",
            "worktrees/w/HEAD",
        ] {
            write(at, "b");
            let now = print(common);
            assert_ne!(now, last, "{at}");
            last = now;
        }
        std::fs::remove_file(common.join("refs/heads/unit/a")).unwrap();
        assert_ne!(print(common), last, "a branch removed");
    }

    /// An event tells of a change to a repository's refs, and not of a lock,
    /// another file of git's or a file of sluice's.
    #[test]
    fn an_event_tells_of_refs_alone() {
        let common = Path::new("/r/repo.git");
        for told in [
            "refs/heads/main",
            "refs/sluice-fetched/origin/main",
            "packed-refs",
            "worktrees/a/HEAD",
        ] {
            assert!(tells(common, &common.join(told)), "{told}");
        }
        for not in [
            "refs/heads/main.lock",
            "index",
            "FETCH_HEAD",
            "objects/ab/cdef",
            "worktrees/a/index",
            "sluice/main/lock",
            "sluice/.runs/p/out.log",
        ] {
            assert!(!tells(common, &common.join(not)), "{not}");
        }
        assert!(!tells(common, Path::new("/r/other.git/refs/heads/main")));
    }
}
