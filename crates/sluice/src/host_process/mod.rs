//! sluice's host process: the one process for each user on a host that moves
//! every repository's queues, each apart, holds the host's bound on runs, and
//! reads each repository it holds for the watches and waits that follow it. A
//! command that needs the host's queues moved reaches it or starts it; it ends
//! once nothing is in play and nothing follows it, and keeps nothing the
//! records and the host's state do not hold.
//!
//! ```text
//! $XDG_STATE_HOME/sluice/host/        (default ~/.local/state)
//!   lock           held by the host process while it lives
//!   start.lock     held by a command starting it, and by the process as
//!                  it decides to end
//!   version        its version, pid and start time, written whole
//!   newest         the newest sluice that has run as its host process,
//!                  written whole, never lowered
//!   drained        while the host is drained: since when, and what the next
//!                  process starts by ([`drain`])
//!   log            what its passes say, its warnings and failures; turned
//!                  over at a size, with the few before it kept as log.1 and
//!                  on ([`own_log`])
//!   repositories   the index of repositories, written whole
//!   stores/sluice_<drive>/
//!                  each drive's store, the drive its submissions' submit
//!                  named, and `sluice_local` for those that named none,
//!                  which it alone opens, and shuts before it ends or hands
//!                  over
//!   stores/sluice_host/
//!                  sluice's store of the host, which holds each worktree's
//!                  claim, belongs to no drive and never syncs
//! <the user's directory>/host-<digest>.sock
//!                  the socket that takes every request
//! <the user's directory>/git/<digest>.sock
//!                  the git hook's own, which takes its transaction alone
//! ```
//!
//! No run of sluice's reaches the first socket, since who asks there acts as
//! the person; the hook asks at the second, from inside a run and from
//! outside (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`).
//!
//! Each socket is in the user's own short directory, named by a digest of
//! the state folder's real path, so each state folder has its own process
//! and a socket's path stays within the 104 bytes macOS binds, however deep
//! the state folder.
//!
//! The host process runs a tokio runtime at its edge
//! (`tokio-streams-before-rxrust@0b9fc11cda8b`): the socket, the connections,
//! the signals, the timers, the file events and each repository's scheduler are
//! tokio tasks. The core and its seams stay synchronous: the host process calls
//! them on tokio's pool for blocking work. It waits on events and timers, on
//! tokio's clock, and no wait of it sleeps and looks again. `SIGTERM` and
//! `SIGINT` stop each host process.
//!
//! Each worker of the host process, a run's supervisor, a git command, a
//! credential command, an equip step or a release command, is its child in
//! a process group of its own, started through weir-resident's `Children`
//! and recorded in `host/children/`. A stop ends the children, and a run
//! that ends so has no outcome. A hand-over starts the newer image afresh
//! in place, with the same pid, so the children stay its own. Each
//! `sluice exec` it runs is passed on with its client's connection, and the
//! image started afresh follows it on (`commands`). A host process that
//! starts ends the groups that a killed host process left.
//!
//! `sluice daemon` is the same process with its idle end off, on a machine that
//! chooses to keep it running. It takes the host's place from a host process
//! that ends when idle, which ends for it, and waits behind another daemon.
//! Every host process hands over by starting afresh in its own process, keeping
//! its pid and its socket, so whatever keeps it running keeps the new image.

pub mod ask;
pub mod asks;
pub mod changes;
pub mod claims;
pub mod client;
pub mod clock;
pub mod clones;
pub mod commands;
pub mod conflicts;
pub mod doors;
pub mod drain;
pub mod environment;
pub mod folder;
pub mod index;
pub mod joined;
pub mod no_queue;
pub mod own_log;
pub mod pass;
pub mod protection;
pub mod protocol;
pub mod reads;
pub mod refresh;
mod registered;
pub mod results;
pub mod room;
pub mod state;
pub mod subscription;
pub mod tasks;
pub mod transaction;
pub mod upkeep;
pub mod version;
pub mod watch;
pub mod worktrees;

use std::ffi::OsString;
use std::fs::File;
use std::io::ErrorKind;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, Notify};
use tokio::time::Instant;
use tokio_util::codec::{FramedRead, LinesCodec};
use tokio_util::sync::CancellationToken;
use weir_resident::tasks::Tasks as Resident;

use crate::exec::Host;
use crate::host_settings::{HostSettings, Look};
use crate::instance::Instance;
use crate::profiles::places::{repository_key, user_scratch, USER_SCRATCH_VAR};
use crate::version::Version;
pub use ask::{Here, Holding, Holds, HostProcess, Socketed, Subscription};
use drain::Leaving;
use folder::Folder;
pub(crate) use own_log::{log, log_again};
use protocol::{Answer, FollowKind, Hello, Named, Request, RoomView};
use room::{Room, Shared};

/// Set to `record` in tests: the host process takes no pass of its own, and
/// passes only when a command asks.
pub const ROUND_SLEEP_VAR: &str = "SLUICE_ROUND_SLEEP";

/// The variable a daemon starting afresh in place names its start lock's
/// descriptor in, so the image started afresh holds it until its
/// socket answers.
pub const START_LOCK_FD_VAR: &str = "SLUICE_START_LOCK_FD";

/// The variable a daemon starting afresh in place names its socket's
/// descriptor in, so the image started afresh answers on the same socket,
/// and a command that connects meanwhile waits in its queue.
pub const SOCKET_FD_VAR: &str = "SLUICE_SOCKET_FD";

/// As [`SOCKET_FD_VAR`], for the git hook's own socket.
pub const HOOK_SOCKET_FD_VAR: &str = "SLUICE_HOOK_SOCKET_FD";

/// The variable a host process starting afresh in place names the host's
/// lock's descriptor in, so the image started afresh holds the lock its
/// last image held, with no moment between the two in which another
/// process may take it.
pub const LOCK_FD_VAR: &str = "SLUICE_LOCK_FD";

/// The variable a host process that hands over names a descriptor in, to
/// which its successor writes once its socket answers.
pub const READY_FD_VAR: &str = "SLUICE_READY_FD";

/// The variable a host process starting afresh in place names the
/// descriptor of a file in, which holds each `sluice exec` it passes on:
/// the descriptor of its client's connection, kept open across the start,
/// its request and where it had got (`commands::PassedDoc`).
pub const EXECS_FD_VAR: &str = "SLUICE_EXECS_FD";

/// How often a repository with nothing in play is read, at most, by the host
/// process's look, at once after a command tells of a change: the minute's
/// backstop, a reading of each idle repository at least this often, for a
/// change no event reported, the resident's one backstop
/// (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`).
/// No reading asks a remote; only an act does
/// (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
pub const IDLE_READ: Duration = weir_resident::wait::BACKSTOP;

/// The tick a reading is current within for a one-shot read.
pub const READ_TICK: Duration = Duration::from_secs(3);

/// How long a one-shot read waits for the state read of a change before
/// its ask, at most: the round's retry bound and a tick, a backstop for a
/// host whose own files are not read in time.
pub fn read_for() -> Duration {
    crate::retry::COMMAND_FOR + READ_TICK
}

/// The threads of tokio's pool for blocking work, at most: a worker for
/// each repository in play, the looks, and the connections that read. The
/// tests' kit bounds its own pool to it, as `main` bounds the host's.
pub const BLOCKING_THREADS: usize = 256;

/// The longest line a connection reads.
const LINE_MAX: usize = 1 << 20;

/// How long a host process that is no daemon stays idle before it ends:
/// a command that closes one connection and opens the next within it
/// meets the same process. It is the time the host process looked at
/// whether it was idle before it ran on tokio.
const IDLE_LINGER: Duration = Duration::from_millis(100);

/// How long a connection waits for its hello and its request.
const ASK_WAIT: Duration = Duration::from_secs(10);

/// The files of `host/`, by their names in it.
const LOCK: &str = "lock";
const START_LOCK: &str = "start.lock";
const VERSION: &str = "version";
const NEWEST: &str = "newest";
const LOG: &str = "log";

/// Where one state folder's host process keeps its files and its sockets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// sluice's state folder, `$XDG_STATE_HOME/sluice`.
    pub state: PathBuf,
    /// Its `host/`.
    pub dir: PathBuf,
    /// The socket that takes every request, which no run reaches.
    pub socket: PathBuf,
    /// The git hook's own socket, in a folder apart, which takes its
    /// transaction and nothing else.
    pub hook: PathBuf,
}

/// The two sockets of the host process whose state folder resolves to
/// `state`, in the user's directory `user`: the one that takes every
/// request, and the git hook's.
fn sockets(state: &Path, user: &Path) -> (PathBuf, PathBuf) {
    let key = repository_key(state);
    (
        user.join(format!("host-{key}.sock")),
        user.join("git").join(format!("{key}.sock")),
    )
}

impl Paths {
    /// The host process's of the state folder `state`, its socket in the
    /// user's directory `user`; `host/` is made where it is not there.
    pub fn of(state: &Path, user: &Path) -> Result<Paths> {
        let dir = state.join("host");
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let real = std::fs::canonicalize(state)
            .with_context(|| format!("resolving {}", state.display()))?;
        crate::profiles::places::make_own(user)?;
        let (socket, hook) = sockets(&real, user);
        Ok(Paths {
            state: state.to_path_buf(),
            dir,
            socket,
            hook,
        })
    }

