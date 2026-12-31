//! The host process's upkeep of what it watches: the repositories it
//! serves, its index's and those its drives register
//! ([`super::registered`]), each one's refs and records, the folders of the runs, and its own
//! folders, kept by a task of the edge of its own
//! (`a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`).
//!
//! Each step of the upkeep reads files, and waits for the system: the
//! index's read, the read of what the drives register, a lock the index is
//! written under. Each step runs as a core call on the blocking pool. The
//! host process's loop, which accepts each connection and answers its
//! hello, asks a step and goes on: it never waits on one, so a client is
//! answered while a step runs long.
//!
//! What a step changes of the watch's paths is asked of the system on a
//! thread of its own, one change at a time, as macOS's file service can
//! take minutes to answer, or never answer. The steps go on meanwhile, and
//! the host process's end waits for no part of it: the thread is no task
//! of the resident's, whose stop waits [`super::tasks::FINISH_FOR`] for
//! each. The end asks the service nothing itself, and says in the log that
//! it leaves the watch, which the system closes with the process.
//!
//! The steps asked while one runs are taken together after it, each once:
//! each says what to watch or read now, so a later step of the same kind
//! makes an earlier one needless. What each burst of the watch's events
//! touched, what each path newly watched may have missed, and each repository
//! the watch took in afresh come to the loop as [`Seen`]: a repository's
//! watch can begin after whatever named it read it, so it is read once
//! more once its watch began.

use std::collections::BTreeSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::index::{self, Index};
use super::watch::{self, Bursts, Seen, Watch};
use super::{log, log_again, Hosting};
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
    /// The registry of running checks.
    Runs,
    /// The process of the system's file service, looked for again.
    Service,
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

/// What a step changes of the watch's paths. Each says what to watch now,
/// whatever it watched before.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Change {
    State {
        state: PathBuf,
        dir: PathBuf,
    },
    Settings(PathBuf),
    Accounts(PathBuf),
    /// Each repository to watch, and no other.
    Repositories(Vec<PathBuf>),
    Repository(PathBuf),
    /// The registry of running checks.
    Runs(PathBuf),
    /// Each stream opened again where another process is the file service.
    Service,
}

/// `change` after `changes`, each that it makes needless left out, so they
/// never gather while the system is yet to answer.
fn then(changes: &mut Vec<Change>, change: Change) {
    let lists = |c: &Change| matches!(c, Change::Repositories(_));
    changes.retain(|c| *c != change && !(lists(c) && lists(&change)));
    changes.push(change);
}

/// Changes `watch` as `changes` say, a stream the system would not start
/// started again first where `revive` asks: what the watch may have missed,
/// and each repository it took in afresh, which is read once more, and each
/// worktree of it a subscription follows, as whatever named it may have
/// read it before its watch began.
fn changed(watch: &mut Watch, changes: Vec<Change>, revive: bool) -> Seen {
    if revive {
        watch.revive();
    }
    let mut afresh = Vec::new();
    for change in changes {
        match change {
            Change::State { state, dir } => watch.state(&state, &dir),
            Change::Settings(file) => watch.settings(Some(&file)),
            Change::Accounts(folder) => watch.accounts(&folder),
            Change::Repositories(all) => afresh.extend(watch.repositories(&all)),
            Change::Repository(r) => {
                if watch.repository(&r) {
                    afresh.push(r);
                }
            }
            Change::Runs(registry) => watch.runs(&registry),
            Change::Service => watch.serves(watch::service(watch.service())),
        }
    }
    let mut seen = watch.missed();
    seen.repositories.extend(afresh.iter().cloned());
    seen.worktrees.extend(afresh);
    seen
}

/// The upkeep, as the host process's loop holds it: each step asked
/// returns at once.
pub(crate) struct Upkeep {
    steps: mpsc::UnboundedSender<Step>,
    seen: mpsc::UnboundedReceiver<Seen>,
}

