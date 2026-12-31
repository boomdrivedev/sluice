//! The door of each sandboxed run: the one socket on which the git hook of
//! the run's own git writes asks `sluice host`
//! (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`,
//! `the-git-hook-asks-sluice-host@33bf194a52c8`).
//!
//! The host process opens a run's door before the run starts, tells each
//! connection that comes by it the repository of the run's checkout, and
//! closes it as the run ends. Which repository that is comes from the run's
//! folder and never from what is asked, and is read once, as the door opens.
//! A host process that starts afresh in place opens the door of each run that
//! goes on again.
//!
//! A run's folder is too deep for a socket's path on macOS, which holds 104
//! bytes, so a door lies beside the hook's common socket, in a folder that
//! no sandboxed run writes, and is named by that socket's name and a digest
//! of the run's folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::{Context as _, Result};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio_util::sync::CancellationToken;

use super::index::{identity, Identity};
use crate::profiles::places::{make_own, repository_key};
use crate::Locked as _;

/// The repository that a door is bound to, as it stood when the door opened: a
/// run of a plain clone may write the clone's git directory, and what it puts
/// there later moves no door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// The common git directory of the run's checkout, by its real path.
    pub common: PathBuf,
    /// What that directory is, whatever a run calls it.
    pub id: Identity,
    /// Whether the host process knew each repository that it serves as the
    /// door opened. Where it did not, the run may have renamed one that the
    /// host process then cannot know.
    pub all_known: bool,
}

impl Own {
    /// The repository whose common git directory is at `common` now, each that
    /// the host process serves known where `all_known`.
    pub fn at(common: &Path, all_known: bool) -> std::io::Result<Own> {
        let common = std::fs::canonicalize(common)?;
        let id = identity(&common)?;
        Ok(Own {
            common,
            id,
            all_known,
        })
    }
}

/// How many connections one door has open at once. Each holds a descriptor of
/// the host process, which has a bound on them for all that it does. A
/// connection past them waits in the system's queue, at no cost to the host
/// process, and its hook refuses the write where its turn does not come in
/// time.
const AT_ONCE: usize = 16;

/// What answers a connection that came by a door: the connection, the
/// repository that the door is bound to, and the connection's turn, one of
/// [`AT_ONCE`], held until it is closed.
type Serve = Box<dyn Fn(UnixStream, Arc<Own>, OwnedSemaphorePermit) + Send + Sync>;

/// The doors that are open, each by its path, with the number of the
/// opening that holds the path now.
#[derive(Default)]
struct Open {
    held: BTreeMap<PathBuf, u64>,
    last: u64,
}

/// The doors of one host process.
pub struct Doors {
    /// The hook's common socket.
    hook: PathBuf,
    tasks: weir_resident::tasks::Tasks,
    serve: Arc<OnceLock<Serve>>,
    /// Asked before each door opens, while no run is behind it: whether the
    /// host process knows each repository that it serves.
    before: OnceLock<Box<dyn Fn() -> bool + Send + Sync>>,
    open: Arc<Mutex<Open>>,
    /// The doors of the runs that an earlier image of this process started,
    /// by the run's folder.
    kept: Mutex<BTreeMap<PathBuf, Door>>,
}

/// An open door, closed as this drops.
pub struct Door {
    at: PathBuf,
    number: u64,
    open: Arc<Mutex<Open>>,
    closing: CancellationToken,
}

impl Drop for Door {
    /// The run after this one in the same folder may hold the path by now;
    /// its door stays.
    fn drop(&mut self) {
        self.closing.cancel();
        let mut open = self.open.locked();
        if open.held.get(&self.at) == Some(&self.number) {
            open.held.remove(&self.at);
            let _ = std::fs::remove_file(&self.at);
        }
    }
}

/// The door of the run whose folder is `dir`, beside the common socket
/// `hook`.
fn beside(hook: &Path, dir: &Path) -> PathBuf {
    let host = hook.file_stem().unwrap_or_default().to_string_lossy();
    hook.with_file_name(format!("{host}-{}.sock", repository_key(dir)))
}