    /// The user's own short directory, or the one the tests name in its
    /// stead, of a process whose environment `var` reads, making nothing.
    fn user_from_env(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<PathBuf> {
        match var(USER_SCRATCH_VAR).filter(|d| !d.is_empty()) {
            Some(d) => Ok(PathBuf::from(d)),
            None => user_scratch(),
        }
    }

    /// The host process's two sockets, `socket` and `hook`, as a process
    /// whose environment `var` reads finds them, making nothing, whether or
    /// not a host process has run.
    pub fn sockets_from_env(
        var: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Result<(PathBuf, PathBuf)> {
        let state = Paths::state_from_env(&var)?;
        Ok(sockets(
            &crate::profiles::checks::resolved(&state),
            &Paths::user_from_env(&var)?,
        ))
    }

    /// As [`Paths::from_env`] finds them, where a host process has had
    /// them, making nothing: `None` where the state folder's `host/` or the
    /// user's directory is not there.
    pub fn found_from_env(
        var: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Result<Option<Paths>> {
        let state = Paths::state_from_env(&var)?;
        let user = Paths::user_from_env(&var)?;
        let dir = state.join("host");
        if !dir.is_dir() || !user.is_dir() {
            return Ok(None);
        }
        let real = std::fs::canonicalize(&state)
            .with_context(|| format!("resolving {}", state.display()))?;
        let (socket, hook) = sockets(&real, &user);
        Ok(Some(Paths {
            state,
            dir,
            socket,
            hook,
        }))
    }

    /// The state folder `$XDG_STATE_HOME/sluice` of a process whose
    /// environment `var` reads, making nothing.
    pub fn state_from_env(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<PathBuf> {
        Ok(match var("XDG_STATE_HOME").filter(|d| !d.is_empty()) {
            Some(d) => PathBuf::from(d),
            None => PathBuf::from(var("HOME").context("HOME is not set")?)
                .join(".local")
                .join("state"),
        }
        .join("sluice"))
    }

    /// As a process whose environment `var` reads finds them: its state
    /// folder `$XDG_STATE_HOME/sluice`, and the user's own short directory,
    /// or the one the tests name in its stead.
    pub fn from_env(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Paths> {
        let state = Paths::state_from_env(&var)?;
        Paths::of(&state, &Paths::user_from_env(&var)?)
    }

    /// This process's.
    pub fn host() -> Result<Paths> {
        Paths::from_env(|k| std::env::var_os(k))
    }

    pub fn lock(&self) -> PathBuf {
        self.dir.join(LOCK)
    }

    pub fn start_lock(&self) -> PathBuf {
        self.dir.join(START_LOCK)
    }

    pub fn version(&self) -> PathBuf {
        self.dir.join(VERSION)
    }

    pub fn log(&self) -> PathBuf {
        self.dir.join(LOG)
    }

    /// A command's index, of the folder at `host/` as each call finds it.
    pub fn index(&self) -> index::Index {
        index::Index::at(&self.dir)
    }

    /// The host process as `host/version` names it, where one has.
    pub fn named(&self) -> Option<Named> {
        let bytes = std::fs::read(self.version()).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// `host/newest`: the newest sluice that has run as this state folder's
    /// host process.
    pub fn newest(&self) -> PathBuf {
        self.dir.join(NEWEST)
    }

    /// The newest sluice that has run as the host process, as
    /// `host/newest` names it; `None` where none has, or the file cannot
    /// be read.
    pub fn newest_run(&self) -> Option<Newest> {
        Newest::from_bytes(&std::fs::read(self.newest()).ok()?)
    }

    /// Why the sluice that says `own` starts no host process, where a
    /// newer sluice has run as the host process: the newer version and its
    /// executable, the sluice to run, and the file to remove; `None` where
    /// none has. A sluice of no version is older than every version, and is
    /// called a sluice of no version, at its revision
    /// (`a-tool-reads-its-version-from-the-package-that-installed-it`).
    pub fn refused_start(&self, own: &Hello) -> Option<String> {
        let newest = self.newest_run()?;
        let theirs = Version::parse(&newest.version)?;
        let version = own.version();
        version::older(version.as_ref(), Some(&theirs)).then(|| {
            let whose = match &version {
                Some(v) => format!("sluice {v}'s"),
                None => "its".to_string(),
            };
            format!(
                "{} starts no host process: sluice {theirs} has run as this host's process{}. \
                 Run sluice {theirs} or newer, or remove {} to run {whose} host process.",
                own.naming(),
                newest
                    .program
                    .as_ref()
                    .map(|p| format!(" ({})", p.display()))
                    .unwrap_or_default(),
                self.newest().display()
            )
        })
    }
}

/// The newest sluice that has run as a state folder's host process, as
/// `host/newest` keeps it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Newest {
    pub version: String,
    /// Its executable, where it knew it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<PathBuf>,
}

impl Newest {
    fn from_bytes(bytes: &[u8]) -> Option<Newest> {
        serde_json::from_slice(bytes).ok()
    }
}

/// `host/newest` raised to `own` where it is absent or unreadable, or names
/// a sluice older than `own`; never lowered. A host process of no version
/// writes it only where it is absent or unreadable, since every version,
/// and another of none, is as new as it or newer.
fn raise_newest(folder: &Folder, own: &Newest) -> Result<()> {
    let held = folder
        .read(NEWEST)
        .ok()
        .and_then(|b| Newest::from_bytes(&b));
    let version = Version::parse(&own.version);
    if held
        .as_ref()
        .is_none_or(|n| version::older(Version::parse(&n.version).as_ref(), version.as_ref()))
    {
        folder.write(NEWEST, &serde_json::to_vec(own)?)?;
    }
    Ok(())
}

/// Why the host process `own`, in `folder`, hands over to no sluice that
/// said `by`: the newest that has run, or its own, is newer; `None` where
/// neither is. A sluice of no version is older than every version.
fn refused_hand_over(folder: &Folder, own: &Named, by: &Hello) -> Option<String> {
    let version = own.release();
    let recorded = folder
        .read(NEWEST)
        .ok()
        .and_then(|b| Newest::from_bytes(&b))
        .and_then(|n| Version::parse(&n.version))
        .filter(|v| !version::older(Some(v), version.as_ref()))
        .or(version)?;
    version::older(by.version().as_ref(), Some(&recorded)).then(|| {
        format!(
            "{} asked this host process, {}, to hand over, and a host process hands over to no \
             sluice older than {recorded}, which has run as this host's process. Run sluice \
             {recorded} or newer.",
            by.naming(),
            own.naming()
        )
    })
}

/// Whether passes are taken only when asked, as this process's environment
/// says: a command's own setting.
pub fn asked_only() -> bool {
    std::env::var(ROUND_SLEEP_VAR).as_deref() == Ok("record")
}

/// Whether passes are taken only when asked, as the environment `env` says:
/// a host process's, from the environment it started with.
pub fn asked_only_in(env: &[(OsString, OsString)]) -> bool {
    env.iter()
        .any(|(k, v)| k == ROUND_SLEEP_VAR && v.as_os_str() == "record")
}

/// What every task of the host process shares.
pub(crate) struct Hosting {
    pub paths: Paths,
    pub named: Named,
    pub room: Shared,
    /// Whether the host is drained: its file, and the room it closes.
    pub drain: drain::Drain,
    pub tasks: tasks::Tasks,
    /// Connections accepted and not yet closed, and the nudge of the host
    /// process's loop as one closes, which looks at whether it is idle.
    pub connections: Arc<Connections>,
    /// Connections accepted whose one request is not answered yet, which
    /// a start afresh answers before it replaces the image.
    pub unanswered: Arc<Unanswered>,
    /// The `sluice exec`s it runs, which a start afresh passes on to the
    /// image started afresh.
    pub execs: Arc<commands::Execs>,
    /// What a connection asks of the host process itself: a hand-over.
    pub control: mpsc::UnboundedSender<Control>,
    /// The host process's tasks, on one tracker under one tree of stop
    /// tokens (`a-resident-tracks-its-tasks-with-tokio-util-and-uses-no-actor-crate@c8571790c0d3`):
    /// each scope of it, its stores' among them, ends with its stop.
    pub resident: Resident,
    /// The scope of the connections: each connection, each subscription
    /// and each read runs as its task, and its stop ends every connection
    /// as the host process ends.
    pub connected: Resident,
    /// Its folder, `host/`, held open since it started: every file it opens
    /// or moves there is named through it, and its device and inode tell a
    /// folder made again at that path, which is not its own.
    pub folder: Arc<Folder>,
    /// The host's settings it holds, which every binding it makes is of.
    pub settings: Arc<tasks::Settings>,
    /// The tokens of sluice's identity it holds, one for each repository,
    /// which every binding it makes holds its own in, on every thread, so
    /// no git call or API call of its gets a repository's token while one
    /// it holds lasts.
    pub tokens: crate::profiles::Tokens,
    /// The stores of the drives the host serves, in `host/stores/`, which
    /// every binding it makes commits each write of its records to, and
    /// which it shuts after every task's last round, before it ends or
    /// hands over.
    pub stores: Arc<crate::profiles::Stores>,
    /// Each worktree's claim by its submitter, kept in sluice's store of
    /// the host, which belongs to no drive and never syncs ([`claims`];
    /// `a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`).
    pub claims: claims::Claims,
    /// The cloud's asks of its previews, read from the store of each drive
    /// a `host.toml` names, which it serves from its start ([`asks`]).
    pub asks: Arc<asks::Asks>,
    /// The repositories the host's drives register, which it serves beside
    /// its index's.
    pub registered: Arc<registered::Registered>,
    /// flume's accounts folder, whose `host.toml` attach the host to its
    /// drives; none where the host has no home to name it.
    pub accounts: Option<PathBuf>,
    /// The child call each program of its bindings runs through, and its
    /// name, which each git command of theirs carries to the git hook.
    pub programs: crate::programs::Programs,
    /// What starts each run's supervisor, which a start afresh waits for
    /// until none is still starting.
    pub supervisors: Arc<crate::runs::EdgeSupervisors>,
    /// The door of each sandboxed run.
    pub doors: Arc<doors::Doors>,
    /// What each repository it serves is, whatever path it is asked about by.
    pub seen: index::Seen,
    /// What pushes the files of runs that ended, which a start afresh stops:
    /// the next image does each end again that this one did not finish.
    pub pushes: Arc<crate::run_push::EdgeWorkers>,
    /// Its children: each worker it starts, a run's supervisor and each
    /// core call's child, and the count of those that run, which its idle
    /// check reads and its loop wakes on.
    pub children: weir_resident::children::Children,
    /// The reads joined: a folder's repository, and each read of
    /// a repository.
    pub reads: reads::Reads,
    /// What the pull request driver remembers of the requests each
    /// repository's waits follow, from one step to the next.
    pub followed: std::sync::Mutex<
        std::collections::BTreeMap<PathBuf, crate::profiles::github::pulls::Remembered>,
    >,
    /// The hooks folder of each folder a request named, which branch
    /// protection's hook is put back in.
    pub hooks: protection::Hooks,
    /// The file events of each repository whose worktrees are followed, and
    /// each folder's follow.
    pub worktree_events: worktrees::Events,
    pub worktree_follows: worktrees::Follows,
}

/// The connections open: each from its accept until its task ends, a
/// panic too, so a host process that is no daemon still ends for being
/// idle (`an-idle-host-process-ends@6928bb83d559`). Each close nudges the
/// host process's loop, which then looks at whether it is idle.
pub(crate) struct Connections {
    open: AtomicUsize,
    closed: Notify,
}

impl Connections {
    pub fn new() -> Self {
        Connections {
            open: AtomicUsize::new(0),
            closed: Notify::new(),
        }
    }

    /// One more connection, counted until the guard drops.
    fn open(self: &Arc<Self>) -> Open {
        self.open.fetch_add(1, Ordering::SeqCst);
        Open(self.clone())
    }

    /// Whether no connection is open.
    fn none(&self) -> bool {
        self.open.load(Ordering::SeqCst) == 0
    }

    /// Once a connection closes, or at once where one closed since the
    /// last wait.
    async fn closed(&self) {
        self.closed.notified().await;
    }
}

/// A connection counted in [`Connections`] until it drops, on every end of
/// its task, a panic too. Its drop nudges the host process's loop.
struct Open(Arc<Connections>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::SeqCst);
        self.0.closed.notify_one();
    }
}

/// The connections whose one request is not answered yet: each from its
/// accept until its answer is sent, or until it becomes a subscription or
/// a session's command, which go on past a start afresh. A start afresh
/// waits until none is left, so a command whose request the image took in
/// is answered and not cut off by the new image.
pub(crate) struct Unanswered(tokio::sync::watch::Sender<usize>);

impl Unanswered {
    pub fn new() -> Self {
        Unanswered(tokio::sync::watch::Sender::new(0))
    }

    /// One more connection, counted until the guard drops.
    fn hold(self: &Arc<Self>) -> Asking {
        self.0.send_modify(|n| *n += 1);
        Asking(self.clone())
    }

    /// Once no connection waits for its answer.
    async fn answered(&self) {
        let mut seen = self.0.subscribe();
        // The sender is `self`, so the wait ends only on a count of 0.
        let _ = seen.wait_for(|n| *n == 0).await;
    }
}

/// A connection counted in [`Unanswered`] until it drops.
pub(crate) struct Asking(Arc<Unanswered>);

impl Drop for Asking {
    fn drop(&mut self) {
        self.0 .0.send_modify(|n| *n -= 1);
    }
}

impl Hosting {
    /// What the waits on `repository` last remembered of the requests they
    /// follow.
    pub(crate) fn followed(&self, repository: &Path) -> crate::profiles::github::pulls::Remembered {
        self.followed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(repository)
            .cloned()
            .unwrap_or_default()
    }

    /// Keep what a wait on `repository` remembers for its next step.
    pub(crate) fn keep_followed(
        &self,
        repository: &Path,
        remembered: crate::profiles::github::pulls::Remembered,
    ) {
        self.followed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(repository.to_path_buf(), remembered);
    }
}

/// What a connection asks of the host process itself.
pub(crate) enum Control {
    /// A newer command asked it to hand over: it starts afresh in place as
    /// the executable the asker named, or as its own where it named none.
    /// Where the asker takes the host's place itself, as a daemon does,
    /// it ends.
    HandOver {
        program: Option<PathBuf>,
        /// The asker, as words name it from its `hello`: its version, or
        /// its revision where it has none.
        by: String,
        /// The asker takes the host's place itself.
        ends: bool,
    },
    /// A command named a repository: the edge watches it, where it does
    /// not yet.
    Noted(PathBuf),
}

impl Hosting {
    /// Whether its folder is gone, or is another made again at its path
    /// since it started.
    fn folder_gone(&self) -> bool {
        folder_gone(&self.paths.dir, &self.folder)
    }

    /// Its index, of the folder it holds, whose list is what it serves:
    /// the repositories a command noted, and those its drives register.
    fn index(&self) -> index::Index {
        index::Index::held(self.folder.clone(), self.registered.clone())
    }

    /// Take in what each repository of its index is: whether each is known. An
    /// index that does not read is said on the log.
    fn look(&self) -> bool {
        let looked = self.seen.look(&self.index());
        if let Err(e) = &looked {
            log_again(&format!("sluice host: reading the index: {e:#}"));
        }
        looked.is_ok()
    }
}

/// Whether the folder at `dir` is gone, or is another made again at that
/// path since `held` was opened there: not the host process's own, which
/// then ends.
fn folder_gone(dir: &Path, held: &Folder) -> bool {
    use std::os::unix::fs::MetadataExt;
    !std::fs::metadata(dir).is_ok_and(|m| m.is_dir() && (m.dev(), m.ino()) == held.id())
}

/// The host process as it started, which its successor starts as: its
/// environment before telemetry took anything out of it, and the executable
/// it started as resolved through every link, or why that could not
/// be read.
#[derive(Clone)]
struct Successor {
    env: Vec<(OsString, OsString)>,
    program: Result<PathBuf, String>,
}

impl Successor {
    /// This process as it starts.
    fn now() -> Successor {
        Successor::in_env(std::env::vars_os().collect())
    }

    /// This process, started in the environment `env`.
    fn in_env(env: Vec<(OsString, OsString)>) -> Successor {
        Successor {
            env,
            program: std::env::current_exe()
                .and_then(std::fs::canonicalize)
                .map_err(|e| format!("the executable the host process started as: {e}")),
        }
    }
}

/// How the host process's loop ended: no work in play, a signal or its
/// state folder gone. A hand-over does not end it: the process starts
/// afresh in place.
enum Ending {
    Ended,
}

/// What an earlier image of this process, or the process that started it,
/// handed it by descriptor, each taken out of the environment and set to
/// close on exec, so no child inherits it. Taken first in `main`, before
/// any thread or child starts.
#[derive(Default)]
pub struct Carried {
    /// The start lock a daemon started afresh in place was handed, held
    /// until its socket answers.
    pub start: Option<File>,
    /// The socket a daemon started afresh in place was handed, which it
    /// answers on as it is.
    pub socket: Option<std::os::unix::net::UnixListener>,
    /// The git hook's own socket, handed as `socket` is; `None` from a
    /// sluice that had none.
    pub hook: Option<std::os::unix::net::UnixListener>,
    /// Where a successor says that its socket answers.
    pub ready: Option<File>,
    /// The host's lock a host process started afresh in place was handed,
    /// which it holds as its last image held it.
    pub lock: Option<File>,
    /// Each `sluice exec` its last image passed on: its client's
    /// connection, and its request and where it had got, or why that could
    /// not be read.
    execs: Vec<(OwnedFd, std::result::Result<commands::PassedDoc, String>)>,
}

/// The descriptor `var` names, taken out of the environment and set to
/// close on exec again; `None` where none was handed, or the variable
/// names no open descriptor.
fn take_fd(var: &str) -> Option<OwnedFd> {
    let named = std::env::var_os(var)?;
    std::env::remove_var(var);
    take_raw(named.to_str()?.parse().ok()?)
}

/// The descriptor `fd`, which this process's last image or the process
/// that started it named for it, set to close on exec again; `None` where
/// it is not open.
fn take_raw(fd: RawFd) -> Option<OwnedFd> {
    // SAFETY: the descriptor is this process's from its last image, or the
    // process that started it, which named it for this process alone; only
    // one that is open is taken.
    let held = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) };
    nix::fcntl::fcntl(held, nix::fcntl::FcntlArg::F_GETFD).ok()?;
    nix::fcntl::fcntl(
        held,
        nix::fcntl::FcntlArg::F_SETFD(nix::fcntl::FdFlag::FD_CLOEXEC),
    )
    .ok()?;
    // SAFETY: as above; nothing else of this process owns it.
    Some(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// What this process was handed by descriptor ([`Carried`]).
pub fn take_carried() -> Carried {
    Carried {
        start: take_fd(START_LOCK_FD_VAR).map(File::from),
        socket: take_fd(SOCKET_FD_VAR).map(std::os::unix::net::UnixListener::from),
        hook: take_fd(HOOK_SOCKET_FD_VAR).map(std::os::unix::net::UnixListener::from),
        ready: take_fd(READY_FD_VAR).map(File::from),
        lock: take_fd(LOCK_FD_VAR).map(File::from),
        execs: take_fd(EXECS_FD_VAR)
            .map(|fd| take_execs(File::from(fd)))
            .unwrap_or_default(),
    }
}

/// Each `sluice exec` the document in `file` names, as [`passed_on`] wrote
/// it: the connection its descriptor names, taken, and its request and
/// where it had got, or why they could not be read. A document that cannot
/// be read takes nothing, and its connections close as this process
/// closes what it inherited.
fn take_execs(mut file: File) -> Vec<(OwnedFd, std::result::Result<commands::PassedDoc, String>)> {
    let mut text = String::new();
    if std::io::Read::read_to_string(&mut file, &mut text).is_err() {
        return Vec::new();
    }
    let Ok(entries) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter_map(|entry| {
            let fd = RawFd::try_from(entry.get("fd")?.as_i64()?).ok()?;
            let connection = take_raw(fd)?;
            let doc = serde_json::from_value(entry).map_err(|e| e.to_string());
            Some((connection, doc))
        })
        .collect()
}

/// The document of the `sluice exec`s passed on, in a file of the host's
/// folder that no path names: one entry for each, its connection's
/// descriptor `fd` beside its request and where it had got, read from its
/// start ([`take_execs`]).
fn passed_on(dir: &Path, passed: &[commands::Passed]) -> Result<File> {
    use std::io::{Seek, Write};
    let doc: Vec<serde_json::Value> = passed
        .iter()
        .map(|p| {
            let mut entry = serde_json::to_value(&p.doc)?;
            entry["fd"] = p.connection.as_raw_fd().into();
            Ok(entry)
        })
        .collect::<Result<_>>()?;
    let mut file = tempfile::tempfile_in(dir)
        .with_context(|| format!("a file in {} for the execs passed on", dir.display()))?;
    file.write_all(&serde_json::to_vec(&doc)?)?;
    file.rewind()?;
    Ok(file)
}

/// Close each descriptor that this process inherited and keeps for no use
/// of its own: each at 3 or above that is not set to close on exec. sluice
/// sets each descriptor that it opens to close on exec, and
/// [`take_carried`] sets so each that it takes. A host process runs long,
/// and a descriptor that its starter's caller left open, such as the write
/// end of a test runner's pipe, would stay open as long as it runs, and in
/// each worker that it starts (`nothing-detached@f807c7f5fcea`). Called in
/// `main` after [`take_carried`], before any thread starts. The
/// descriptors that it closed.
pub fn close_inherited() -> Vec<RawFd> {
    let open: Vec<RawFd> = match std::fs::read_dir("/dev/fd") {
        Ok(entries) => entries
            .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
            .collect(),
        Err(_) => return Vec::new(),
    };
    let mut closed = Vec::new();
    for fd in open.into_iter().filter(|fd| *fd > 2) {
        // SAFETY: fcntl and close read only their integer arguments; a
        // descriptor of the listing that is closed already answers EBADF.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        if flags >= 0 && flags & libc::FD_CLOEXEC == 0 && unsafe { libc::close(fd) } == 0 {
            closed.push(fd);
        }
    }
    closed
}

/// `sluice host`: run as the host process of this user's state folder, or,
/// where another holds its lock, end at once and move nothing. `choices`
/// are the telemetry its own command line and sluice's variables choose.
/// Its exit.
pub fn run(choices: crate::telemetry::Choices, carried: Carried) -> Result<i32> {
    run_in(std::env::vars_os().collect(), choices, carried)
}

/// [`run`] in the environment `env`, the one this host process starts with:
/// its state folder, its settings file and its telemetry are those `env`
/// names, and the environment its workers and a successor start from is
/// `env`'s, so a host process a test serves on a thread of its own is held
/// apart from the test's own environment.
pub fn run_in(
    env: Vec<(OsString, OsString)>,
    choices: crate::telemetry::Choices,
    mut carried: Carried,
) -> Result<i32> {
    // Each submission a round takes in names its own span, as a command's
    // does.
    crate::name_submission_spans();
    let successor = Successor::in_env(env);
    let var = |k: &str| {
        successor
            .env
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
    };
    let paths = Paths::from_env(var)?;
    // An image started afresh in place holds the start lock that its last
    // image handed it, until its socket answers.
    let start = carried.start.take();
    let afresh = start.is_some();
    // An older sluice than the newest that has run starts no host process;
    // an image started afresh in place was asked for.
    if !afresh {
        if let Some(why) = paths.refused_start(&Hello::of(crate::version::own())) {
            anyhow::bail!(why);
        }
    }
    let folder =
        Folder::open(&paths.dir).with_context(|| format!("opening {}", paths.dir.display()))?;
    // An image started afresh in place holds the lock its last image
    // handed it.
    let lock = match carried.lock.take() {
        Some(lock) => lock,
        None => match folder.try_lock(LOCK)? {
            Some(lock) => lock,
            None => {
                log("sluice host: another host process holds this host's lock; this one ends");
                return Ok(0);
            }
        },
    };
    // The resident's one runtime, of many threads, with its pool for
    // blocking work bounded
    // (`the-runtime-flavour-is-chosen-in-main-and-tests-pause-tokios-clock@aed40c61e3b7`).
    let runtime = weir_resident::tasks::runtime(BLOCKING_THREADS)
        .context("starting the host process's runtime")?;
    run_holding(
        &runtime,
        Holder {
            paths,
            folder: Arc::new(folder),
            lock,
            choices,
            successor,
            daemon: false,
            start,
            afresh,
            carried,
        },
    )
}

/// `sluice daemon`: run as the host process of this user's state folder, in
/// the foreground, never ending for being idle. It notes the repository it
/// is started in where that has sluice, takes the host's place from a host
/// process that ends when idle, or waits behind another daemon, and stops
/// on `SIGTERM` or `SIGINT`. The start lock its last image handed it is
/// held until its socket answers. Its exit.
pub fn daemon(choices: crate::telemetry::Choices, mut carried: Carried) -> Result<i32> {
    // The resident's one runtime, of many threads, with its pool for
    // blocking work bounded
    // (`the-runtime-flavour-is-chosen-in-main-and-tests-pause-tokios-clock@aed40c61e3b7`).
    let runtime = weir_resident::tasks::runtime(BLOCKING_THREADS)
        .context("starting the host process's runtime")?;
    let successor = Successor::now();
    let paths = Paths::host()?;
    // Its last image noted it: one started afresh notes nothing, so it
    // takes no lock on the start lock it holds.
    let start = carried.start.take();
    let afresh = start.is_some();
    if !afresh {
        // Before it takes the host's lock or asks a host process to
        // hand over.
        if let Some(why) = paths.refused_start(&Hello::of(crate::version::own())) {
            anyhow::bail!(why);
        }
        note_here(&paths, &host_programs(&paths)?);
    }
    let folder = Arc::new(
        Folder::open(&paths.dir).with_context(|| format!("opening {}", paths.dir.display()))?,
    );
    // Until it holds the host, what it says goes where its service manager
    // sends it.
    own_log::turn_opened(&folder);
    // An image started afresh in place holds the lock its last image
    // handed it.
    let handed = carried.lock.take();
    let (lock, start) = match handed.map_or_else(|| folder.try_lock(LOCK), |l| Ok(Some(l)))? {
        Some(lock) => (lock, start),
        None => {
            // A start lock it was handed is let go before it waits, so the
            // host process that holds the host can start afresh itself; the
            // sockets it was handed are no longer the host's.
            drop(start);
            drop(carried.socket.take());
            drop(carried.hook.take());
            // The wait is a core call of the wait's own tasks, whose stop
            // the first of `SIGTERM` and `SIGINT` is.
            let placed = runtime.block_on(async {
                let waiting = weir_resident::tasks::Tasks::new();
                waiting.spawn(|stop| async move {
                    tokio::select! {
                        () = signalled_to_stop() => stop.cancel(),
                        () = stop.cancelled() => {}
                    }
                });
                let stop = waiting.token().clone();
                let (paths, folder, successor) = (paths.clone(), folder.clone(), successor.clone());
                let placed = waiting
                    .core(move |_| take_place(&paths, &folder, &successor, &stop))
                    .await;
                let _ = waiting.stop(tasks::FINISH_FOR).await;
                placed.context("waiting for the host's place")
            })?;
            match placed {
                Some(placed) => placed,
                None => return Ok(0),
            }
        }
    };
    run_holding(
        &runtime,
        Holder {
            paths,
            folder,
            lock,
            choices,
            successor,
            daemon: true,
            start,
            afresh,
            carried,
        },
    )
}

/// The folders of the runs that go on on this computer.
fn live_runs() -> Result<std::collections::BTreeSet<PathBuf>> {
    crate::host_count::HostCount::host()?.run_dirs()
}

/// The repository whose run's folder is `dir`, `<common>/sluice/.runs/...`:
/// its common git directory.
fn repository_of_run(dir: &Path) -> Option<PathBuf> {
    let runs = dir
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == ".runs"))?;
    Some(runs.parent()?.parent()?.to_path_buf())
}

/// The programs of the `sluice host` of `paths`: each run through a child
/// call on its folder, `host/`, each git command naming this host, by its
/// pid and its start time, to the git hook.
fn host_programs(paths: &Paths) -> Result<crate::programs::Programs> {
    let pid = std::process::id();
    let name =
        crate::protect::started(pid as i32).map(|start| crate::protect::host_name(pid, start));
    let direct = weir_resident::children::Direct::new(&paths.dir)
        .with_context(|| format!("the child call of {}", paths.dir.display()))?;
    let supervisors = Arc::new(crate::runs::DirectSupervisors::new(paths.dir.clone()));
    Ok(crate::programs::Programs::new(
        Arc::new(direct),
        name,
        supervisors,
    ))
}

