//! The host process's upkeep of what it watches: the repositories it
//! serves, its index's and those its drives register
//! ([`super::registered`]), each one's refs and records, the folders of the runs, and its own
//! folders, kept by a task of the edge of its own
//! (`a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`).
//!
//! Each step of the upkeep reads files or changes the paths of the watch,
//! and waits for the system: the index's read, the read of what the drives
//! register, a lock the index is written under, and, on macOS, each start afresh of an FSEvents stream, which
//! under load takes seconds. Each step runs as a core call on the blocking
//! pool. The host process's loop, which accepts each connection and
//! answers its hello, asks a step and goes on: it never waits on one, so a
//! client is answered while a step runs long.
//!
//! The steps asked while one runs are taken together after it, each once:
//! each says what to watch or read now, so a later step of the same kind
//! makes an earlier one needless. What each burst of the watch's events
//! touched, what each start afresh may have missed, and each repository
//! the watch took in afresh come to the loop as [`Seen`]: a repository's
//! watch can begin after whatever named it read it, so it is read once
//! more once its watch began.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::index::{self, Index};
use super::watch::{self, Bursts, Seen, Watch};
use super::{log, Hosting};
use crate::host_count::HostCount;

/// A step of the upkeep. Each says what to watch or read now, whatever it
/// watched before.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// The state folder, and the host process's folder in it.
    State { state: PathBuf, dir: PathBuf },
    /// The folder of the host's settings file.
    Settings(PathBuf),
    /// flume's accounts folder.
    Accounts(PathBuf),
    /// What the host serves: each repository whose directory is gone out of
    /// the index, what the drives register read again, each it serves and
    /// each something follows watched, and each it serves looked at.
    Scan,
    /// The registry of running checks, and the folder of each run it
    /// counts now.
    Runs,
    /// One repository's refs and records, its branches' folders as they
    /// stand now.
    Repository(PathBuf),
}

/// `steps` with each that a later equal step makes needless left out, the
/// rest in their order.
fn once(steps: Vec<Step>) -> Vec<Step> {
    let mut kept: Vec<Step> = Vec::new();
    for step in steps.into_iter().rev() {
        if !kept.contains(&step) {
            kept.push(step);
        }
    }
    kept.reverse();
    kept
}

/// The upkeep, as the host process's loop holds it: each step asked
/// returns at once.
pub(crate) struct Upkeep {
    steps: mpsc::UnboundedSender<Step>,
    seen: mpsc::UnboundedReceiver<Seen>,
    /// Each repository the watch sees, as its last step left it.
    seeing: Arc<Mutex<BTreeSet<PathBuf>>>,
}

impl Upkeep {
    /// The upkeep of `hosting`, which reads the running checks of
    /// `registry`, its task on the host process's tasks. Where the system
    /// gives no watch, it says so once and keeps the index alone; the
    /// minute's backstop reads each repository.
    pub(crate) fn start(hosting: &Arc<Hosting>, registry: HostCount) -> Upkeep {
        let (watch, bursts) = match Watch::new() {
            Ok((watch, bursts)) => (Some(watch), Some(bursts)),
            Err(e) => {
                log(&format!(
                    "sluice host: watching files: {e:#}; the minute's backstop reads each repository"
                ));
                (None, None)
            }
        };
        let (steps, asked) = mpsc::unbounded_channel();
        let (told, seen) = mpsc::unbounded_channel();
        let seeing = Arc::new(Mutex::new(BTreeSet::new()));
        let keeper = Keeper {
            hosting: hosting.clone(),
            watch: Arc::new(Mutex::new(watch)),
            registry,
            told,
            seeing: seeing.clone(),
            away: Arc::default(),
        };
        hosting
            .resident
            .spawn(move |stop| keeper.keep(bursts, asked, stop));
        Upkeep {
            steps,
            seen,
            seeing,
        }
    }

    fn ask(&self, step: Step) {
        let _ = self.steps.send(step);
    }

    /// Watch `state`, the state folder, and `dir`, the host process's
    /// folder in it.
    pub(crate) fn state(&self, state: &Path, dir: &Path) {
        self.ask(Step::State {
            state: state.to_path_buf(),
            dir: dir.to_path_buf(),
        });
    }

    /// Watch the folder of the settings file `file`, where there is one.
    pub(crate) fn settings(&self, file: Option<&Path>) {
        if let Some(file) = file {
            self.ask(Step::Settings(file.to_path_buf()));
        }
    }

