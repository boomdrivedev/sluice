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
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::host_facts::HostFacts;
use sluice_core::machine::log::results;
use sluice_core::machine::{new_id, with_kept, BranchKey, Commit};
use sluice_core::records::{parse_lines, submission_file, to_line, ResultLine, Submission};
use sluice_core::told::Words;
use sluice_events::host::v1::SubmitterRecorded;
use sluice_events::host::Event as HostEvent;
use sluice_events::Event;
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
use crate::host_events;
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

    /// The results of each of `runs`, in their order: those that verify with
    /// a key that the policy of `branch` lists for their signer, and with no
    /// other (`a-run-counts-only-through-a-signer-the-gate-trusts`); none for
    /// a run that does not verify.
    fn verified(&self, branch: &str, runs: &[SignedRun]) -> Result<Vec<Vec<ResultLine>>>;

    /// The SHA-256 fingerprint of the key that this computer signs with, as
    /// `SHA256:` and its base64; none where it signs nothing or its key does
    /// not read.
    fn key_fingerprint(&self) -> Option<String>;

    /// [`State::own_public`].
    fn key_public(&self) -> Option<String>;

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
    /// Why the store of the host took no event, or was not read, while it is
    /// so.
    facts_refused: Mutex<Option<String>>,
    facts_waiting: Mutex<Waiting>,
    /// The clones that this process knows of each repository, by its name
    /// here in lower case.
    clones: Mutex<BTreeMap<String, BTreeSet<PathBuf>>>,
    /// What this process asked of already ([`Stores::first`]).
    pub(crate) asked: Mutex<BTreeSet<String>>,
}

impl Memory {
    pub(crate) fn knows_clone(&self, repository: &str, clone: &Path) {
        let mut clones = locked(&self.clones);
        let of = clones.entry(repository.to_ascii_lowercase()).or_default();
        of.insert(clone.to_path_buf());
    }

    pub(crate) fn is_known_clone(&self, clone: &Path) -> bool {
        let clones = locked(&self.clones);
        clones.values().any(|of| of.contains(clone))
    }

    /// The clones here of each of `repositories`, named in lower case.
    pub(crate) fn clones_of(&self, repositories: &[String]) -> BTreeSet<PathBuf> {
        let clones = locked(&self.clones);
        let of = repositories.iter().filter_map(|name| clones.get(name));
        of.flatten().cloned().collect()
    }