/// The first of `SIGTERM` and `SIGINT`, from now.
async fn signalled_to_stop() {
    use tokio::signal::unix::{signal, SignalKind};
    let (Ok(mut term), Ok(mut int)) = (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
}

/// The repository of the folder the daemon is started in noted in the
/// host's index where it has sluice, as every command notes its own. A
/// folder in no repository, or one with no sluice, notes nothing, and the
/// daemon starts all the same.
fn note_here(paths: &Paths, programs: &crate::programs::Programs) {
    if let Ok(dir) = std::env::current_dir() {
        note_in(&dir, paths, programs);
    }
}

/// The repository that holds the folder `dir`, as its common git
/// directory, read with no process started; an error where none does.
fn repository_of(dir: &Path) -> Result<PathBuf> {
    crate::profiles::local_refs::LocalRefs::open(dir).and_then(|refs| refs.common_dir())
}

/// [`note_here`], the daemon started in `dir`: only a folder that a
/// repository holds is noted.
fn note_in(dir: &Path, paths: &Paths, programs: &crate::programs::Programs) {
    let noted = repository_of(dir).and_then(|repository| {
        let index = paths.index();
        if !index.list()?.contains(&repository) && index::has_sluice(&repository, programs)? {
            index.note(&repository)?;
        }
        Ok(())
    });
    drop(noted);
}

/// How often a daemon looks again at the host's lock while another
/// holds it.
const PLACE_LOOK: Duration = Duration::from_millis(100);

/// The host's place, where another holds its lock as the daemon starts: its
/// lock, and the start lock where it holds that too, until its socket
/// answers; `None` where it was stopped first. A holder that is no daemon,
/// whatever its version, is asked to hand over, as a newer command asks,
/// and waited for as long; the start lock is held meanwhile, so a command
/// that meets neither reaches the daemon. Where the holder still lives
/// then, the daemon fails, naming the log. A holder that is a daemon is
/// asked nothing: this one says once on stderr which daemon it waits for,
/// and takes the host's place once its lock goes, never while a start holds
/// the start lock, so a daemon starting afresh in place keeps its place.
/// The daemon is not the host process while it waits: it looks again every
/// 100 ms on a thread of tokio's pool for blocking work, and `SIGTERM` or
/// `SIGINT` ends the wait through `stop`.
fn take_place(
    paths: &Paths,
    folder: &Folder,
    successor: &Successor,
    stop: &CancellationToken,
) -> Result<Option<(File, Option<File>)>> {
    let client = client::Client::new(
        successor
            .program
            .as_deref()
            .unwrap_or_else(|_| Path::new("sluice")),
        successor.env.clone(),
    )?;
    let mut said = None;
    loop {
        if stop.is_cancelled() {
            return Ok(None);
        }
        if let Some(lock) = folder.try_lock(LOCK)? {
            return Ok(Some((lock, None)));
        }
        let holder = client
            .answering()?
            .map(|c| c.named)
            .or_else(|| paths.named());
        match placing(holder.as_ref(), said) {
            Placing::Behind(named, line) => {
                if let Some(line) = line {
                    eprintln!("{line}");
                    said = Some(named.pid);
                }
                // Until its lock goes, or `host/version` names another.
                loop {
                    std::thread::sleep(PLACE_LOOK);
                    if stop.is_cancelled() {
                        return Ok(None);
                    }
                    if let Some(lock) = folder.try_lock(LOCK)? {
                        match folder.try_lock(START_LOCK)? {
                            Some(start) => {
                                drop(start);
                                return Ok(Some((lock, None)));
                            }
                            None => drop(lock),
                        }
                    }
                    match paths.named() {
                        Some(n) if n.daemon && n.pid == named.pid => {}
                        _ => break,
                    }
                }
            }
            Placing::AskHandOver => match handed_over(paths, folder, &client, successor, stop)? {
                Handed::Placed(placed) => return Ok(Some(placed)),
                Handed::Daemon => {}
                Handed::Stopped => return Ok(None),
            },
        }
    }
}

/// What a daemon that finds the host held does with its holder.
#[derive(Debug, PartialEq, Eq)]
enum Placing {
    /// The holder is a daemon: this one asks it nothing and waits for it
    /// to end, saying so where it has not said so of it yet.
    Behind(Named, Option<String>),
    /// The holder is no daemon, whatever its version, or none names
    /// itself: this one asks it to hand over and end.
    AskHandOver,
}

/// A daemon waits behind a holder that is a daemon, saying once which, by
/// its pid and version, where `said` names no other pid; it asks any other
/// holder to hand over.
fn placing(holder: Option<&Named>, said: Option<u32>) -> Placing {
    match holder {
        Some(named) if named.daemon => Placing::Behind(
            named.clone(),
            (said != Some(named.pid)).then(|| {
                format!(
                    "sluice daemon: the daemon {} of sluice {} holds this host; this one waits \
                     for it to end",
                    named.pid, named.version
                )
            }),
        ),
        _ => Placing::AskHandOver,
    }
}

/// What a daemon asks a host process that is no daemon: to end, its place
/// the daemon's, naming the daemon's own executable where it knows it.
fn daemons_hand_over(successor: &Successor) -> Request {
    Request::HandOver {
        program: successor.program.as_ref().ok().cloned(),
        ends: true,
    }
}

/// Why a daemon fails where the host process `last` that it asked to hand
/// over, or the one `host/version` names, has not ended within the
/// hand-over's wait: naming the log.
fn not_handed_over(last: Option<&Named>, log: &Path) -> String {
    let holder = match last {
        Some(n) => format!("sluice's host process {} (pid {})", n.version, n.pid),
        None => "sluice's host process".to_string(),
    };
    format!(
        "{holder} holds this host, was asked to hand over and has not ended within {} seconds; \
         see {}",
        client::HAND_OVER_WAIT.as_secs(),
        log.display()
    )
}

/// How a host process that is no daemon came to hand over to a daemon.
enum Handed {
    /// Its place is the daemon's: the host's lock and the start lock.
    Placed((File, Option<File>)),
    /// A daemon holds the host now.
    Daemon,
    /// The daemon was stopped first.
    Stopped,
}

/// Under the start lock, have each host process that is no daemon and holds
/// the host hand over, and wait for its lock as long as a newer command
/// waits ([`client::HAND_OVER_WAIT`]).
fn handed_over(
    paths: &Paths,
    folder: &Folder,
    client: &client::Client,
    successor: &Successor,
    stop: &CancellationToken,
) -> Result<Handed> {
    let start = folder.lock(START_LOCK)?;
    let until = std::time::Instant::now() + client::HAND_OVER_WAIT;
    let mut asked = std::collections::BTreeSet::new();
    let mut last = None;
    loop {
        if stop.is_cancelled() {
            return Ok(Handed::Stopped);
        }
        if let Some(lock) = folder.try_lock(LOCK)? {
            return Ok(Handed::Placed((lock, Some(start))));
        }
        // A holder already asked is waited for, with no connection made to
        // it again; one `host/version` names afresh, or none, is reached.
        let known = paths.named().map(|n| n.pid);
        if known.is_none_or(|pid| !asked.contains(&pid)) {
            if let Some(mut c) = client.answering()? {
                if c.named.daemon {
                    return Ok(Handed::Daemon);
                }
                if asked.insert(c.named.pid) {
                    let _ = c.ask(&daemons_hand_over(successor));
                }
                last = Some(c.named);
            }
        }
        if std::time::Instant::now() >= until {
            anyhow::bail!(not_handed_over(
                last.or_else(|| paths.named()).as_ref(),
                &paths.log()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A host process that holds the host's lock, as it starts.
struct Holder {
    paths: Paths,
    folder: Arc<Folder>,
    lock: File,
    choices: crate::telemetry::Choices,
    successor: Successor,
    daemon: bool,
    /// The start lock, held until its socket answers.
    start: Option<File>,
    /// Whether it is a daemon started afresh in place.
    afresh: bool,
    carried: Carried,
}

fn run_holding(runtime: &tokio::runtime::Runtime, holder: Holder) -> Result<i32> {
    let Holder {
        paths,
        folder,
        lock,
        choices,
        successor,
        daemon,
        start,
        afresh,
        carried,
    } = holder;
    let passed = carried.execs;
    let mut lock = Some(lock);
    own_log::take(&folder)?;
    let asked_only = asked_only_in(&successor.env);
    let named = Named {
        version: crate::version::own()
            .map(ToString::to_string)
            .unwrap_or_default(),
        revision: crate::REVISION.to_string(),
        build: crate::BUILD.to_string(),
        pid: std::process::id(),
        since: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        asked_only,
        daemon,
        program: successor.program.as_ref().ok().cloned(),
    };
    let last = paths.named().and_then(|last| last.program);
    folder.write(VERSION, &serde_json::to_vec(&named)?)?;
    // The newest sluice that has run as the host process is kept, so no
    // older sluice starts a host process after it.
    raise_newest(
        &folder,
        &Newest {
            version: named.version.clone(),
            program: named.program.clone(),
        },
    )?;
    // Whether it starts drained is read before its socket answers, so no
    // command starts a run on a host that the last image passed on drained.
    let boot = drain::boot();
    let drained = drain::start(&folder, boot.as_deref())?;
    // A daemon started afresh in place answers on the socket it was handed,
    // so a command that connected meanwhile is answered.
    // The hook's socket is there before the other answers, so a hook that
    // finds this process answering finds its own socket too.
    let hook = match carried.hook {
        Some(hook) => hook,
        None => {
            if let Some(folder) = paths.hook.parent() {
                crate::profiles::places::make_own(folder)?;
            }
            bind(&paths.hook)?
        }
    };
    hook.set_nonblocking(true)?;
    let listener = match carried.socket {
        Some(socket) => socket,
        None => bind(&paths.socket)?,
    };
    listener.set_nonblocking(true)?;
    // Its socket answers, so a command that waited on the start lock its
    // last image or its taking of the host's place held reaches it.
    drop(start);
    // A host process that handed over to this one is told that its
    // socket answers.
    if let Some(mut ready) = carried.ready {
        let _ = std::io::Write::write_all(&mut ready, b"ready\n");
    }
    // The host's settings, held with the sign of their file, which it looks
    // at when the file's folder changes.
    let host_settings = HostSettings::read_in(&successor.env)?;
    let instance = host_settings.held().clone();
    // Its rounds' telemetry, as the host's settings and its own choices
    // say, started before any thread of its own; a change of `[telemetry]`
    // goes to a successor.
    let chosen = crate::telemetry::Settings::choose(
        choices,
        instance.telemetry.as_ref(),
        &crate::profiles::checks::hostname(),
        successor
            .env
            .iter()
            .filter_map(|(k, v)| Some((k.to_str()?.to_string(), v.to_str()?.to_string()))),
    );
    let telemetry = match chosen.send {
        true => match crate::telemetry::Telemetry::start(&chosen) {
            Ok(t) => Some(t),
            Err(e) => {
                log(&format!("sluice host: warning: telemetry off: {e:#}"));
                None
            }
        },
        false => None,
    };
    let settings = tasks::Settings::new(instance.clone());
    let room = Shared::new(Room::over(
        crate::host_count::HostCount::host()?,
        instance.allocation(),
        instance.bound,
        instance.reserved,
    ));
    if let Some(since) = drained {
        log(&format!(
            "sluice host: the host is drained since {since}; it starts no check"
        ));
        room.drain(since);
    }
    // One token for each repository, held for the process's life and shared
    // by its workers and its looks.
    let tokens = crate::profiles::Tokens::default();
    // Each drive's store, opened through weir-resident at its first commit, its
    // client id kept in its folder, speaking the versions of `SPOKEN`, which
    // the cloud's pin marks. What fails of a store is said on the host's
    // log, whatever thread the write ran on, and through `tracing::warn!`. Each
    // drive's store but `local`'s syncs while an account's `host.toml` in
    // flume's accounts folder, as the host's start environment names it, names
    // the drive and lists sluice's store, its tokens signed by the key the host's credential store
    // keeps. The host process's tasks, of which the stores' are a scope.
    let resident = Resident::new();
    // The host's clock decides the times its stores commit and when an
    // ask's lease ends.
    let host_clock = clock::TokioClock::new();
    let peer = instance.peers.name.clone();
    let peer = peer.unwrap_or_else(crate::profiles::checks::hostname);
    let stores = {
        let _entered = runtime.enter();
        crate::profiles::Stores::new(
            &paths.dir,
            &resident,
            sluice_store::drive::SPOKEN,
            crate::store_build(),
        )
        .saying(|line| {
            log_again(&format!("sluice host: {line}"));
            tracing::warn!("{line}");
        })
        .clocked(move || sluice_core::Clock::now(&host_clock))
        .named(peer)
    };
    let accounts = crate::instance::flume_accounts_in(|name| {
        successor
            .env
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    });
    let ending = runtime.block_on(async {
        // Its children, owned on its folder before its first worker, as a
        // scope of its tasks: the sweep of what a stopped host process left
        // and the children of an earlier image owned again
        // (`nothing-detached@f807c7f5fcea`), each child in a process group
        // of its own, recorded in `host/children/`, killed whole where it
        // drops, and ended with its owner
        // (`workers-end-with-their-owner@292e869158d6`). The limit is the
        // bound of its pool for blocking work: a run's supervisor, which
        // `[runs] max` already bounds, or a core call's child, which the
        // pool's bound holds, so no git command or credential command
        // waits for a slot of `[runs] max`
        // (`runs-max-counts-checks-only@2409f7ec2f4f`). That departs in part
        // from `workers-within-their-tools-limit@205585d82c6b`, which has
        // the host's settings give the limit: they give `[runs] max` for
        // checks, and the rest of the limit is the pool's bound.
        let owning = resident.scope();
        let children =
            weir_resident::children::Children::own(&paths.dir, &owning, BLOCKING_THREADS)
                .await
                .with_context(|| format!("owning the children of {}", paths.dir.display()))?;
        // The stores' reads of the host's key are children of the host process.
        let stores = Arc::new(match accounts.clone() {
            Some(folder) => stores.attached(sluice_store::drive::Accounts {
                folder,
                keys: Arc::new(sluice_store::drive::HostCredentials::new(Arc::new(
                    children.clone(),
                ))),
                words: sluice_store::drive::host_calls(),
            }),
            None => stores,
        });
        // The cloud's asks of the host's previews, read from the store of each
        // drive a `host.toml` names ([`asks`]).
        let asks = asks::Asks::new(stores.clone(), move || sluice_core::Clock::now(&host_clock));
        // Each run's supervisor is started on its edge, as a task of the
        // runs' scope, and the run's scheduler is told how its start went.
        let told_to: Arc<std::sync::OnceLock<tasks::Tasks>> = Arc::default();
        let telling = told_to.clone();
        let doors = Arc::new(doors::Doors::new(&paths.hook, resident.scope()));
        let supervisors = crate::runs::EdgeSupervisors::new(
            crate::runs::HostChildren::new(children.clone(), owning.token().clone()),
            resident.scope(),
            Arc::new(move |dir: &Path, outcome: Result<(), String>| {
                if let Err(words) = &outcome {
                    log(&format!("sluice host: {}: {words}", dir.display()));
                }
                if let (Some(tasks), Some(repository)) = (telling.get(), repository_of_run(dir)) {
                    tasks.event(&repository);
                }
            }),
        );
        let supervisors = Arc::new(supervisors.with_doors(doors.clone()));
        // The push of a run's files is a task of the resident's too, and the
        // repository's scheduler reads how it ended.
        let telling = told_to.clone();
        let pushes = Arc::new(crate::run_push::EdgeWorkers::new(
            &resident,
            Arc::new(move |dir: &Path| {
                if let (Some(tasks), Some(repository)) = (telling.get(), repository_of_run(dir)) {
                    tasks.event(&repository);
                }
            }),
        ));
        // Each program of its bindings runs through its children, served
        // from its pool for blocking work, each git command of theirs
        // naming this host to the git hook.
        let owner = children.owner_of();
        let programs = crate::programs::Programs::new(
            Arc::new(children.clone()),
            Some(crate::protect::host_name(owner.pid, owner.start)),
            supervisors.clone(),
        )
        .with_workers(pushes.clone());
        let looked_with = settings.clone();
        let looked_holding = tokens.clone();
        let looked_storing = stores.clone();
        let looked_running = programs.clone();
        let looked_asking = asks.clone();
        let stated_with = settings.clone();
        let stated_holding = tokens.clone();
        let stated_storing = stores.clone();
        let stated_running = programs.clone();
        // Each worktree's claim by its submitter, in sluice's store of the
        // host, which belongs to no drive, and which every binding's release
        // drops once its worktree is gone
        // (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
        let claims = claims::Claims::new(stores.clone());
        let tasks = tasks::Tasks::new(
            tasks::repository_bind(
                room.clone(),
                asked_only,
                named.clone(),
                settings.clone(),
                tokens.clone(),
                stores.clone(),
                programs.clone(),
                Some(asks.clone()),
                Some(claims.clone()),
            ),
            Arc::new(move |r: &Path| {
                index::in_play(
                    r,
                    looked_with.instance(),
                    &looked_holding,
                    &looked_storing,
                    &looked_running,
                    Some(&looked_asking),
                )
                .unwrap_or(tasks::Looked {
                    in_play: true,
                    refused: None,
                    ..Default::default()
                })
            }),
            Arc::new(move |r: &Path| {
                index::state(
                    r,
                    stated_with.instance(),
                    &stated_holding,
                    &stated_storing,
                    &stated_running,
                )
                .map_err(|e| format!("{e:#}"))
            }),
            &resident,
        );
        let tasks = match asked_only {
            true => tasks.passes_when_asked(),
            false => tasks,
        };
        let _ = told_to.set(tasks.clone());
        // A freed part has the repository it is owed to pass at once.
        let told = tasks.clone();
        room.on_free(move |r| told.owed(r));
        let (control, controls) = mpsc::unbounded_channel();
        let connected = resident.scope();
        let registered = registered::Registered::new(
            stores.accounts().cloned(),
            settings.clone(),
            programs.clone(),
            Arc::new(log),
        );
        let hosting = Arc::new(Hosting {
            registered,
            reads: reads::Reads::new(connected.clone()),
            followed: Default::default(),
            hooks: Default::default(),
            worktree_events: Default::default(),
            worktree_follows: Default::default(),
            tasks,
            paths,
            named,
            drain: drain::Drain::new(folder.clone(), room.clone(), boot),
            room,
            connections: Arc::new(Connections::new()),
            unanswered: Arc::new(Unanswered::new()),
            execs: Arc::new(commands::Execs::new()),
            control,
            resident,
            connected,
            folder,
            settings,
            tokens,
            claims,
            stores,
            asks: asks.clone(),
            accounts,
            programs: programs.clone(),
            supervisors,
            doors,
            seen: index::Seen::default(),
            pushes,
            children,
        });
        // Each sandboxed run's door asks this host process, which judges the
        // run's own repository and each that the host has a queue for; the
        // door of each run that went on past the last image is opened again.
        let answering = Arc::downgrade(&hosting);
        hosting.doors.served_by(move |stream, own, turn| {
            if let Some(hosting) = answering.upgrade() {
                connect(&hosting, stream, By::Door(own), Some(turn));
            }
        });
        // A run may rename a repository that it can write, so what each is
        // was read before the run began.
        let looking = Arc::downgrade(&hosting);
        hosting
            .doors
            .after(move || looking.upgrade().is_some_and(|hosting| hosting.look()));
        match live_runs() {
            Ok(live) => {
                // No run is left that began before this image, so none that
                // could have renamed what an earlier one served.
                if live.is_empty() {
                    hosting.seen.begins();
                }
                hosting.doors.again(live);
            }
            Err(e) => log_again(&format!("sluice host: reading the runs that go on: {e:#}")),
        }
        // An ask is taken on a call of its own, as `sluice host` runs a
        // change, and its repository's reading is due once the call answers.
        let taking = Arc::downgrade(&hosting);
        let waking = Arc::downgrade(&hosting);
        asks.taking_with(
            Arc::new(move |repository, open| {
                if let Some(hosting) = taking.upgrade() {
                    commands::take_ask(&hosting, repository, open);
                }
            }),
            Arc::new(move |repository: &Path| {
                if let Some(hosting) = waking.upgrade() {
                    wake_asks(&hosting, repository);
                }
            }),
        );
        // Each repository's document is the one-shot overview's read,
        // joined with it.
        let documenting = Arc::downgrade(&hosting);
        hosting
            .tasks
            .documenting(Arc::new(move |repository, after| {
                let hosting = documenting.clone();
                Box::pin(async move {
                    let hosting = hosting.upgrade()?;
                    reads::document(&hosting, repository, after).await
                })
            }));
        log(&format!(
            "sluice {} {} (revision {}) started{}, pid {}{}",
            if daemon { "daemon" } else { "host" },
            match hosting.named.release() {
                Some(v) => v.to_string(),
                None => "of no version".to_string(),
            },
            hosting.named.revision,
            match (&successor.program, afresh) {
                (Ok(program), true) => format!(" afresh in place as {}", program.display()),
                (Err(_), true) => " afresh in place".to_string(),
                (_, false) => String::new(),
            },
            hosting.named.pid,
            if asked_only {
                "; it passes only when asked"
            } else {
                ""
            }
        ));
        // The repositories it holds, found again; a gone one, or one with
        // no sluice, leaves the index.
        let index = hosting.index();
        match index.prune(|r| !index::has_sluice(r, &hosting.programs).unwrap_or(true)) {
            Ok(gone) => {
                for r in gone {
                    log(&format!(
                        "{}: no sluice here; out of the index",
                        r.display()
                    ));
                }
            }
            Err(e) => log_again(&format!("sluice host: reading the index: {e:#}")),
        }
        // And those its drives register, though no command ran in them here.
        index.renew();
        if let Err(e) = index::know_clones(&index, &hosting.stores) {
            log_again(&format!("sluice host: reading the index: {e:#}"));
        }
        protection::renew(&hosting, last).await;
        // Each `sluice exec` its last image passed on is followed on from
        // where it had got.
        for (connection, doc) in passed {
            commands::take_up(&hosting, connection, doc);
        }
        let listeners = Listeners {
            all: UnixListener::from_std(listener)
                .with_context(|| format!("serving {}", hosting.paths.socket.display()))?,
            hook: UnixListener::from_std(hook)
                .with_context(|| format!("serving {}", hosting.paths.hook.display()))?,
        };
        let ending = serve(
            &hosting,
            listeners,
            TakeUp::new(host_settings),
            &mut lock,
            &successor,
            telemetry.as_ref(),
            controls,
        )
        .await;
        unbind(&hosting.paths);
        hosting.doors.close();
        // A stop ends its children, each with its grace: a run that ended
        // so has no outcome (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
        let _ = owning.stop(tasks::FINISH_FOR).await;
        let _ = hosting.connected.stop(Duration::from_secs(1)).await;
        // Every task has had its last round: each drive's store it opened
        // is shut, so the process after it finds every event committed.
        hosting.stores.shut().await;
        // Every task left of the host process is stopped and waited for.
        let _ = hosting.resident.stop(tasks::FINISH_FOR).await;
        own_log::settle();
        log(&format!(
            "sluice {} {} ends",
            if hosting.named.daemon {
                "daemon"
            } else {
                "host"
            },
            hosting.named.pid
        ));
        ending
    });
    if let Some(t) = telemetry {
        t.finish();
    }
    // The lock goes with the process: a command that takes it, as `sluice
    // host --stop` does, finds none running.
    std::mem::forget(lock);
    ending.map(|_| 0)
}

/// The host process's two sockets, as it serves them.
struct Listeners {
    /// The one that takes every request.
    all: UnixListener,
    /// The git hook's own.
    hook: UnixListener,
}

/// Which socket a connection came by, and so what it may ask.
#[derive(Clone, Debug, PartialEq, Eq)]
enum By {
    /// The one that takes every request.
    All,
    /// The git hook's own, which takes its transaction and nothing else.
    Hook,
    /// A sandboxed run's door, which takes what the hook's does and is bound
    /// to the repository of the run's checkout, which it judges beside those
    /// that the host has a queue for.
    Door(Arc<doors::Own>),
}

impl By {
    /// Why a connection by this socket may not ask `request`; `None` where
    /// it may.
    fn refuses(&self, request: &Request) -> Option<&'static str> {
        (*self != By::All && !matches!(request, Request::ReferenceTransaction { .. })).then_some(
            "this socket takes the transaction of sluice's git hook and nothing else; \
             run a sluice command outside a run",
        )
    }
}

/// How long the host process waits, where a socket gave it no connection,
/// before it asks that socket again.
const ACCEPTS_AGAIN: Duration = Duration::from_millis(100);

/// Removes the host process's two sockets as it ends.
fn unbind(paths: &Paths) {
    for socket in [&paths.socket, &paths.hook] {
        let _ = std::fs::remove_file(socket);
    }
}

/// A socket of the host process at `path`, bound afresh: a socket a dead
/// process left is removed first, as nothing answers on it while this
/// process holds the lock.
fn bind(path: &Path) -> Result<std::os::unix::net::UnixListener> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            return Err(e).with_context(|| format!("removing {}", path.display()))
        }
        _ => {}
    }
    std::os::unix::net::UnixListener::bind(path)
        .with_context(|| format!("binding {}", path.display()))
}

/// The host's settings as the host process holds them, and a change being
/// bound on tokio's pool for blocking work. It looks at the file when its
/// folder changes, and at the minute's backstop.
struct TakeUp {
    settings: HostSettings,
    /// When it looks once more after a file event: a look that met the
    /// file mid-write finds nothing, and no further event may come.
    again: Option<Instant>,
    /// A change being bound: its settings, the tables it moves, and the
    /// binding's answer.
    binding: Option<(
        Instance,
        Vec<&'static str>,
        tokio::task::JoinHandle<Result<(), String>>,
    )>,
    /// Where it says what it took up or refused: the host process's log.
    say: Arc<dyn Fn(&str) + Send + Sync>,
}

/// What a look at the host's settings asks of the host process.
enum Taken {
    /// Nothing more: taken up in place, refused, or nothing changed.
    Done,
    /// A change it takes up only by handing over, bound: the tables
    /// it moves.
    HandOver(Vec<&'static str>),
}

impl TakeUp {
    fn new(settings: HostSettings) -> TakeUp {
        TakeUp {
            settings,
            again: None,
            binding: None,
            say: Arc::new(log),
        }
    }

    /// The settings file, as its log names it.
    fn file(&self) -> String {
        self.settings
            .path()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }

    /// Never within a pass: a change found is bound on tokio's pool for
    /// blocking work against the repositories it holds, the host's systems
    /// checked. A file gone, unreadable or refused leaves it on what it
    /// holds, said once by the sign kept.
    fn look(&mut self, hosting: &Hosting) {
        if self.binding.is_some() {
            return;
        }
        match self.settings.look() {
            Look::Same => {}
            Look::Refused(why) => self.refused(&why),
            Look::Changed(instance, _text) => {
                let tables = self.settings.held().changed_tables(&instance);
                let mut repositories = hosting.tasks.held();
                if repositories.is_empty() {
                    repositories = hosting.index().list().unwrap_or_default();
                }
                let checked = instance.clone();
                let tokens = hosting.tokens.clone();
                let stores = hosting.stores.clone();
                let programs = hosting.programs.clone();
                let tasks = hosting.resident.clone();
                let binding = hosting.resident.spawn(move |_| async move {
                    tasks
                        .core(move |_| {
                            binds(&checked, &repositories, &tokens, &stores, &programs)
                                .map_err(|e| format!("{e:#}"))
                        })
                        .await
                });
                self.binding = Some((instance, tables, binding));
            }
        }
    }

    /// The binding's answer, once it comes.
    async fn bound(&mut self) -> Result<(), String> {
        let Some((_, _, binding)) = &mut self.binding else {
            return std::future::pending().await;
        };
        binding
            .await
            .unwrap_or_else(|_| Err("binding them stopped short".to_string()))
    }

    /// A change bound: held for every worker's next pass and the room's
    /// next admission, said once in its log; or handed to a successor where
    /// it moves a table no binding takes up in place.
    fn landed(
        &mut self,
        room: &Shared,
        settings: &tasks::Settings,
        bound: Result<(), String>,
    ) -> Taken {
        let Some((instance, tables, _)) = self.binding.take() else {
            return Taken::Done;
        };
        let afresh = tables.iter().any(|t| crate::instance::AFRESH.contains(t));
        match bound {
            // The successor reads the file itself; this process keeps what
            // it holds until it ends.
            Ok(()) if afresh => {
                (self.say)(&format!(
                    "sluice: {} changed {}, which the host process takes up by starting afresh \
                     in place",
                    self.file(),
                    tables.join(", ")
                ));
                return Taken::HandOver(tables);
            }
            Err(why) if afresh => self.not_handed(&tables, "its settings do not bind", &why),
            Ok(()) => {
                room.lock()
                    .allocate(instance.allocation(), instance.bound, instance.reserved);
                room.changed();
                settings.take_up(instance.clone());
                self.settings.accept(instance);
                (self.say)(&format!(
                    "sluice: took up the host's settings in {}: {} changed",
                    self.file(),
                    tables.join(", ")
                ));
            }
            Err(why) => self.refused(&why),
        }
        Taken::Done
    }

    /// A change it takes up only by handing over that it could not hand
    /// over for, said once with the tables.
    fn not_handed(&self, tables: &[&str], cause: &str, why: &str) {
        (self.say)(&format!(
            "sluice: warning: {} changed {}, which the host process takes up only by handing \
             over, and {cause}, so it keeps the settings it holds until the file changes: {why}",
            self.file(),
            tables.join(", ")
        ));
    }

    fn refused(&self, why: &str) {
        (self.say)(&format!(
            "sluice: warning: {} is refused, so the host process keeps the settings it holds \
             until the file changes: {why}",
            self.file()
        ));
    }
}

/// Whether `instance` binds: sluice's identity on the forge where it names
/// one, and each of `repositories` bound with it, holding its tokens in
/// `tokens`, the host's systems checked against its policies.
fn binds(
    instance: &Instance,
    repositories: &[PathBuf],
    tokens: &crate::profiles::Tokens,
    stores: &Arc<crate::profiles::Stores>,
    programs: &crate::programs::Programs,
) -> Result<()> {
    let retry = std::sync::Arc::new(crate::retry::Policy::round().recording_where_set());
    if let Some(forge) = &instance.forge {
        crate::profiles::github::App::open(forge, retry.clone(), programs.clone())?;
    }
    for r in repositories {
        let bound = crate::profiles::Bound::open_holding(
            &tasks::open_dir(r),
            std::env::current_exe()?,
            instance.clone(),
            retry.clone(),
            tokens,
            Some(stores),
            programs,
        )?;
        sluice_core::Sluice::new(bound.seams(), &sluice_core::SystemClock)
            .as_peer(bound.peer())
            .check_host_systems()?;
    }
    Ok(())
}

/// The start lock, once whatever holds it lets go, waited for as a core
/// call of `tasks`. A panic of the wait answers its words, and the start
/// afresh does not go on.
async fn start_lock(tasks: &Resident, folder: &Arc<Folder>) -> Result<File> {
    let folder = folder.clone();
    tasks
        .core_caught(move |_| folder.lock(START_LOCK))
        .await
        .unwrap_or_else(|panicked| Err(anyhow::anyhow!("waiting for the start lock: {panicked}")))
}

/// Send what telemetry holds, on this thread, which may block.
fn flush(telemetry: Option<&crate::telemetry::Telemetry>) {
    if let Some(t) = telemetry {
        tokio::task::block_in_place(|| t.flush());
    }
}

/// A host process starts afresh in its own process as `program`, running
/// `daemon` or `host` as it does, with the environment it started with. It
/// keeps its pid, so its workers stay its children, and whatever keeps it
/// running keeps the image started afresh
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`). Every scheduler
/// finishes its reading and lets its worker go, each request it took in is
/// answered, and each `sluice exec` stops where it had got, its run going
/// on, and each run's supervisor that is starting holds its run, within
/// [`tasks::FINISH_FOR`] in all; one that is still starting then is ended,
/// and its run starts again under the image started afresh. Its telemetry
/// sends what it holds. Then, under the start lock, it replaces its image,
/// the start lock, its sockets and the host's lock each handed to the image
/// started afresh by its descriptor, so no other process takes the host's
/// lock between the two images. Each exec's client's connection is handed
/// so too, named in a document of where each had got, which the image
/// started afresh follows each on from. A command that connects meanwhile
/// waits in its socket's queue for the new image. It returns only where the
/// start failed: its schedulers and its execs going on, and why.
async fn start_afresh(
    hosting: &Arc<Hosting>,
    listeners: &Listeners,
    lock: &mut Option<File>,
    successor: &Successor,
    telemetry: Option<&crate::telemetry::Telemetry>,
    program: &Path,
) -> String {
    let start = match start_lock(&hosting.resident, &hosting.folder).await {
        Ok(f) => f,
        Err(e) => return format!("{e:#}"),
    };
    let role = if hosting.named.daemon {
        "daemon"
    } else {
        "host"
    };
    log(&format!(
        "sluice {role}: it starts afresh in its own process, keeping its pid"
    ));
    // The edge accepts no connection from here. Each request it took in
    // is answered meanwhile, from the last reading where its scheduler has
    // stopped, and each `sluice exec` stops where it had got at its next
    // pause, so the new image cuts no command off. Then no supervisor is
    // still starting: the hold of its run's room closes with this image,
    // and the new one counts a run by its supervisor's lock alone.
    hosting.execs.hand_over();
    let finishing = async {
        tokio::join!(
            hosting.tasks.stop_all(),
            hosting.unanswered.answered(),
            hosting.execs.settled()
        );
        hosting.pushes.leave(tasks::FINISH_FOR).await;
    };
    hosting
        .supervisors
        .leave(finishing, tasks::FINISH_FOR)
        .await;
    flush(telemetry);
    own_log::settle();
    // Every task has had its last round: each drive's store it opened is
    // shut before the image is replaced, so the newer sluice finds every
    // event committed. A start that fails opens each again at its
    // next commit.
    hosting.stores.shut().await;
    let passed = hosting.execs.passed();
    // The execs passed on, in a file the image started afresh reads; where
    // it cannot be written, their clients read their connections closed.
    let execs = match passed.is_empty() {
        true => None,
        false => match passed_on(&hosting.paths.dir, &passed) {
            Ok(file) => Some(file),
            Err(e) => {
                log(&format!(
                    "sluice {role}: warning: it passes on no exec it runs: {e:#}"
                ));
                None
            }
        },
    };
    let connections: Vec<RawFd> = match &execs {
        Some(_) => passed.iter().map(|p| p.connection.as_raw_fd()).collect(),
        None => Vec::new(),
    };
    let sockets = [listeners.all.as_raw_fd(), listeners.hook.as_raw_fd()];
    let inherit = |fd: RawFd, flag: nix::fcntl::FdFlag| {
        // SAFETY: both descriptors are this process's own, open for its
        // life.
        let held = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) };
        nix::fcntl::fcntl(held, nix::fcntl::FcntlArg::F_SETFD(flag))
    };
    let held = lock.as_ref().map(|l| l.as_raw_fd());
    let named = execs.as_ref().map(|f| f.as_raw_fd());
    let handed = || -> Result<std::process::Command> {
        inherit(start.as_raw_fd(), nix::fcntl::FdFlag::empty())?;
        for socket in sockets {
            inherit(socket, nix::fcntl::FdFlag::empty())?;
        }
        if let Some(fd) = held {
            inherit(fd, nix::fcntl::FdFlag::empty())?;
        }
        for fd in named.iter().chain(&connections) {
            inherit(*fd, nix::fcntl::FdFlag::empty())?;
        }
        Ok(afresh_command(
            program,
            role,
            &successor.env,
            start.as_raw_fd(),
            sockets,
            held,
            named,
        ))
    };
    // A drained host stays drained in the image started afresh, or this one
    // starts none.
    let why = match hosting.drain.leave(Leaving::Afresh).and_then(|()| handed()) {
        Ok(command) => format!("{:#}", crate::hand_over::replace(&command)),
        Err(e) => format!("{e:#}"),
    };
    // The start failed: the process as it was, its sockets and its lock
    // still its own, and a drained host still drained.
    if let Err(e) = hosting.drain.stay() {
        log(&format!(
            "sluice {role}: warning: the host is drained, and stays so past this host process: \
             {e:#}"
        ));
    }
    let _ = inherit(start.as_raw_fd(), nix::fcntl::FdFlag::FD_CLOEXEC);
    for socket in sockets {
        let _ = inherit(socket, nix::fcntl::FdFlag::FD_CLOEXEC);
    }
    if let Some(fd) = held {
        let _ = inherit(fd, nix::fcntl::FdFlag::FD_CLOEXEC);
    }
    for fd in named.iter().chain(&connections) {
        let _ = inherit(*fd, nix::fcntl::FdFlag::FD_CLOEXEC);
    }
    drop(execs);
    hosting.supervisors.stay();
    hosting.pushes.stay();
    // Each exec it passed on, and each that stops where it had got from
    // here, is followed on in place.
    for p in passed.into_iter().chain(hosting.execs.held()) {
        commands::take_up(hosting, p.connection, Ok(p.doc));
    }
    if lock.is_none() {
        match hosting.folder.try_lock(LOCK) {
            Ok(Some(f)) => *lock = Some(f),
            Ok(None) => log(&format!("sluice {role}: another holds the host's lock now")),
            Err(e) => log(&format!(
                "sluice {role}: taking the host's lock again: {e:#}"
            )),
        }
    }
    hosting.tasks.resume();
    drop(start);
    why
}

/// The image a host process starts afresh as, in place: `program`, running
/// `role`, `daemon` or `host` as it does, with the environment `env` it
/// started with, the start lock, the `sockets`, the one that takes every
/// request and then the git hook's, the host's lock where it holds it and the document of the execs it passes on where it passes
/// any each named by its descriptor in place of any such name `env`
/// carried.
fn afresh_command(
    program: &Path,
    role: &str,
    env: &[(OsString, OsString)],
    start: RawFd,
    [socket, hook]: [RawFd; 2],
    lock: Option<RawFd>,
    execs: Option<RawFd>,
) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    command
        .arg(role)
        .env_clear()
        .envs(
            env.iter()
                .filter(|(name, _)| {
                    ![
                        START_LOCK_FD_VAR,
                        SOCKET_FD_VAR,
                        HOOK_SOCKET_FD_VAR,
                        LOCK_FD_VAR,
                        EXECS_FD_VAR,
                    ]
                    .iter()
                    .any(|var| *name == *var)
                })
                .cloned(),
        )
        .env(START_LOCK_FD_VAR, start.to_string())
        .env(SOCKET_FD_VAR, socket.to_string())
        .env(HOOK_SOCKET_FD_VAR, hook.to_string());
    if let Some(fd) = lock {
        command.env(LOCK_FD_VAR, fd.to_string());
    }
    if let Some(fd) = execs {
        command.env(EXECS_FD_VAR, fd.to_string());
    }
    command
}

/// The edge's own wakes, by what woke it: the measure of the claim that
/// the host process waits on events, not on a poll.
#[derive(Debug, Default)]
pub struct EdgeWakes {
    /// The minute's backstop, or a long pass that keeps its part no more.
    pub timers: std::sync::atomic::AtomicU64,
    /// A connection, a signal, a file event, a binding's answer or a
    /// connection's close.
    pub events: std::sync::atomic::AtomicU64,
}

/// Accept connections, each answered on a task of its own, and take file
/// events, signals and the room's changes, until the process should end or
/// hands over. It waits on each of these at once: nothing sleeps and
/// looks again.
async fn serve(
    hosting: &Arc<Hosting>,
    listeners: Listeners,
    mut take_up: TakeUp,
    lock: &mut Option<File>,
    successor: &Successor,
    telemetry: Option<&crate::telemetry::Telemetry>,
    mut controls: mpsc::UnboundedReceiver<Control>,
) -> Result<Ending> {
    // What it watches is kept by a task of its own, whose each step this
    // loop asks and never waits on.
    let mut upkeep = upkeep::Upkeep::start(hosting, crate::host_count::HostCount::host()?);
    let mut kept = true;
    upkeep.state(&hosting.paths.state, &hosting.paths.dir);
    upkeep.settings(take_up.settings.path());
    if let Some(accounts) = &hosting.accounts {
        upkeep.accounts(accounts);
    }
    // Each repository it serves, its index's and its drives', is watched
    // and looked at as it starts.
    upkeep.scan();
    upkeep.runs();
    upkeep.service();
    // The store of each drive a `host.toml` names is open from its start,
    // and its asks followed.
    serve_asks(hosting);
    read_at_news(&hosting.stores, &hosting.tasks, &hosting.resident);
    // The refresh of the clones, on its own timer, which asks nothing
    // while the host's settings leave it off.
    clones::Refresh {
        settings: hosting.settings.clone(),
        open: clones::opener(
            hosting.tokens.clone(),
            hosting.stores.clone(),
            hosting.programs.clone(),
        ),
        say: Arc::new(log),
    }
    .start(&hosting.resident);
    // The early check for conflicts, on its own timer, which is on unless
    // the host's settings turn it off, and checks nothing while they do.
    // A finding that changed wakes the repository's readers as a file
    // event does.
    let index = hosting.index();
    let tasks = hosting.tasks.clone();
    conflicts::Check {
        settings: hosting.settings.clone(),
        repositories: Arc::new(move || index.list().unwrap_or_default()),
        bind: conflicts::binder(
            hosting.tokens.clone(),
            hosting.stores.clone(),
            hosting.programs.clone(),
        ),
        wake: Arc::new(move |repository: &Path| tasks.event(repository)),
        say: Arc::new(log),
    }
    .start(&hosting.resident);
    // The folder held tells of its own removal or move.
    let mut moves = hosting.folder.moves().unwrap_or_else(|e| {
        log(&format!(
            "sluice host: watching its folder: {e}; its file events and the minute's backstop read it"
        ));
        None
    });
    let mut signalled = Box::pin(signalled_to_stop());
    // A child's end, a run's supervisor's among them, moves the count of
    // its live children: an event at its edge.
    let mut children = hosting.children.count();
    let mut activity = hosting.tasks.activity();
    let mut room = hosting.room.subscribe();
    let mut backstop = tokio::time::interval_at(Instant::now() + IDLE_READ, IDLE_READ);
    backstop.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // The rows of the room last sent, and each repository's name as its
    // binding names it, read once.
    let mut sent = std::collections::BTreeSet::new();
    let mut names = std::collections::BTreeMap::new();
    let far = Instant::now() + Duration::from_secs(86_400 * 365);
    // When a host process that is no daemon, idle since, ends.
    let mut ends_at: Option<Instant> = None;
    loop {
        // A host process that is no daemon ends once it has been idle for
        // [`IDLE_LINGER`], decided under the start lock after taking every
        // connection already queued. Where another holds the start lock,
        // the holder connects to it, and its connection's end has it
        // look again.
        let idle_now = !hosting.named.daemon && idle(hosting);
        ends_at = ending(hosting.named.daemon, idle_now, ends_at, Instant::now());
        if ends_at.is_some_and(|at| at <= Instant::now()) {
            if let Ok(Some(start)) = hosting.folder.try_lock(START_LOCK) {
                // A drained host stays so for the next host process; where
                // that cannot be written, this one does not end.
                if accept_queued(hosting, &listeners) == 0 && leaves(hosting, Leaving::Idle) {
                    unbind(&hosting.paths);
                    // The start lock goes with the process.
                    std::mem::forget(start);
                    return Ok(Ending::Ended);
                }
                drop(start);
            }
        }
        let let_go = hosting.room.lock().next_let_go();
        let again = take_up.again;
        let ending = ends_at.filter(|at| *at > Instant::now());
        tokio::select! {
            () = tokio::time::sleep_until(ending.unwrap_or(far)), if ending.is_some() => {
                count(&EDGE.timers);
            }
            (by, accepted) = async {
                tokio::select! {
                    accepted = listeners.all.accept() => (By::All, accepted),
                    accepted = listeners.hook.accept() => (By::Hook, accepted),
                }
            } => {
                count(&EDGE.events);
                match accepted {
                    Ok((stream, _)) => connect(hosting, stream, by, None),
                    Err(e) => {
                        log_again(&format!("sluice host: accepting: {e}"));
                        // Out of descriptors, say: not asked again at once.
                        tokio::time::sleep(ACCEPTS_AGAIN).await;
                    }
                }
            }
            () = &mut signalled => {
                count(&EDGE.events);
                log(&format!(
                    "sluice {}: signalled to stop; it ends",
                    if hosting.named.daemon { "daemon" } else { "host" }
                ));
                return end(hosting).await;
            }
            control = controls.recv() => {
                count(&EDGE.events);
                let (program, by) = match control {
                    Some(Control::HandOver { by, ends: true, program }) => {
                        // A daemon takes the host's place, or `sluice host
                        // --stop` asked: this process ends, and its runs end
                        // with it.
                        leaves(hosting, Leaving::asked(program.as_deref()));
                        log(&format!(
                            "sluice {}: {by} takes the host's place; it ends",
                            if hosting.named.daemon { "daemon" } else { "host" }
                        ));
                        return end(hosting).await;
                    }
                    Some(Control::HandOver { program, by, .. }) => (program, by),
                    Some(Control::Noted(repository)) => {
                        // A repository the watch takes in now is read once
                        // more once its watch began, for a change made
                        // before: the upkeep tells of it.
                        upkeep.repository(&repository);
                        continue;
                    }
                    None => continue,
                };
                // A host process that a newer command asked to hand over
                // starts afresh as the executable the asker named, or as
                // its own, and keeps its workers; where it cannot, it goes
                // on as it was, said once.
                let role = if hosting.named.daemon { "daemon" } else { "host" };
                log(&format!(
                    "sluice {role}: {by} asked this one to hand over; it starts afresh in place"
                ));
                let program = match (program, &successor.program) {
                    (Some(p), _) => Ok(p),
                    (None, Ok(p)) => Ok(p.clone()),
                    (None, Err(why)) => Err(why.clone()),
                };
                let (shown, why) = match &program {
                    Ok(p) => {
                        let why =
                            start_afresh(hosting, &listeners, lock, successor, telemetry, p).await;
                        // Its schedulers resumed: each repository is looked
                        // at again.
                        upkeep.scan();
                        (p.display().to_string(), why)
                    }
                    Err(why) => ("its own executable".to_string(), why.clone()),
                };
                log(&format!(
                    "sluice {role}: warning: {by} asked it to hand over, and it could not \
                     start afresh as {shown}, so it goes on as it was: {why}"
                ));
            }
            seen = upkeep.next(), if kept => {
                count(&EDGE.events);
                let Some(seen) = seen else {
                    log(
                        "sluice host: its upkeep of what it watches ended; the minute's \
                         backstop reads what moved in each repository something follows",
                    );
                    kept = false;
                    continue;
                };
                if let Some(ending) = act(hosting, &mut take_up, &upkeep, seen).await {
                    return ending;
                }
            }
            bound = take_up.bound() => {
                count(&EDGE.events);
                if let Some(ending) = taken(
                    hosting, &listeners, &mut take_up, &upkeep, lock, successor, telemetry,
                    bound,
                ).await {
                    return Ok(ending);
                }
            }
            Some(()) = async {
                match moves.as_mut() {
                    Some(m) => m.recv().await,
                    None => std::future::pending().await,
                }
            } => {
                count(&EDGE.events);
                if hosting.folder_gone() {
                    log("sluice host: its state folder is gone; it ends");
                    return end(hosting).await;
                }
            }
            () = tokio::time::sleep_until(again.unwrap_or(far)), if again.is_some() => {
                count(&EDGE.timers);
                take_up.again = None;
                take_up.look(hosting);
            }
            () = hosting.connections.closed() => count(&EDGE.events),
            // A child ended: a run's part of the bound is free whatever way
            // its run ended.
            Ok(()) = children.changed() => {
                count(&EDGE.events);
                runs_changed(hosting, &upkeep);
            }
            _ = activity.changed() => count(&EDGE.events),
            _ = room.changed() => {
                count(&EDGE.events);
                upkeep.runs();
                send_room(hosting, telemetry, &mut sent, &mut names);
            }
            () = tokio::time::sleep_until(let_go.unwrap_or(far)), if let_go.is_some() => {
                count(&EDGE.timers);
                hosting.room.let_go_long_passes();
            }
            _ = backstop.tick() => {
                count(&EDGE.timers);
                own_log::tick();
                // The minute's backstop: what no event reported.
                if hosting.folder_gone() {
                    log("sluice host: its state folder is gone; it ends");
                    return end(hosting).await;
                }
                take_up.look(hosting);
                upkeep.service();
                upkeep.scan();
                serve_asks(hosting);
                runs_changed(hosting, &upkeep);
                send_room(hosting, telemetry, &mut sent, &mut names);
                hosting.worktree_events.all();
            }
        }
    }
}

