//! The branches of one clone in the store of their repository's drive: what
//! the core reads of a branch, and the commit of what it decided, over the
//! events alone
//! (`a-branchs-records-are-events-in-sluices-store@863b834af166`,
//! `a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository@242be8dbd01a`).
//!
//! A decision on a branch with a remote stands once the store's order has
//! it, and one on a branch with no remote at its commit
//! ([`crate::branch::stands`]). Only `sluice host` opens the store, so the
//! lock of a branch is one of its process, and what this computer alone
//! needs of a branch while the process runs is in its memory
//! ([`Memory`]). Git is behind [`Git`], which the sluice crate gives.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::machine::{with_kept, BranchKey, Commit};
use sluice_core::records::{finished_name, parse_lines, submission_file, to_line, ResultLine};
use sluice_events::{v8, Event};
use sluice_seams::connected::{Connected, Connections, Presence, Signs};
use sluice_seams::{
    log_kind, Alive, BesideWhy, Brought, Guard, Hand, KeptHere, KeptSubmitter, NextNumber, OpenAct,
    Own, ReadRefused, RemoteSaid, RemoteWaits, ResultAsk, Rev, Signed, SignedRun, Snapshot, State,
    StoreCommit, TaskProgress, Waits, Written, FINISHED, KEPT_LOGS,
};
use weir_resident::health::SyncHealth;
use weir_resident::queues::Tables;
use weir_resident::store::OpenStore;
use weir_resident::sync::Backend;

use crate::branch;
use crate::drive::{Drive, Stores};
use crate::live::{self, Live};
use crate::queues::BranchQueues;
use crate::read;

/// How long a commit waits for the store's order before it says that it
/// waits. It goes on waiting, and goes on by itself.
const SAID_AFTER: Duration = Duration::from_secs(5);

/// How many lines of a branch's log a status reads.
const HELD_LINES: usize = 1000;

/// What the state of a branch needs of Git and of the policy in it, beside
/// the store: its remote, the refs by which another computer gets its work,
/// and its signatures.
pub trait Git: Send + Sync {
    /// The remote that `branch` is on, by its policy; none for a branch that
    /// this computer alone keeps.
    fn remote(&self, branch: &str) -> Result<Option<String>>;

    /// The remote that a branch `branch` made at `at` is on, by the policy
    /// there.
    fn remote_at(&self, branch: &str, at: &Rev) -> Result<Option<String>>;

    /// [`State::publish_head`], of a branch on a remote.
    fn publish_head(&self, branch: &str, head: &Rev) -> Result<bool>;

    /// [`State::unpublish_head`], of a branch on a remote.
    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()>;

    /// [`State::publish_candidate`], of a branch on a remote.
    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<bool>;

    /// [`State::unpublish_candidate`], of a branch on a remote.
    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()>;

    /// [`State::fetch_work`], of a branch on a remote.
    fn fetch_work(&self, branch: &str) -> Result<()>;

    /// [`State::fetch_candidate`], of a branch on a remote.
    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()>;

    /// [`State::stale`].
    fn stale(&self, branch: &str) -> Option<ReadRefused>;

    /// The revision of `branch` as this computer holds it, asking no remote.
    fn tip(&self, branch: &str) -> Result<Option<Rev>>;

    /// Whether the history of `tip` holds `rev`.
    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool>;

    /// The highest number of a submission that a landing commit of `branch`
    /// names, which the first number of a new store follows.
    fn highest_landing(&self, branch: &str) -> Result<Option<i64>>;

    /// Whether the results of `branch` count by a signature alone: it is on a
    /// remote, and its policy names signers. The results of any other branch
    /// count where this computer recorded them.
    fn counts_signed(&self, branch: &str) -> Result<bool>;

    /// `lines`, results of `branch`, signed with this computer's key, a
    /// statement for each run ([`State::signed`]).
    fn sign(&self, branch: &str, lines: &[u8]) -> Result<Vec<SignedRun>>;