impl Doors {
    /// The doors beside the common socket `hook`, each served as one of
    /// `tasks`. Those that an earlier image left are removed: none answers.
    pub fn new(hook: &Path, tasks: weir_resident::tasks::Tasks) -> Doors {
        let doors = Doors {
            hook: hook.to_path_buf(),
            tasks,
            serve: Arc::default(),
            before: OnceLock::new(),
            open: Arc::default(),
            kept: Mutex::default(),
        };
        let left = hook.parent().and_then(|d| std::fs::read_dir(d).ok());
        for entry in left.into_iter().flatten().flatten() {
            if doors.owns(&entry.path()) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        doors
    }

    /// Whether `at` is a door's path of this host process, and of no other.
    fn owns(&self, at: &Path) -> bool {
        let name = |p: &Path| p.file_stem().map(|n| n.to_string_lossy().into_owned());
        let (Some(host), Some(door)) = (name(&self.hook), name(at)) else {
            return false;
        };
        at.parent() == self.hook.parent()
            && at.extension().is_some_and(|e| e == "sock")
            && door
                .strip_prefix(&host)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|run| run.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    /// Answer each connection with `serve`. One that comes before is closed,
    /// and its hook asks again.
    pub fn served_by(
        &self,
        serve: impl Fn(UnixStream, Arc<Own>, OwnedSemaphorePermit) + Send + Sync + 'static,
    ) {
        let _ = self.serve.set(Box::new(serve));
    }

    /// Have `look` run before each door opens: what the host process is to
    /// know of its repositories before a run can rename one, and whether it
    /// knows each.
    pub fn after(&self, look: impl Fn() -> bool + Send + Sync + 'static) {
        let _ = self.before.set(Box::new(look));
    }

    /// Where the door of the run whose folder is `dir` lies.
    pub fn at(&self, dir: &Path) -> PathBuf {
        beside(&self.hook, dir)
    }

    /// Open the door that the run in `dir` was started with; `None` for a
    /// run started with none, as an open run is.
    pub fn open(&self, dir: &Path) -> Result<Option<Door>> {
        let Some(request) = crate::runs::request_of(dir)? else {
            return Ok(None);
        };
        let Some(at) = request.door else {
            return Ok(None);
        };
        // Where it lies is read from the run's folder alone: a run of a clone
        // that holds its git directory may write its own request.
        anyhow::ensure!(
            at == self.at(dir),
            "{} is not the door of this run",
            at.display()
        );
        let repository = super::repository_of_run(dir)
            .with_context(|| format!("{} is no run's folder", dir.display()))?;
        let mut own = Own::at(&repository, true)
            .with_context(|| format!("reading {}", repository.display()))?;
        if let Some(look) = self.before.get() {
            own.all_known = look();
        }
        let own = Arc::new(own);
        if let Some(folder) = at.parent() {
            make_own(folder)?;
        }
        let closing = CancellationToken::new();
        let mut open = self.open.locked();
        let listener = super::bind(&at)?;
        listener.set_nonblocking(true)?;
        open.last += 1;
        let number = open.last;
        open.held.insert(at.clone(), number);
        drop(open);
        let door = Door {
            at,
            number,
            open: self.open.clone(),
            closing: closing.clone(),
        };
        let serve = self.serve.clone();
        self.tasks.spawn(move |stop| async move {
            let listener = match UnixListener::from_std(listener) {
                Ok(listener) => listener,
                Err(e) => {
                    return super::log_again(&format!("sluice host: serving a run's door: {e}"))
                }
            };
            let turns = Arc::new(Semaphore::new(AT_ONCE));
            loop {
                // Its turn first, so a connection is taken only to be answered.
                let turn = tokio::select! {
                    () = stop.cancelled() => return,
                    () = closing.cancelled() => return,
                    turn = turns.clone().acquire_owned() => match turn {
                        Ok(turn) => turn,
                        Err(_) => return,
                    },
                };
                let accepted = tokio::select! {
                    () = stop.cancelled() => return,
                    () = closing.cancelled() => return,
                    accepted = listener.accept() => accepted,
                };
                match accepted {
                    Ok((stream, _)) => {
                        if let Some(serve) = serve.get() {
                            serve(stream, own.clone(), turn);
                        }
                    }
                    Err(e) => {
                        super::log_again(&format!("sluice host: accepting at a run's door: {e}"));
                        // Out of descriptors, say: not asked again at once.
                        tokio::time::sleep(super::ACCEPTS_AGAIN).await;
                    }
                }
            }
        });
        Ok(Some(door))
    }

    /// [`Doors::open`], a failure said on the host's log: the run goes on,
    /// and each write of its git to a branch is refused.
    pub fn opened(&self, dir: &Path) -> Option<Door> {
        self.open(dir).unwrap_or_else(|e| {
            super::log_again(&format!(
                "sluice host: warning: the door of {} is not open, so its git writes to no \
                 branch: {e:#}",
                dir.display()
            ));
            None
        })
    }

    /// Open the door again of each run of `live`, the folders of the runs
    /// that an earlier image of this process started and that go on.
    pub fn again(&self, live: BTreeSet<PathBuf>) {
        for dir in live {
            // A run of another host process's, of the same user, is that
            // one's to open.
            let request = crate::runs::request_of(&dir).ok().flatten();
            let started_with = request.and_then(|r| r.door);
            if started_with.as_ref() == Some(&self.at(&dir)) {
                if let Some(door) = self.opened(&dir) {
                    self.kept.locked().insert(dir, door);
                }
            }
        }
    }

    /// Close each door opened [again](Doors::again) whose run has ended,
    /// `live` giving the folders of the runs that go on, and asked only where
    /// there is such a door.
    pub fn ended(&self, live: impl FnOnce() -> Result<BTreeSet<PathBuf>>) {
        let mut kept = self.kept.locked();
        if kept.is_empty() {
            return;
        }
        match live() {
            Ok(live) => kept.retain(|dir, _| live.contains(dir)),
            Err(e) => super::log_again(&format!("sluice host: reading the runs that go on: {e:#}")),
        }
    }

    /// Close each door opened [again](Doors::again), as the process ends.
    pub fn close(&self) {
        self.kept.locked().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::io::AsyncReadExt as _;

    /// A run's folder of the repository `<state>/<repository>`, started with
    /// the door that `doors` gives it, or with none.
    fn run(state: &Path, repository: &str, n: &str, doors: Option<&Doors>) -> PathBuf {
        let dir = state.join(repository).join("sluice/.runs/session").join(n);
        std::fs::create_dir_all(&dir).unwrap();
        let mut request = serde_json::json!({
            "argv": [], "cwd": "/", "env": {}, "limit": null
        });
        if let Some(doors) = doors {
            request["door"] = doors.at(&dir).to_string_lossy().into();
        }
        std::fs::write(dir.join("request.json"), request.to_string()).unwrap();
        dir
    }

    /// What the door of a run of `<state>/<repository>` is bound to.
    fn bound_to(state: &Path, repository: &str) -> PathBuf {
        std::fs::canonicalize(state.join(repository)).unwrap()
    }

    /// Doors under `<state>/u`, each connection told, and closed, by what
    /// its door is bound to.
    fn doors(
        kit: &weir_resident::kit::Kit,
    ) -> (Doors, tokio::sync::mpsc::UnboundedReceiver<PathBuf>) {
        let hook = kit.state().join("u/0123456789.sock");
        let doors = Doors::new(&hook, kit.tasks().scope());
        let (tell, told) = tokio::sync::mpsc::unbounded_channel();
        doors.served_by(move |_, own, _| {
            let _ = tell.send(own.common.clone());
        });
        (doors, told)
    }

    /// Two runs of one repository at once, and one of another, have a door
    /// each. A connection by a door is told the repository of that run's
    /// checkout, and each door closes with its own run alone.
    #[test]
    fn each_run_has_a_door_bound_to_its_repository_and_closed_with_it() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (doors, mut told) = doors(&kit);
            let one = run(kit.state(), "a.git", "1", Some(&doors));
            let two = run(kit.state(), "a.git", "2", Some(&doors));
            let other = run(kit.state(), "b.git", "1", Some(&doors));
            let at = [&one, &two, &other].map(|dir| doors.at(dir));
            assert_eq!(at.iter().collect::<BTreeSet<_>>().len(), 3, "{at:?}");
            let first = doors.open(&one).unwrap().expect("a door");
            let _second = doors.open(&two).unwrap().expect("a door");
            let _third = doors.open(&other).unwrap().expect("a door");
            for (at, repository) in at.iter().zip(["a.git", "a.git", "b.git"]) {
                let _asks = UnixStream::connect(at).await.unwrap();
                assert_eq!(
                    told.recv().await.unwrap(),
                    bound_to(kit.state(), repository)
                );
            }
            drop(first);
            assert!(!at[0].exists(), "closed with its run");
            assert!(UnixStream::connect(&at[0]).await.is_err());
            UnixStream::connect(&at[1]).await.unwrap();
        });
    }