/// The edge's wakes in this process.
pub static EDGE: EdgeWakes = EdgeWakes {
    timers: std::sync::atomic::AtomicU64::new(0),
    events: std::sync::atomic::AtomicU64::new(0),
};

fn count(n: &std::sync::atomic::AtomicU64) {
    n.fetch_add(1, Ordering::Relaxed);
}

/// When a host process ends for being idle, `ends_at` as it stood: a
/// moment, [`IDLE_LINGER`], after it became `idle`, so a command that
/// closes one connection and opens the next meets it; never while anything
/// keeps it; and never for a `daemon`, which a host keeps running by its
/// own choice.
fn ending(daemon: bool, idle: bool, ends_at: Option<Instant>, now: Instant) -> Option<Instant> {
    match (!daemon && idle, ends_at) {
        (false, _) => None,
        (true, None) => Some(now + IDLE_LINGER),
        (true, at) => at,
    }
}

/// The host process leaves the host as `leaving` says, a drained host kept
/// so for the next where it passes the host on: whether that is written,
/// said in its log where it is not.
fn leaves(hosting: &Hosting, leaving: Leaving) -> bool {
    match hosting.drain.leave(leaving) {
        Ok(()) => true,
        Err(e) => {
            log(&format!(
                "sluice host: warning: the host is drained, and could not be kept so for the \
                 next host process: {e:#}"
            ));
            false
        }
    }
}