    /// The results of `runs` that verify with a key that the policy of
    /// `branch` lists for their signer, and with no other
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts`).
    fn verified(&self, branch: &str, runs: &[SignedRun]) -> Result<Vec<ResultLine>>;

    /// The SHA-256 fingerprint of the key that this computer signs with, as
    /// `SHA256:` and its base64; none where it signs nothing or its key does
    /// not read.
    fn key_fingerprint(&self) -> Option<String>;

    /// [`State::lists`].
    fn lists(&self, branch: &str, at: &Rev, who: &Signs) -> Result<bool>;
}

/// What one host process keeps of the branches while it runs, and reads
/// again where it is lost. No event says it, since no other computer reads
/// it.
#[derive(Default)]
pub(crate) struct Memory {
    branches: Mutex<BTreeMap<Of, OfBranch>>,
    /// What each branch of each clone, by the clone's folder, was last found
    /// to be.
    found: Mutex<BTreeMap<(String, String), Of>>,
    /// The marker of each host's sign of life as it was first seen, and
    /// when, by the repository and the host.
    beats: Mutex<BTreeMap<(String, String), (String, String)>>,
    /// Each host's last sign of life that this process has, by the repository
    /// and the host, and how many came before it.
    shown: Mutex<BTreeMap<(String, String), (u64, Alive)>>,
    /// The branches whose locks are held, and the wait for one to be let go.
    locks: Arc<(Mutex<BTreeSet<Of>>, Condvar)>,
    /// Whether each branch is on a remote, by the clone's folder and its name,
    /// as its last ref there said, or its maker where it had none yet.
    made: Mutex<BTreeMap<(String, String), bool>>,
    /// When a delivery last could not be recorded, by the drive and its key.
    deliveries: Mutex<BTreeMap<(String, String), String>>,
    /// The drive that each repository was last found to be in whole, by the
    /// repository's name here in lower case ([`StoreState::is_whole_in`]).
    whole_in: Mutex<BTreeMap<String, Drive>>,
    /// The clones that this process opened of each repository, by its name
    /// here in lower case.
    clones: Mutex<BTreeMap<String, BTreeSet<PathBuf>>>,
    /// What this process asked of already ([`Stores::first`]).
    pub(crate) asked: Mutex<BTreeSet<String>>,
}

impl Memory {
    pub(crate) fn delivery_failed(&self, drive: &str, key: &str) -> Option<String> {
        let of = (drive.into(), key.into());
        locked(&self.deliveries).get(&of).cloned()
    }

    pub(crate) fn note_delivery(&self, drive: &str, key: &str, at: Option<&str>) {
        let of = (drive.into(), key.into());
        match at {
            Some(at) => locked(&self.deliveries).insert(of, at.into()),
            None => locked(&self.deliveries).remove(&of),
        };
    }
}

/// A branch as this process remembers it: by its repository and its name as
/// the store has them, whichever clone of the repository works at it. Only a
/// branch that this computer alone has is of its clone too, by its folder.
type Of = (Option<String>, BranchKey);

/// What is kept of one branch.
#[derive(Default)]
struct OfBranch {
    /// The version last seen, and when it was first seen.
    observed: Option<(u64, String)>,
    /// When its held landing was last pushed.
    held_pushed: Option<String>,
    /// Since when each of its runs waits for a pool.
    pool_waits: BTreeMap<String, String>,
    refusal: Option<Vec<u8>>,
    intake_refusal: Option<Vec<u8>>,
    pool_refusal: Option<Vec<u8>>,
    waits_behind: BTreeMap<u64, (u64, BesideWhy)>,
    /// The tasks of each combination under test here.
    progress: BTreeMap<String, Vec<TaskProgress>>,
}

pub(crate) fn locked<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A branch's lock, let go when dropped.
struct Hold {
    locks: Arc<(Mutex<BTreeSet<Of>>, Condvar)>,
    of: Of,
}

impl Guard for Hold {}

impl Drop for Hold {
    fn drop(&mut self) {
        locked(&self.locks.0).remove(&self.of);
        self.locks.1.notify_all();
    }
}

/// The branches of one clone in its drive's store.
pub struct StoreState {
    stores: Arc<Stores>,
    git: Arc<dyn Git>,
    /// The repository, as its origin or its folder names it.
    repository: String,
    /// The folder of the clone's repository.
    clone: PathBuf,
    /// This computer, by the name that its peers know it by.
    host: String,
}

/// The store that holds the clone's branches, open, and the name that it
/// holds them under.
struct Held {
    store: Arc<OpenStore>,
    queues: Arc<BranchQueues>,
    tables: Tables,
    repository: String,
    /// Who is connected to it; none where no cloud orders it.
    live: Option<Arc<Live>>,
}

impl StoreState {
    /// The branches of the clone in the folder `clone`, of `repository` as
    /// its origin or its folder names it, on the computer `host`.
    pub fn new(
        stores: Arc<Stores>,
        git: Arc<dyn Git>,
        repository: &str,
        clone: &Path,
        host: &str,
    ) -> StoreState {
        locked(&stores.memory.clones)
            .entry(repository.to_ascii_lowercase())
            .or_default()
            .insert(clone.to_path_buf());
        StoreState {
            stores,
            git,
            repository: repository.into(),
            clone: clone.to_path_buf(),
            host: host.into(),
        }
    }

    /// The store of the drive that registers the repository, else that of
    /// `local`, and the repository's name there: the one that the drive
    /// registers, never the spelling of an origin, which would give one
    /// branch two queues.
    fn held(&self) -> Result<Held> {
        let (drive, repository) = self.stores.drive_of(&self.repository)?;
        self.is_whole_in(&drive, &repository)?;
        let store = self.stores.open(&drive)?;
        let queues = self.stores.queues(&drive)?;
        let live = self.stores.live(&drive)?;
        let tables = store
            .tables()
            .ok_or_else(|| anyhow!("the store {} is shut", drive.store()))?;
        let new = queues.serve(&self.host, &repository, (&self.clone, &self.git), || {
            read::branches(&tables, &repository).map_err(unread)
        })?;
        if let Some(live) = live.as_ref().filter(|_| new) {
            live.wake();
        }
        Ok(Held {
            store,
            queues,
            tables,
            repository,
            live,
        })
    }

    /// Refuses the repository, `repository` in `drive`, while the store of
    /// another drive on this computer holds an open submission of it, on any
    /// branch: it moves to a drive only with empty queues
    /// (`a-repository-moves-to-another-drive-only-with-empty-queues@4d604cbacd3e`).
    /// The other stores are read once for each drive that it comes to, and
    /// at each read while the move is refused. One that does not open refuses
    /// it too, since what that store holds is not known.
    fn is_whole_in(&self, drive: &Drive, repository: &str) -> Result<()> {
        let whole = &self.stores.memory.whole_in;
        let name = self.repository.to_lowercase();
        if locked(whole).get(&name) == Some(drive) {
            return Ok(());
        }
        for other in crate::deliveries::kept(&self.stores)? {
            let other = Drive::named(&other);
            if other == *drive {
                continue;
            }
            let open = self.open_of(&other, repository).with_context(|| {
                format!("whether {repository} has open work in the drive {other} is not known")
            })?;
            if !open.is_empty() {
                let numbers: Vec<String> = open.iter().map(|n| format!("#{n}")).collect();
                bail!(
                    "{repository} does not move to the drive {drive}: its queue in the drive \
                     {other} still holds {}. Have the drive {other} hold the repository again, \
                     and move it once each is done or withdrawn there",
                    numbers.join(", ")
                );
            }
        }
        locked(whole).insert(name, drive.clone());
        Ok(())
    }

    /// The open submissions of every branch of `repository` in the store of
    /// `drive`, which may have it by that name or by the one that the clone
    /// gives it, in any case.
    fn open_of(&self, drive: &Drive, repository: &str) -> Result<BTreeSet<u64>> {
        let store = self.stores.open(drive)?;
        let tables = store
            .tables()
            .ok_or_else(|| anyhow!("the store {} is shut", drive.store()))?;
        let mut open = BTreeSet::new();
        for name in read::repositories(&tables).map_err(unread)? {
            let names = [repository, &self.repository];
            if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                continue;
            }
            for key in read::branches(&tables, &name).map_err(unread)? {
                open.extend(numbers(&read::live_files(&tables, &key).map_err(unread)?));
            }
        }
        Ok(open)
    }

    /// `branch` in `held`: a branch with no remote is its store's own. One
    /// with no ref here, which was removed, moved aside or not made yet, has
    /// no policy that says where it is: it is where its last ref or its maker
    /// had it, and else where the store's events have it.
    fn key(&self, held: &Held, branch: &str) -> Result<BranchKey> {
        let on_remote = BranchKey::with_remote(&held.repository, branch);
        let here = (self.clone_name(), branch.to_string());
        let named = self.git.remote(branch)?.is_some();
        let gone = !named && self.git.tip(branch)?.is_none();
        let made = {
            let mut made = locked(&self.stores.memory.made);
            if !gone {
                made.insert(here.clone(), named);
            }
            made.get(&here).copied()
        };
        let remote = match (gone, made) {
            (false, _) => named,
            (true, Some(remote)) => remote,
            (true, None) => read::holds(&held.tables, &on_remote).map_err(unread)?,
        };
        Ok(match remote {
            true => on_remote,
            false => BranchKey::with_no_remote(&held.repository, held.store.client_id(), branch),
        })
    }

    /// What `of` makes of what this process keeps of `branch`.
    fn kept<T>(&self, branch: &str, of: impl FnOnce(&mut OfBranch) -> T) -> T {
        self.kept_of(self.lock_of(branch), of)
    }

    fn kept_of<T>(&self, at: Of, of: impl FnOnce(&mut OfBranch) -> T) -> T {
        of(locked(&self.stores.memory.branches).entry(at).or_default())
    }

    fn clone_name(&self) -> String {
        self.clone.to_string_lossy().into_owned()
    }

    /// What this process remembers `branch` by. While its store or its policy
    /// does not read it is as it was last found, or this clone's alone, since
    /// what refused the read is remembered too.
    fn lock_of(&self, branch: &str) -> Of {
        let here = (self.clone_name(), branch.to_string());
        let key = self.held().and_then(|held| self.key(&held, branch));
        let mut found = locked(&self.stores.memory.found);
        match key {
            Ok(key) => {
                let of = self.of(key);
                found.insert(here, of.clone());
                of
            }
            Err(_) => found.get(&here).cloned().unwrap_or_else(|| {
                let key = BranchKey::with_remote(&self.repository, branch);
                (Some(here.0), key)
            }),
        }
    }

    fn of(&self, key: BranchKey) -> Of {
        (key.owner.is_some().then(|| self.clone_name()), key)
    }

    /// The hosts that are connected to `held`'s store beside this one; none
    /// where that is not known.
    fn others(&self, held: &Held) -> BTreeMap<String, sluice_seams::connected::Host> {
        let now = held.live.as_ref().map(|l| l.connected(&self.host, true));
        let Some(Connected::Here(here)) = now else {
            return BTreeMap::new();
        };
        let mut hosts = here.hosts;
        hosts.remove(&self.host);
        hosts
    }

    fn hold(&self, of: Of) -> Box<dyn Guard> {
        Box::new(Hold {
            locks: self.stores.memory.locks.clone(),
            of,
        })
    }

    /// What this computer alone keeps of the branch `key`, whose documents
    /// are `files`: the submitters that it wrote for each clone of the
    /// repository, or of a branch that it alone has for this clone, and what
    /// its memory holds.
    fn kept_here(
        &self,
        held: &Held,
        key: &BranchKey,
        files: &BTreeMap<String, Vec<u8>>,
        submitters: Vec<v8::SubmitterKept>,
    ) -> KeptHere {
        let clones = match key.owner {
            Some(_) => BTreeSet::from([self.clone_name()]),
            None => held.queues.folders(&held.repository),
        };
        let mut kept = BTreeMap::new();
        for s in submitters {
            let Some(submission) = u64::try_from(s.submission.0).ok() else {
                continue;
            };
            // Two clones can have expected one number, which one of them got.
            let other = kept.contains_key(&submission);
            if !clones.contains(&s.repository.0)
                || (other && head_of(files, submission).as_ref() != Some(&s.head.0))
            {
                continue;
            }
            let by = KeptSubmitter {
                submission,
                head: Rev::new(s.head.0),
                session: s.session.0,
                path: s.worktree.0,
                trace: s.trace.0,
                span: s.span.0,
            };
            kept.insert(submission, by);
        }
        KeptHere {
            submitters: kept,
            waits_behind: self.kept_of(self.of(key.clone()), |kept| kept.waits_behind.clone()),
        }
    }

    /// Refuses `branch`, which has no remote, where a submission in its
    /// queue was made in another clone that is still here: the two clones
    /// have one name, so their branches would share one queue though they
    /// share no commit.
    fn of_this_clone(
        &self,
        branch: &str,
        files: &BTreeMap<String, Vec<u8>>,
        submitters: &[v8::SubmitterKept],
    ) -> Result<()> {
        let clone = self.clone_name();
        for kept in submitters {
            if kept.repository.0 == clone || !Path::new(&kept.repository.0).exists() {
                continue;
            }
            let id = u64::try_from(kept.submission.0).unwrap_or_default();
            let Some(live) = files.get(&submission_file(id)) else {
                continue;
            };
            let live: serde_json::Value = serde_json::from_slice(live)?;
            if live["head"].as_str() == Some(&kept.head.0) {
                bail!(
                    "{branch} has no remote, and its queue is that of the clone at {}, which has \
                     the same name",
                    kept.repository.0
                );
            }
        }
        Ok(())
    }

    /// Keeps the files that events name, before the events.
    fn keep(&self, files: &Brought) -> Result<()> {
        let host = self.stores.files();
        for (digest, bytes) in &files.small {
            host.keep(digest, bytes)
                .with_context(|| format!("keeping the file {digest}"))?;
        }
        for (digest, printed) in &files.outputs {
            host.keep_output(digest, printed)
                .with_context(|| format!("keeping what a run printed, {digest}"))?;
        }
        Ok(())
    }

    /// Has the queue of `key` take `commit`, however long the cloud is away,
    /// and says once that it waits. False where the branch moved since what
    /// `commit` was decided on.
    fn queue(&self, held: &Held, key: &BranchKey, commit: Commit) -> Result<bool> {
        let syncs = !matches!(held.store.backend(), Backend::None);
        let before = (syncs && key.owner.is_none())
            .then(|| read::held(&held.tables, key, HELD_LINES).map_err(unread))
            .transpose()?;
        let _waits = before.map(|before| held.queues.waits_on(key, before));
        self.stores.block_on(async {
            let written = held.queues.commit(key, commit);
            tokio::pin!(written);
            tokio::select! {
                written = &mut written => return written,
                () = tokio::time::sleep(SAID_AFTER) => {}
            }
            let what = with_refusal("a decision".into(), refusal_of(&held.store).as_deref());
            self.stores.say(&format!(
                "{key}: {what} waits for the cloud to order it, and goes on by itself"
            ));
            written.await
        })
    }

    /// Drops what this computer keeps of the runs of `branch` past the last
    /// [`KEPT_LOGS`] combinations, and as many asks
    /// (`a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`).
    fn drop_old_outputs(&self, held: &Held, key: &BranchKey) -> Result<()> {
        let host = self.stores.files();
        let outputs = read::outputs(&held.tables, key, &self.host).map_err(unread)?;
        let mut owners: BTreeMap<Option<char>, BTreeSet<&str>> = BTreeMap::new();
        let (mut keeps, mut goes) = (BTreeSet::new(), BTreeSet::new());
        for output in &outputs {
            let owner = output
                .run
                .rsplit_once('/')
                .map_or(output.run.as_str(), |o| o.0);
            let of_kind = owners.entry(log_kind(owner)).or_default();
            if of_kind.contains(owner) || of_kind.len() < KEPT_LOGS {
                of_kind.insert(owner);
                keeps.insert(&output.digest);
            } else {
                goes.insert(&output.digest);
            }
        }
        for digest in goes.difference(&keeps) {
            host.drop_output(digest)?;
        }
        Ok(())
    }

    /// The documents of `branch` that `of` reads, with what this computer
    /// alone keeps in them.
    fn documents(
        &self,
        branch: &str,
        of: impl FnOnce(&Held, &BranchKey) -> Result<Snapshot, String>,
    ) -> Result<Snapshot> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let mut snapshot = of(&held, &key).map_err(unread)?;
        let submitters = self
            .stores
            .host_tables(|rows| read::submitters(rows, branch).map_err(unread))?;
        if key.owner.is_some() {
            self.of_this_clone(branch, &snapshot.files, &submitters)?;
        }
        let kept = self.kept_here(&held, &key, &snapshot.files, submitters);
        with_kept(&mut snapshot.files, &self.host, &kept);
        Ok(snapshot)
    }
}

/// The number of each submission among `files`, the live documents of a
/// branch.
fn numbers(files: &BTreeMap<String, Vec<u8>>) -> BTreeSet<u64> {
    let number = |path: &String| {
        let number = path.strip_prefix("submissions/")?;
        number.strip_suffix(".json")?.parse().ok()
    };
    files.keys().filter_map(number).collect()
}

/// The head of the submission `number` among `files`, the documents of a
/// branch.
fn head_of(files: &BTreeMap<String, Vec<u8>>, number: u64) -> Option<String> {
    let live = files.get(&submission_file(number));
    let body = live.or_else(|| files.get(&finished_name(number)))?;
    let body: serde_json::Value = serde_json::from_slice(body).ok()?;
    Some(body["head"].as_str()?.into())
}

fn unread(why: String) -> anyhow::Error {
    anyhow!("the store's tables could not be read: {why}")
}

/// What `events` of `branch`, which wait for the store's order, say, for a
/// person: a landing before all else, and otherwise the submissions.
fn what_waits(rows: &Tables, branch: &BranchKey, events: &[Event]) -> Result<String, String> {
    let landed = events.iter().filter_map(|event| match event {
        Event::LandingStarted(e) => Some(e.commits.iter().map(|c| c.submission_id.as_str())),
        _ => None,
    });
    let submitted = events.iter().filter_map(|event| match event {
        Event::WorkSubmitted(e) => Some(e.submission_id.as_str()),
        _ => None,
    });
    let of = |ids: BTreeSet<&str>, what: &str| -> Result<Option<String>, String> {
        let mut numbers = BTreeSet::new();
        for id in ids {
            numbers.extend(read::number_of(rows, branch, id)?);
        }
        let numbers: Vec<String> = numbers.iter().map(|n| format!("#{n}")).collect();
        Ok((!numbers.is_empty()).then(|| format!("{}'s {what}", numbers.join(", "))))
    };
    if let Some(landing) = of(landed.flatten().collect(), "landing")? {
        return Ok(landing);
    }
    if let Some(submission) = of(submitted.collect(), "submission")? {
        return Ok(submission);
    }
    let any = |is: fn(&Event) -> bool| events.iter().any(is);
    Ok(if any(|e| matches!(e, Event::LandingCompleted(_))) {
        "a landing"
    } else if any(|e| matches!(e, Event::RunClaimed(_))) {
        "a run"
    } else {
        "a decision"
    }
    .into())
}

/// `what` waits, with the cloud's words where it refuses what the store pushes.
fn with_refusal(what: String, refusal: Option<&str>) -> String {
    match refusal {
        Some(words) => format!("{what} (the cloud refuses it: {words})"),
        None => what,
    }
}

/// Why the cloud refuses the events that `store` pushes; none where it takes
/// them, or was not reached.
fn refusal_of(store: &OpenStore) -> Option<String> {
    match store.health() {
        SyncHealth::Cloud(sync) => sync.push_refusal.map(|refusal| refusal.reason),
        SyncHealth::NoBackend => None,
    }
}

/// The events of `branch` that wait for their place in the store's order; none
/// where no cloud orders them, as those of a branch that this computer alone
/// has: these have it at their commit.
fn waiting(held: &Held, branch: &BranchKey) -> Vec<Event> {
    if matches!(held.store.backend(), Backend::None) || branch.owner.is_some() {
        return Vec::new();
    }
    let Some(log) = held.store.log() else {
        return Vec::new();
    };
    let states = log.sync_state();
    let pending = states.borrow().pending.clone();
    let of_branch = pending.into_iter().filter_map(|event| {
        let event = Event::read(&event.name, event.args).ok()?;
        let (of, _) = branch::branch_of(&event, held.store.client_id())?;
        (of == *branch).then_some(event)
    });
    of_branch.collect()
}

/// Those of `found` that `client` recorded, as lines; nothing here reads a
/// signature, so none is claimed.
fn own_lines(found: Vec<read::CheckResult>, client: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    for result in found.into_iter().filter(|r| r.client == client) {
        let line: ResultLine = serde_json::from_str(&result.line)?;
        bytes.extend(to_line(&ResultLine {
            signer: None,
            ..line
        }));
    }
    Ok(bytes)
}

/// The event by which the store of the host keeps `submitter` of `branch`,
/// submitted in the clone at `clone`.
fn submitter_kept(clone: &str, branch: &str, submitter: KeptSubmitter) -> Event {
    Event::SubmitterKept(v8::SubmitterKept {
        branch: v8::Branch(branch.into()),
        head: v8::Revision(submitter.head.0),
        repository: v8::HostPath(clone.into()),
        session: v8::NameOrNone(submitter.session),
        span: v8::TraceOrNone(submitter.span),
        submission: v8::Submission(submitter.submission.try_into().unwrap_or(i64::MAX)),
        trace: v8::TraceOrNone(submitter.trace),
        worktree: v8::HostPathOrNone(submitter.path),
    })
}

/// The answer of who is connected, by the branches of one clone. A branch that
/// cannot be read is of a store that cannot be reached.
impl Connections for StoreState {
    fn connected(&self, branch: &str) -> Connected {
        State::connected(self, branch).unwrap_or(Connected::Unknown)
    }

    fn on_change(&self, tell: Arc<dyn Fn() + Send + Sync>) {
        self.stores.on_change(tell);
    }
}

impl State for StoreState {
    fn lock<'a>(&'a self, branch: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
        let of = self.lock_of(branch);
        let taken = locked(&self.stores.memory.locks.0).insert(of.clone());
        Ok(taken.then(|| self.hold(of) as Box<dyn Guard + 'a>))
    }

    fn wait_lock<'a>(&'a self, branch: &str) -> Result<Box<dyn Guard + 'a>> {
        let of = self.lock_of(branch);
        let (locks, let_go) = &*self.stores.memory.locks;
        let mut held = locked(locks);
        while !held.insert(of.clone()) {
            held = let_go.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
        drop(held);
        Ok(self.hold(of))
    }

    fn read(&self, branch: &str) -> Result<Snapshot> {
        self.documents(branch, |held, key| read::snapshot(&held.tables, key))
    }

    /// With no decision in it that still waits for the store's order.
    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        self.documents(branch, |held, key| {
            let now = || read::held(&held.tables, key, HELD_LINES);
            held.queues.settled(key, now)
        })
    }

    fn waits(&self, branch: &str) -> Result<Option<Waits>> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let of_branch = waiting(&held, &key);
        let Some(first) = of_branch.first() else {
            return Ok(None);
        };
        Ok(Some(Waits {
            since: branch::written_at(first).unwrap_or_default().into(),
            what: with_refusal(
                what_waits(&held.tables, &key, &of_branch).map_err(unread)?,
                refusal_of(&held.store).as_deref(),
            ),
        }))
    }

    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        let whole = format!("{FINISHED}/{name}");
        let mut read = self.documents(branch, |held, key| {
            let found = read::document(&held.tables, key, &whole)?;
            Ok(Snapshot {
                version: 0,
                files: found.map(|body| (name.into(), body)).into_iter().collect(),
            })
        })?;
        Ok(read.files.remove(name))
    }

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        let prefix = format!("{FINISHED}/");
        let read = self.documents(branch, |held, key| {
            let files = read::finished(&held.tables, key)?;
            let files = files.into_iter();
            Ok(Snapshot {
                version: 0,
                files: files
                    .filter_map(|(name, body)| Some((name.strip_prefix(&prefix)?.into(), body)))
                    .collect(),
            })
        })?;
        Ok(read.files)
    }

    fn branches(&self) -> Result<Vec<String>> {
        let held = self.held()?;
        let own = held.store.client_id();
        let all = read::branches(&held.tables, &held.repository).map_err(unread)?;
        let names: BTreeSet<String> = all
            .into_iter()
            .filter(|key| key.owner.as_deref().is_none_or(|owner| owner == own))
            .map(|key| key.branch)
            .collect();
        Ok(names.into_iter().collect())
    }

    fn client(&self) -> String {
        let held = self.held();
        held.map_or_else(|_| String::new(), |held| held.store.client_id().into())
    }

    fn open_in(&self, branch: &str, client: &str) -> Result<Option<Vec<u64>>> {
        let (_, repository) = self.stores.drive_of(&self.repository)?;
        for drive in crate::deliveries::kept(&self.stores)? {
            let store = self.stores.open(&Drive::named(&drive))?;
            if store.client_id() != client {
                continue;
            }
            let tables = store
                .tables()
                .ok_or_else(|| anyhow!("the store of the drive {drive} is shut"))?;
            // A store may hold the repository by its drive's name for it, or
            // by the one that the clone gives it.
            let mut open = BTreeSet::new();
            for name in [&repository, &self.repository] {
                let key = BranchKey::with_remote(name, branch);
                open.extend(numbers(&read::live_files(&tables, &key).map_err(unread)?));
            }
            return Ok(Some(open.into_iter().collect()));
        }
        Ok(None)
    }

    fn commit(&self, branch: &str, commit: StoreCommit) -> Result<Written> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        if read::version(&held.tables, &key).map_err(unread)? != commit.read_at {
            return Ok(Written::Refused);
        }
        // Each submitter first: one kept for a submission that never stands
        // counts for none, since it names the head.
        let clone = self.clone_name();
        let kept = |submitters: Vec<KeptSubmitter>| {
            let events = submitters.into_iter();
            let events = events.map(|kept| submitter_kept(&clone, branch, kept));
            self.stores.host_store().commit(events.collect())
        };
        kept(commit.submitters.clone())?;
        self.keep(&commit.files)?;
        let outputs = !commit.files.outputs.is_empty();
        let mut events = commit.events;
        for event in &mut events {
            branch::place(event, &key);
        }
        let submitted: Vec<(String, String)> = events
            .iter()
            .filter_map(|event| match event {
                Event::WorkSubmitted(e) => Some((e.submission_id.clone(), e.head_revision.clone())),
                _ => None,
            })
            .collect();
        let request = Commit {
            read_at: Some(commit.read_at),
            events,
            brought: commit.files,
            push_out: commit.push_out,
        };
        if !self.queue(&held, &key, request)? {
            return Ok(Written::Refused);
        }
        // The store's order gives the numbers, so another branch's work can have
        // taken the one that this work was to get.
        let mut others = Vec::new();
        for (id, head) in submitted {
            let number = read::number_of(&held.tables, &key, &id).map_err(unread)?;
            let number = number.and_then(|number| u64::try_from(number).ok());
            let by = commit.submitters.iter().find(|by| by.head.0 == head);
            if let Some((submission, by)) = number.zip(by) {
                if by.submission != submission {
                    others.push(KeptSubmitter {
                        submission,
                        ..by.clone()
                    });
                }
            }
        }
        kept(others)?;
        if outputs {
            if let Err(e) = self.drop_old_outputs(&held, &key) {
                self.stores.say(&format!(
                    "{} {branch}: old output is not dropped: {e:#}",
                    held.repository
                ));
            }
        }
        let version = read::version(&held.tables, &key).map_err(unread)?;
        Ok(Written::Written(version))
    }

    fn work(&self, branch: &str, act: &OpenAct, hand: &dyn Hand) -> Result<()> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        held.queues.work(&key, act, hand)
    }

    /// A fact goes through its branch's queue, and rests on nothing. The
    /// signatures of a run stand with its end, or neither does.
    fn note(&self, facts: Vec<Event>, files: Brought) -> Result<()> {
        let held = self.held()?;
        self.keep(&files)?;
        let mut events = Vec::new();
        let mut facts = facts.into_iter().peekable();
        while let Some(mut fact) = facts.next() {
            let (of, _) = branch::branch_of(&fact, held.store.client_id())
                .context("a fact of no branch is not for a branch's store")?;
            let key = self.key(&held, &of.branch)?;
            branch::place(&mut fact, &key);
            let signature = matches!(fact, Event::RunResultSigned(_));
            events.push(fact);
            if signature && facts.peek().is_some() {
                continue;
            }
            let commit = Commit {
                read_at: None,
                events: std::mem::take(&mut events),
                brought: Brought::default(),
                push_out: false,
            };
            if !self.queue(&held, &key, commit)? {
                bail!("{key}: a fact that rests on nothing was passed over");
            }
        }
        Ok(())
    }

    fn own(&self, branch: &str) -> Result<Own> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        // What this computer alone has stands at its commit.
        let waiting = match key.owner {
            Some(_) => Vec::new(),
            None => waiting(&held, &key),
        };
        Ok(Own {
            waiting,
            ..held.queues.own(&key)
        })
    }

    fn change_own(&self, branch: &str, change: &mut dyn FnMut(&mut Own)) -> Result<()> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        if held.queues.change_own(&key, change) {
            self.stores.block_on(held.queues.settle(&key))?;
        }
        Ok(())
    }

    fn number_of(&self, branch: &str, id: &str) -> Result<Option<u64>> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let number = read::number_of(&held.tables, &key, id).map_err(unread)?;
        Ok(number.map(u64::try_from).transpose()?)
    }

    fn next_number(&self, branch: &str) -> Result<NextNumber> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let last = read::last_number(&held.tables, &key).map_err(unread)?;
        let starts = last.is_none();
        let last = match last {
            Some(last) => last,
            None => self.git.highest_landing(branch)?.unwrap_or(0),
        };
        Ok(NextNumber {
            number: u64::try_from(last)? + 1,
            starts,
        })
    }

    /// Of a branch that counts signed results, those that a signature bears
    /// out, whoever recorded them. Of any other, those that this store itself
    /// recorded, which nobody else wrote.
    fn results_for(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        let held = self.held()?;
        let found = read::results(&held.tables, &held.repository, ask).map_err(unread)?;
        let mut bytes = Vec::new();
        if self.git.counts_signed(branch)? {
            let runs = read::signed(&held.tables, &found).map_err(unread)?;
            for line in self.git.verified(branch, &runs)? {
                bytes.extend(to_line(&line));
            }
        } else {
            bytes = own_lines(found, held.store.client_id())?;
        }
        Ok(ask.answer(&bytes))
    }

    fn own_results(&self, _branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        let held = self.held()?;
        let found = read::results(&held.tables, &held.repository, ask).map_err(unread)?;
        Ok(ask.answer(&own_lines(found, held.store.client_id())?))
    }

    fn own_key(&self) -> Result<Option<String>> {
        Ok(self.git.key_fingerprint())
    }

    fn lists(&self, branch: &str, at: &Rev, who: &Signs) -> Result<bool> {
        self.git.lists(branch, at, who)
    }

    fn has_another_clone(&self) -> Result<bool> {
        let clones = locked(&self.stores.memory.clones);
        let of = clones.get(&self.repository.to_ascii_lowercase());
        let mut others = of.into_iter().flatten().filter(|at| **at != self.clone);
        Ok(others.any(|at| at.exists()))
    }

    fn signed(&self, branch: &str, lines: &[u8]) -> Result<Signed> {
        if !self.git.counts_signed(branch)? {
            return Ok(Signed {
                counted: lines.to_vec(),
                runs: Vec::new(),
            });
        }
        let runs = self.git.sign(branch, lines)?;
        let counted = self.git.verified(branch, &runs)?;
        debug_assert!(counted.len() <= parse_lines::<ResultLine>(lines)?.len());
        Ok(Signed {
            counted: counted.iter().flat_map(to_line).collect(),
            runs,
        })
    }

    fn outputs(&self) -> String {
        self.stores.files().folder()
    }

    fn connected(&self, branch: &str) -> Result<Connected> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let Some(live) = held.live.as_ref().filter(|_| key.owner.is_none()) else {
            return Ok(Connected::Alone);
        };
        let lead = read::doc(&held.tables, &key).map_err(unread)?.lead;
        let another = lead.is_some_and(|lead| lead != self.host);
        if !another {
            self.stores.block_on(live.greet());
        }
        let mut now = live.connected(&self.host, another);
        if let Connected::Here(here) = &mut now {
            // Each count is told by the name that this clone has the
            // repository under, that of the one entry for all of them too.
            for there in here.hosts.values_mut() {
                if let Some(barred) = live::barred_from(there, &held.repository) {
                    there.barred.insert(self.repository.clone(), barred);
                }
            }
        }
        Ok(now)
    }

    fn connected_anew(&self, branch: &str) -> Result<Connected> {
        let held = self.held()?;
        let live = held.live.as_ref();
        let live = live.filter(|_| !matches!(self.git.remote(branch), Ok(None)));
        let anew = live.is_none_or(|live| self.stores.block_on(live.ask()));
        Ok(match State::connected(self, branch)? {
            Connected::Here(_) if !anew => Connected::Unknown,
            now => now,
        })
    }

    fn makes(&self, branch: &str, at: &Rev) -> Result<()> {
        let remote = self.git.remote_at(branch, at)?.is_some();
        let here = (self.clone_name(), branch.to_string());
        locked(&self.stores.memory.made).insert(here, remote);
        Ok(())
    }

    fn waits_for_a_lead(&self, branch: &str, waits: bool) -> Result<()> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        if let Some(live) = &held.live {
            if held.queues.waits_for_a_lead(&key, waits) {
                live.wake();
            }
        }
        Ok(())
    }

    fn remote_said(&self, branch: &str, said: RemoteSaid) -> Result<()> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        if key.owner.is_none() {
            held.queues.remote_said(&key, &self.clone, said);
            held.live.iter().for_each(|live| live.wake());
        }
        Ok(())
    }

    fn remote_waits(&self, branch: &str, lease: Duration) -> Result<RemoteWaits> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        Ok(held.queues.remote_waits(&key, &self.clone, lease))
    }

    fn shows(&self, alive: Alive) -> Result<()> {
        let held = self.held()?;
        if let Some(live) = &held.live {
            live.shows(&held.repository, alive.clone());
        }
        let of = (self.repository.clone(), self.host.clone());
        let mut shown = locked(&self.stores.memory.shown);
        let count = shown.get(&of).map_or(0, |(count, _)| count + 1);
        shown.insert(of, (count, alive));
        Ok(())
    }

    /// This computer's own, and of each other host that is connected what it
    /// says of itself, which the time that the cloud last saw it tells apart.
    fn beats(&self) -> Result<BTreeMap<String, (String, Alive)>> {
        let others = self.others(&self.held()?);
        let shown = locked(&self.stores.memory.shown);
        let of_repository = shown.iter().filter(|((of, _), _)| *of == self.repository);
        let beats = of_repository.map(|((_, host), (count, alive))| {
            let marker = count.to_string();
            (host.clone(), (marker, alive.clone()))
        });
        let others = others.iter().map(|(name, there)| {
            let beat = (there.last_seen_at.clone(), live::alive(name, there));
            (name.clone(), beat)
        });
        Ok(others.chain(beats).collect())
    }

    /// Of another host of a store that a cloud orders, the connection says how
    /// long it is missed: none where it is there or nobody knows, and else no
    /// beat, since then.
    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        let live = self.held()?.live.filter(|_| host != self.host);
        if let Some(live) = live {
            let since = match live.connected(&self.host, true).of(host) {
                Presence::NotConnected { unseen } => Some(self.stores.ago(unseen)),
                _ => None,
            };
            return Ok(since.map(|since| (String::new(), since)));
        }
        let of = (self.repository.clone(), host.to_string());
        Ok(locked(&self.stores.memory.beats).get(&of).cloned())
    }

    fn observe_beat(&self, host: &str, marker: &str, at: &str) -> Result<()> {
        if host != self.host && self.held()?.live.is_some() {
            return Ok(());
        }
        let of = (self.repository.clone(), host.to_string());
        locked(&self.stores.memory.beats).insert(of, (marker.into(), at.into()));
        Ok(())
    }

    fn observed(&self, branch: &str) -> Result<Option<(u64, String)>> {
        Ok(self.kept(branch, |kept| kept.observed.clone()))
    }

    fn observe(&self, branch: &str, version: u64, at: &str) -> Result<()> {
        self.kept(branch, |kept| kept.observed = Some((version, at.into())));
        Ok(())
    }

    fn held_pushed(&self, branch: &str) -> Result<Option<String>> {
        Ok(self.kept(branch, |kept| kept.held_pushed.clone()))
    }

    fn note_held_pushed(&self, branch: &str, at: &str) -> Result<()> {
        self.kept(branch, |kept| kept.held_pushed = Some(at.into()));
        Ok(())
    }

    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>> {
        Ok(self.kept(branch, |kept| kept.pool_waits.clone()))
    }

    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()> {
        self.kept(branch, |kept| kept.pool_waits.clone_from(waits));
        Ok(())
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        self.git.stale(branch)
    }

    fn refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.kept(branch, |kept| kept.refusal.clone()))
    }

    fn keep_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        self.kept(branch, |kept| kept.refusal = doc.map(<[u8]>::to_vec));
        Ok(())
    }

    fn intake_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.kept(branch, |kept| kept.intake_refusal.clone()))
    }

    fn keep_intake_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        self.kept(branch, |kept| kept.intake_refusal = doc.map(<[u8]>::to_vec));
        Ok(())
    }

    fn pool_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.kept(branch, |kept| kept.pool_refusal.clone()))
    }

    fn keep_pool_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        self.kept(branch, |kept| kept.pool_refusal = doc.map(<[u8]>::to_vec));
        Ok(())
    }

    fn keep_wait_behind(
        &self,
        branch: &str,
        submission: u64,
        behind: u64,
        why: BesideWhy,
    ) -> Result<()> {
        self.kept(branch, |kept| {
            kept.waits_behind.insert(submission, (behind, why))
        });
        Ok(())
    }

    fn publish_head(&self, branch: &str, head: &Rev) -> Result<bool> {
        match self.git.remote(branch)? {
            Some(_) => self.git.publish_head(branch, head),
            None => Ok(false),
        }
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.unpublish_head(branch, head),
            None => Ok(()),
        }
    }

    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<bool> {
        match self.git.remote(branch)? {
            Some(_) => self.git.publish_candidate(branch, id, rev),
            None => Ok(false),
        }
    }

    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.unpublish_candidate(branch, id),
            None => Ok(()),
        }
    }

    fn fetch_work(&self, branch: &str) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.fetch_work(branch),
            None => Ok(()),
        }
    }

    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.fetch_candidate(branch, id),
            None => Ok(()),
        }
    }

    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        Ok(self.kept(branch, |kept| kept.progress.clone()))
    }

    fn put_progress(
        &self,
        branch: &str,
        candidate: &str,
        tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        self.kept(branch, |kept| match tasks {
            Some(tasks) => kept.progress.insert(candidate.into(), tasks.to_vec()),
            None => kept.progress.remove(candidate),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
