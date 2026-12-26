//! The branches of one clone in the store of their repository's drive: what
//! the core reads of a branch, and the commit of what it decided, over the
//! events alone
//! (`a-branchs-records-are-events-in-sluices-store@863b834af166`,
//! `a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository@242be8dbd01a`).
//!
//! A decision on a branch with a remote stands once the store's order has
//! it, and one on a branch with no remote at its commit
//! ([`super::decided::stands`]). Only `sluice host` opens the store, so the
//! lock of a branch is one of its process, and what this computer alone
//! needs of a branch while the process runs is in its memory
//! ([`Memory`]). Git is behind [`Git`], which the sluice crate gives.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::machine::things::{advanced, Thing};
use sluice_core::machine::{alive, with_kept, Commit};
use sluice_core::records::{parse_lines, submission_file, to_line, ResultLine};
use sluice_events::{v8, Event};
use sluice_seams::{
    log_kind, Alive, BesideWhy, Brought, Guard, Hand, KeptHere, KeptSubmitter, OpenAct,
    ReadRefused, ResultAsk, Rev, Signed, SignedRun, Snapshot, State, StoreCommit, TaskProgress,
    Waits, Written, FINISHED, KEPT_LOGS,
};
use weir_resident::queues::Tables;
use weir_resident::store::OpenStore;
use weir_resident::sync::Backend;

use crate::decided::{read, write, BranchKey};
use crate::drive::{Drive, Stores};
use crate::queues::BranchQueues;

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

    /// [`State::publish_head`], of a branch on a remote.
    fn publish_head(&self, branch: &str, head: &Rev) -> Result<()>;

    /// [`State::unpublish_head`], of a branch on a remote.
    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()>;

    /// [`State::publish_candidate`], of a branch on a remote.
    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<()>;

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

    /// [`State::verifies_own`].
    fn verifies_own(&self, branch: &str, at: &Rev) -> Result<bool>;
}

