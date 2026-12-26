//! A followed worktree
//! (`a-subscription-follows-a-worktrees-head-branch-commits-ahead-and-remotes`).
//!
//! `sluice host` reads a worktree's line with gix when a client asks to
//! follow it: its repository, its top, its branch, its head, how many
//! commits it is ahead of and behind each branch the repository's overview
//! lists, and its remotes. It reads the line again on each file event of the
//! repository that can change it, the refs, `packed-refs`, `config`, the
//! common folder's `HEAD` and each linked worktree's `HEAD`; on each new
//! document of the repository, as a round that moves a branch makes one;
//! and at the host process's one backstop, its edge's tick once a minute
//! (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`).
//! A follow has no timer of its own.
//!
//! A follow keeps its counts ahead and behind by the worktree's head and
//! each branch's revision, and walks the history for a branch again only
//! when one of them moves, so a read where neither moved walks no history
//! and opens no object
//! (`a-read-of-sluices-overview-walks-no-history@c1635c88b06c`). A follow
//! that starts, as after a restart, counts once.
//!
//! `sluice host` follows a folder only in a repository that sluice serves:
//! one its index lists, or whose records or a revision it holds say so,
//! read with no remote asked. A folder in any other repository gets its
//! one line, with `set_up` false, which ends the follow; the repository is
//! noted nowhere and its remote is asked nothing.
//!
//! A read that fails ends no follow: the line says the failure and keeps
//! what the last read gave, and the follow reads again at the next event
//! or the backstop. Only a folder that no folder up from it holds a
//! repository in ends its follow, after its one line.
//!
//! The followers of one folder share one follow and its one read in
//! flight (`one-read-in-flight@46e5af6765be`), whatever connection each
//! follows on; the follows of one repository's worktrees share its watch.
//! A follow ends with its last follower.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};

use gix::ObjectId;
use tokio::sync::watch;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::protocol::WorktreeLine;
use super::subscription::Followed;
use super::Hosting;
use crate::profiles::git_read;

/// The events of each repository whose worktrees are followed: a count
/// that moves at each file event that can change a worktree's line, and
/// the backstop's count, for a follow whose first read failed.
pub(crate) struct Events {
    repositories: Mutex<BTreeMap<PathBuf, watch::Sender<u64>>>,
    backstop: watch::Sender<u64>,
}

impl Default for Events {
    fn default() -> Events {
        Events {
            repositories: Mutex::default(),
            backstop: watch::Sender::new(0),
        }
    }
}