    /// Watch flume's accounts folder `folder`.
    pub(crate) fn accounts(&self, folder: &Path) {
        self.ask(Step::Accounts(folder.to_path_buf()));
    }

    /// Each repository in the index whose directory is gone leaves it until it
    /// is found back, and is watched no longer, as is one its drive registers no more; each
    /// other the host serves is watched, and looked at, so work another host
    /// wrote to its records is found.
    pub(crate) fn scan(&self) {
        self.ask(Step::Scan);
    }

    /// Watch the registry of running checks, and each run it counts now.
    pub(crate) fn runs(&self) {
        self.ask(Step::Runs);
    }

    /// Watch `common`'s refs and records, its branches' folders as they
    /// stand now.
    pub(crate) fn repository(&self, common: &Path) {
        self.ask(Step::Repository(common.to_path_buf()));
    }

    /// Whether the watch sees `common`'s refs and records, as its last step
    /// left it.
    pub(crate) fn sees(&self, common: &Path) -> bool {
        locked(&self.seeing).contains(common)
    }

    /// What a burst of events touched, or what the watch may have missed;
    /// `None` once the upkeep ended.
    pub(crate) async fn next(&mut self) -> Option<Seen> {
        self.seen.recv().await
    }
}

/// The upkeep's task.
struct Keeper {
    hosting: Arc<Hosting>,
    /// The watch, which a step changes on the blocking pool and the task
    /// reads between steps; none where the system gave none.
    watch: Arc<Mutex<Option<Watch>>>,
    registry: HostCount,
    told: mpsc::UnboundedSender<Seen>,
    seeing: Arc<Mutex<BTreeSet<PathBuf>>>,
    /// Each repository that left the index as it was gone, looked for at each
    /// scan: a disk can be away for a moment.
    away: Arc<Mutex<BTreeSet<PathBuf>>>,
}

impl Keeper {
    /// Take each step asked, and each burst of the watch's events, until
    /// the host process's tasks stop or the loop lets the upkeep go. A
    /// stream the system would not start is started again
    /// [`watch::STALLED_FOR`] later.
    async fn keep(
        self,
        mut bursts: Option<Bursts>,
        mut asked: mpsc::UnboundedReceiver<Step>,
        stop: CancellationToken,
    ) {
        let far = Instant::now() + Duration::from_secs(86_400 * 365);
        let mut revive_at: Option<Instant> = None;
        loop {
            tokio::select! {
                () = stop.cancelled() => break,
                step = asked.recv() => {
                    let Some(step) = step else { break };
                    let mut steps = vec![step];
                    while let Ok(more) = asked.try_recv() {
                        steps.push(more);
                    }
                    self.take(once(steps), false).await;
                }
                burst = async { bursts.as_mut()?.next().await }, if bursts.is_some() => {
                    match burst {
                        None => bursts = None,
                        Some(Ok(events)) => {
                            let seen = locked(&self.watch)
                                .as_ref()
                                .map(|w| {
                                    w.seen(
                                        events
                                            .iter()
                                            .flat_map(|e| e.paths.iter().map(PathBuf::as_path)),
                                    )
                                })
                                .unwrap_or_default();
                            self.tell(seen);
                        }
                        Some(Err(errors)) => {
                            for e in errors {
                                log(&format!("sluice host: watching files: {e}"));
                            }
                        }
                    }
                }
                () = tokio::time::sleep_until(revive_at.unwrap_or(far)), if revive_at.is_some() => {
                    revive_at = None;
                    self.take(Vec::new(), true).await;
                }
            }
            let stalled = locked(&self.watch).as_ref().is_some_and(Watch::stalled);
            revive_at = match (stalled, revive_at) {
                (false, _) => None,
                (true, None) => Some(Instant::now() + watch::STALLED_FOR),
                (true, at) => at,
            };
        }
        // Its streams stop on the blocking pool too.
        let watch = self.watch.clone();
        let _ = self
            .hosting
            .resident
            .core_caught(move |_| drop(locked(&watch).take()))
            .await;
    }