/// Whether nothing keeps a host process that is no daemon: no scheduler busy,
/// no connection open, no part held or run waiting, no child of its own
/// running, which would end with it: a run's supervisor that a hand-over owned
/// again counts; and no `host.toml` attaching it to a drive, so a cloud's
/// ask reaches it and a lease ends on time. This is the new version of
/// `an-idle-host-process-ends` that this change proposes: "A host process
/// that is no daemon ends once no queue that it holds has work in play,
/// nothing follows it and no `host.toml` attaches it to a drive."
fn idle(hosting: &Hosting) -> bool {
    *hosting.children.count().borrow() == 0
        && !hosting.tasks.any()
        && hosting.connections.none()
        && !hosting.room.lock().busy()
        && !attached(&hosting.stores)
}

/// Whether a `host.toml` attaches the host to a drive: [`Stores::served`]
/// names one. A folder that cannot be read attaches nothing.
///
/// [`Stores::served`]: crate::profiles::Stores::served
fn attached(stores: &crate::profiles::Stores) -> bool {
    stores.served().is_ok_and(|served| !served.is_empty())
}

/// The process ends: every connection ends, and every scheduler finishes
/// its reading and lets its worker go, as a hand-over ends it.
async fn end(hosting: &Arc<Hosting>) -> Result<Ending> {
    hosting.connected.token().cancel();
    hosting.tasks.stop_all().await;
    Ok(Ending::Ended)
}

/// What a burst of events touched, or what the watch may have missed,
/// acted on: each step of the upkeep it needs asked, and never waited on.
/// `Some` where the process ends.
async fn act(
    hosting: &Arc<Hosting>,
    take_up: &mut TakeUp,
    upkeep: &upkeep::Upkeep,
    seen: watch::Seen,
) -> Option<Result<Ending>> {
    if seen.state {
        // A state folder removed ends it, its socket with it, though
        // another made a folder at its path again since; it reads no
        // repository after, so nothing of it writes there again.
        if hosting.folder_gone() {
            log("sluice host: its state folder is gone; it ends");
            return Some(end(hosting).await);
        }
        upkeep.scan();
    }
    if seen.settings {
        upkeep.settings(take_up.settings.path());
        take_up.look(hosting);
        take_up.again = Some(Instant::now() + Duration::from_secs(1));
    }
    if seen.runs {
        runs_changed(hosting, upkeep);
    }
    if seen.accounts {
        if let Some(accounts) = &hosting.accounts {
            upkeep.accounts(accounts);
        }
        // What the drives register may have changed.
        upkeep.scan();
        serve_asks(hosting);
    }
    for repository in &seen.repositories {
        upkeep.repository(repository);
        hosting.tasks.event(repository);
    }
    for repository in &seen.worktrees {
        hosting.worktree_events.event(repository);
    }
    None
}

/// The answer of a change of the settings being bound. `Some` where the
/// process handed over.
#[allow(clippy::too_many_arguments)]
async fn taken(
    hosting: &Arc<Hosting>,
    listeners: &Listeners,
    take_up: &mut TakeUp,
    upkeep: &upkeep::Upkeep,
    lock: &mut Option<File>,
    successor: &Successor,
    telemetry: Option<&crate::telemetry::Telemetry>,
    bound: Result<(), String>,
) -> Option<Ending> {
    let clones = hosting.settings.instance().clones;
    let Taken::HandOver(tables) = take_up.landed(&hosting.room, &hosting.settings, bound) else {
        // The registered repositories are found under another root.
        if hosting.settings.instance().clones != clones {
            upkeep.scan();
        }
        return None;
    };
    // A host process starts afresh in place as the executable it started
    // as, and keeps its workers.
    let why = match &successor.program {
        Ok(program) => {
            let why = start_afresh(hosting, listeners, lock, successor, telemetry, program).await;
            // Its schedulers resumed: each repository is looked at again.
            upkeep.scan();
            why
        }
        Err(why) => why.clone(),
    };
    take_up.not_handed(&tables, "it could not start afresh", &why);
    None
}

/// A run ended or began, or the registry changed: the run that ended frees
/// its part for the repository it is owed to, each run the registry counts
/// now is watched, and the room says it changed.
fn runs_changed(hosting: &Hosting, upkeep: &upkeep::Upkeep) {
    hosting.doors.ended(live_runs);
    let owed = hosting.room.lock().freed(Instant::now()).ok().flatten();
    if let Some(r) = owed {
        hosting.tasks.owed(&r);
    }
    upkeep.runs();
    hosting.room.changed();
}

/// Opens the store of each drive that an account's `host.toml` names, with
/// its backend, before any commit, and follows the asks of each that no
/// task follows yet; on the pool for blocking work, so the edge never
/// waits on a store. What the host does as it starts, at each change of
/// the accounts folder, and at the minute's backstop.
fn serve_asks(hosting: &Arc<Hosting>) {
    if hosting.accounts.is_none() {
        return;
    }
    let held = hosting.clone();
    hosting.resident.spawn(move |_| async move {
        let stores = held.stores.clone();
        let served = held.resident.core(move |_| stores.serve()).await;
        if served.is_empty() {
            return;
        }
        let find = finding(held.index(), held.registered.clone());
        let waking = Arc::downgrade(&held);
        let wake: asks::Wake = Arc::new(move |repository: &Path| {
            if let Some(hosting) = waking.upgrade() {
                wake_asks(&hosting, repository);
            }
        });
        held.asks.serve(served, find, wake, &held.resident);
    });
}

/// Has `tasks` read each repository that an event of another computer names,
/// and each of a drive in the cloud when who is connected changes, as at a
/// file event, for as long as `resident` runs: once for all that comes
/// together
/// (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@3d0e00e2473a`).
fn read_at_news(
    stores: &Arc<crate::profiles::Stores>,
    tasks: &tasks::Tasks,
    resident: &weir_resident::tasks::Tasks,
) {
    let (stores, tasks) = (stores.clone(), tasks.clone());
    resident.spawn(move |stop| async move {
        loop {
            tokio::select! {
                () = stop.cancelled() => return,
                clones = stores.news() => clones.iter().for_each(|clone| tasks.event(clone)),
            }
        }
    });
}

/// How the host finds the repository an ask names: among those that
/// `index` lists, what the drives register read again first, and among the
/// clones that `registered` finds them in.
fn finding(index: index::Index, registered: Arc<registered::Registered>) -> asks::Find {
    let served = move |name: &str| {
        // An ask can come with the registration of its repository.
        index.renew();
        let named: Vec<(PathBuf, String)> = index
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|r| {
                let named = crate::profiles::local_refs::LocalRefs::open(&r)
                    .and_then(|refs| refs.repository_name())
                    .ok()?;
                Some((r, named))
            })
            .collect();
        asks::found(&named, name)
    };
    asks::Find {
        served: Arc::new(served),
        cloned: Arc::new(move |name: &str| registered.cloned(name)),
    }
}

/// The asks of `repository` are due: its reading is, by its scheduler, whose
/// pass acts on them. One the host serves no longer has no pass, so its
/// asks are acted on by a call of their own.
fn wake_asks(hosting: &Arc<Hosting>, repository: &Path) {
    if hosting.asks.left(repository) || hosting.tasks.left(repository) {
        commands::release_left(hosting, repository.to_path_buf());
    } else {
        hosting.tasks.event(repository);
    }
}

/// Take every connection queued now on either socket, each answered on a
/// task of its own: how many.
fn accept_queued(hosting: &Arc<Hosting>, listeners: &Listeners) -> usize {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    let mut n = 0;
    for (listener, by) in [(&listeners.all, By::All), (&listeners.hook, By::Hook)] {
        while let std::task::Poll::Ready(Ok((stream, _))) = listener.poll_accept(&mut cx) {
            connect(hosting, stream, by.clone(), None);
            n += 1;
        }
    }
    n
}

/// Answer `stream`, which came `by` a socket, on a task of its own, counted
/// open until the task ends, a panic too, and counted unanswered from its
/// accept, before its task runs. `turn` is its turn at a run's door, which it
/// holds as long.
fn connect(
    hosting: &Arc<Hosting>,
    stream: UnixStream,
    by: By,
    turn: Option<tokio::sync::OwnedSemaphorePermit>,
) {
    let open = hosting.connections.open();
    let asking = hosting.unanswered.hold();
    let held = hosting.clone();
    hosting.connected.spawn(move |_| async move {
        let (_open, _turn) = (open, turn);
        if let Err(e) = answer(&held, stream, by, asking).await {
            log_again(&format!("sluice host: a connection: {e:#}"));
        }
    });
}

/// At each scan the room's waits are drained, whether or not anything is
/// sent, so they never gather; and while `telemetry` sends metrics, the
/// room is measured by repository and branch, each repository named once as
/// its binding names it, `names` keeping it.
fn send_room(
    hosting: &Hosting,
    telemetry: Option<&crate::telemetry::Telemetry>,
    sent: &mut std::collections::BTreeSet<(PathBuf, String)>,
    names: &mut std::collections::BTreeMap<PathBuf, Option<String>>,
) {
    let (running, allocation, waits) = {
        let mut room = hosting.room.lock();
        let running = room.running_by_branch().unwrap_or_else(|e| {
            log_again(&format!("sluice host: counting the room by branch: {e:#}"));
            Default::default()
        });
        (running, room.allocation(), room.waits())
    };
    if !telemetry.is_some_and(|t| t.sends_metrics()) {
        return;
    }
    let repositories: Vec<PathBuf> = running
        .keys()
        .chain(sent.iter())
        .map(|(r, _)| r.clone())
        .chain(waits.iter().map(|w| w.repository.clone()))
        .collect();
    for r in repositories {
        names
            .entry(r.clone())
            .or_insert_with(|| name_of(hosting, &r));
    }
    measure_room(
        &running,
        allocation,
        &waits,
        &|r| names.get(r).cloned().flatten(),
        sent,
    );
}

/// The name `repository`'s binding gives it in its metrics; `None` where it
/// cannot be opened, said in the host process's log.
fn name_of(hosting: &Hosting, repository: &Path) -> Option<String> {
    let bound = crate::profiles::Bound::open_holding(
        &tasks::open_dir(repository),
        std::env::current_exe().ok()?,
        hosting.settings.instance(),
        std::sync::Arc::new(crate::retry::Policy::round()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    );
    match bound {
        Ok(b) => Some(b.peer().repository),
        Err(e) => {
            log_again(&format!(
                "sluice host: naming {} for its metrics: {e:#}",
                repository.display()
            ));
            None
        }
    }
}

/// `sluice.host.cores.allocation` and `sluice.host.memory.allocation`, the
/// gate's `allocation`, once, with no attribute: the host's, which the
/// resource's `host.name` names, sent whether or not a run holds room and
/// on no branch's row. Then, for each repository and branch with runs
/// counted now (`running`) or at the last sending (`sent`),
/// `sluice.host.running`, its runs, and `sluice.host.cores.held` and
/// `sluice.host.memory.held`, the cores and the bytes of memory they hold,
/// a row whose runs ended reading 0 once; and for each of `waits` that
/// names a branch, `sluice.run.waited_for_room` in seconds. Each of those
/// carries the repository as `name` gives it, and the branch, and nothing
/// else; a repository `name` gives none is passed by. `sent` becomes the
/// rows with runs now.
pub(crate) fn measure_room(
    running: &std::collections::BTreeMap<(PathBuf, String), room::BranchRuns>,
    allocation: sluice_core::costs::Cost,
    waits: &[room::Wait],
    name: &dyn Fn(&Path) -> Option<String>,
    sent: &mut std::collections::BTreeSet<(PathBuf, String)>,
) {
    tracing::info!(gauge.sluice.host.cores.allocation = allocation.cores as u64);
    tracing::info!(gauge.sluice.host.memory.allocation = allocation.memory);
    let rows: std::collections::BTreeSet<&(PathBuf, String)> =
        running.keys().chain(sent.iter()).collect();
    for row in rows {
        let Some(repository) = name(&row.0) else {
            continue;
        };
        let (repository, branch) = (repository.as_str(), row.1.as_str());
        let now = running.get(row).copied().unwrap_or_default();
        tracing::info!(
            gauge.sluice.host.running = now.runs as u64,
            sluice.repository = repository,
            sluice.branch = branch,
        );
        tracing::info!(
            gauge.sluice.host.cores.held = now.holds.cores as u64,
            sluice.repository = repository,
            sluice.branch = branch,
        );
        tracing::info!(
            gauge.sluice.host.memory.held = now.holds.memory,
            sluice.repository = repository,
            sluice.branch = branch,
        );
    }
    for wait in waits {
        let (Some(branch), Some(repository)) = (&wait.branch, name(&wait.repository)) else {
            continue;
        };
        tracing::info!(
            histogram.sluice.run.waited_for_room = wait.waited.as_secs_f64(),
            sluice.repository = repository.as_str(),
            sluice.branch = branch.as_str(),
        );
    }
    *sent = running
        .iter()
        .filter(|(_, b)| b.runs > 0)
        .map(|(row, _)| row.clone())
        .collect();
}

/// A connection's lines as it reads them.
type Lines = FramedRead<tokio::net::unix::OwnedReadHalf, LinesCodec>;

/// Send `value` on `to` as one line of JSON.
async fn send(
    to: &mut (impl tokio::io::AsyncWrite + Unpin),
    value: &impl serde::Serialize,
) -> Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    to.write_all(&line).await?;
    to.flush().await?;
    Ok(())
}

/// The next line of `lines`, within [`ASK_WAIT`]; `None` where the other
/// end closed the connection.
async fn next_line(lines: &mut Lines) -> Result<Option<String>> {
    use tokio_stream::StreamExt;
    match tokio::time::timeout(ASK_WAIT, lines.next()).await {
        Err(_) => anyhow::bail!("no line within {} seconds", ASK_WAIT.as_secs()),
        Ok(None) => Ok(None),
        Ok(Some(line)) => Ok(Some(line.context("reading a line")?)),
    }
}

/// Once the other end of `lines` closed the connection: a read that finds
/// its end or fails. A line it sends meanwhile is passed by.
async fn closed(lines: &mut Lines) {
    use tokio_stream::StreamExt;
    while let Some(Ok(_)) = lines.next().await {}
}