impl Events {
    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<PathBuf, watch::Sender<u64>>> {
        self.repositories.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The backstop's ticks, from now on.
    pub fn backstop(&self) -> watch::Receiver<u64> {
        self.backstop.subscribe()
    }

    /// The events of `repository`, from now on.
    pub fn subscribe(&self, repository: &Path) -> watch::Receiver<u64> {
        self.held()
            .entry(repository.to_path_buf())
            .or_insert_with(|| watch::Sender::new(0))
            .subscribe()
    }

    /// A file event of `repository`: each follow of its worktrees reads
    /// its line again. A repository no follow holds any more is let go.
    pub fn event(&self, repository: &Path) {
        let mut held = self.held();
        let Some(tx) = held.get(repository) else {
            return;
        };
        if tx.receiver_count() == 0 {
            held.remove(repository);
        } else {
            tx.send_modify(|n| *n += 1);
        }
    }

    /// The host process's backstop, its edge's tick once a minute: each
    /// follow of every repository reads its line again, for a change no
    /// event reported. A repository no follow holds any more is let go.
    pub fn all(&self) {
        self.backstop.send_modify(|n| *n += 1);
        self.held().retain(|_, tx| {
            let held = tx.receiver_count() > 0;
            if held {
                tx.send_modify(|n| *n += 1);
            }
            held
        });
    }
}

/// The follows of the host process, one for each folder followed.
#[derive(Default)]
pub(crate) struct Follows(Mutex<BTreeMap<PathBuf, Weak<Shared>>>);

/// One folder's follow, which its followers share: its lines, and what
/// ends its task with the last of them.
struct Shared {
    lines: watch::Receiver<Option<WorktreeLine>>,
    _ends: DropGuard,
}

/// What keeps a worktree followed for one follower.
pub(crate) struct Following(#[allow(dead_code)] Arc<Shared>);

/// Follow the worktree that holds `folder` for a subscription of
/// `hosting`'s: the folder's follow that runs, or one started now, whose
/// task reads the line at once and again as the module says. A folder in
/// no repository, or in one sluice does not serve, gets its one line,
/// which ends the follow; a first read that fails is said, and read again
/// at the backstop.
pub(crate) fn follow(hosting: &Arc<Hosting>, folder: PathBuf) -> Followed<WorktreeLine, Following> {
    let mut follows = hosting
        .worktree_follows
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    follows.retain(|_, f| f.strong_count() > 0);
    if let Some(shared) = follows.get(&folder).and_then(Weak::upgrade) {
        return Followed {
            lines: shared.lines.clone(),
            following: Following(shared),
        };
    }
    let token = hosting.connected.token().child_token();
    let (lines, rx) = watch::channel(None);
    let shared = Arc::new(Shared {
        lines: rx.clone(),
        _ends: token.clone().drop_guard(),
    });
    follows.insert(folder.clone(), Arc::downgrade(&shared));
    let held = hosting.clone();
    hosting.connected.spawn(move |_| async move {
        let read = reader(held.clone(), folder);
        let backstop = held.worktree_events.backstop();
        let Some(mut first) = first_line(&read, backstop, &lines, &token).await else {
            return;
        };
        let repository = first.repository.clone();
        first.set_up = match &repository {
            Some(repository) => served(&held, repository).await,
            None => false,
        };
        let set_up = first.set_up;
        lines.send_replace(Some(first));
        let (Some(repository), true) = (repository, set_up) else {
            return;
        };
        // A repository sluice serves: each line read of it says so, but
        // one of a folder that has left it.
        let read = move |overview| {
            let read = read(overview);
            async move {
                read.await.map(|mut line| {
                    line.set_up = line.repository.is_some();
                    line
                })
            }
        };
        // Watched and held as a watch's `add` of the folder holds it, so
        // its events and its documents come; where the host passes only
        // when asked, as a test's host does, its first document is asked
        // now, as an `add` asks it. A follow is a read: the repository is
        // noted in no index, and one no change noted is looked at alone
        // (`a-read-of-sluice-changes-nothing`).
        held.tasks.watched(&repository);
        super::watch_files(&held, &repository);
        let events = held.worktree_events.subscribe(&repository);
        let documents = held.tasks.documents(&repository);
        let _held = held
            .tasks
            .handle(&repository)
            .following(super::protocol::FollowKind::Watch, false);
        if held.named.asked_only {
            held.tasks
                .read(&repository, super::READ_TICK, super::read_for(), true)
                .await;
        }
        following_loop(read, events, documents, lines, token).await;
    });
    Followed {
        lines: rx,
        following: Following(shared),
    }
}

/// A read of a followed worktree's line, given the repository's overview
/// where one is given.
type Read = Box<
    dyn Fn(Option<serde_json::Value>) -> Pin<Box<dyn Future<Output = Option<WorktreeLine>> + Send>>
        + Send
        + Sync,
>;

/// Whether sluice serves `repository`: the host's index lists it, or its
/// records list a branch, or a revision this host holds has the policy,
/// read on `hosting`'s pool for blocking work with no remote asked.
async fn served(hosting: &Arc<Hosting>, repository: &Path) -> bool {
    if hosting
        .index()
        .list()
        .is_ok_and(|listed| listed.iter().any(|r| r == repository))
    {
        return true;
    }
    let programs = hosting.programs.clone();
    let repository = repository.to_path_buf();
    hosting
        .connected
        .core_caught(move |_| super::index::has_sluice(&repository, &programs).unwrap_or(false))
        .await
        .unwrap_or(false)
}

/// The first line of a follow that `read` gives with no failure; each
/// failed read before it goes to `lines`, and is read again at the next of
/// `backstop`. `None` where `token` ends the follow first.
pub(crate) async fn first_line<F, Fut>(
    read: &F,
    mut backstop: watch::Receiver<u64>,
    lines: &watch::Sender<Option<WorktreeLine>>,
    token: &CancellationToken,
) -> Option<WorktreeLine>
where
    F: Fn(Option<serde_json::Value>) -> Fut,
    Fut: Future<Output = Option<WorktreeLine>>,
{
    loop {
        match read(None).await {
            Some(line) if line.error.is_none() => return Some(line),
            Some(failed) => {
                lines.send_replace(Some(failed));
            }
            None => {}
        }
        tokio::select! {
            () = token.cancelled() => return None,
            changed = backstop.changed() => changed.ok()?,
        }
    }
}

/// What reads `folder`'s line on `hosting`'s pool for blocking work, given
/// the repository's overview, else the one its task holds: a line with
/// only its folder and the failure's words where the read failed, and
/// `None` where it panicked.
///
/// The follow keeps one set of counts, which each read takes out for
/// [`line`] and puts back once done: its first read counts each pair, and
/// each later read counts only a pair whose head or revision moved. A read
/// that fails leaves the set as it was; one that panics loses it, and the
/// next read counts each pair once again.
fn reader(hosting: Arc<Hosting>, folder: PathBuf) -> Read {
    let kept: Arc<Mutex<Counts>> = Arc::default();
    Box::new(move |overview| {
        let hosting = hosting.clone();
        let folder = folder.clone();
        let kept = kept.clone();
        Box::pin(async move {
            let held = hosting.clone();
            hosting
                .connected
                .core_caught(move |_| {
                    let held_counts = || kept.lock().unwrap_or_else(|e| e.into_inner());
                    let mut counts = std::mem::take(&mut *held_counts());
                    let read = line(
                        &folder,
                        |repository| {
                            let overview = overview.or_else(|| {
                                held.tasks
                                    .documents(repository)
                                    .and_then(|d| d.borrow().clone())
                            });
                            revisions(overview.as_ref())
                        },
                        &mut counts,
                    );
                    *held_counts() = counts;
                    read.unwrap_or_else(|error| WorktreeLine {
                        folder: folder.clone(),
                        error: Some(error),
                        ..Default::default()
                    })
                })
                .await
                .ok()
        })
    })
}

/// Reads a followed worktree's line again, with `read`, on each of
/// `events`, the backstop's among them, and on each new document of
/// `documents`; each line goes to `lines` where it differs from the one
/// there. A read that failed keeps the line there, with the failure's
/// words. It ends with `token`.
pub(crate) async fn following_loop<F, Fut>(
    read: F,
    events: watch::Receiver<u64>,
    documents: Option<watch::Receiver<Option<serde_json::Value>>>,
    lines: watch::Sender<Option<WorktreeLine>>,
    token: CancellationToken,
) where
    F: Fn(Option<serde_json::Value>) -> Fut,
    Fut: Future<Output = Option<WorktreeLine>>,
{
    let mut events = Some(events);
    let mut documents = documents;
    loop {
        tokio::select! {
            () = token.cancelled() => return,
            changed = changed(&mut events) => {
                if changed.is_err() {
                    events = None;
                    continue;
                }
            }
            changed = changed(&mut documents) => {
                if changed.is_err() {
                    documents = None;
                    continue;
                }
            }
        }
        let overview = documents.as_ref().and_then(|d| d.borrow().clone());
        if let Some(mut line) = read(overview).await {
            lines.send_if_modified(|held| {
                if let (Some(error), Some(last)) = (line.error.take(), held.as_ref()) {
                    line = WorktreeLine {
                        error: Some(error),
                        ..last.clone()
                    };
                }
                let differs = held.as_ref() != Some(&line);
                if differs {
                    *held = Some(line);
                }
                differs
            });
        }
    }
}

/// The next change of `values`; never, where there are none to follow.
async fn changed<T>(
    values: &mut Option<watch::Receiver<T>>,
) -> Result<(), watch::error::RecvError> {
    match values {
        Some(v) => v.changed().await,
        None => std::future::pending().await,
    }
}

/// The revision of each branch `overview` lists at one, as `sluice host`
/// holds it.
fn revisions(overview: Option<&serde_json::Value>) -> Vec<(String, String)> {
    let Some(branches) = overview.and_then(|o| o["branches"].as_array()) else {
        return Vec::new();
    };
    branches
        .iter()
        .filter_map(|b| {
            Some((
                b["branch"].as_str()?.to_string(),
                b["at"].as_str()?.to_string(),
            ))
        })
        .collect()
}

/// A worktree's lead on a branch's revision: how many commits of the head
/// are not on the revision, and how many of the revision are not on the
/// head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lead {
    pub ahead: u64,
    pub behind: u64,
}

/// A follow's kept counts: the lead of each pair it counted, the head's id
/// and a branch's revision. A commit's id names its whole history, so a
/// pair's lead never changes.
pub type Counts = std::collections::HashMap<(ObjectId, ObjectId), Lead>;

/// `folder`'s line, read with gix: its repository, top, branch and head,
/// its lead on each of the revisions that `revisions_of` gives for the
/// repository, and the remotes' addresses as configured. A folder that no
/// folder up from it holds a repository in has none of them. Any other
/// failure gives its words.
///
/// A pair's lead is taken from `counts` where it holds the pair, and is
/// otherwise counted and kept there, so a read where neither the head nor
/// a revision moved walks no history and opens no object
/// (`a-read-of-sluices-overview-walks-no-history@c1635c88b06c`). After a
/// read that used a pair, `counts` holds only the pairs it used; a read
/// that used none leaves it as it was.
pub fn line(
    folder: &Path,
    revisions_of: impl FnOnce(&Path) -> Vec<(String, String)>,
    counts: &mut Counts,
) -> Result<WorktreeLine, String> {
    let mut line = WorktreeLine {
        folder: folder.to_path_buf(),
        ..Default::default()
    };
    let failed = |e: anyhow::Error| format!("reading {}: {e:#}", folder.display());
    let Some(repo) = git_read::found(folder).map_err(failed)? else {
        return Ok(line);
    };
    let seen = git_read::seen(&repo, folder).map_err(failed)?;
    let head = seen
        .head
        .as_deref()
        .and_then(|h| ObjectId::from_hex(h.as_bytes()).ok());
    if let Some(head) = head {
        let mut used = Counts::new();
        for (branch, at) in revisions_of(&seen.common) {
            let Ok(at) = ObjectId::from_hex(at.as_bytes()) else {
                continue;
            };
            let pair = (head, at);
            let kept = used.get(&pair).or_else(|| counts.get(&pair)).copied();
            let Some(lead) = kept.or_else(|| lead(&repo, head, at)) else {
                continue;
            };
            used.insert(pair, lead);
            line.ahead.insert(branch.clone(), lead.ahead);
            line.behind.insert(branch, lead.behind);
        }
        if !used.is_empty() {
            *counts = used;
        }
    }
    line.remotes = remotes(&repo);
    line.repository = Some(seen.common);
    line.top = seen.top;
    line.branch = seen.branch;
    line.head = seen.head;
    Ok(line)
}

/// `head`'s lead on `at`, as `git rev-list --count` counts `at..head` and
/// `head..at`, with one walk each; `None` where this host holds no commit
/// `at`.
fn lead(repo: &gix::Repository, head: ObjectId, at: ObjectId) -> Option<Lead> {
    if head == at {
        return Some(Lead {
            ahead: 0,
            behind: 0,
        });
    }
    repo.find_commit(at).ok()?;
    let count = |from: ObjectId, hidden: ObjectId| -> Option<u64> {
        let walk = repo.rev_walk([from]).with_hidden([hidden]).all().ok()?;
        Some(walk.filter(Result::is_ok).count() as u64)
    };
    Some(Lead {
        ahead: count(head, at)?,
        behind: count(at, head)?,
    })
}

/// Each remote's address, as its `url` is configured, before any rewrite.
fn remotes(repo: &gix::Repository) -> BTreeMap<String, String> {
    let config = repo.config_snapshot();
    repo.remote_names()
        .iter()
        .filter_map(|name| {
            let url = config.string(format!("remote.{name}.url").as_str())?;
            Some((name.to_string(), url.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// `residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`:
    /// a followed worktree has no timer of its own: with no event, its
    /// line is not read for an hour. The host's backstop reads each
    /// follow of every repository once, and a read that gives the line
    /// already held sends nothing. A repository no follow holds any more
    /// is let go at the backstop. On the kit's paused clock.
    #[test]
    fn the_backstop_reads_each_followed_worktree_once() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let reads = Arc::new(AtomicUsize::new(0));
            let heads = Arc::new(AtomicUsize::new(0));
            let read = |reads: Arc<AtomicUsize>, heads: Arc<AtomicUsize>| {
                move |_: Option<serde_json::Value>| {
                    reads.fetch_add(1, Ordering::SeqCst);
                    let head = heads.load(Ordering::SeqCst);
                    async move {
                        Some(WorktreeLine {
                            head: Some(head.to_string()),
                            ..Default::default()
                        })
                    }
                }
            };
            let events = Events::default();
            let token = CancellationToken::new();
            let mut follows = Vec::new();
            for repository in ["/r/a", "/r/b"] {
                let (lines, mut rx) = watch::channel(Some(WorktreeLine {
                    head: Some("0".into()),
                    ..Default::default()
                }));
                rx.mark_unchanged();
                let task = tokio::spawn(following_loop(
                    read(reads.clone(), heads.clone()),
                    events.subscribe(Path::new(repository)),
                    None,
                    lines,
                    token.clone(),
                ));
                follows.push((rx, task));
            }
            drop(events.subscribe(Path::new("/r/gone")));

            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            assert_eq!(reads.load(Ordering::SeqCst), 0, "no timer of its own");
            heads.store(1, Ordering::SeqCst);
            events.all();
            for (rx, _) in &mut follows {
                rx.changed().await.unwrap();
                assert_eq!(rx.borrow().as_ref().unwrap().head.as_deref(), Some("1"));
            }
            assert_eq!(reads.load(Ordering::SeqCst), 2, "one read of each follow");
            assert!(!events.held().contains_key(Path::new("/r/gone")));
            events.all();
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            assert_eq!(reads.load(Ordering::SeqCst), 4);
            for (rx, _) in &follows {
                assert!(
                    !rx.has_changed().unwrap(),
                    "the same line is not sent again"
                );
            }
            token.cancel();
            for (_, task) in follows {
                task.await.unwrap();
            }
        });
    }

    /// `a-read-of-sluices-overview-walks-no-history@c1635c88b06c`: a
    /// followed worktree's lead on a branch is counted again only when its
    /// head or the branch's revision moves. With the repository's objects
    /// away, a read where neither moved gives the same line, and so does
    /// one given `main` again after one given no branch; a commit, then a
    /// move of `main` the head does not hold, are each counted.
    #[test]
    fn a_line_walks_only_when_its_head_or_a_branchs_revision_moves() {
        crate::in_kit(|kit, _| {
            let repo = crate::scratch_repo::ScratchRepo::new(kit.state(), "walks");
            let base = repo.commit(&[], &[("README", "scratch\n")]);
            let one = repo.commit(&[&base], &[("a", "1\n")]);
            let two = repo.commit(&[&one], &[("a", "2\n")]);
            repo.set_ref("refs/heads/main", &base);
            repo.set_ref("refs/heads/unit/a", &two);
            std::fs::write(repo.git_dir().join("HEAD"), "ref: refs/heads/unit/a\n").unwrap();
            let main_at = |at: &sluice_seams::Rev| {
                let at = at.to_string();
                move |_: &Path| vec![("main".to_string(), at)]
            };
            let lead = |line: &WorktreeLine| (line.ahead.clone(), line.behind.clone());
            let counted = |ahead: u64, behind: u64| {
                (
                    BTreeMap::from([("main".to_string(), ahead)]),
                    BTreeMap::from([("main".to_string(), behind)]),
                )
            };
            let mut counts = Counts::new();
            let first = line(repo.path(), main_at(&base), &mut counts).unwrap();
            assert_eq!(first.head.as_deref(), Some(two.as_str()));
            assert_eq!(lead(&first), counted(2, 0));

            // The objects away: a read where nothing moved opens none.
            let objects = repo.git_dir().join("objects");
            let away = repo.path().with_file_name("walks-objects");
            std::fs::rename(&objects, &away).unwrap();
            std::fs::create_dir(&objects).unwrap();
            let again = line(repo.path(), main_at(&base), &mut counts).unwrap();
            assert_eq!(again, first);
            let none = line(repo.path(), |_| Vec::new(), &mut counts).unwrap();
            assert!(none.ahead.is_empty() && none.behind.is_empty(), "{none:?}");
            assert_eq!(none.head, first.head);
            let kept = line(repo.path(), main_at(&base), &mut counts).unwrap();
            assert_eq!(lead(&kept), counted(2, 0));
            std::fs::remove_dir(&objects).unwrap();
            std::fs::rename(&away, &objects).unwrap();

            // The head moves.
            let three = repo.commit(&[&two], &[("a", "3\n")]);
            repo.set_ref("refs/heads/unit/a", &three);
            let committed = line(repo.path(), main_at(&base), &mut counts).unwrap();
            assert_eq!(committed.head.as_deref(), Some(three.as_str()));
            assert_eq!(lead(&committed), counted(3, 0));

            // `main` moves past the old revision, to a commit the head
            // does not hold.
            let moved = repo.commit(&[&base], &[("b", "1\n")]);
            let landed = line(repo.path(), main_at(&moved), &mut counts).unwrap();
            assert_eq!(landed.head, committed.head);
            assert_eq!(lead(&landed), counted(3, 1));
        });
    }

    /// A read error ends no follow. A repository whose branch holds no
    /// commit id fails to read, where a folder in no repository reads as
    /// one with no repository. A first read that fails is said, and read
    /// again at the backstop; a later one keeps the last line with the
    /// failure's words, and the next read that does not fail clears them.
    #[test]
    fn a_read_error_ends_no_follow() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let nowhere = tempfile::tempdir().unwrap();
            let none = line(nowhere.path(), |_| Vec::new(), &mut Counts::new()).unwrap();
            assert_eq!(none.repository, None);
            assert_eq!(none.error, None);
            let broken = tempfile::tempdir().unwrap();
            let git = broken.path().join(".git");
            std::fs::create_dir_all(git.join("objects")).unwrap();
            std::fs::create_dir_all(git.join("refs/heads")).unwrap();
            std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            std::fs::write(git.join("refs/heads/main"), "no commit id\n").unwrap();
            let failed = line(broken.path(), |_| Vec::new(), &mut Counts::new()).unwrap_err();
            assert!(failed.starts_with("reading "), "{failed}");

            // Each read's answer, in turn: failed, failed, then head 1.
            let answers = Arc::new(Mutex::new(vec![Some("1".to_string()), None, None]));
            let read = {
                let answers = answers.clone();
                move |_: Option<serde_json::Value>| {
                    let head = answers.lock().unwrap().pop().unwrap_or(Some("2".into()));
                    async move {
                        Some(match head {
                            Some(head) => WorktreeLine {
                                head: Some(head),
                                repository: Some("/r".into()),
                                ..Default::default()
                            },
                            None => WorktreeLine {
                                error: Some("reading /w: refused".into()),
                                ..Default::default()
                            },
                        })
                    }
                }
            };
            let events = Events::default();
            let (lines, mut rx) = watch::channel(None);
            let token = CancellationToken::new();
            let first = {
                let waiting = first_line(&read, events.backstop(), &lines, &token);
                tokio::pin!(waiting);
                for _ in 0..2 {
                    tokio::select! {
                        _ = &mut waiting => panic!("a failed read is no first line"),
                        changed = rx.changed() => changed.unwrap(),
                    }
                    assert_eq!(
                        rx.borrow_and_update().as_ref().unwrap().error.as_deref(),
                        Some("reading /w: refused")
                    );
                    events.all();
                }
                waiting.await
            };
            assert_eq!(first.unwrap().head.as_deref(), Some("1"));

            // A later read that fails keeps the line held.
            answers.lock().unwrap().push(None);
            lines.send_replace(Some(WorktreeLine {
                head: Some("1".into()),
                repository: Some("/r".into()),
                ..Default::default()
            }));
            rx.mark_unchanged();
            let (repository_events, repository_rx) = watch::channel(0u64);
            let task = tokio::spawn(following_loop(
                read,
                repository_rx,
                None,
                lines,
                token.clone(),
            ));
            repository_events.send_modify(|n| *n += 1);
            rx.changed().await.unwrap();
            let held = rx.borrow_and_update().clone().unwrap();
            assert_eq!(held.head.as_deref(), Some("1"), "{held:?}");
            assert_eq!(held.repository.as_deref(), Some(Path::new("/r")));
            assert_eq!(held.error.as_deref(), Some("reading /w: refused"));
            repository_events.send_modify(|n| *n += 1);
            rx.changed().await.unwrap();
            let held = rx.borrow().clone().unwrap();
            assert_eq!(held.head.as_deref(), Some("2"));
            assert_eq!(held.error, None);
            token.cancel();
            task.await.unwrap();
        });
    }
}