    /// Take `steps`, a stalled stream started again first where `revive`
    /// asks, as one core call; then look at each repository the host
    /// serves, and tell the loop what the watch may have missed.
    async fn take(&self, steps: Vec<Step>, revive: bool) {
        let index = self.hosting.index();
        let followed = self.hosting.tasks.followed();
        let registry = self.registry.clone();
        let watch = self.watch.clone();
        let away = self.away.clone();
        let taken = self
            .hosting
            .resident
            .core_caught(move |_| {
                let mut watch = locked(&watch);
                let mut taken = Taken::default();
                if revive {
                    if let Some(w) = watch.as_mut() {
                        w.revive();
                    }
                }
                for step in steps {
                    let away = &mut locked(&away);
                    taken.take(step, watch.as_mut(), &index, away, &followed, &registry);
                }
                if let Some(w) = watch.as_mut() {
                    taken.seen.join(w.missed());
                    taken.seeing = w.seeing();
                }
                taken
            })
            .await;
        let taken = match taken {
            Ok(taken) => taken,
            Err(panicked) => {
                log(&format!("sluice host: its upkeep: {panicked}"));
                return;
            }
        };
        for r in &taken.gone {
            self.hosting.tasks.forget(r);
        }
        if let Some(listed) = &taken.listed {
            self.hosting.tasks.serve(listed);
            let (clones, stores) = (listed.clone(), self.hosting.stores.clone());
            let unread = taken.unread;
            let ended = self
                .hosting
                .resident
                .core_caught(move |_| index::end_with_no_clone(&clones, &unread, &stores));
            match ended.await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => log(&format!(
                    "sluice host: the runs of repositories with no clone here: {e:#}"
                )),
                Err(panicked) => log(&format!("sluice host: its upkeep: {panicked}")),
            }
        }
        *locked(&self.seeing) = taken.seeing;
        self.tell(taken.seen);
    }

    fn tell(&self, seen: Seen) {
        if !seen.is_empty() {
            let _ = self.told.send(seen);
        }
    }
}

/// What a core call of the upkeep took, for the edge to act on.
#[derive(Default)]
struct Taken {
    /// Each repository that left the index, its directory gone.
    gone: Vec<PathBuf>,
    /// The names of those whose clone is there and does not read.
    unread: Vec<String>,
    /// Each repository the host serves, to be looked at; none where no
    /// scan was taken, or the index did not read, which takes no repository
    /// away.
    listed: Option<Vec<PathBuf>>,
    /// What the watch may have missed, and each repository it took in
    /// afresh.
    seen: Seen,
    /// Each repository the watch sees now.
    seeing: BTreeSet<PathBuf>,
}

impl Taken {
    fn take(
        &mut self,
        step: Step,
        watch: Option<&mut Watch>,
        index: &Index,
        away: &mut BTreeSet<PathBuf>,
        followed: &[PathBuf],
        registry: &HostCount,
    ) {
        match step {
            Step::Scan => {
                away.retain(|r| {
                    if crate::profiles::repository_gone(r) {
                        return true;
                    }
                    let noted = index.note(r);
                    match &noted {
                        Ok(_) => log(&format!("{}: back; in the index again", r.display())),
                        Err(e) => log(&format!("sluice host: writing the index: {e:#}")),
                    }
                    noted.is_err()
                });
                match index.prune(crate::profiles::repository_gone) {
                    Ok(gone) => {
                        for r in gone {
                            log(&format!("{}: gone; out of the index", r.display()));
                            away.insert(r.clone());
                            self.gone.push(r);
                        }
                    }
                    Err(e) => log(&format!("sluice host: reading the index: {e:#}")),
                }
                // One its drive registers no more is listed no longer: it is
                // not gone, so its followers are told nothing, and what is in
                // play there goes on to its end.
                index.renew();
                self.listed = index.list().ok();
                self.unread = index.unread();
                let listed = self.listed.clone().unwrap_or_default();
                // The files of each repository something follows stay
                // watched beside those it serves.
                if let Some(w) = watch {
                    let mut watched = listed;
                    for f in followed {
                        if !watched.contains(f) {
                            watched.push(f.clone());
                        }
                    }
                    let afresh = w.repositories(&watched);
                    self.afresh(afresh);
                }
            }
            Step::Runs => {
                if let Some(w) = watch {
                    let dirs = registry.run_dirs().unwrap_or_default();
                    w.runs(registry.dir(), &dirs);
                }
            }
            Step::Repository(r) => {
                if let Some(w) = watch {
                    if w.repository(&r) {
                        self.afresh(vec![r]);
                    }
                }
            }
            Step::State { state, dir } => {
                if let Some(w) = watch {
                    w.state(&state, &dir);
                }
            }
            Step::Settings(file) => {
                if let Some(w) = watch {
                    w.settings(Some(&file));
                }
            }
            Step::Accounts(folder) => {
                if let Some(w) = watch {
                    w.accounts(&folder);
                }
            }
        }
    }