/// Answer one connection: its hello, then its one request, where the
/// `socket` it came by takes it. `asking`
/// counts it unanswered until its answer is sent, or until it becomes a
/// subscription or a session's command.
async fn answer(
    hosting: &Arc<Hosting>,
    stream: UnixStream,
    socket: By,
    asking: Asking,
) -> Result<()> {
    // The process that sent the request, as the kernel reports it, read
    // before the stream is split.
    let kernel = claims::Connection::of(&stream);
    let (reader, mut writer) = stream.into_split();
    let mut lines = FramedRead::new(reader, LinesCodec::new_with_max_length(LINE_MAX));
    let Some(line) = next_line(&mut lines).await? else {
        anyhow::bail!("the connection closed before its hello");
    };
    let hello = hello_of(&line)?;
    send(&mut writer, &hosting.named).await?;
    let Some(line) = next_line(&mut lines).await? else {
        return Ok(());
    };
    let request = match request_of(&line, &hello.naming(), &hosting.named.naming()) {
        Ok(r) => r,
        Err(words) => {
            // The line can hold variables of the client's environment.
            log_again(&format!(
                "sluice host: {} asked what this host process does not know",
                hello.naming()
            ));
            return send(&mut writer, &Answer::Error(words)).await;
        }
    };
    // Before anything else is made of it: a run reaches the hook's socket.
    if let Some(why) = socket.refuses(&request) {
        log_again(&format!("sluice host: refused {}: {why}", request.said()));
        return send(&mut writer, &Answer::Error(why.into())).await;
    }
    // A submitter's claim and its release are answered before any read or
    // change: they note no repository, put back no hook and wake no pass.
    match &request {
        Request::Claim {
            worktree,
            branch,
            socket,
        } => {
            let claimed = hosting
                .claims
                .claim(&kernel, &hosting.connected, worktree, branch, socket)
                .await;
            return send(
                &mut writer,
                &claimed_answer(claimed, || {
                    format!(
                        "sluice host: {}: claimed for {} on {branch}",
                        worktree.display(),
                        socket.display()
                    )
                }),
            )
            .await;
        }
        Request::ReleaseClaim { worktree, socket } => {
            let released = hosting
                .claims
                .release(&kernel, &hosting.connected, worktree, socket)
                .await;
            return send(
                &mut writer,
                &claimed_answer(released, || {
                    format!(
                        "sluice host: {}: the claim for {} released",
                        worktree.display(),
                        socket.display()
                    )
                }),
            )
            .await;
        }
        _ => {}
    }
    // A drain and an undrain are the host's own acts, of no repository.
    if let Request::Drain { .. } | Request::Undrain { .. } = &request {
        return drain::answer(hosting, request, asking, lines, writer).await;
    }
    // The hook's transaction is judged before any read or change, from the
    // state the host keeps, with no wait for a round or a reading.
    if let Request::ReferenceTransaction {
        folder,
        git_dir,
        by,
        lines,
    } = request
    {
        let asker = crate::protect::Asker {
            hook: claims::Kernel::sender(&kernel),
            sandboxed: matches!(socket, By::Door(_)),
        };
        let own = match socket {
            By::Door(own) => Some(own),
            By::All | By::Hook => None,
        };
        let asked = transaction::Asked {
            folder,
            git_dir,
            by,
            lines,
        };
        let output = transaction::answer(hosting, asked, asker, own).await;
        return send(&mut writer, &Answer::Output(output)).await;
    }
    // The guard's judgment and the policy's patterns, read with gix and the
    // forge state the host keeps, with no binding and no wait for
    // a reading.
    if let Request::Guard { .. } | Request::Protected { .. } = &request {
        let state = hosting.paths.state.clone();
        let asked = request.clone();
        // The claim of the folder's worktree, which the session note names,
        // read on the connection's task before the core thread answers.
        let claim = match &request {
            Request::Protected { folder, json: true } => {
                let at = folder.clone();
                let claims = hosting.claims.clone();
                hosting
                    .connected
                    .core_caught(move |_| {
                        claims
                            .standing_now()
                            .ok()
                            .and_then(|standing| claims::of_folder(&standing, &at))
                    })
                    .await
                    .ok()
                    .flatten()
            }
            _ => None,
        };
        let output = hosting
            .connected
            .core_caught(move |_| guarded(&state, asked, claim))
            .await
            .unwrap_or_else(|panicked| {
                let words = format!("sluice host: the read ended: {panicked}");
                log_again(&words);
                protocol::Output {
                    stdout: String::new(),
                    stderr: vec![words],
                    code: 3,
                    pass: None,
                }
            });
        return send(&mut writer, &Answer::Output(output)).await;
    }
    // A refresh asks the repository's remotes through their one fetcher,
    // with no wait for a round, in a repository with a queue on this host
    // or none; it puts back no hook, notes nothing and wakes no pass
    // (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).
    if let Request::Refresh { .. } = &request {
        return refresh::answer_on(hosting, request, &mut writer).await;
    }
    // A listing of previews and a wait start no queue: of a repository
    // that has none on this host, each is answered so before any hook is
    // put back or anything bound (`a-read-of-sluice-changes-nothing`).
    if let Some(answer) = no_queue::answer(hosting, &request).await {
        return send(&mut writer, &answer).await;
    }
    // `sluice host` puts back the hook in each repository it binds for a
    // change, by its own path; a read has it put back none.
    protection::put(hosting, &request).await;
    if reads::is_read(&request) {
        let output = reads::answer(hosting, request).await;
        return send(&mut writer, &Answer::Output(output)).await;
    }
    // A session's command runs here, its output sent as it comes.
    if commands::is_command(&request) {
        let sender = claims::Kernel::sender(&kernel);
        return commands::answer(hosting, request, sender, asking, lines, writer).await;
    }
    // `sluice host` makes each change, and says it is still being made
    // until it answers.
    if changes::is_change(&request) {
        return changes::answer_on(hosting, request, &kernel, &mut writer).await;
    }
    let said = request.said();
    match request {
        // Answered above.
        Request::Status { .. }
        | Request::Overview { .. }
        | Request::Home { .. }
        | Request::Forecast { .. }
        | Request::Inbox { .. }
        | Request::Outcomes { .. }
        | Request::Exec { .. }
        | Request::Preview { .. }
        | Request::Equip { .. }
        | Request::ReleaseWorktree { .. }
        | Request::Previews { .. }
        | Request::Submit { .. }
        | Request::SubmitCommit { .. }
        | Request::Amend { .. }
        | Request::Withdraw { .. }
        | Request::Confirm { .. }
        | Request::Release { .. }
        | Request::Branch { .. }
        | Request::Protect { .. }
        | Request::Check { .. }
        | Request::Checks { .. }
        | Request::CheckStatus { .. }
        | Request::Guard { .. }
        | Request::Protected { .. }
        | Request::ForgeCheck { .. }
        | Request::Init { .. }
        | Request::PoolCheck { .. }
        | Request::MarkEarlier { .. }
        | Request::ReferenceTransaction { .. }
        | Request::Claim { .. }
        | Request::ReleaseClaim { .. }
        | Request::Refresh { .. }
        | Request::Drain { .. }
        | Request::Undrain { .. } => Ok(()),
        Request::Wait {
            folder,
            caller,
            wait,
        } => {
            // A line every ten seconds while the step lasts, then its
            // answer.
            reads::wait_on(hosting, folder, caller, wait, &mut writer).await
        }
        Request::Subscribe { folders, alive } => {
            drop(asking);
            subscribe(hosting, folders, alive, lines, writer).await
        }
        Request::Serve { repository } => {
            note(hosting, &repository);
            // The change's own state read begins at once.
            hosting.tasks.told(&repository);
            // Where passes are taken only when asked, the repository is
            // held for the next ask; otherwise it is passed at once.
            let task = hosting.tasks.handle(&repository);
            if !hosting.named.asked_only {
                task.wake();
            }
            send(&mut writer, &Answer::Ok).await
        }
        Request::Pass { folder, at } => {
            // A follower names its folder.
            let repository = match reads::resolved(hosting, &folder).await {
                Ok(r) => r,
                Err(words) => return send(&mut writer, &refused(&said, words)).await,
            };
            note(hosting, &repository);
            let at = at.and_then(|at| at.parse::<chrono::DateTime<chrono::Utc>>().ok());
            let answer = match hosting.tasks.handle(&repository).pass(at).await {
                Ok(report) => Answer::Pass(report),
                Err(e) => refused(&said, e),
            };
            send(&mut writer, &answer).await
        }
        Request::Step { folder, branch } => {
            // `sluice step` names its folder.
            let repository = match reads::resolved(hosting, &folder).await {
                Ok(r) => r,
                Err(words) => return send(&mut writer, &refused(&said, words)).await,
            };
            note(hosting, &repository);
            let answer = match hosting.tasks.handle(&repository).step(&branch).await {
                Ok(doc) => Answer::Step(doc),
                Err(e) => refused(&said, e),
            };
            send(&mut writer, &answer).await
        }
        Request::Results {
            repository,
            branch,
            wants,
        } => {
            let held = hosting.clone();
            let results = hosting
                .connected
                .core_caught(move |_| results_of(&held, &repository, &branch, &wants))
                .await
                .unwrap_or_else(|panicked| Err(anyhow::anyhow!("reading the results: {panicked}")));
            let answer = match results {
                Ok(lines) => Answer::Results(String::from_utf8_lossy(&lines).into_owned()),
                Err(e) => refused(&said, format!("{e:#}")),
            };
            send(&mut writer, &answer).await
        }
        Request::Measured {
            repository,
            branch,
            tasks,
        } => {
            let held = hosting.clone();
            let measured = hosting
                .connected
                .core_caught(move |_| measured_of(&held, &repository, &branch, &tasks))
                .await
                .unwrap_or_else(|panicked| Err(anyhow::anyhow!("reading the results: {panicked}")));
            let answer = match measured {
                Ok(m) => Answer::Measured(m),
                Err(e) => refused(&said, format!("{e:#}")),
            };
            send(&mut writer, &answer).await
        }
        // The host process starts afresh in place, or ends where the asker
        // takes its place.
        Request::HandOver { program, ends } => {
            // It hands over to no sluice older than the newest that
            // has run.
            if let Some(why) = refused_hand_over(&hosting.folder, &hosting.named, &hello) {
                log_again(&format!(
                    "sluice {}: warning: {why}",
                    if hosting.named.daemon {
                        "daemon"
                    } else {
                        "host"
                    }
                ));
                return send(&mut writer, &Answer::Error(why)).await;
            }
            let _ = hosting.control.send(Control::HandOver {
                program,
                by: hello.naming(),
                ends,
            });
            send(&mut writer, &Answer::Ok).await
        }
    }
}

/// The answer to a request that failed, `said` as the log names it, for
/// `words`, said on the host's log.
fn refused(said: &str, words: String) -> Answer {
    log_again(&format!("sluice host: {said} failed: {words}"));
    Answer::Error(words)
}

/// The answer to a claim or its release, `ok` where it was taken, said on
/// the host's log as `taken` gives it, or its refusal's words, said there
/// too.
fn claimed_answer(
    decided: std::result::Result<(), String>,
    taken: impl FnOnce() -> String,
) -> Answer {
    match decided {
        Ok(()) => {
            log(&taken());
            Answer::Ok
        }
        Err(words) => {
            log_again(&format!("sluice host: {words}"));
            Answer::Error(words)
        }
    }
}

/// The answer to `request`, a `guard` or a `protected` request, of a host
/// whose state folder is `state`: the guard's refusal, or nothing; or the
/// policy's patterns, one a line or as one document, which the session
/// start note takes from `sluice protect --list --json`, the document
/// naming `claim`, the claim of the folder's worktree, as its `submitter`.
fn guarded(state: &Path, request: Request, claim: Option<claims::Claim>) -> protocol::Output {
    let output = |stdout: String| protocol::Output {
        stdout,
        stderr: Vec::new(),
        code: 0,
        pass: None,
    };
    match request {
        Request::Guard { folder, command } => {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let found = crate::guard::destinations(&command, &folder, home.as_deref());
            let reads = crate::guard::HostReads {
                forge: crate::profiles::github::kept::Kept::new(state),
            };
            output(crate::guard::refusal(&found, &reads).unwrap_or_default())
        }
        Request::Protected { folder, json } => {
            let patterns = crate::guard::policy_at_head(&folder)
                .map(|p| crate::guard::patterns(&p))
                .unwrap_or_default();
            match json {
                true => output(format!(
                    "{}\n",
                    serde_json::to_value(&patterns)
                        .map(|doc| claims::protected_document(doc, claim.as_ref()))
                        .unwrap_or_default()
                )),
                false => output(
                    patterns
                        .protected
                        .iter()
                        .map(|p| format!("{p}\n"))
                        .collect(),
                ),
            }
        }
        _ => output(String::new()),
    }
}

/// The hello `line`, as a client of sluice sends it. A connection's error goes
/// on the host's log, so the error of one that does not read says its length
/// and no word of it: whoever connects chose them.
fn hello_of(line: &str) -> Result<Hello> {
    let line = line.trim_end();
    serde_json::from_str(line)
        .map_err(|_| anyhow::anyhow!("its hello, of {} bytes, does not read", line.len()))
}

/// The request `line` of a client of sluice `hello`, as this host process,
/// sluice `own`, reads it; or, for a request it does not know, the words
/// that say so and name the sluice to run. It answers only the requests of
/// its own release. A submit under the other name than its commits ask for is
/// refused too.
fn request_of(line: &str, hello: &str, own: &str) -> std::result::Result<Request, String> {
    let line = line.trim_end();
    let request: Request = serde_json::from_str(line).map_err(|_| {
        format!("{hello} asked what this host process, {own}, does not know: {line}. Run {own}.")
    })?;
    match request.misnamed() {
        Some(why) => Err(why.into()),
        None => Ok(request),
    }
}

/// sluice's part in a subscription: a folder resolves to its repository's
/// document channel, a follower of the kind its `add` line names, and, for
/// `sluice run`, the follower's reports.
struct Subscribed(Arc<Hosting>);

impl subscription::Serves for Subscribed {
    type Kind = FollowKind;
    type Document = serde_json::Value;
    type Report = pass::Report;
    type Guard = tasks::Follower;
    type Worktree = protocol::WorktreeLine;
    type Following = worktrees::Following;
    type Stating = tokio_util::sync::DropGuard;

    async fn serve(
        &self,
        folder: PathBuf,
        kind: FollowKind,
    ) -> Result<
        subscription::Served<serde_json::Value, pass::Report, tasks::Follower>,
        serde_json::Value,
    > {
        let hosting = &self.0;
        let resolved = reads::resolved(hosting, &folder).await;
        let gone = |words: &str| {
            let mut doc = crate::told::document(crate::told::Kind::Internal, words, &[]);
            doc["gone"] = true.into();
            doc
        };
        let repository = resolved.map_err(|words| {
            log_again(&format!(
                "sluice host: {} is not followed: {words}",
                folder.display()
            ));
            gone(&words)
        })?;
        // A watch is a read: it notes nothing, and a repository no change
        // noted is read by looks alone
        // (`a-read-of-sluice-changes-nothing`). A wait and `sluice run`
        // note it as a change does.
        match kind {
            FollowKind::Watch => {
                hosting.tasks.watched(&repository);
                watch_files(hosting, &repository);
            }
            FollowKind::Wait | FollowKind::Run => note(hosting, &repository),
        }
        // The channel first, so the first reading's document has a
        // receiver to go to.
        let documents = hosting
            .tasks
            .documents(&repository)
            .ok_or_else(|| gone("sluice's host process stops"))?;
        // `sluice run` and a wait take each pass's report; a watch takes
        // none.
        let reports_kept = kind != FollowKind::Watch;
        let mut follower = hosting
            .tasks
            .handle(&repository)
            .following(kind, reports_kept);
        let reports = reports_kept.then(|| follower.reports());
        // Where passes are taken only when asked, the follower's first
        // document is of a reading afresh, which its coming asks for: the
        // repository is read before its first document is sent.
        if hosting.named.asked_only && kind != FollowKind::Run {
            let tasks = hosting.tasks.clone();
            let read = repository.clone();
            hosting.connected.spawn(move |_| async move {
                tasks.read(&read, READ_TICK, read_for(), true).await;
            });
        }
        Ok(subscription::Served {
            documents,
            reports,
            guard: follower,
        })
    }

    fn ends(&self, document: &serde_json::Value) -> bool {
        crate::overview::no_sluice(document) || document["gone"] == true
    }

    /// The forecast a subscription asks: the read `sluice submit <branch>
    /// --check --json` asks in the worktree `folder`, joined with each
    /// such read of it, and the document it prints. A read that prints no
    /// document gives the error document of what it said.
    async fn forecast(&self, folder: PathBuf, branch: String) -> serde_json::Value {
        let request = Request::Forecast {
            folder: folder.clone(),
            caller: std::collections::BTreeMap::new(),
            branch,
            worktree: folder,
            head: None,
            after: Vec::new(),
            json: true,
        };
        let output = reads::answer(&self.0, request).await;
        serde_json::from_str(output.stdout.trim()).unwrap_or_else(|_| {
            crate::told::document(crate::told::Kind::Internal, &output.stderr.join("\n"), &[])
        })
    }

    /// The worktree that holds `folder`, followed.
    async fn follow(
        &self,
        folder: PathBuf,
    ) -> subscription::Followed<protocol::WorktreeLine, worktrees::Following> {
        worktrees::follow(&self.0, folder)
    }

    /// A folder in no repository, or in one sluice does not serve,
    /// leaves the subscription after its line; a line that says a read
    /// failed ends no follow.
    fn unfollowed(&self, line: &protocol::WorktreeLine) -> bool {
        !line.set_up && line.error.is_none()
    }

    /// The state of the repository that holds `folder`, followed.
    fn state(
        &self,
        folder: PathBuf,
        after: std::collections::BTreeMap<String, u64>,
        works: Vec<String>,
    ) -> subscription::Stated<serde_json::Value, tokio_util::sync::DropGuard> {
        state::follow(&self.0, folder, after, works)
    }
}