    /// Each repository that has a clone here which is not `gone`.
    pub(crate) fn repositories_here(&self, gone: impl Fn(&Path) -> bool) -> Vec<String> {
        let clones = locked(&self.clones);
        let there = clones
            .iter()
            .filter(|(_, of)| of.iter().any(|clone| !gone(clone)));
        there.map(|(repository, _)| repository.clone()).collect()
    }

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

/// What the store of the host has not taken yet.
#[derive(Default)]
struct Waiting {
    /// In their order. Every read has them over what the store holds, and the
    /// next write writes them too.
    events: Vec<HostEvent>,
    /// Until when the store is not opened again, and why it did not open.
    opens: Option<(Instant, String)>,
    /// Until when it is not written again, and why it took nothing.
    takes: Option<(Instant, String)>,
}

/// `why` a call of the store of the host failed, which began at `from`, and
/// how long it is left alone: twenty times what the call took. One that waits
/// for a lock takes seconds, and every branch would wait for it at each read.
fn rests(from: Instant, why: String) -> Option<(Instant, String)> {
    Some((Instant::now() + from.elapsed() * 20, why))
}

/// Why the store of the host is left alone, where it is.
fn at_rest(rest: &Option<(Instant, String)>) -> Option<String> {
    let rest = rest.as_ref().filter(|(until, _)| Instant::now() < *until);
    rest.map(|(_, why)| why.clone())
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
    /// How many tries met each problem that is open on this computer alone.
    tries: BTreeMap<String, u64>,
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
        stores.knows_clone(repository, clone);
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

    /// The highest number that this repository gave a submission before its
    /// count in the store started, so none names two: an outcome that has the
    /// key of an older one would be told to nobody.
    fn numbered_before(&self, held: &Held) -> Result<i64> {
        let names = [held.repository.as_str(), self.repository.as_str()];
        let mut recorded = read::highest_recorded(&held.tables, names).map_err(unread)?;
        let (drive, _) = self.stores.drive_of(&self.repository)?;
        // An older sluice kept what was submitted with no drive in `local`.
        let local = Drive::local();
        if drive != local && self.stores.folder(&local).is_dir() {
            let store = self.stores.open(&local)?;
            let tables = store
                .tables()
                .ok_or_else(|| anyhow!("the store {} is shut", local.store()))?;
            recorded = recorded.max(read::highest_recorded(&tables, names).map_err(unread)?);
        }
        let mut told = 0;
        for drive in [drive, local] {
            for name in names {
                told = told.max(crate::deliveries::highest_number(
                    &self.stores,
                    &drive,
                    name,
                )?);
            }
        }
        Ok(recorded.max(i64::try_from(told)?))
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

    /// Who made each submission among `files`, documents of a branch, from
    /// this computer, by its number: in whichever clone.
    fn submitters(&self, files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<u64, SubmitterRecorded> {
        let submissions = files.values();
        let submissions =
            submissions.filter_map(|file| serde_json::from_slice::<Submission>(file).ok());
        let named: Vec<(u64, String, String)> = submissions
            .filter_map(|s| Some((s.id, s.uid?, s.head.0)))
            .collect();
        let read = |rows: &Tables| {
            let mut all = BTreeMap::new();
            for (number, id, head) in &named {
                let by = host_events::submitter(rows, id, head).map_err(unread)?;
                all.extend(by.map(|by| (*number, by)));
            }
            Ok(all)
        };
        self.of_host(read, |all, waiting| {
            for event in waiting {
                let HostEvent::SubmitterRecorded(by) = event else {
                    continue;
                };
                let of = |(_, id, head): &&(u64, String, String)| {
                    *id == by.submission_id && *head == by.head_revision
                };
                all.extend(named.iter().find(of).map(|(n, ..)| (*n, by.clone())));
            }
        })
    }

    /// What this computer alone keeps of the branch `key`: the submitters that
    /// it wrote for each clone of the repository, or of a branch that it alone
    /// has for this clone, and what its memory holds.
    fn kept_here(
        &self,
        held: &Held,
        key: &BranchKey,
        submitters: BTreeMap<u64, SubmitterRecorded>,
    ) -> KeptHere {
        let clones = match key.owner {
            Some(_) => BTreeSet::from([self.clone_name()]),
            None => held.queues.folders(&held.repository),
        };
        let own = submitters.into_iter();
        let own = own.filter(|(_, by)| clones.contains(&by.repository_path));
        let kept = own.map(|(submission, by)| {
            let kept = KeptSubmitter {
                submission,
                head: Rev::new(by.head_revision),
                // A worktree's work always has its folder.
                by_name: by.worktree_path.is_none() && by.session.is_none(),
                session: by.session,
                path: by.worktree_path,
                trace: by.trace_id,
                span: by.span_id,
            };
            (submission, kept)
        });
        KeptHere {
            submitters: kept.collect(),
            waits_behind: self.kept_of(self.of(key.clone()), |kept| kept.waits_behind.clone()),
        }
    }

    /// Refuses `branch`, which has no remote, where a submission in its
    /// queue was made in another clone that is still here: the two clones
    /// have one name, so their branches would share one queue though they
    /// share no commit. While this computer has another clone, one that
    /// nobody is known to have made may be that clone's, so it refuses too:
    /// only a take has no submitter.
    fn of_this_clone(
        &self,
        branch: &str,
        files: &BTreeMap<String, Vec<u8>>,
        submitters: &BTreeMap<u64, SubmitterRecorded>,
    ) -> Result<()> {
        let clone = self.clone_name();
        for (id, by) in submitters {
            let other = by.repository_path != clone && is_there(Path::new(&by.repository_path));
            if other && files.contains_key(&submission_file(*id)) {
                bail!(
                    "{branch} has no remote, and its queue is that of the clone at {}, which has \
                     the same name",
                    by.repository_path
                );
            }
        }
        let made = files.iter().filter(|(path, _)| path.starts_with(LIVE));
        let made = made.filter_map(|(_, file)| serde_json::from_slice::<Submission>(file).ok());
        let mut unknown = made.filter(|s| s.takes.is_none() && !submitters.contains_key(&s.id));
        let Some(first) = unknown.next().map(|s| s.id) else {
            return Ok(());
        };
        if !self.has_another_clone()? {
            return Ok(());
        }
        let why = match self.facts_refused() {
            Some(why) => format!("this computer's own store could not be read: {why}"),
            None => "this computer's own store does not say it".into(),
        };
        bail!(
            "{branch} has no remote, and this computer has another clone of the same name, so its \
             queue may be that clone's. Which of them made #{first} is not known: {why}. While \
             only one of the clones is in its folder, that one goes on"
        )
    }

    /// `snapshot` of `branch` with what is so of it on this computer alone.
    fn with_facts(&self, branch: &str, mut snapshot: Snapshot) -> Snapshot {
        self.host_facts(branch).lay_in(&mut snapshot.files);
        snapshot
    }

    fn host_facts(&self, branch: &str) -> HostFacts {
        let clone = self.clone_name();
        let read = |rows: &Tables| host_events::facts(rows, &clone, branch).map_err(unread);
        let facts = self.of_host(read, |facts, waiting| {
            for event in waiting {
                if host_events::place_of(event) == (&clone, branch) {
                    facts.get_or_insert_default().read(event);
                }
            }
        });
        let tries = self.kept(branch, |kept| kept.tries.clone());
        facts.unwrap_or_default().of(&self.host, &tries)
    }

    /// What `read` gets of the store of the host, with the events that it has
    /// not taken yet laid over it by `lay`. A store that can not be read holds
    /// nothing: what one computer alone can use stops no branch.
    fn of_host<T: Default>(
        &self,
        read: impl FnOnce(&Tables) -> Result<T>,
        lay: impl FnOnce(&mut T, &[HostEvent]),
    ) -> T {
        // Held through the read, so that no event is read twice or not at all.
        let mut waiting = locked(&self.stores.memory.facts_waiting);
        let opened = self.opens_host(&mut waiting);
        let read = opened.and_then(|()| {
            let read = self.stores.host_tables(read);
            read.map_err(|e| format!("{e:#}"))
        });
        let why = read.as_ref().err().cloned();
        if why.is_some() || waiting.events.is_empty() {
            self.note_refused(why);
        }
        let mut found = read.unwrap_or_default();
        lay(&mut found, &waiting.events);
        found
    }

    /// Opens the store of the host where it is not open, or says why not.
    fn opens_host(&self, waiting: &mut Waiting) -> Result<(), String> {
        if let Some(why) = at_rest(&waiting.opens) {
            return Err(why);
        }
        let from = Instant::now();
        let opened = self.stores.open_host().map_err(|e| format!("{e:#}"));
        waiting.opens = opened.clone().err().and_then(|why| rests(from, why));
        opened
    }

    /// Writes `events` to the store of the host, after those that it has not
    /// taken yet. What it does not take now waits in memory for the next
    /// write.
    fn tell_host(&self, events: Vec<HostEvent>) {
        let mut waiting = locked(&self.stores.memory.facts_waiting);
        waiting.events.extend(events);
        if waiting.events.is_empty() {
            return;
        }
        let ready = self.opens_host(&mut waiting);
        let ready = ready.and_then(|()| at_rest(&waiting.takes).map_or(Ok(()), Err));
        let taken = ready.and_then(|()| {
            let from = Instant::now();
            let taken = self.stores.host_store().take(&waiting.events);
            let taken = taken.map_err(|e| format!("{e:#}"));
            waiting.takes = taken.as_ref().err().and_then(|e| rests(from, e.clone()));
            taken
        });
        let why = match taken {
            Ok((left, why)) => {
                waiting.events = left;
                why
            }
            Err(why) => Some(why),
        };
        self.note_refused(why);
    }

    /// Keeps `why` the store of the host is of no use now, none where it is,
    /// and says it once.
    fn note_refused(&self, why: Option<String>) {
        if let Some(why) = &why {
            let line = format!(
                "what is so of this computer alone is kept in memory, and goes when sluice host \
                 stops, until its own store takes it: {why}"
            );
            if self.stores.first(&line) {
                self.stores.say(&line);
            }
        }
        *locked(&self.stores.memory.facts_refused) = why;
    }

    /// The branches of this clone that `read` gets of the store of the host,
    /// each of which `is` so, with the events that it has not taken yet.
    fn host_branches(
        &self,
        read: impl FnOnce(&Tables, &str) -> Result<Vec<String>, String>,
        is: impl Fn(&HostFacts) -> bool,
    ) -> BTreeSet<String> {
        let clone = self.clone_name();
        let mut told = BTreeSet::new();
        let read = |rows: &Tables| read(rows, &clone).map_err(unread);
        let found = self.of_host(read, |_, waiting| {
            let places = waiting.iter().map(host_events::place_of);
            let here = places.filter(|(of, _)| *of == clone);
            told.extend(here.map(|(_, branch)| branch.to_string()));
        });
        let mut found: BTreeSet<String> = found.into_iter().collect();
        for branch in told {
            match is(&self.host_facts(&branch)) {
                true => found.insert(branch),
                false => found.remove(&branch),
            };
        }
        found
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
        let submitters = self.submitters(&snapshot.files);
        if key.owner.is_some() {
            self.of_this_clone(branch, &snapshot.files, &submitters)?;
        }
        let kept = self.kept_here(&held, &key, submitters);
        with_kept(&mut snapshot.files, &self.host, &kept);
        Ok(snapshot)
    }
}

/// Whether the clone at `folder` is there: one that can not be read is.
fn is_there(folder: &Path) -> bool {
    folder.try_exists().unwrap_or(true)
}

/// The path of each live submission's document begins so.
const LIVE: &str = "submissions/";

/// The number of each submission among `files`, the live documents of a
/// branch.
fn numbers(files: &BTreeMap<String, Vec<u8>>) -> BTreeSet<u64> {
    let number = |path: &String| {
        let number = path.strip_prefix(LIVE)?;
        number.strip_suffix(".json")?.parse().ok()
    };
    files.keys().filter_map(number).collect()
}

fn unread(why: String) -> anyhow::Error {
    anyhow!("the store's tables could not be read: {why}")
}

/// What `events` of `branch`, which wait for the store's order, say, for a
/// person: a landing before all else, and otherwise the submissions. The end
/// of a landing names no submission, so they are read of its start, which it
/// names as its cause.
fn what_waits(rows: &Tables, branch: &BranchKey, events: &[Event]) -> Result<String, String> {
    let mut started = Vec::new();
    for event in events {
        if let Event::LandingCompleted(e) = event {
            if let Some(cause) = &e.cause {
                started.extend(read::answered(rows, branch, cause)?);
            }
        }
    }
    let landed = events.iter().chain(&started);
    let landed = landed.filter_map(|event| match event {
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
    .or_else(|| facts_refusal_of(store).map(|(_, words)| words))
}

/// Since when the cloud refuses what this computer says of itself to `store`,
/// and why; none where it does not.
fn facts_refusal_of(store: &OpenStore) -> Option<(String, String)> {
    let SyncHealth::Cloud(sync) = store.health() else {
        return None;
    };
    let refusal = sync.facts_refusal?;
    let since = chrono::DateTime::from_timestamp(refusal.since.unix_timestamp(), 0)?;
    let since = since.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let words = Words::of(&refusal.words).to_string();
    Some((since, crate::live::with_way_out(&words)))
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
        let read = self.documents(branch, |held, key| read::snapshot(&held.tables, key))?;
        Ok(self.with_facts(branch, read))
    }

    /// With no decision in it that still waits for the store's order.
    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        let read = self.documents(branch, |held, key| {
            let now = || read::held(&held.tables, key, HELD_LINES);
            held.queues.settled(key, now)
        })?;
        Ok(self.with_facts(branch, read))
    }

    fn waits(&self, branch: &str) -> Result<Option<Waits>> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let of_branch = waiting(&held, &key);
        let Some(first) = of_branch.first() else {
            // The cloud takes no connect of this computer, so all waits.
            return Ok(facts_refusal_of(&held.store).map(|(since, words)| Waits {
                since,
                what: with_refusal("this computer's connection".into(), Some(&words)),
            }));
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
        // A branch that this computer refused a write of is shown with it.
        let refused = self.host_branches(host_events::with_writes, |f| !f.writes.is_empty());
        let names: BTreeSet<String> = names.into_iter().chain(refused).collect();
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
        // counts for none, since it names the submission and its head.
        let clone = self.clone_name();
        let submitted = commit.events.iter().filter_map(|event| match event {
            Event::WorkSubmitted(e) => Some(e),
            _ => None,
        });
        let recorded = submitted.filter_map(|e| {
            let by = commit.submitters.iter();
            let by = by.clone().find(|by| by.head.0 == e.head_revision)?;
            Some(HostEvent::SubmitterRecorded(SubmitterRecorded {
                at: e.at.clone(),
                branch: branch.into(),
                event_id: new_id(&self.host, branch),
                head_revision: e.head_revision.clone(),
                repository_path: clone.clone(),
                session: by.session.clone(),
                span_id: by.span.clone(),
                submission_id: e.submission_id.clone(),
                trace_id: by.trace.clone(),
                worktree_path: by.path.clone(),
            }))
        });
        self.tell_host(recorded.collect());
        self.keep(&commit.files)?;
        let outputs = !commit.files.outputs.is_empty();
        let mut events = commit.events;
        for event in &mut events {
            branch::place(event, &key);
        }
        let request = Commit {
            read_at: Some(commit.read_at),
            events,
            brought: commit.files,
            push_out: commit.push_out,
        };
        if !self.queue(&held, &key, request)? {
            return Ok(Written::Refused);
        }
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
        Ok(Own {
            waiting: waiting(&held, &key),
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
            // The remote is asked right before the count starts, so two
            // computers that start it at once read the same landings. Where it
            // does not answer, nothing is written.
            None => {
                self.fetch_work(branch)?;
                let landed = self.git.highest_landing(branch)?.unwrap_or(0);
                landed.max(self.numbered_before(&held)?)
            }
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
        if !self.git.counts_signed(branch)? {
            let bytes = own_lines(found, held.store.client_id())?;
            return Ok(ask.answer(&bytes));
        }
        // What only the end of its run says of each signed result.
        let mut taken = Vec::new();
        let mut ended: BTreeMap<String, Vec<ResultLine>> = BTreeMap::new();
        for result in found {
            let line: ResultLine = serde_json::from_str(&result.line)?;
            if ask.takes(line.again) {
                ended.entry(result.run.clone()).or_default().push(line);
                taken.push(result);
            }
        }
        let signed = read::signed(&held.tables, &taken).map_err(unread)?;
        let (of, runs): (Vec<String>, Vec<SignedRun>) = signed.into_iter().unzip();
        let mut bytes = Vec::new();
        for (id, lines) in of.iter().zip(self.git.verified(branch, &runs)?) {
            let ended = ended.get(id).map(Vec::as_slice).unwrap_or_default();
            for line in results::of_signed(lines, ended) {
                bytes.extend(to_line(&line));
            }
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

    fn own_public(&self) -> Result<Option<String>> {
        Ok(self.git.key_public())
    }

    fn lists(&self, branch: &str, at: &Rev, who: &Signs) -> Result<bool> {
        self.git.lists(branch, at, who)
    }

    fn has_another_clone(&self) -> Result<bool> {
        Ok(!self.other_clones()?.is_empty())
    }

    fn other_clones(&self) -> Result<Vec<PathBuf>> {
        let clones = locked(&self.stores.memory.clones);
        let of = clones.get(&self.repository.to_ascii_lowercase());
        let others = of.into_iter().flatten().filter(|at| **at != self.clone);
        // One folder can be named by two paths. One that can not be read is
        // still there.
        let own = self.clone.canonicalize().ok();
        let another = |at: &Path| at.canonicalize().map_or(true, |at| Some(at) != own);
        let others = others.filter(|at| is_there(at) && another(at));
        Ok(others.cloned().collect())
    }

    fn signed(&self, branch: &str, lines: &[u8]) -> Result<Signed> {
        if !self.git.counts_signed(branch)? {
            return Ok(Signed {
                counted: lines.to_vec(),
                runs: Vec::new(),
            });
        }
        let signed = self.counted(branch, self.git.sign(branch, lines)?)?;
        debug_assert!(
            parse_lines::<ResultLine>(&signed.counted)?.len()
                <= parse_lines::<ResultLine>(lines)?.len()
        );
        Ok(signed)
    }

    fn counted(&self, branch: &str, runs: Vec<sluice_seams::SignedRun>) -> Result<Signed> {
        let counted = self.git.verified(branch, &runs)?.concat();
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

    fn facts(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        Ok(Some(self.host_facts(branch).to_bytes()))
    }

    fn keep_facts(
        &self,
        branch: &str,
        mut events: Vec<HostEvent>,
        tries: BTreeMap<String, u64>,
    ) -> Result<()> {
        let clone = self.clone_name();
        for event in &mut events {
            match event {
                HostEvent::CheckoutReleaseFailed(e) => e.repository_path.clone_from(&clone),
                HostEvent::CheckoutReleased(e) => e.repository_path.clone_from(&clone),
                HostEvent::HostProblemFixed(e) => e.repository_path.clone_from(&clone),
                HostEvent::HostProblemFound(e) => e.repository_path.clone_from(&clone),
                HostEvent::RefWriteRefused(e) => e.repository_path.clone_from(&clone),
                HostEvent::SubmitterRecorded(e) => e.repository_path.clone_from(&clone),
            }
        }
        self.tell_host(events);
        self.kept(branch, |kept| kept.tries = tries);
        Ok(())
    }

    fn with_problems(&self) -> Result<Vec<String>> {
        let open = self.host_branches(host_events::with_problems, |f| !f.problems.is_empty());
        Ok(open.into_iter().collect())
    }

    fn facts_refused(&self) -> Option<String> {
        locked(&self.stores.memory.facts_refused).clone()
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