    /// Each of `repositories`, which the watch took in afresh, is read
    /// once more, and each worktree of it a subscription follows: whatever
    /// named it may have read it before its watch began.
    fn afresh(&mut self, repositories: Vec<PathBuf>) {
        for r in repositories {
            self.seen.repositories.insert(r.clone());
            self.seen.worktrees.insert(r);
        }
    }
}

/// `mutex` held, though a thread panicked holding it.
fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::super::registered::tests as registered;
    use super::*;

    /// The steps asked while one runs are taken each once, in the order of
    /// their last asking: a later step of a kind makes an earlier equal one
    /// needless, and steps of other repositories each stay.
    #[test]
    fn steps_asked_together_are_taken_once() {
        let r = |n: &str| Step::Repository(PathBuf::from(n));
        assert_eq!(
            once(vec![
                Step::Runs,
                Step::Scan,
                r("/a.git"),
                Step::Runs,
                r("/b.git"),
                r("/a.git"),
                Step::Runs,
            ]),
            vec![Step::Scan, r("/b.git"), r("/a.git"), Step::Runs]
        );
        assert_eq!(once(Vec::new()), Vec::new());
    }

    /// A scan lists what the drives register now: a repository that
    /// `host.toml` came to register after the scan before it is listed, and
    /// once it is taken off its drive the next lists it no more, and does
    /// not call it gone.
    #[test]
    fn a_scan_lists_what_the_drives_register_now() {
        crate::in_kit(|kit, _| {
            let host = registered::Host::new(&kit, "scanned");
            let atlas = host.clone_of("acme", "atlas", registered::POLICY);
            let dir = host.state.join("host");
            std::fs::create_dir_all(&dir).unwrap();
            let folder = super::super::folder::Folder::open(&dir).unwrap();
            let index = Index::held(Arc::new(folder), host.registered.clone());
            let registry = HostCount::new(host.state.join("runs"));
            let scan = || {
                let mut taken = Taken::default();
                let away = &mut BTreeSet::new();
                taken.take(Step::Scan, None, &index, away, &[], &registry);
                assert!(taken.gone.is_empty(), "{:?}", taken.gone);
                taken.listed.expect("the index reads")
            };
            host.registers("acct-1", "[]");
            assert!(scan().is_empty());
            host.registers("acct-1", "[\"acme/atlas\"]");
            assert_eq!(scan(), [atlas]);
            host.registers("acct-1", "[]");
            assert!(scan().is_empty());
        })
    }

    /// A repository that a command noted, whose disk is away at one scan, is
    /// served again from the next that finds it, with no command run in it.
    #[test]
    fn a_repository_that_is_back_is_listed_again() {
        crate::in_kit(|kit, _| {
            let host = registered::Host::new(&kit, "away");
            let atlas = host.clone_of("acme", "atlas", registered::POLICY);
            let dir = host.state.join("host");
            std::fs::create_dir_all(&dir).unwrap();
            let folder = super::super::folder::Folder::open(&dir).unwrap();
            let index = Index::held(Arc::new(folder), host.registered.clone());
            let registry = HostCount::new(host.state.join("runs"));
            let mut away = BTreeSet::new();
            let mut scan = || {
                let mut taken = Taken::default();
                taken.take(Step::Scan, None, &index, &mut away, &[], &registry);
                (taken.gone, taken.listed.expect("the index reads"))
            };
            index.note(&atlas).unwrap();
            assert_eq!(scan(), (vec![], vec![atlas.clone()]));
            let elsewhere = host.state.join("elsewhere");
            std::fs::rename(&atlas, &elsewhere).unwrap();
            assert_eq!(scan(), (vec![atlas.clone()], vec![]));
            assert_eq!(scan(), (vec![], vec![]));
            std::fs::rename(&elsewhere, &atlas).unwrap();
            assert_eq!(scan(), (vec![], vec![atlas.clone()]));
        })
    }
}