impl Upkeep {
    /// The upkeep of `hosting`, which reads the running checks of
    /// `registry`, its task on the host process's tasks. Where the system
    /// gives no watch, it says so once and keeps the index alone; the
    /// minute's backstop reads each repository.
    pub(crate) fn start(hosting: &Arc<Hosting>, registry: HostCount) -> Upkeep {
        let watching = match Watch::new() {
            Ok(watching) => Some(watching),
            Err(e) => {
                log_again(&format!(
                    "sluice host: watching files: {e:#}; the minute's backstop reads each repository"
                ));
                None
            }
        };
        let (watch, bursts) = watching.unzip();
        let (steps, asked) = mpsc::unbounded_channel();
        let (told, seen) = mpsc::unbounded_channel();
        let watching = Watching {
            watch: Arc::new(Mutex::new(watch)),
            told,
        };
        let keeper = Arc::new(Keeper {
            hosting: hosting.clone(),
            registry,
            away: Arc::default(),
        });
        let take = move |steps| {
            let keeper = keeper.clone();
            async move { keeper.take(steps).await }
        };
        hosting.resident.spawn(move |stop| async move {
            if let Some(left) = watching.keep(bursts, asked, stop, take).await {
                log(&format!("sluice host: {left}"));
            }
        });
        Upkeep { steps, seen }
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

    /// Watch the registry of running checks.
    pub(crate) fn runs(&self) {
        self.ask(Step::Runs);
    }

    /// Open the watch again where the system's file service was restarted.
    pub(crate) fn service(&self) {
        self.ask(Step::Service);
    }

    /// Watch `common`'s refs and records, its branches' folders as they
    /// stand now.
    pub(crate) fn repository(&self, common: &Path) {
        self.ask(Step::Repository(common.to_path_buf()));
    }

    /// What a burst of events touched, or what the watch may have missed;
    /// `None` once the upkeep ended.
    pub(crate) async fn next(&mut self) -> Option<Seen> {
        self.seen.recv().await
    }
}

/// The watch, as the upkeep's task keeps it.
struct Watching {
    /// The watch, which a thread of its own changes and the task reads
    /// between changes; none where the system gave none.
    watch: Arc<Mutex<Option<Watch>>>,
    told: mpsc::UnboundedSender<Seen>,
}

impl Watching {
    /// Take each step asked, and each burst of the watch's events, until
    /// the host process's tasks stop or the loop lets the upkeep go. A
    /// stream the system would not start is started again
    /// [`watch::stalled_for`] later. It never waits on the system's answer
    /// to a change of the watch: a burst that comes before the answer is
    /// read after it. `take` takes the steps, and says what they change of
    /// the watch. What it leaves behind as it ends, in words; `None` where
    /// there was no watch.
    async fn keep<T: Future<Output = Vec<Change>>>(
        self,
        mut bursts: Option<Bursts>,
        mut asked: mpsc::UnboundedReceiver<Step>,
        stop: CancellationToken,
        take: impl Fn(Vec<Step>) -> T,
    ) -> Option<&'static str> {
        let far = Instant::now() + Duration::from_secs(86_400 * 365);
        let mut revive_at: Option<Instant> = None;
        // How often a stream that does not run was started again.
        let mut tries = 0;
        let mut revive = false;
        // The changes of the watch yet to be asked, and the answer to those
        // asked.
        let mut changes: Vec<Change> = Vec::new();
        let mut changing: Option<oneshot::Receiver<Seen>> = None;
        loop {
            if changing.is_none() && (revive || !changes.is_empty()) {
                changing = self.change(std::mem::take(&mut changes), std::mem::take(&mut revive));
            }
            tokio::select! {
                () = stop.cancelled() => break,
                step = asked.recv() => {
                    let Some(step) = step else { break };
                    let mut steps = vec![step];
                    while let Ok(more) = asked.try_recv() {
                        steps.push(more);
                    }
                    for change in take(once(steps)).await {
                        then(&mut changes, change);
                    }
                }
                answer = async { changing.as_mut().expect("a change asked").await },
                    if changing.is_some() =>
                {
                    changing = None;
                    match answer {
                        Ok(seen) => self.tell(seen),
                        Err(_) => log("sluice host: a change of its watch of files panicked"),
                    }
                    let stalled = locked(&self.watch).as_ref().is_some_and(Watch::stalled);
                    revive_at = match (stalled, revive_at) {
                        (false, _) => {
                            tries = 0;
                            None
                        }
                        (true, None) => Some(Instant::now() + watch::stalled_for(tries)),
                        (true, at) => at,
                    };
                }
                burst = async { bursts.as_mut()?.next().await },
                    if bursts.is_some() && changing.is_none() =>
                {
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
                                log_again(&format!("sluice host: watching files: {e}"));
                            }
                        }
                    }
                }
                () = tokio::time::sleep_until(revive_at.unwrap_or(far)),
                    if revive_at.is_some() && changing.is_none() =>
                {
                    revive_at = None;
                    tries += 1;
                    revive = true;
                }
            }
        }
        if changing.is_some() {
            return Some(
                "the system has not answered a change of its watch of files; it ends without \
                 the answer and leaves its watch behind, which the system closes with the process",
            );
        }
        locked(&self.watch).take().map(|_| {
            "it leaves its watch of files behind, which the system closes with the process"
        })
    }

    /// Asks the system for `changes` of the watch, on a thread of their
    /// own that no stop waits for, and for each stream it would not start
    /// where `revive`: what the watch may have missed, once it answered.
    /// None where there is no watch.
    fn change(&self, changes: Vec<Change>, revive: bool) -> Option<oneshot::Receiver<Seen>> {
        if locked(&self.watch).is_none() {
            return None;
        }
        let (answer, answered) = oneshot::channel();
        let watch = self.watch.clone();
        let asking = std::thread::Builder::new()
            .name("sluice-host-watch".to_string())
            .spawn(move || {
                let seen = locked(&watch)
                    .as_mut()
                    .map(|w| changed(w, changes, revive))
                    .unwrap_or_default();
                let _ = answer.send(seen);
            });
        match asking {
            Ok(_) => Some(answered),
            Err(e) => {
                log_again(&format!(
                    "sluice host: changing its watch of files: {e}; the minute's backstop reads \
                     each repository"
                ));
                None
            }
        }
    }

    fn tell(&self, seen: Seen) {
        if !seen.is_empty() {
            let _ = self.told.send(seen);
        }
    }
}

