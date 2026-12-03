//! A followed worktree (the change `sluices-clients-reach-sluice-host-alone`,
//! design "A subscription follows a worktree";
//! `a-subscription-follows-a-worktrees-head-branch-commits-ahead-and-remotes`).
//!
//! `sluice host` reads a worktree's line with gix when a client asks to
//! follow it: its repository, its top, its branch, its head, how many
//! commits it is ahead of each branch the repository's overview lists, and
//! its remotes. It reads the line again on each file event of the
//! repository that can change it, the refs, `packed-refs`, `config`, the
//! common folder's `HEAD` and each linked worktree's `HEAD`; on each new
//! document of the repository, as a round that moves a branch makes one;
//! and at the host process's one backstop, its edge's tick once a minute
//! (`residents-learn-of-change-from-events-and-poll-once-a-minute-as-a-backstop@93e1b76a8138`).
//! A follow has no timer of its own.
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
/// that moves at each file event that can change a worktree's line.
#[derive(Default)]
pub(crate) struct Events(Mutex<BTreeMap<PathBuf, watch::Sender<u64>>>);

impl Events {
    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<PathBuf, watch::Sender<u64>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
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
/// no repository gets its one line, which ends the follow.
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
        let Some(first) = read(None).await else {
            return;
        };
        let repository = first.repository.clone();
        lines.send_replace(Some(first));
        let Some(repository) = repository else {
            return;
        };
        // Watched and held as a watch's `add` of the folder holds it, so
        // its events and its documents come; where the host passes only
        // when asked, its first document is asked now, as an `add` asks
        // it (D14).
        super::note(&held, &repository);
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

/// What reads `folder`'s line on `hosting`'s pool for blocking work, given
/// the repository's overview, else the one its task holds: `None` where
/// the read panicked.
fn reader(hosting: Arc<Hosting>, folder: PathBuf) -> Read {
    Box::new(move |overview| {
        let hosting = hosting.clone();
        let folder = folder.clone();
        Box::pin(async move {
            let held = hosting.clone();
            hosting
                .connected
                .core_caught(move || {
                    line(&folder, |repository| {
                        let overview = overview.or_else(|| {
                            held.tasks
                                .documents(repository)
                                .and_then(|d| d.borrow().clone())
                        });
                        revisions(overview.as_ref())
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
/// there. It ends with `token`.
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
        if let Some(line) = read(overview).await {
            lines.send_if_modified(|held| {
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

/// `folder`'s line, read with gix: its repository, top, branch and head,
/// how many commits of the head are not on each of the revisions that
/// `revisions_of` gives for the repository, and the remotes' addresses as
/// configured. A folder in no repository has none of them.
pub fn line(
    folder: &Path,
    revisions_of: impl FnOnce(&Path) -> Vec<(String, String)>,
) -> WorktreeLine {
    let mut line = WorktreeLine {
        folder: folder.to_path_buf(),
        ..Default::default()
    };
    let Ok(repo) = git_read::open(folder) else {
        return line;
    };
    let Ok(seen) = git_read::seen(&repo, folder) else {
        return line;
    };
    let head = seen
        .head
        .as_deref()
        .and_then(|h| ObjectId::from_hex(h.as_bytes()).ok());
    if let Some(head) = head {
        for (branch, at) in revisions_of(&seen.common) {
            if let Some(n) = ObjectId::from_hex(at.as_bytes())
                .ok()
                .and_then(|at| ahead(&repo, head, at))
            {
                line.ahead.insert(branch, n);
            }
        }
    }
    line.remotes = remotes(&repo);
    line.repository = Some(seen.common);
    line.top = seen.top;
    line.branch = seen.branch;
    line.head = seen.head;
    line
}

/// How many commits of `head` are not on `at`, as `git rev-list --count
/// at..head` counts them; `None` where this host holds no commit `at`.
fn ahead(repo: &gix::Repository, head: ObjectId, at: ObjectId) -> Option<u64> {
    if head == at {
        return Some(0);
    }
    repo.find_commit(at).ok()?;
    let walk = repo.rev_walk([head]).with_hidden([at]).all().ok()?;
    Some(walk.filter(Result::is_ok).count() as u64)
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
}