/// What one host process keeps of the branches while it runs, and reads
/// again where it is lost. No event says it, since no other computer reads
/// it.
#[derive(Default)]
pub(crate) struct Memory {
    branches: Mutex<BTreeMap<Of, OfBranch>>,
    /// The marker of each host's sign of life as it was first seen, and
    /// when, by the repository and the host.
    beats: Mutex<BTreeMap<(String, String), (String, String)>>,
    /// The branches whose locks are held, and the wait for one to be let go.
    locks: Arc<(Mutex<BTreeSet<Of>>, Condvar)>,
    /// When a delivery last could not be recorded, by the drive and its key.
    deliveries: Mutex<BTreeMap<(String, String), String>>,
    /// The drive that each repository was last found to be in whole, by the
    /// repository's name here in lower case ([`StoreState::is_whole_in`]).
    whole_in: Mutex<BTreeMap<String, Drive>>,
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

/// A branch of a repository.
type Of = (String, String);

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
        let tables = store
            .tables()
            .ok_or_else(|| anyhow!("the store {} is shut", drive.store()))?;
        queues.serve(&self.host, &repository, &self.git, || {
            read::branches(&tables, &repository).map_err(unread)
        })?;
        Ok(Held {
            store,
            queues,
            tables,
            repository,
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

    /// `branch` in `held`: a branch with no remote is its store's own.
    fn key(&self, held: &Held, branch: &str) -> Result<BranchKey> {
        Ok(match self.git.remote(branch)? {
            Some(_) => BranchKey::with_remote(&held.repository, branch),
            None => BranchKey::with_no_remote(&held.repository, held.store.client_id(), branch),
        })
    }

    fn kept<T>(&self, branch: &str, of: impl FnOnce(&mut OfBranch) -> T) -> T {
        let at = (self.clone_name(), branch.to_string());
        of(locked(&self.stores.memory.branches).entry(at).or_default())
    }

    fn clone_name(&self) -> String {
        self.clone.to_string_lossy().into_owned()
    }

    fn lock_of(&self, branch: &str) -> Of {
        (self.clone_name(), branch.into())
    }

    fn hold(&self, of: Of) -> Box<dyn Guard> {
        Box::new(Hold {
            locks: self.stores.memory.locks.clone(),
            of,
        })
    }

    /// What this computer alone keeps of `branch`: the submitters that it
    /// wrote for this clone, and what its memory holds.
    fn kept_here(&self, branch: &str, submitters: Vec<v8::SubmitterKept>) -> KeptHere {
        let clone = self.clone_name();
        let own = submitters.into_iter().filter(|s| s.repository.0 == clone);
        KeptHere {
            submitters: own
                .filter_map(|s| {
                    let submission = u64::try_from(s.submission.0).ok()?;
                    let kept = KeptSubmitter {
                        submission,
                        head: Rev::new(s.head.0),
                        session: s.session.0,
                        path: s.worktree.0,
                        trace: s.trace.0,
                        span: s.span.0,
                    };
                    Some((submission, kept))
                })
                .collect(),
            waits_behind: self.kept(branch, |kept| kept.waits_behind.clone()),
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
            self.stores.say(&format!(
                "{key}: a decision waits for the cloud to order it, and goes on by itself"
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
        let kept = self.kept_here(branch, submitters);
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

fn unread(why: String) -> anyhow::Error {
    anyhow!("the store's tables could not be read: {why}")
}

/// What `decided`, which wait for the store's order, decide, for a person: a
/// landing before all else, and otherwise the submissions.
fn what_waits(decided: &[v8::Decided]) -> String {
    let changes = || decided.iter().flat_map(|one| &one.changes);
    let landed = changes().filter_map(|change| match change {
        v8::Change::Landed { commits, .. } | v8::Change::LandingStarted { commits, .. } => {
            Some(commits.iter().map(|commit| commit.submission.0))
        }
        _ => None,
    });
    let submitted = changes().filter_map(|change| match change {
        v8::Change::Submitted { submission, .. } => Some(submission.0),
        _ => None,
    });
    let of = |numbers: BTreeSet<i64>, what: &str| {
        let numbers: Vec<String> = numbers.iter().map(|n| format!("#{n}")).collect();
        (!numbers.is_empty()).then(|| format!("{}'s {what}", numbers.join(", ")))
    };
    of(landed.flatten().collect(), "landing")
        .or_else(|| of(submitted.collect(), "submission"))
        .unwrap_or_else(|| "a decision".into())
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
        if matches!(held.store.backend(), Backend::None) || key.owner.is_some() {
            return Ok(None);
        }
        let Some(log) = held.store.log() else {
            return Ok(None);
        };
        let states = log.sync_state();
        let pending = states.borrow().pending.clone();
        let of_branch = pending.into_iter().filter_map(|event| {
            let Ok(Event::Decided(decided)) = Event::read(&event.name, event.args) else {
                return None;
            };
            (BranchKey::of(&decided)? == key).then_some(decided)
        });
        let of_branch: Vec<v8::Decided> = of_branch.collect();
        let first = of_branch.first();
        Ok(first.map(|first| Waits {
            since: first.at.0.clone(),
            what: what_waits(&of_branch),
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
        let first = match read::last_number(&held.tables, &key).map_err(unread)? {
            Some(last) => last + 1,
            None => self.git.highest_landing(branch)?.unwrap_or(0) + 1,
        };
        let numbers = commit.decided.iter().flat_map(|d| &d.changes);
        let numbers = numbers.filter_map(|change| match change {
            v8::Change::Submitted { submission, .. } => Some(submission.0),
            _ => None,
        });
        if (first..).zip(numbers).any(|(next, number)| next != number) {
            return Ok(Written::Refused);
        }
        // What each one read, by the last event of it: that of the tables,
        // or that of a decision before it in this commit.
        let mut last = BTreeMap::new();
        let mut decided = Vec::new();
        for mut one in commit.decided {
            one.repository = v8::Repository(held.repository.clone());
            one.owner = v8::IdOrNone(key.owner.clone());
            let things: Vec<Thing> = one.read.iter().map(|read| Thing::of(read).0).collect();
            let mut reads = read::reads(&held.tables, &key, &things).map_err(unread)?;
            for (read, thing) in reads.iter_mut().zip(&things) {
                if let Some(event) = last.get(&thing.key_in(&key)) {
                    *read = thing.read(Some(String::clone(event)));
                }
            }
            one.read = reads;
            for thing in advanced(&one) {
                last.insert(thing, one.id.0.clone());
            }
            decided.push(one);
        }
        // Each submitter first: one kept for a submission that never stands
        // counts for none, since it names the head.
        let clone = self.clone_name();
        let submitters = commit.submitters.into_iter();
        let submitters: Vec<Event> = submitters
            .map(|kept| submitter_kept(&clone, branch, kept))
            .collect();
        self.stores.host_store().commit(submitters)?;
        self.keep(&commit.files)?;
        let outputs = !commit.files.outputs.is_empty();
        let request = Commit {
            read_at: Some(commit.read_at),
            decided,
            brought: commit.files,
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

    /// A fact of a branch goes through its queue, and rests on nothing. One
    /// of the computer alone is of no queue.
    fn note(&self, facts: Vec<v8::Decided>, files: Brought) -> Result<()> {
        let held = self.held()?;
        self.keep(&files)?;
        for mut fact in facts {
            fact.repository = v8::Repository(held.repository.clone());
            let Some(branch) = fact.branch.0.clone() else {
                let input = write::input(fact, held.store.client_id())?;
                self.stores.block_on(held.store.commit(vec![input]))?;
                continue;
            };
            let key = self.key(&held, &branch)?;
            fact.owner = v8::IdOrNone(key.owner.clone());
            let commit = Commit {
                read_at: None,
                decided: vec![fact],
                brought: Brought::default(),
            };
            if !self.queue(&held, &key, commit)? {
                bail!("{key}: a fact that rests on nothing was passed over");
            }
        }
        Ok(())
    }

    fn next_number(&self, branch: &str) -> Result<u64> {
        let held = self.held()?;
        let key = self.key(&held, branch)?;
        let last = match read::last_number(&held.tables, &key).map_err(unread)? {
            Some(last) => last,
            None => self.git.highest_landing(branch)?.unwrap_or(0),
        };
        Ok(u64::try_from(last)? + 1)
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

    fn verifies_own(&self, branch: &str, at: &Rev) -> Result<bool> {
        self.git.verifies_own(branch, at)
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

    fn beats(&self) -> Result<BTreeMap<String, (String, Alive)>> {
        let held = self.held()?;
        let facts = read::computer_facts(&held.tables, &held.repository).map_err(unread)?;
        let shown = facts.into_iter().filter_map(|fact| {
            let alive = alive::read(&fact.said, &fact.at)?;
            Some((fact.host, (fact.event, alive)))
        });
        Ok(shown.collect())
    }

    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        let of = (self.repository.clone(), host.to_string());
        Ok(locked(&self.stores.memory.beats).get(&of).cloned())
    }

    fn observe_beat(&self, host: &str, marker: &str, at: &str) -> Result<()> {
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

    fn publish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.publish_head(branch, head),
            None => Ok(()),
        }
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.unpublish_head(branch, head),
            None => Ok(()),
        }
    }

    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<()> {
        match self.git.remote(branch)? {
            Some(_) => self.git.publish_candidate(branch, id, rev),
            None => Ok(()),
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