    /// A door takes no more connections at once than its bound, whatever comes
    /// by it, and takes the next as one is closed. Another run's door is open
    /// meanwhile.
    #[test]
    fn a_door_takes_so_many_connections_at_once_and_no_more() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let hook = kit.state().join("u/0123456789.sock");
            let doors = Doors::new(&hook, kit.tasks().scope());
            let (tell, mut told) = tokio::sync::mpsc::unbounded_channel();
            doors.served_by(move |stream, own, turn| {
                let _ = tell.send((own.common.clone(), stream, turn));
            });
            let full = run(kit.state(), "a.git", "1", Some(&doors));
            let free = run(kit.state(), "b.git", "1", Some(&doors));
            let _full = doors.open(&full).unwrap().expect("a door");
            let _free = doors.open(&free).unwrap().expect("a door");
            let mut asks = Vec::new();
            let mut taken = Vec::new();
            for _ in 0..AT_ONCE {
                asks.push(UnixStream::connect(doors.at(&full)).await.unwrap());
                taken.push(told.recv().await.unwrap());
            }
            asks.push(UnixStream::connect(doors.at(&full)).await.unwrap());
            // The other door's is told, and this one's is not.
            asks.push(UnixStream::connect(doors.at(&free)).await.unwrap());
            let (own, ..) = told.recv().await.unwrap();
            assert_eq!(own, bound_to(kit.state(), "b.git"));
            let next = tokio::time::timeout(Duration::from_secs(1), told.recv());
            assert!(next.await.is_err(), "taken past the bound");
            taken.pop();
            let (own, ..) = told.recv().await.unwrap();
            assert_eq!(own, bound_to(kit.state(), "a.git"));
        });
    }

    /// A door stays bound to the repository that it was opened for, though
    /// the run puts a link to another in that one's place. What the host
    /// process is to know before a run starts is asked as each door opens.
    #[test]
    fn a_door_stays_bound_to_the_repository_it_was_opened_for() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (doors, mut told) = doors(&kit);
            let dir = run(kit.state(), "a.git", "1", Some(&doors));
            run(kit.state(), "b.git", "1", None);
            let own = bound_to(kit.state(), "a.git");
            let looks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let looked = looks.clone();
            doors.after(move || {
                looked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                true
            });
            let _door = doors.open(&dir).unwrap().expect("a door");
            assert_eq!(looks.load(std::sync::atomic::Ordering::SeqCst), 1);
            let at = kit.state().join("a.git");
            std::fs::rename(&at, kit.state().join("aside.git")).unwrap();
            std::os::unix::fs::symlink(kit.state().join("b.git"), &at).unwrap();
            let _asks = UnixStream::connect(doors.at(&dir)).await.unwrap();
            assert_eq!(told.recv().await.unwrap(), own);
        });
    }

    /// A run started with no door, as an open run is, has none opened; one
    /// whose request names another host process's, or another run's, has none
    /// either.
    #[test]
    fn a_run_started_with_no_door_has_none() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (doors, _told) = doors(&kit);
            let open = run(kit.state(), "a.git", "1", None);
            assert!(doors.open(&open).unwrap().is_none());
            let theirs = Doors::new(&kit.state().join("u/9876543210.sock"), kit.tasks().scope());
            let dir = run(kit.state(), "a.git", "2", Some(&theirs));
            assert!(doors.open(&dir).is_err());
            assert!(!theirs.at(&dir).exists());
            let anothers = run(kit.state(), "a.git", "3", Some(&doors));
            let copied = run(kit.state(), "b.git", "1", None);
            let request = std::fs::read(anothers.join("request.json")).unwrap();
            std::fs::write(copied.join("request.json"), request).unwrap();
            assert!(doors.open(&copied).is_err());
            doors.again(BTreeSet::from([copied]));
            assert!(!doors.at(&anothers).exists());
        });
    }

    /// A folder used again, as a submission's place is: the earlier run's
    /// door, let go late, takes nothing from the later run's.
    #[test]
    fn a_door_let_go_late_leaves_the_next_runs() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (doors, _told) = doors(&kit);
            let dir = run(kit.state(), "a.git", "1", Some(&doors));
            let earlier = doors.open(&dir).unwrap().expect("a door");
            let later = doors.open(&dir).unwrap().expect("a door");
            drop(earlier);
            UnixStream::connect(doors.at(&dir)).await.unwrap();
            drop(later);
            assert!(!doors.at(&dir).exists());
        });
    }

    /// The image started afresh removes what the last one left, opens the
    /// door of each run that goes on again, on the same path and for the
    /// same repository, and closes it once that run has ended.
    #[test]
    fn a_host_started_afresh_opens_the_doors_of_its_runs_again() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let (last, _) = doors(&kit);
            let goes_on = run(kit.state(), "a.git", "1", Some(&last));
            let ended = run(kit.state(), "a.git", "2", Some(&last));
            // The image is replaced, and nothing of it is let go.
            std::mem::forget(last.open(&goes_on).unwrap());
            std::mem::forget(last.open(&ended).unwrap());
            let common = kit.state().join("u/0123456789.sock");
            std::fs::write(&common, "").unwrap();

            let (doors, mut told) = doors(&kit);
            assert!(!doors.at(&ended).exists(), "nothing answers there");
            assert!(common.exists(), "the common socket is no door");
            let live = BTreeSet::from([goes_on.clone()]);
            doors.again(live.clone());
            let at = doors.at(&goes_on);
            assert_eq!(at, last.at(&goes_on), "the path that the run was given");
            let _asks = UnixStream::connect(&at).await.unwrap();
            assert_eq!(told.recv().await.unwrap(), bound_to(kit.state(), "a.git"));
            doors.ended(|| Ok(live));
            assert!(at.exists(), "its run goes on");
            doors.ended(|| Ok(BTreeSet::new()));
            assert!(!at.exists(), "its run has ended");
        });
    }

    /// A connection that comes before the host process answers is closed, so
    /// its hook asks again and waits on nothing.
    #[test]
    fn a_door_that_nothing_serves_yet_closes_its_connections() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let hook = kit.state().join("u/0123456789.sock");
            let doors = Doors::new(&hook, kit.tasks().scope());
            let dir = run(kit.state(), "a.git", "1", Some(&doors));
            let _door = doors.open(&dir).unwrap().expect("a door");
            let mut asks = UnixStream::connect(doors.at(&dir)).await.unwrap();
            let mut said = Vec::new();
            let read = tokio::time::timeout(Duration::from_secs(60), asks.read_to_end(&mut said));
            read.await.expect("closed").unwrap();
            assert!(said.is_empty());
        });
    }

    /// A door's path fits a socket's on macOS, 103 bytes and its end, for the
    /// longest name of a user's folder, however deep the run's own folder is;
    /// one that would not fit is an error, and no run is refused for it.
    #[test]
    fn a_doors_path_fits_a_socket_whatever_the_runs_folder() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let hook = format!("/private/tmp/sluice-{}/git/0123456789.sock", u32::MAX);
            let deep = Path::new("/Users/someone").join("deep/".repeat(60));
            let at = beside(Path::new(&hook), &deep);
            assert!(at.as_os_str().len() < 104, "{}", at.display());

            let long = kit.state().join("l".repeat(120)).join("0123456789.sock");
            let doors = Doors::new(&long, kit.tasks().scope());
            let dir = run(kit.state(), "a.git", "1", Some(&doors));
            assert!(doors.open(&dir).is_err());
            assert!(doors.opened(&dir).is_none());
        });
    }
}