/// Serve a subscription on the connection, until the client closes it or
/// the host process stops, with a line every ten seconds where the client
/// asked for them, `alive`.
async fn subscribe(
    hosting: &Arc<Hosting>,
    folders: Vec<protocol::Added>,
    alive: bool,
    lines: Lines,
    writer: tokio::net::unix::OwnedWriteHalf,
) -> Result<()> {
    let sink =
        tokio_util::codec::FramedWrite::new(writer, LinesCodec::new_with_max_length(LINE_MAX));
    let folders = folders.into_iter().map(|a| (a.folder, a.kind)).collect();
    subscription::serve(
        &Subscribed(hosting.clone()),
        folders,
        lines,
        sink,
        alive.then_some(changes::STILL_MAKING),
        hosting.connected.token().child_token(),
    )
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// The results `ask` names of `repository`, as `branch`'s gate reads them,
/// from the host process's index, on the connection's own thread and with
/// no wait on the repository's task: its binding reads every remote as the
/// last ask fetched it.
fn results_of(
    hosting: &Hosting,
    repository: &Path,
    branch: &str,
    ask: &sluice_seams::ResultAsk,
) -> Result<Vec<u8>> {
    let bound = crate::profiles::Bound::open_holding(
        &tasks::open_dir(repository),
        std::env::current_exe()?,
        hosting.settings.instance(),
        std::sync::Arc::new(crate::retry::Policy::round().recording_where_set()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    )?;
    bound.git.reads();
    bound.state.results_for(branch, ask)
}

/// What each of `tasks` measured in the last results on `branch` that this
/// host ran in `repository`, from the host process's index of each of its
/// own logs.
fn measured_of(
    hosting: &Hosting,
    repository: &Path,
    branch: &str,
    tasks: &std::collections::BTreeSet<String>,
) -> Result<std::collections::BTreeMap<String, results::Measured>> {
    let bound = crate::profiles::Bound::open_holding(
        &tasks::open_dir(repository),
        std::env::current_exe()?,
        hosting.settings.instance(),
        std::sync::Arc::new(crate::retry::Policy::round().recording_where_set()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    )?;
    bound.git.reads();
    results::measured(&*bound.state, branch, tasks)
}

/// Note `repository` in the index, for a change: the host serves it
/// from now.
pub(crate) fn note(hosting: &Hosting, repository: &Path) {
    hosting.tasks.served(repository);
    // The edge watches it at once, where it does not yet: a change made
    // before the index's own event would come is read all the same.
    watch_files(hosting, repository);
    if let Err(e) = hosting.index().note(repository) {
        log_again(&format!(
            "sluice host: noting {} in the index: {e:#}",
            repository.display()
        ));
    }
    hosting.look();
}

/// Have the edge watch `repository`'s files at once, where it does not yet,
/// noting nothing: a watch's repository, which the minute's scan keeps
/// watched while something follows it.
pub(crate) fn watch_files(hosting: &Hosting, repository: &Path) {
    let _ = hosting
        .control
        .send(Control::Noted(repository.to_path_buf()));
}

/// `room` as a person reads it.
pub(crate) fn view_of(room: &Shared) -> Result<RoomView> {
    let room = room.lock();
    let running = room.running()?;
    Ok(RoomView {
        bound: room.bound(),
        reserve: room.reserved(),
        queue: running.queue,
        sessions: running.sessions,
        waiting: room.waiting(),
        turn: room.turn(),
        drained: room.drained().map(str::to_string),
        repositories: room.repositories()?,
        in_line: room.in_line(),
        combinations: room.combinations(Instant::now())?,
    })
}

#[cfg(test)]
mod tests {

    /// A command during a daemon's start afresh reaches the daemon: a start
    /// afresh waits while a connection it took in has no answer, ends its
    /// wait once the last one has its answer, and waits for nothing where
    /// none asked.
    #[test]
    fn a_start_afresh_waits_for_each_request_it_took_in() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let unanswered = Arc::new(Unanswered::new());
            let within = |d| tokio::time::timeout(Duration::from_secs(d), unanswered.answered());
            within(1).await.expect("none asked");
            let first = unanswered.hold();
            let second = unanswered.hold();
            assert!(within(60).await.is_err(), "two have no answer");
            drop(first);
            assert!(within(60).await.is_err(), "one has no answer");
            let waiting = tokio::spawn({
                let unanswered = unanswered.clone();
                async move { unanswered.answered().await }
            });
            tokio::task::yield_now().await;
            assert!(!waiting.is_finished(), "one has no answer");
            drop(second);
            tokio::time::timeout(Duration::from_secs(1), waiting)
                .await
                .expect("the last answer ends the wait")
                .unwrap();
        });
    }

    /// `an-idle-host-process-ends@6928bb83d559`: a connection whose task
    /// ends by a panic is counted open no more, and its close wakes the
    /// host process's loop, which then finds no connection open.
    #[test]
    fn a_connection_that_ends_by_a_panic_is_not_counted() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let connections = Arc::new(Connections::new());
            let answered = connections.open();
            let open = connections.open();
            let ended = kit.tasks().spawn(move |_| async move {
                let _open = open;
                panic!("a request the host cannot answer");
            });
            assert!(ended.await.expect_err("the task panics").is_panic());
            assert!(!connections.none(), "the other connection is open");
            tokio::time::timeout(Duration::ZERO, connections.closed())
                .await
                .expect("the panicked task's close wakes the loop");
            drop(answered);
            assert!(connections.none(), "no connection is counted open");
            tokio::time::timeout(Duration::ZERO, connections.closed())
                .await
                .expect("the last close wakes the loop");
        });
    }

    /// A host process passes only when asked as the environment it started
    /// with says, whatever the environment of the process it runs in.
    #[test]
    fn passes_are_asked_only_as_the_start_environment_says() {
        use std::ffi::OsString;
        let env = |v: &str| vec![(OsString::from(ROUND_SLEEP_VAR), OsString::from(v))];
        assert!(asked_only_in(&env("record")));
        assert!(!asked_only_in(&env("0")));
        assert!(!asked_only_in(&[]));
    }

    /// A follower over a given client, before any host process said how it
    /// passes, passes only when asked as its client's environment says,
    /// whatever the environment of the process it runs in.
    #[test]
    fn a_follower_over_a_given_client_reads_its_clients_environment() {
        crate::in_kit(|kit, _| {
            use std::ffi::OsString;
            let dir = kit.state().join("follower");
            let client = |sleep: Option<&str>| {
                let mut env: Vec<(OsString, OsString)> = vec![
                    ("XDG_STATE_HOME".into(), dir.join("state").into()),
                    (USER_SCRATCH_VAR.into(), dir.join("scratch").into()),
                ];
                if let Some(v) = sleep {
                    env.push((ROUND_SLEEP_VAR.into(), v.into()));
                }
                client::Client::new(Path::new("/nonexistent/sluice"), env).unwrap()
            };
            assert!(Socketed::over(client(Some("record"))).asked_only());
            assert!(!Socketed::over(client(None)).asked_only());
        })
    }

    /// Each request an older client sends that this release does not know,
    /// a `read`, a `follow`, a `hold` or a `step` naming a repository, is
    /// refused before anything is read or held, its words naming both
    /// versions, the request, and the sluice to run; a request of its own
    /// release reads.
    #[test]
    fn a_request_of_another_release_is_refused_naming_both_versions() {
        for line in [
            r#"{"ask":"read","repository":"/r.git"}"#,
            r#"{"ask":"follow","repository":"/r.git","kind":"watch"}"#,
            r#"{"ask":"hold","kind":"session","repository":"/r.git","place":"unit/a","branch":"main"}"#,
            r#"{"ask":"step","repository":"/r.git","branch":"main"}"#,
        ] {
            let words =
                request_of(&format!("{line}\n"), "sluice 0.97.0", "sluice 0.99.0").unwrap_err();
            assert_eq!(
                words,
                format!(
                    "sluice 0.97.0 asked what this host process, sluice 0.99.0, does not know: \
                     {line}. Run sluice 0.99.0."
                )
            );
        }
        let own = r#"{"ask":"step","folder":"/w/a","branch":"main"}"#;
        assert!(matches!(
            request_of(own, "sluice 0.99.0", "sluice 0.99.0"),
            Ok(Request::Step { .. })
        ));
    }

    /// A commit in a `submit` is refused, since an older host process would
    /// pass over it, and so is a `submit-commit` that names none. Neither
    /// answer repeats the line.
    #[test]
    fn a_submit_names_its_commit_under_its_own_name_alone() {
        let read = |line: &str| request_of(line, "sluice 0.99.0", "sluice 0.99.0");
        let named = r#""folder":"/w/a","branch":"main","match_head_commit":["4f1c9ae"]}"#;
        let bare = r#""folder":"/w/a","branch":"main"}"#;
        for (ask, rest, says) in [
            ("submit", named, "asks as `submit-commit`"),
            ("submit-commit", bare, "names no commit"),
        ] {
            let words = read(&format!(r#"{{"ask":"{ask}",{rest}"#)).unwrap_err();
            assert!(words.contains(says), "{words}");
            assert!(!words.contains("/w/a"), "{words}");
        }
        assert!(read(&format!(r#"{{"ask":"submit",{bare}"#)).is_ok());
        assert!(read(&format!(r#"{{"ask":"submit-commit",{named}"#)).is_ok());
    }
    use super::*;
    use std::sync::Mutex;
    use tracing::field::{Field, Visit};
    use tracing_subscriber::layer::SubscriberExt;

    /// A repository's worker whose passes are the core's rounds of `main`
    /// over the fakes, as many as they are counted.
    struct Rounds(Arc<sluice_fakes::Fakes>, Arc<Mutex<usize>>);

    impl Rounds {
        fn sluice(&self) -> sluice_core::Sluice<'_> {
            sluice_core::Sluice::new(self.0.seams(), &self.0.clock)
        }
    }

    impl tasks::Worker for Rounds {
        fn in_play(&mut self) -> bool {
            self.sluice().in_play("main").unwrap()
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: Duration,
        ) -> Result<pass::Report, String> {
            let round = self.sluice().round("main").map_err(|e| format!("{e:#}"));
            *self.1.lock().unwrap() += 1;
            round?;
            Ok(pass::Report {
                in_play: self.in_play(),
                ..Default::default()
            })
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            (Ok(serde_json::Value::Null), self.in_play())
        }

        fn gone(&mut self) -> bool {
            false
        }
    }

    /// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
    /// a check that no gate requires is started by an ask alone. A host
    /// process passes over a landing, a tag at it and a day of its clock,
    /// and neither asks for the check nor runs it; asked for, the same
    /// passes run it once, and a day more runs it no second time.
    #[test]
    fn nothing_but_an_ask_starts_an_asked_check() {
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let f = Arc::new(sluice_fakes::Fakes::new());
            let policy = "[branches.main]\nrequire = [\"#gate\"]\n";
            let tip = f.world.init(
                "main",
                &[(sluice_core::policy::POLICY_PATH, policy), ("lib", "1")],
            );
            f.world.task("cli:test", "lib");
            f.world.tagged_task("cli:e2e", "lib", "check-e2e");

            let passes = Arc::new(Mutex::new(0));
            let bind: tasks::Bind = {
                let (f, passes) = (f.clone(), passes.clone());
                Arc::new(move |_: &Path| {
                    let rounds = Rounds(f.clone(), passes.clone());
                    Ok(Box::new(rounds) as Box<dyn tasks::Worker>)
                })
            };
            let look: tasks::InPlay = {
                let f = f.clone();
                Arc::new(move |_: &Path| tasks::Looked {
                    in_play: sluice_core::Sluice::new(f.seams(), &f.clock)
                        .in_play("main")
                        .unwrap(),
                    ..Default::default()
                })
            };
            let state: tasks::StateRead = Arc::new(|_: &Path| Ok(()));
            let tasks = tasks::Tasks::new(bind, look, state, kit.tasks());
            let repo = PathBuf::from("/host/asked.git");
            let passed_over = || async {
                for _ in 0..3 {
                    tasks.told(&repo);
                    tasks.handle(&repo).pass(None).await.expect("a pass");
                }
            };
            // A day of both clocks: the world's, which the core reads, and
            // the host process's own timers.
            let a_day = || async {
                f.world.advance(chrono::Duration::days(1));
                tasks.event(&repo);
                tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
            };
            let ran = |check: &str| {
                let asked = f.world.requests();
                asked
                    .iter()
                    .filter(|r| r.required.iter().any(|c| c == check))
                    .count()
            };
            let sluice = || sluice_core::Sluice::new(f.seams(), &f.clock);

            let head = f.world.work(&tip, &[("lib", Some("2"))]);
            f.world.session("unit/1", "agent", &head);
            let submission = SubmitRequest {
                head: SubmitHead::Worktree("unit/1".into()),
                branch: "main".into(),
                after: Vec::new(),
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            };
            sluice().submit(&submission).unwrap().unwrap();
            passed_over().await;
            let landed = f.world.tip("main");
            assert_ne!(landed, tip, "it landed");
            f.world.tag("v0.42.0", &landed);
            a_day().await;
            passed_over().await;
            assert!(ran("#gate") > 0, "the gate ran");
            assert_eq!(ran("#check-e2e"), 0, "nobody asked for it");
            assert!(!sluice().in_play("main").unwrap());

            let checks = ["#check-e2e".to_string()];
            let asked = sluice().read_ask("main", "v0.42.0", &checks).unwrap();
            sluice().ask_checks(&asked.unwrap()).unwrap();
            passed_over().await;
            assert_eq!(ran("#check-e2e"), 1, "the ask started it");
            a_day().await;
            passed_over().await;
            assert_eq!(ran("#check-e2e"), 1, "nothing starts it again");
            assert!(*passes.lock().unwrap() >= 12);
        });
    }

    /// Each metric event, as `<metric> <value>` and its other fields after
    /// it as `<field>=<value>`.
    #[derive(Clone, Default)]
    struct Seen(Arc<Mutex<Vec<String>>>);

    struct Line(Vec<String>);

    impl Visit for Line {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            let name = field.name();
            match ["gauge.", "histogram.", "monotonic_counter."]
                .iter()
                .any(|p| name.starts_with(p))
            {
                true => self.0.insert(0, format!("{name} {value:?}")),
                false => self.0.push(format!("{name}={value:?}")),
            }
        }

        fn record_str(&mut self, field: &Field, value: &str) {
            self.0.push(format!("{}={value}", field.name()));
        }
    }

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Seen {
        fn on_event(
            &self,
            event: &tracing::Event<'_>,
            _: tracing_subscriber::layer::Context<'_, S>,
        ) {
            let mut line = Line(Vec::new());
            event.record(&mut line);
            self.0.lock().unwrap().push(line.0.join(" "));
        }
    }

    /// The room's rows as `measure_room` sends them to a subscriber, from
    /// `running` and `waits` on an allocation of twelve cores and 48 GiB,
    /// `sent` as the last sending left it: each event's line.
    fn sending(
        running: std::collections::BTreeMap<(PathBuf, String), room::BranchRuns>,
        waits: Vec<room::Wait>,
        sent: &mut std::collections::BTreeSet<(PathBuf, String)>,
    ) -> Vec<String> {
        let seen = Seen::default();
        let name = |r: &Path| (r == Path::new("/host/repo.git")).then(|| "acme/app".to_string());
        let allocation = sluice_core::costs::Cost {
            cores: 12,
            memory: 48 << 30,
        };
        let subscriber = tracing_subscriber::registry().with(seen.clone());
        tracing::subscriber::with_default(subscriber, || {
            measure_room(&running, allocation, &waits, &name, sent)
        });
        let lines = seen.0.lock().unwrap().clone();
        for line in &lines {
            for field in line.split(' ').skip(2) {
                let key = field.split_once('=').map_or(field, |(k, _)| k);
                assert!(sluice_core::METRIC_KEYS.contains(&key), "{key} in {line}");
            }
        }
        lines
    }

    /// `runs` runs of a branch holding `cores` cores and `gib` GiB.
    fn branch_runs(runs: usize, cores: usize, gib: u64) -> room::BranchRuns {
        room::BranchRuns {
            runs,
            holds: sluice_core::costs::Cost {
                cores,
                memory: gib << 30,
            },
        }
    }

    /// The allocation's two lines as `measure_room` sends them for an
    /// allocation of twelve cores and 48 GiB: once, with no attribute.
    fn allocation_lines() -> [String; 2] {
        [
            "gauge.sluice.host.cores.allocation 12".to_string(),
            format!("gauge.sluice.host.memory.allocation {}", 48_u64 << 30),
        ]
    }

    /// telemetry's "The room is sent by branch": two runs for `main`
    /// holding eight cores and 4 GiB, with a wait of 20 s drained, are sent
    /// as such; then none, as 0 held once; then nothing for it; each with
    /// the repository and the branch, and no row with the allocation.
    #[test]
    fn the_host_s_room_is_measured_by_branch() {
        let main = (PathBuf::from("/host/repo.git"), "main".to_string());
        let mut sent = std::collections::BTreeSet::new();
        let named = "sluice.repository=acme/app sluice.branch=main";
        let first = sending(
            std::collections::BTreeMap::from([(main.clone(), branch_runs(2, 8, 4))]),
            vec![room::Wait {
                repository: main.0.clone(),
                branch: Some("main".into()),
                waited: Duration::from_secs(20),
            }],
            &mut sent,
        );
        let rows = |lines: &[String]| -> Vec<String> {
            lines
                .iter()
                .filter(|l| !l.contains(".allocation "))
                .cloned()
                .collect()
        };
        assert_eq!(
            rows(&first),
            [
                format!("gauge.sluice.host.running 2 {named}"),
                format!("gauge.sluice.host.cores.held 8 {named}"),
                format!("gauge.sluice.host.memory.held {} {named}", 4_u64 << 30),
                format!("histogram.sluice.run.waited_for_room 20.0 {named}"),
            ]
        );
        let second = sending(Default::default(), Vec::new(), &mut sent);
        assert_eq!(
            rows(&second),
            [
                format!("gauge.sluice.host.running 0 {named}"),
                format!("gauge.sluice.host.cores.held 0 {named}"),
                format!("gauge.sluice.host.memory.held 0 {named}"),
            ]
        );
        let third = sending(Default::default(), Vec::new(), &mut sent);
        assert!(rows(&third).is_empty(), "{third:?}");
        for lines in [first, second, third] {
            assert!(
                lines
                    .iter()
                    .filter(|l| l.contains(".allocation "))
                    .all(|l| !l.contains("sluice.repository") && !l.contains("sluice.branch")),
                "{lines:?}"
            );
        }
    }

    /// telemetry's "The allocation once for the host": a run for `main`
    /// and one for `bolt/x` of an allocation of twelve cores and 48 GiB
    /// send the allocation once each, with no repository and no branch,
    /// on neither branch's row, and nothing as `sluice.host.bound`.
    #[test]
    fn the_host_s_allocation_is_sent_once_for_the_host() {
        let repo = PathBuf::from("/host/repo.git");
        let lines = sending(
            std::collections::BTreeMap::from([
                ((repo.clone(), "main".to_string()), branch_runs(1, 4, 2)),
                ((repo.clone(), "bolt/x".to_string()), branch_runs(1, 4, 2)),
            ]),
            Vec::new(),
            &mut std::collections::BTreeSet::new(),
        );
        let allocation: Vec<&String> = lines
            .iter()
            .filter(|l| l.contains(".allocation "))
            .collect();
        assert_eq!(allocation, allocation_lines().iter().collect::<Vec<_>>());
        for branch in ["main", "bolt/x"] {
            let named = format!("sluice.branch={branch}");
            let row: Vec<&String> = lines.iter().filter(|l| l.contains(&named)).collect();
            assert_eq!(row.len(), 3, "{row:?}");
            assert!(row.iter().all(|l| !l.contains(".allocation ")), "{row:?}");
        }
        assert!(
            !lines.iter().any(|l| l.contains("sluice.host.bound")),
            "{lines:?}"
        );
    }

    /// telemetry's "An idle host's allocation": a room that counts no run,
    /// and counted none at its last sending, sends the allocation once and
    /// no branch's row.
    #[test]
    fn an_idle_host_s_allocation_is_sent() {
        let lines = sending(
            Default::default(),
            Vec::new(),
            &mut std::collections::BTreeSet::new(),
        );
        assert_eq!(lines, allocation_lines());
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

    fn named_as(version: &str, pid: u32, daemon: bool) -> Named {
        Named {
            version: version.to_string(),
            revision: "8d41b7c".to_string(),
            build: "rustc 1.99.1 for aarch64-apple-darwin".to_string(),
            pid,
            since: "2026-11-18T00:00:00.000Z".to_string(),
            asked_only: false,
            daemon,
            program: None,
        }
    }

    /// The host process's folder removed, or made again at its path by
    /// another, is no longer its own, so it ends; the folder it holds is
    /// its own while it stands.
    #[test]
    fn a_folder_gone_or_made_again_is_not_the_host_processs() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "folder-gone");
            let host = dir.0.join("host");
            std::fs::create_dir_all(&host).unwrap();
            let held = Folder::open(&host).unwrap();
            assert!(!folder_gone(&host, &held));
            std::fs::rename(&host, dir.0.join("aside")).unwrap();
            std::fs::create_dir_all(&host).unwrap();
            assert!(folder_gone(&host, &held), "a folder made again");
            std::fs::remove_dir_all(&host).unwrap();
            assert!(folder_gone(&host, &held), "a folder gone");
        })
    }

    /// A host process writes its own version and executable in
    /// `host/newest` where the file cannot be read or names an older
    /// sluice, and never lowers it; one of no version writes it only where
    /// it is absent or cannot be read.
    #[test]
    fn the_newest_sluice_is_raised_and_never_lowered() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "newest");
            let folder = Folder::open(&dir.0).unwrap();
            let read = || Newest::from_bytes(&folder.read(NEWEST).unwrap()).unwrap();
            let of = |version: &str| Newest {
                version: version.into(),
                program: Some(PathBuf::from(format!("/opt/sluice-{version}"))),
            };
            raise_newest(&folder, &of("")).unwrap();
            assert_eq!(read(), of(""), "no version, where none has run");
            raise_newest(&folder, &of("2.0.0")).unwrap();
            assert_eq!(read(), of("2.0.0"), "a version raises no version");
            raise_newest(&folder, &of("")).unwrap();
            assert_eq!(read(), of("2.0.0"), "no version lowers none");
            folder.write(NEWEST, b"not a record").unwrap();
            raise_newest(&folder, &of("")).unwrap();
            assert_eq!(read(), of(""), "no version, where none reads");
            folder.write(NEWEST, b"not a record").unwrap();
            raise_newest(&folder, &of("2.0.0")).unwrap();
            assert_eq!(read(), of("2.0.0"));
            raise_newest(&folder, &of("3.0.0")).unwrap();
            assert_eq!(read(), of("3.0.0"));
            raise_newest(&folder, &of("1.0.0")).unwrap();
            assert_eq!(read(), of("3.0.0"), "never lowered");
        })
    }

    /// A sluice older than the newest that has run starts no host process,
    /// and says why: the newer version and its executable, the sluice to
    /// run, and the file to remove; the newest, or a newer one, starts one.
    #[test]
    fn a_sluice_older_than_the_newest_starts_no_host_process_and_says_why() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "refused-start");
            let paths = Paths::of(&dir.0.join("state"), &dir.0.join("user")).unwrap();
            let of = |version: &str| Hello::of(Version::parse(version).as_ref());
            assert_eq!(paths.refused_start(&of("1.0.0")), None, "none has run");
            assert_eq!(paths.refused_start(&of("")), None, "none has run");
            std::fs::write(paths.newest(), r#"{"version":""}"#).unwrap();
            assert_eq!(
                paths.refused_start(&of("")),
                None,
                "none of a version has run"
            );
            std::fs::write(
                paths.newest(),
                r#"{"version":"9.0.0","program":"/nowhere/sluice"}"#,
            )
            .unwrap();
            let said = paths.refused_start(&of("1.0.0")).expect("an older sluice");
            for words in [
                "sluice 1.0.0 starts no host process".to_string(),
                "sluice 9.0.0 has run as this host's process (/nowhere/sluice)".to_string(),
                "Run sluice 9.0.0 or newer".to_string(),
                format!("remove {}", paths.newest().display()),
            ] {
                assert!(said.contains(&words), "{words:?} in {said}");
            }
            assert_eq!(paths.refused_start(&of("9.0.0")), None);
            assert_eq!(paths.refused_start(&of("9.1.0")), None);
            let said = paths
                .refused_start(&of(""))
                .expect("a sluice of no version");
            for words in [
                format!(
                    "a sluice of no version (revision {}) starts no host process",
                    crate::REVISION
                ),
                "sluice 9.0.0 has run as this host's process".to_string(),
                format!(
                    "remove {} to run its host process",
                    paths.newest().display()
                ),
            ] {
                assert!(said.contains(&words), "{words:?} in {said}");
            }
        })
    }

    /// A host process answers a hand-over that a sluice older than the
    /// newest that has run, or older than itself, asks with words naming
    /// both versions and the sluice to run; a newer asker is answered.
    #[test]
    fn a_host_process_hands_over_to_no_sluice_older_than_the_newest() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "refused-hand-over");
            let folder = Folder::open(&dir.0).unwrap();
            let own = named_as("2.0.0", 7, false);
            let by = |version: &str| Hello {
                hello: version.into(),
                revision: "1a2b3c4".into(),
                build: String::new(),
            };
            let words = refused_hand_over(&folder, &own, &by("1.0.0")).expect("older than itself");
            assert!(
                words.contains("sluice 1.0.0 asked this host process, sluice 2.0.0, to hand over")
                    && words.contains("no sluice older than 2.0.0"),
                "{words}"
            );
            assert_eq!(refused_hand_over(&folder, &own, &by("3.0.0")), None);
            let words = refused_hand_over(&folder, &own, &by("")).expect("no version");
            assert!(
                words.contains(
                    "a sluice of no version (revision 1a2b3c4) asked this host process, sluice \
                     2.0.0, to hand over"
                ),
                "{words}"
            );
            let none = named_as("", 7, false);
            assert_eq!(
                refused_hand_over(&folder, &none, &by("")),
                None,
                "as old as itself"
            );
            folder
                .write(
                    NEWEST,
                    br#"{"version":"9.0.0","program":"/nowhere/sluice"}"#,
                )
                .unwrap();
            let words =
                refused_hand_over(&folder, &own, &by("3.0.0")).expect("older than the newest");
            assert!(
                words.contains("hands over to no sluice older than 9.0.0")
                    && words.contains("Run sluice 9.0.0 or newer"),
                "{words}"
            );
            assert_eq!(refused_hand_over(&folder, &own, &by("9.0.0")), None);
            let words = refused_hand_over(&folder, &none, &by("")).expect("older than the newest");
            assert!(
                words.contains("hands over to no sluice older than 9.0.0"),
                "{words}"
            );
        })
    }

    /// A daemon that finds the host held by a daemon asks it nothing and
    /// waits for it, saying once which daemon, by its pid and version; any
    /// other holder, whatever its version, is asked to end, its place the
    /// daemon's, naming the daemon's own executable; one that has not ended
    /// within the hand-over's wait fails the daemon, naming the holder and
    /// the log.
    #[test]
    fn a_daemon_waits_behind_a_daemon_and_has_any_other_holder_end() {
        let first = named_as("0.72.0", 41, true);
        let Placing::Behind(behind, Some(line)) = placing(Some(&first), None) else {
            panic!("a daemon is no holder to ask");
        };
        assert_eq!(behind, first);
        assert!(line.contains("the daemon 41 of sluice 0.72.0"), "{line}");
        assert_eq!(
            placing(Some(&first), Some(41)),
            Placing::Behind(first.clone(), None)
        );
        let other = named_as("0.73.0", 42, true);
        assert!(matches!(
            placing(Some(&other), Some(41)),
            Placing::Behind(_, Some(_))
        ));
        for holder in [
            Some(named_as("0.71.0", 7, false)),
            Some(named_as("9.0.0", 7, false)),
            None,
        ] {
            assert_eq!(
                placing(holder.as_ref(), None),
                Placing::AskHandOver,
                "{holder:?}"
            );
        }
        let successor = Successor {
            env: Vec::new(),
            program: Ok(PathBuf::from("/opt/sluice")),
        };
        assert_eq!(
            daemons_hand_over(&successor),
            Request::HandOver {
                program: Some(PathBuf::from("/opt/sluice")),
                ends: true
            }
        );
        let said = not_handed_over(
            Some(&named_as("0.71.0", 7, false)),
            Path::new("/s/host/log"),
        );
        assert!(
            said.contains("sluice's host process 0.71.0 (pid 7)") && said.contains("/s/host/log"),
            "{said}"
        );
    }

    /// The execs a start afresh passes on read back in the image started
    /// afresh as they were written: each client's connection, taken by
    /// its descriptor, is the same connection, and its request and where
    /// it had got are as written; an entry that cannot be read still takes
    /// its connection, and says why.
    #[test]
    fn the_execs_passed_on_read_back_with_their_connections() {
        use std::io::{Read, Write};
        let dir = tempfile::tempdir().unwrap();
        let (ours, mut theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let carried = commands::tests::carried();
        let passed = commands::Passed {
            connection: OwnedFd::from(ours),
            doc: commands::PassedDoc {
                request: commands::tests::exec_request(),
                carried: carried.clone(),
            },
        };
        let file = passed_on(dir.path(), std::slice::from_ref(&passed)).unwrap();
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "no path names it"
        );
        // The image started afresh owns the connection by its number.
        std::mem::forget(passed.connection);
        let mut execs = take_execs(file);
        assert_eq!(execs.len(), 1);
        let (connection, doc) = execs.remove(0);
        assert_eq!(doc.expect("read").carried, carried);
        let mut taken = std::os::unix::net::UnixStream::from(connection);
        taken.write_all(b"after\n").unwrap();
        let mut got = [0u8; 6];
        theirs.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"after\n");

        let (unread, _theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let fd = unread.as_raw_fd();
        std::mem::forget(unread);
        let mut file = tempfile::tempfile_in(dir.path()).unwrap();
        std::io::Write::write_all(
            &mut file,
            serde_json::json!([{"fd": fd, "request": {"ask": "unknown"}}])
                .to_string()
                .as_bytes(),
        )
        .unwrap();
        std::io::Seek::rewind(&mut file).unwrap();
        let execs = take_execs(file);
        assert_eq!(execs.len(), 1, "its connection taken");
        assert!(execs[0].1.is_err(), "and why it cannot be read");
    }

    /// A host process starts afresh in place as the executable named,
    /// running its own role, with the environment it started with, and
    /// hands the image its start lock, its two sockets, the host's lock and the
    /// document of the execs it passes on by their descriptors, in place of
    /// any it was handed itself.
    #[test]
    fn a_start_afresh_runs_its_role_with_its_descriptors() {
        let env = vec![
            (OsString::from("XDG_STATE_HOME"), OsString::from("/s")),
            (OsString::from(SOCKET_FD_VAR), OsString::from("99")),
            (OsString::from(EXECS_FD_VAR), OsString::from("98")),
            (OsString::from(HOOK_SOCKET_FD_VAR), OsString::from("97")),
        ];
        let command = afresh_command(
            Path::new("/opt/sluice-new"),
            "daemon",
            &env,
            3,
            [4, 7],
            Some(5),
            Some(6),
        );
        assert_eq!(command.get_program(), "/opt/sluice-new");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["daemon"]);
        let envs: std::collections::BTreeMap<_, _> = command
            .get_envs()
            .map(|(k, v)| (k.to_os_string(), v.map(|v| v.to_os_string())))
            .collect();
        let set = |k: &str, v: &str| (OsString::from(k), Some(OsString::from(v)));
        assert_eq!(
            envs,
            std::collections::BTreeMap::from([
                set("XDG_STATE_HOME", "/s"),
                set(START_LOCK_FD_VAR, "3"),
                set(SOCKET_FD_VAR, "4"),
                set(HOOK_SOCKET_FD_VAR, "7"),
                set(LOCK_FD_VAR, "5"),
                set(EXECS_FD_VAR, "6"),
            ])
        );
        let host = afresh_command(
            Path::new("/opt/sluice-new"),
            "host",
            &env,
            3,
            [4, 7],
            None,
            None,
        );
        assert_eq!(host.get_args().collect::<Vec<_>>(), ["host"]);
        assert!(host
            .get_envs()
            .all(|(k, _)| k != LOCK_FD_VAR && k != EXECS_FD_VAR));
    }

    /// The git hook's socket, and a run's door as it, takes the hook's
    /// transaction and refuses every
    /// other request, those that end the host process or change its work
    /// among them; the other socket takes the transaction too, since an
    /// older sluice's hook asks there.
    #[test]
    fn the_hooks_socket_takes_its_transaction_alone() {
        let asked = |line: &str| request_of(line, "sluice 1", "sluice 1").expect(line);
        let hook =
            asked(r#"{"ask":"reference-transaction","folder":"/w","by":"git commit","lines":""}"#);
        let door = By::Door(Arc::new(doors::Own {
            common: "/r/.git".into(),
            all_known: true,
            id: index::Identity::default(),
        }));
        assert_eq!(By::Hook.refuses(&hook), None);
        assert_eq!(door.refuses(&hook), None);
        assert_eq!(By::All.refuses(&hook), None);
        for line in [
            r#"{"ask":"hand-over","ends":true}"#,
            r#"{"ask":"drain"}"#,
            r#"{"ask":"undrain"}"#,
            r#"{"ask":"subscribe"}"#,
            r#"{"ask":"serve","repository":"/r"}"#,
            r#"{"ask":"step","folder":"/w","branch":"main"}"#,
            r#"{"ask":"refresh","folder":"/w"}"#,
            r#"{"ask":"guard","folder":"/w","command":"git push"}"#,
            r#"{"ask":"claim","worktree":"/w","branch":"b","socket":"/s"}"#,
        ] {
            let request = asked(line);
            let why = By::Hook.refuses(&request).expect(line);
            assert!(why.contains("and nothing else"), "{line}: {why}");
            assert_eq!(door.refuses(&request), Some(why), "{line}");
            assert_eq!(By::All.refuses(&request), None, "{line}");
        }
    }

    /// The error of a hello that does not read, which the host's log says,
    /// holds its length and no word of it, whatever is wrong with it.
    #[test]
    fn a_hello_that_does_not_read_is_told_by_its_length_alone() {
        assert_eq!(hello_of("{\"hello\":\"0.1.0\"}\n").unwrap().hello, "0.1.0");
        let long = format!("\"{}\"", "run-this ".repeat(1000));
        for line in [
            "run-this",
            r#""run-this""#,
            r#"{"hello":{"run-this":1}}"#,
            r#"{"run-this":"0.1.0"}"#,
            long.as_str(),
        ] {
            let why = format!("{:#}", hello_of(&format!("{line}\n")).unwrap_err());
            let want = format!("its hello, of {} bytes, does not read", line.len());
            assert_eq!(why, want);
        }
    }

    /// The hook's socket is in a folder apart from the one that no run
    /// reaches, both named by the state folder, and both are found with
    /// nothing made.
    #[test]
    fn the_hooks_socket_is_in_a_folder_apart() {
        crate::in_kit(|kit, _| {
            let (state, user) = (kit.state().join("doors"), kit.state().join("doors-user"));
            let env = |name: &str| match name {
                "XDG_STATE_HOME" => Some(state.clone().into_os_string()),
                USER_SCRATCH_VAR => Some(user.clone().into_os_string()),
                _ => None,
            };
            let found = Paths::sockets_from_env(env).unwrap();
            assert!(!state.exists() && !user.exists(), "it made a folder");
            let paths = Paths::from_env(env).unwrap();
            assert_eq!(found, (paths.socket.clone(), paths.hook.clone()));
            assert_eq!(paths.socket.parent(), Some(user.as_path()));
            assert_eq!(paths.hook.parent(), Some(user.join("git").as_path()));
        })
    }

    /// A host process that is no daemon ends a moment after it became idle,
    /// and not while anything keeps it; `sluice daemon` never ends for
    /// being idle.
    #[test]
    fn only_a_host_process_that_is_no_daemon_ends_when_idle() {
        let now = Instant::now();
        let at = ending(false, true, None, now).expect("it ends");
        assert_eq!(at, now + IDLE_LINGER);
        let later = now + Duration::from_secs(1);
        assert_eq!(
            ending(false, true, Some(at), later),
            Some(at),
            "the moment kept"
        );
        assert_eq!(ending(false, false, Some(at), later), None, "kept again");
        assert_eq!(ending(true, true, None, now), None, "a daemon");
        assert_eq!(ending(true, true, Some(at), later), None, "a daemon");
    }

    /// A host process that a `host.toml` attaches to a drive does not end
    /// when idle, so a cloud's ask reaches it and a lease ends on time; it
    /// ends idle again once no `host.toml` attaches it (the new version of
    /// `an-idle-host-process-ends`).
    #[test]
    fn an_attached_host_process_does_not_end_when_idle() {
        crate::in_kit(|kit, _| {
            let host = Scratch::new(kit.state(), "attached-host");
            let accounts = host.0.join("accounts");
            let stores = crate::profiles::Stores::new(
                &host.0,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            )
            .attached(sluice_store::drive::Accounts {
                folder: accounts.clone(),
                keys: Arc::new(crate::profiles::github::cloud::tests::MemoryKeys::default()),
                words: sluice_store::drive::host_calls(),
            });
            assert!(!attached(&stores), "no accounts folder");
            let file = accounts.join("acct-1/host.toml");
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            weir_attach::write_attachment(
                &file,
                &weir_attach::Attachment {
                    host_id: "hst-21fe31dfa154a261626bf854046fd227".into(),
                    account_id: "acct-1".into(),
                    cloud_origin: weir_attach::Origin::of_address("http://127.0.0.1:9").unwrap(),
                    drives: vec![weir_attach::Drive {
                        id: "d1".into(),
                        name: None,
                        stores: vec![sluice_store::drive::STORE.into()],
                    }],
                    tools: Default::default(),
                },
            )
            .unwrap();
            assert!(attached(&stores), "a host.toml names d1");
            let now = Instant::now();
            let idle = |attached: bool| !attached;
            assert_eq!(ending(false, idle(attached(&stores)), None, now), None);
            std::fs::remove_file(&file).unwrap();
            assert!(!attached(&stores));
            assert_eq!(
                ending(false, idle(attached(&stores)), None, now),
                Some(now + IDLE_LINGER)
            );
        })
    }

    /// What each end of a host process writes of a drained host: an idle
    /// end, a start afresh and an end for a daemon keep it drained for the
    /// next; a signal and `sluice host --stop`, which names no program, do
    /// not; and a start afresh that failed stays drained and keeps nothing
    /// past its own end.
    #[test]
    fn each_end_keeps_the_drain_or_not() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "each-end").0;
            let folder = Arc::new(Folder::open(&dir).unwrap());
            let boot = Some("this boot".to_string());
            let room = || {
                let allocation = sluice_core::costs::Cost {
                    cores: 4,
                    memory: 0,
                };
                Shared::new(Room::new(allocation, 1, 0))
            };
            for (leaving, kept) in [
                (Leaving::Idle, true),
                (Leaving::Afresh, true),
                (Leaving::asked(Some(Path::new("/bin/sluice"))), true),
                (Leaving::asked(None), false),
                (Leaving::Stopped, false),
            ] {
                let drain = drain::Drain::new(folder.clone(), room(), boot.clone());
                drain.leave(leaving).unwrap();
                assert_eq!(
                    drain::start(&folder, boot.as_deref()).unwrap(),
                    None,
                    "{leaving:?} of an open host"
                );
                drain.close(chrono::Utc::now()).unwrap();
                drain.leave(leaving).unwrap();
                assert_eq!(
                    drain::start(&folder, boot.as_deref()).unwrap().is_some(),
                    kept,
                    "{leaving:?}"
                );
            }
            let room = room();
            let drain = drain::Drain::new(folder.clone(), room.clone(), boot.clone());
            drain.close(chrono::Utc::now()).unwrap();
            drain.leave(Leaving::Afresh).unwrap();
            drain.stay().unwrap();
            assert!(room.lock().drained().is_some(), "it stays drained");
            assert_eq!(drain::start(&folder, boot.as_deref()).unwrap(), None);
        })
    }

    /// A daemon started in a folder that is in no repository notes nothing
    /// in the host's index, and starts all the same.
    #[test]
    fn a_daemon_started_in_no_repository_notes_nothing() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "note-nowhere");
            let nowhere = dir.0.join("nowhere");
            std::fs::create_dir_all(&nowhere).unwrap();
            // `note_in` notes only the repository this finds, and it finds
            // none: the daemon's start goes on with nothing noted.
            assert!(repository_of(&nowhere).is_err());
        })
    }

    /// A take-up of the settings in `file`, now holding them, whose words
    /// go to the returned lines.
    fn taking_up(file: &Path) -> (TakeUp, Arc<std::sync::Mutex<Vec<String>>>) {
        let said = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = said.clone();
        let mut take_up = TakeUp::new(HostSettings::at(Some(file), 8, 8).unwrap());
        take_up.say = Arc::new(move |line: &str| kept.lock().unwrap().push(line.to_string()));
        (take_up, said)
    }

    /// The binding of `instance`, moving `tables`, answered with `bound`.
    fn binding(
        instance: Instance,
        tables: Vec<&'static str>,
        bound: Result<(), String>,
    ) -> Option<(
        Instance,
        Vec<&'static str>,
        tokio::task::JoinHandle<Result<(), String>>,
    )> {
        Some((instance, tables, tokio::spawn(async move { bound })))
    }

    /// A change that binds is taken up between passes: the room's bound is
    /// the new one at its next admission, every worker binds the new
    /// settings at its next pass, the settings are held as the file's, and
    /// the take-up is said once, naming the file and the tables. Settings
    /// that do not bind, a key that holds no private key among them, leave
    /// all it holds, said once with the file and why.
    #[test]
    fn a_change_that_binds_is_taken_up_between_passes_and_said_once() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let dir = Scratch::new(kit.state(), "take-up");
            let file = dir.0.join("config.toml");
            std::fs::write(&file, "[runs]\nmax = 1\n").unwrap();
            let (mut take_up, said) = taking_up(&file);
            let room = Shared::new(Room::new(
                sluice_seams::Cost {
                    cores: 4,
                    memory: 0,
                },
                1,
                0,
            ));
            let settings = tasks::Settings::new(take_up.settings.held().clone());
            // A run under test holds the one part of the bound it was started
            // under; a second waits.
            use sluice_seams::RunKind;
            let (a, b) = (Path::new("/host/a.git"), Path::new("/host/b.git"));
            let first = room
                .hold(
                    RunKind::Queue,
                    a,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE,
                )
                .unwrap()
                .expect("room");
            assert!(room
                .hold(
                    RunKind::Queue,
                    b,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE
                )
                .unwrap()
                .is_none());

            std::fs::write(&file, "[runs]\nmax = 2\n").unwrap();
            let two = Instance::from_host(Some(&file), 8, 8).unwrap();
            let tables = take_up.settings.held().changed_tables(&two);
            assert_eq!(tables, ["[runs]"]);
            take_up.binding = binding(two, tables, Ok(()));
            let bound = take_up.bound().await;
            let taken = take_up.landed(&room, &settings, bound);
            assert!(matches!(taken, Taken::Done));
            assert_eq!(room.lock().bound(), 2);
            // The first run keeps its part, and the next admission is under the
            // bound taken up: the second starts beside it.
            let second = room
                .hold(
                    RunKind::Queue,
                    b,
                    "main",
                    &sluice_seams::DeclaredCost::EVEN_SHARE,
                )
                .unwrap();
            assert!(second.is_some(), "the next admission takes the new bound");
            drop((first, second));
            let (taken_up, held) = settings.current();
            assert_eq!(
                (taken_up, held.bound),
                (1, 2),
                "every worker binds it afresh"
            );
            assert_eq!(take_up.settings.held().bound, 2);
            assert_eq!(
                *said.lock().unwrap(),
                [format!(
                    "sluice: took up the host's settings in {}: [runs] changed",
                    file.display()
                )]
            );

            std::fs::write(&file, "[runs]\nmax = 3\n").unwrap();
            let three = Instance::from_host(Some(&file), 8, 8).unwrap();
            take_up.binding = binding(
                three,
                vec!["[runs]"],
                Err("app.pem holds no private key".into()),
            );
            let bound = take_up.bound().await;
            take_up.landed(&room, &settings, bound);
            assert_eq!(room.lock().bound(), 2, "the bound held");
            assert_eq!(settings.current().0, 1, "nothing more taken up");
            let said = said.lock().unwrap().clone();
            assert_eq!(said.len(), 2, "{said:?}");
            assert!(
                said[1].contains(&format!(
                    "{} is refused, so the host process keeps the settings it holds",
                    file.display()
                )) && said[1].contains("app.pem holds no private key"),
                "{said:?}"
            );
        });
    }

    /// A change of `[telemetry]` that binds is handed to an image started
    /// afresh, which reads the file itself, said once; this process takes
    /// up nothing of it. One that does not bind, or whose image could not
    /// start, leaves all it holds, said once with the file, the tables and
    /// why.
    #[test]
    fn a_change_of_telemetry_is_handed_to_an_image_started_afresh() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let dir = Scratch::new(kit.state(), "take-up-afresh");
            let file = dir.0.join("config.toml");
            std::fs::write(&file, "[runs]\nmax = 1\n").unwrap();
            let (mut take_up, said) = taking_up(&file);
            let room = Shared::new(Room::new(
                sluice_seams::Cost {
                    cores: 4,
                    memory: 0,
                },
                1,
                0,
            ));
            let held = take_up.settings.held().clone();
            let settings = tasks::Settings::new(held.clone());

            take_up.binding = binding(held.clone(), vec!["[telemetry]"], Ok(()));
            let bound = take_up.bound().await;
            let Taken::HandOver(tables) = take_up.landed(&room, &settings, bound) else {
                panic!("a change of [telemetry] taken up in place");
            };
            assert_eq!(tables, ["[telemetry]"]);
            assert_eq!(settings.current().0, 0, "nothing taken up in place");
            assert_eq!(
                *said.lock().unwrap(),
                [format!(
                    "sluice: {} changed [telemetry], which the host process takes up by starting \
                     afresh in place",
                    file.display()
                )]
            );

            take_up.binding = binding(
                held.clone(),
                vec!["[runs]", "[forge]", "[telemetry]"],
                Err("app.pem holds no private key".into()),
            );
            let bound = take_up.bound().await;
            assert!(matches!(
                take_up.landed(&room, &settings, bound),
                Taken::Done
            ));
            take_up.not_handed(
                &["[telemetry]"],
                "it could not start afresh",
                "no such file",
            );
            let said = said.lock().unwrap().clone();
            assert_eq!(
                said[1],
                format!(
                    "sluice: warning: {} changed [runs], [forge], [telemetry], which the host \
                     process takes up only by handing over, and its settings do not bind, so it \
                     keeps the settings it holds until the file changes: app.pem holds no private key",
                    file.display()
                )
            );
            assert!(
                said[2].contains("changed [telemetry], which the host process takes up only by handing over, and it could not start afresh"),
                "{said:?}"
            );
            assert_eq!((room.lock().bound(), settings.current().0), (1, 0));
        });
    }
}