/// What takes the upkeep's steps.
struct Keeper {
    hosting: Arc<Hosting>,
    registry: HostCount,
    /// Each repository that left the index as it was gone, looked for at each
    /// scan: a disk can be away for a moment.
    away: Arc<Mutex<BTreeSet<PathBuf>>>,
}

impl Keeper {
    /// Take `steps` as one core call, then look at each repository the host
    /// serves: what they change of the watch.
    async fn take(&self, steps: Vec<Step>) -> Vec<Change> {
        let index = self.hosting.index();
        let followed = self.hosting.tasks.followed();
        let registry = self.registry.clone();
        let away = self.away.clone();
        let taken = self
            .hosting
            .resident
            .core_caught(move |_| {
                let mut taken = Taken::default();
                for step in steps {
                    let away = &mut locked(&away);
                    taken.take(step, &index, away, &followed, &registry);
                }
                taken
            })
            .await;
        let taken = match taken {
            Ok(taken) => taken,
            Err(panicked) => {
                log_again(&format!("sluice host: its upkeep: {panicked}"));
                return Vec::new();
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
                Ok(Err(e)) => log_again(&format!(
                    "sluice host: the runs of repositories with no clone here: {e:#}"
                )),
                Err(panicked) => log_again(&format!("sluice host: its upkeep: {panicked}")),
            }
        }
        taken.changes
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
    /// What to change of the watch's paths, in their order.
    changes: Vec<Change>,
}

impl Taken {
    fn take(
        &mut self,
        step: Step,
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
                        Err(e) => log_again(&format!("sluice host: writing the index: {e:#}")),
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
                    Err(e) => log_again(&format!("sluice host: reading the index: {e:#}")),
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
                let mut watched = listed;
                for f in followed {
                    if !watched.contains(f) {
                        watched.push(f.clone());
                    }
                }
                self.changes.push(Change::Repositories(watched));
            }
            Step::Runs => {
                let registry = registry.dir().to_path_buf();
                self.changes.push(Change::Runs(registry));
            }
            Step::Service => self.changes.push(Change::Service),
            Step::Repository(r) => self.changes.push(Change::Repository(r)),
            Step::State { state, dir } => self.changes.push(Change::State { state, dir }),
            Step::Settings(file) => self.changes.push(Change::Settings(file)),
            Step::Accounts(folder) => self.changes.push(Change::Accounts(folder)),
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

    /// The changes of the watch that wait gather no list of repositories
    /// twice, nor an equal change.
    #[test]
    fn a_later_change_of_the_watch_makes_an_earlier_one_needless() {
        let all = |n: &[&str]| Change::Repositories(n.iter().map(PathBuf::from).collect());
        let one = |n: &str| Change::Repository(PathBuf::from(n));
        let mut changes = Vec::new();
        for c in [
            all(&["/a"]),
            one("/a"),
            one("/b"),
            all(&["/a", "/b"]),
            one("/a"),
        ] {
            then(&mut changes, c);
        }
        assert_eq!(changes, [one("/b"), all(&["/a", "/b"]), one("/a")]);
    }

    /// The upkeep ends at its stop though the file service never answers
    /// the start of a stream, takes its steps meanwhile, and says that it
    /// leaves its watch behind.
    #[test]
    fn the_upkeep_ends_though_the_file_service_never_answers() {
        use super::super::watch::tests::service::{asked, watch, Asked, Silent};
        let folder = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(folder.path()).unwrap();
        let common = root.join("repo.git");
        std::fs::create_dir_all(common.join("refs")).unwrap();
        let left = weir_resident::kit::run(crate::kit_setup(), |_| async move {
            let (watch, bursts) = watch::<Silent>();
            let (told, _seen) = mpsc::unbounded_channel();
            let watching = Watching {
                watch: Arc::new(Mutex::new(Some(watch))),
                told,
            };
            let (steps, asked_of) = mpsc::unbounded_channel();
            let (took, mut taken) = mpsc::unbounded_channel();
            let stop = CancellationToken::new();
            let kept = tokio::spawn(watching.keep(Some(bursts), asked_of, stop.clone(), {
                let common = common.clone();
                move |_| {
                    let _ = took.send(());
                    std::future::ready(vec![Change::Repository(common.clone())])
                }
            }));
            steps.send(Step::Scan).unwrap();
            taken.recv().await.unwrap();
            while asked(Asked::Start, &common) == 0 {
                tokio::task::yield_now().await;
            }
            // The service holds the thread that asked it, and no step.
            steps.send(Step::Scan).unwrap();
            taken.recv().await.unwrap();
            stop.cancel();
            let left = kept.await.unwrap();
            assert_eq!(asked(Asked::Start, &common), 1, "one question at a time");
            assert_eq!(asked(Asked::Stop, &common), 0);
            left
        });
        assert!(left.unwrap().contains("has not answered"), "{left:?}");
    }

    /// The upkeep's end asks the file service nothing, and says that it
    /// leaves its watch behind.
    #[test]
    fn the_upkeeps_end_asks_the_file_service_nothing() {
        use super::super::watch::tests::service::{asked, watch, Asked, Counted};
        let folder = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(folder.path()).unwrap();
        let left = weir_resident::kit::run(crate::kit_setup(), |_| async move {
            let (mut watch, bursts) = watch::<Counted>();
            watch.state(&root, &root);
            let (told, _seen) = mpsc::unbounded_channel();
            let watching = Watching {
                watch: Arc::new(Mutex::new(Some(watch))),
                told,
            };
            let (_steps, asked_of) = mpsc::unbounded_channel();
            let stop = CancellationToken::new();
            stop.cancel();
            let take = |_| std::future::ready(Vec::new());
            let left = watching.keep(Some(bursts), asked_of, stop, take).await;
            assert_eq!(asked(Asked::Start, &root), 1);
            assert_eq!(asked(Asked::Stop, &root), 0);
            left
        });
        assert!(left.unwrap().contains("leaves its watch of files behind"));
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
                taken.take(Step::Scan, &index, away, &[], &registry);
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
                taken.take(Step::Scan, &index, &mut away, &[], &registry);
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
