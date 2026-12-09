//! A submitter's claim of a worktree, and the check that takes a
//! submission of a claimed worktree only from its submitter
//! (`a-worktree-names-its-one-submitter@e3f949d727a0`).
//!
//! A submitter is a resident that serves its own socket
//! (`residents-ask-each-other-by-socket`), and sluice names it by that
//! socket's path alone, so sluice knows no tool by name. The kernel proves
//! it: the sender of a request is the process that the kernel reports for
//! the connection `sluice host` accepted, and the submitter is the process
//! that the kernel reports for a connection `sluice host` opens to the
//! socket, within [`ANSWER_WITHIN`], and closes having written nothing.
//! The two are compared while both connections are open, so a process id
//! that the system gave again to another process never matches. The
//! kernel's two reports are a seam ([`Kernel`]), so each decision here is
//! a unit over a fake.
//!
//! A claim and its end are events of sluice's store for the drive `local`,
//! which never syncs, committed through weir-resident's commit as every
//! event is (`every-tools-records-for-a-drive-are-its-livestore-store`,
//! `weir-residents-commit-checks-each-event-as-the-cloud-speaks-its-store`):
//! a claim is recorded only where the store speaks version 5, and a commit
//! the store refuses refuses the claim with the store's words. Each
//! decision reads the standing claims from the store's table of claims
//! through [`Stores::rows`], and keeps no copy
//! (`tables-are-livestores-wherever-they-are-read`,
//! `the-host-process-keeps-nothing-the-records-do-not-hold`). Its store
//! work runs on the pool for blocking work
//! (`a-residents-core-stays-synchronous-behind-a-tokio-edge`).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use sluice_store::drive::{Drive, Stores};
use sluice_store::events::v5;
use sluice_store::written::Event;
use tokio::net::UnixStream;
use weir_resident::tasks::Tasks as Resident;

/// How long `sluice host` waits for a connection to a claimed socket.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(2);

/// What the kernel reports of the process serving a socket.
#[derive(Debug)]
pub enum Serving {
    /// The process `pid` serves it, the connection to it held open in
    /// `held` until it is dropped.
    By { pid: i32, held: Held },
    /// No process serves it: the connection to it failed.
    None,
    /// It did not connect within [`ANSWER_WITHIN`].
    Silent,
}

/// A connection to a claimed socket, held open while its process is
/// compared with the sender, and closed, having written nothing, when it is
/// dropped. A fake kernel holds none.
#[derive(Debug, Default)]
pub struct Held {
    _open: Option<UnixStream>,
}

/// The kernel's two reports, for one connection that `sluice host`
/// accepted.
pub trait Kernel: Send + Sync {
    /// The process that sent the connection's request, where the kernel
    /// names one.
    fn sender(&self) -> Option<i32>;

    /// The process serving `socket`.
    fn serving(&self, socket: &Path) -> impl Future<Output = Serving> + Send;
}

/// The kernel's reports for a connection that `sluice host` accepted, read
/// with tokio's `peer_cred()`: `SO_PEERCRED` on Linux, `LOCAL_PEERPID` on
/// macOS.
pub struct Connection {
    sender: Option<i32>,
}

impl Connection {
    /// The reports for `stream`, its sender read now, before the stream is
    /// split.
    pub fn of(stream: &UnixStream) -> Connection {
        Connection {
            sender: stream.peer_cred().ok().and_then(|cred| cred.pid()),
        }
    }
}

impl Kernel for Connection {
    fn sender(&self) -> Option<i32> {
        self.sender
    }

    fn serving(&self, socket: &Path) -> impl Future<Output = Serving> + Send {
        serving(socket.to_path_buf())
    }
}

/// The process serving `socket`, as the kernel reports it for a connection
/// opened to it within [`ANSWER_WITHIN`]. The connect completes in the
/// kernel's backlog with no accept, so a submitter busy waiting on `sluice
/// host` still answers; on Linux the process reported is the one that
/// called `listen`, on macOS the last one that used the listening socket.
pub async fn serving(socket: PathBuf) -> Serving {
    match tokio::time::timeout(ANSWER_WITHIN, UnixStream::connect(&socket)).await {
        Err(_) => Serving::Silent,
        Ok(Err(_)) => Serving::None,
        Ok(Ok(stream)) => match stream.peer_cred().ok().and_then(|cred| cred.pid()) {
            Some(pid) => Serving::By {
                pid,
                held: Held {
                    _open: Some(stream),
                },
            },
            None => Serving::None,
        },
    }
}

/// Whether the sender serves a socket, as the kernel reports both.
#[derive(Debug)]
enum Sent {
    /// It does, the connection to the socket held open.
    Serves(Held),
    /// Another process serves the socket.
    Another,
    /// No process serves the socket.
    Unserved,
    /// The socket did not answer.
    Silent,
    /// The kernel names no process that sent the request.
    Unknown,
}

impl Sent {
    /// What failed of `socket`, in the user's words, where the sender does
    /// not serve it.
    fn failed(&self, socket: &Path) -> String {
        let socket = socket.display();
        match self {
            Sent::Serves(_) => String::new(),
            Sent::Another => format!("the process that sent it does not serve {socket}"),
            Sent::Unserved => format!("no process serves {socket}"),
            Sent::Silent => format!(
                "{socket} did not answer within {} seconds",
                ANSWER_WITHIN.as_secs()
            ),
            Sent::Unknown => "the kernel names no process that sent it".into(),
        }
    }
}

/// Whether `kernel`'s sender serves `socket`.
async fn sent(kernel: &impl Kernel, socket: &Path) -> Sent {
    let Some(sender) = kernel.sender() else {
        return Sent::Unknown;
    };
    match kernel.serving(socket).await {
        Serving::By { pid, held } if pid == sender => Sent::Serves(held),
        Serving::By { .. } => Sent::Another,
        Serving::None => Sent::Unserved,
        Serving::Silent => Sent::Silent,
    }
}

/// A standing claim: the worktree's top, the branch the claim gives, and
/// the submitter's socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub worktree: PathBuf,
    pub branch: String,
    pub socket: PathBuf,
}

/// The claims of the store of the drive `local` that stand, those whose row
/// holds no end, read from its table of claims.
pub fn standing(stores: &Stores) -> Result<Vec<Claim>> {
    let rows = stores.rows(
        &Drive::local(),
        "select worktree, branch, socket from claims where released_at is null order by worktree",
    )?;
    rows.into_iter()
        .map(|row| {
            let text = |column: &str| {
                row.get(column)
                    .and_then(|value| value.as_str())
                    .map(str::to_owned)
                    .ok_or_else(|| anyhow!("a row of the claims holds no {column}"))
            };
            Ok(Claim {
                worktree: PathBuf::from(text("worktree")?),
                branch: text("branch")?,
                socket: PathBuf::from(text("socket")?),
            })
        })
        .collect()
}

/// `path` resolved through every link: the path itself where it exists,
/// else its folder resolved with its name after it, else `path` as given.
pub fn resolved(path: &Path) -> PathBuf {
    if let Ok(resolved) = std::fs::canonicalize(path) {
        return resolved;
    }
    folder_resolved(path)
}

/// `path` with its folder resolved through every link, its own name kept:
/// a socket's path, whose file a link could name for another.
pub fn folder_resolved(path: &Path) -> PathBuf {
    match (path.parent(), path.file_name()) {
        (Some(folder), Some(name)) => std::fs::canonicalize(folder)
            .map(|folder| folder.join(name))
            .unwrap_or_else(|_| path.to_path_buf()),
        _ => path.to_path_buf(),
    }
}

/// The claims of the host process: each decided over the kernel's reports
/// and the store of the drive `local`, one at a time, so two claims of one
/// worktree are never both taken.
#[derive(Clone)]
pub struct Claims {
    stores: Arc<Stores>,
    deciding: Arc<Mutex<()>>,
}

impl Claims {
    /// The claims kept in `stores`' store of the drive `local`.
    pub fn new(stores: Arc<Stores>) -> Claims {
        Claims {
            stores,
            deciding: Arc::default(),
        }
    }

    /// The claims that stand now, read on `core`'s pool for blocking work.
    pub async fn standing(&self, core: &Resident) -> Result<Vec<Claim>> {
        let stores = self.stores.clone();
        core.core(move || standing(&stores)).await
    }

    /// Takes the claim of the worktree whose top is `worktree`, on
    /// `branch`, for the submitter serving `socket`, sent by `kernel`'s
    /// sender, committing `v5.WorktreeClaimed`; or refuses it, recording
    /// nothing, with words that name the worktree and what failed. Its
    /// store work runs on `core`'s pool for blocking work.
    pub async fn claim(
        &self,
        kernel: &impl Kernel,
        core: &Resident,
        worktree: &Path,
        branch: &str,
        socket: &Path,
    ) -> std::result::Result<(), String> {
        let refused = |why: String| {
            format!(
                "sluice host takes no claim of {}: {why}",
                worktree.display()
            )
        };
        if !worktree.is_absolute() {
            return Err(refused("the worktree is no absolute path".into()));
        }
        if !socket.is_absolute() {
            return Err(refused(format!(
                "the socket {} is no absolute path",
                socket.display()
            )));
        }
        if branch.is_empty() {
            return Err(refused("the claim names no branch".into()));
        }
        let worktree = resolved(worktree);
        if std::fs::symlink_metadata(worktree.join(".git")).is_err() {
            return Err(refused(format!(
                "{} is not the top of a git worktree: it holds no .git",
                worktree.display()
            )));
        }
        let socket = folder_resolved(socket);
        let held = match sent(kernel, &socket).await {
            Sent::Serves(held) => held,
            other => return Err(refused(other.failed(&socket))),
        };
        let (stores, deciding, branch) = (
            self.stores.clone(),
            self.deciding.clone(),
            branch.to_owned(),
        );
        let decided = core
            .core(move || -> std::result::Result<(), String> {
                let _one = deciding.lock().unwrap_or_else(|e| e.into_inner());
                let standing = standing(&stores).map_err(|e| format!("{e:#}"))?;
                if let Some(other) = standing
                    .iter()
                    .find(|c| c.worktree == worktree && c.socket != socket)
                {
                    return Err(format!("it is claimed for {}", other.socket.display()));
                }
                let claimed = v5::WorktreeClaimed {
                    worktree: v5::Path(worktree.to_string_lossy().into_owned()),
                    branch: v5::Branch(branch),
                    socket: v5::Path(socket.to_string_lossy().into_owned()),
                    claimed_at: stores.now(),
                };
                stores
                    .commit(&Drive::local(), vec![Event::WorktreeClaimed(claimed)])
                    .map_err(|e| format!("{e:#}"))
            })
            .await;
        drop(held);
        decided.map_err(refused)
    }

    /// Ends the claim of `worktree` for `socket`, sent by `kernel`'s
    /// sender, committing `v5.WorktreeReleased` naming `released`; or
    /// refuses it, ending nothing, with words that name what failed.
    pub async fn release(
        &self,
        kernel: &impl Kernel,
        core: &Resident,
        worktree: &Path,
        socket: &Path,
    ) -> std::result::Result<(), String> {
        let refused =
            |why: String| format!("sluice host ends no claim of {}: {why}", worktree.display());
        if !worktree.is_absolute() || !socket.is_absolute() {
            return Err(refused(
                "the worktree and the socket are each an absolute path".into(),
            ));
        }
        let worktree = resolved(worktree);
        let socket = folder_resolved(socket);
        let held = match sent(kernel, &socket).await {
            Sent::Serves(held) => held,
            other => return Err(refused(other.failed(&socket))),
        };
        let (stores, deciding) = (self.stores.clone(), self.deciding.clone());
        let decided = core
            .core(move || -> std::result::Result<(), String> {
                let _one = deciding.lock().unwrap_or_else(|e| e.into_inner());
                let standing = standing(&stores).map_err(|e| format!("{e:#}"))?;
                if !standing
                    .iter()
                    .any(|c| c.worktree == worktree && c.socket == socket)
                {
                    return Err(format!(
                        "no standing claim of it names {}",
                        socket.display()
                    ));
                }
                let released = v5::WorktreeReleased {
                    worktree: v5::Path(worktree.to_string_lossy().into_owned()),
                    socket: v5::Path(socket.to_string_lossy().into_owned()),
                    why: v5::WorktreeReleasedWhy::Released,
                    released_at: stores.now(),
                };
                stores
                    .commit(&Drive::local(), vec![Event::WorktreeReleased(released)])
                    .map_err(|e| format!("{e:#}"))
            })
            .await;
        drop(held);
        decided.map_err(refused)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;

    use weir_resident::check::Spoken;
    use weir_resident::kit::{self, Kit, Setup};

    use super::*;

    /// A store that speaks version 5, as the cloud's pin gives it once it
    /// marks 5: the value the claims' tests give the stores' list of
    /// spoken versions.
    pub(crate) const SPEAKS_5: Spoken = Spoken {
        versions: &[5],
        check: sluice_store::events::check,
        makers: &[],
    };

    /// A kernel that reports `sender` for the connection, and for each
    /// socket the process `serving` names; a socket it names none for is
    /// served by no process, and one in `silent` does not answer.
    #[derive(Clone, Default)]
    pub(crate) struct Fake {
        pub sender: Option<i32>,
        pub serving: BTreeMap<PathBuf, i32>,
        pub silent: Vec<PathBuf>,
    }

    impl Fake {
        /// A kernel whose sender is `sender`, each of `serving` serving its
        /// socket.
        pub(crate) fn sent_by(sender: i32, serving: &[(&Path, i32)]) -> Fake {
            Fake {
                sender: Some(sender),
                serving: serving
                    .iter()
                    .map(|(socket, pid)| (folder_resolved(socket), *pid))
                    .collect(),
                silent: Vec::new(),
            }
        }
    }

    impl Kernel for Fake {
        fn sender(&self) -> Option<i32> {
            self.sender
        }

        fn serving(&self, socket: &Path) -> impl Future<Output = Serving> + Send {
            let socket = folder_resolved(socket);
            let serving = match self.serving.get(&socket) {
                _ if self.silent.contains(&socket) => Serving::Silent,
                Some(pid) => Serving::By {
                    pid: *pid,
                    held: Held::default(),
                },
                None => Serving::None,
            };
            std::future::ready(serving)
        }
    }

    /// The kit's host folder's claims, its stores speaking version 5.
    pub(crate) fn claims(kit: &Kit) -> (Claims, Arc<Stores>) {
        let host = kit.state().join("host");
        std::fs::create_dir_all(&host).unwrap();
        let stores = Arc::new(Stores::new(&host, kit.tasks()).speaking(SPEAKS_5));
        (Claims::new(stores.clone()), stores)
    }

    /// A worktree's top in the kit's state folder, named `name`, holding
    /// `.git`: its path resolved.
    pub(crate) fn worktree(kit: &Kit, name: &str) -> PathBuf {
        let top = kit.state().join("w").join(name);
        std::fs::create_dir_all(&top).unwrap();
        std::fs::write(top.join(".git"), "gitdir: /r/.git/worktrees/x\n").unwrap();
        std::fs::canonicalize(top).unwrap()
    }

    /// A socket's path in the kit's state folder, named `name`, which no
    /// file holds: its path with its folder resolved.
    pub(crate) fn socket(kit: &Kit, name: &str) -> PathBuf {
        let folder = kit.state().join("sockets");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::canonicalize(folder).unwrap().join(name)
    }

    /// The claims that stand in `claims`' store.
    pub(crate) async fn held(kit: &Kit, claims: &Claims) -> Vec<Claim> {
        claims.standing(kit.tasks()).await.unwrap()
    }

    #[test]
    fn a_claim_by_the_process_serving_its_socket_is_taken() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let kernel = Fake::sent_by(7, &[(&s, 7)]);
            claims
                .claim(&kernel, kit.tasks(), &w, "change/x", &s)
                .await
                .unwrap();
            assert_eq!(
                held(&kit, &claims).await,
                [Claim {
                    worktree: w,
                    branch: "change/x".into(),
                    socket: s,
                }]
            );
            stores.shut().await;
        });
    }

    #[test]
    fn a_claim_by_another_process_is_refused() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let kernel = Fake::sent_by(8, &[(&s, 7)]);
            let refused = claims
                .claim(&kernel, kit.tasks(), &w, "change/x", &s)
                .await
                .unwrap_err();
            assert_eq!(
                refused,
                format!(
                    "sluice host takes no claim of {}: the process that sent it does not serve {}",
                    w.display(),
                    s.display()
                )
            );
            assert_eq!(held(&kit, &claims).await, []);
            stores.shut().await;
        });
    }

    #[test]
    fn a_claim_of_a_socket_no_process_serves_is_refused() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let kernel = Fake::sent_by(7, &[]);
            let refused = claims
                .claim(&kernel, kit.tasks(), &w, "change/x", &s)
                .await
                .unwrap_err();
            assert!(
                refused.ends_with(&format!(": no process serves {}", s.display())),
                "{refused}"
            );
            assert_eq!(held(&kit, &claims).await, []);
            stores.shut().await;
        });
    }

    #[test]
    fn a_claim_of_a_worktree_another_socket_holds_is_refused() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let w = worktree(&kit, "change--x");
            let (s, t) = (socket(&kit, "s.sock"), socket(&kit, "t.sock"));
            let first = Fake::sent_by(7, &[(&s, 7), (&t, 9)]);
            claims
                .claim(&first, kit.tasks(), &w, "change/x", &s)
                .await
                .unwrap();
            let second = Fake::sent_by(9, &[(&s, 7), (&t, 9)]);
            let refused = claims
                .claim(&second, kit.tasks(), &w, "change/x", &t)
                .await
                .unwrap_err();
            assert!(
                refused.ends_with(&format!(": it is claimed for {}", s.display())),
                "{refused}"
            );
            assert_eq!(held(&kit, &claims).await[0].socket, s);
            stores.shut().await;
        });
    }

    #[test]
    fn a_claim_by_the_same_socket_takes_its_new_branch() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let kernel = Fake::sent_by(7, &[(&s, 7)]);
            for branch in ["change/x", "change/y"] {
                claims
                    .claim(&kernel, kit.tasks(), &w, branch, &s)
                    .await
                    .unwrap();
            }
            let standing = held(&kit, &claims).await;
            assert_eq!(standing.len(), 1);
            assert_eq!(standing[0].branch, "change/y");
            stores.shut().await;
        });
    }

    #[test]
    fn a_claim_of_a_folder_that_is_no_worktrees_top_is_refused() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let w = worktree(&kit, "change--x");
            let inside = w.join("src");
            std::fs::create_dir_all(&inside).unwrap();
            let s = socket(&kit, "s.sock");
            let kernel = Fake::sent_by(7, &[(&s, 7)]);
            let refused = claims
                .claim(&kernel, kit.tasks(), &inside, "change/x", &s)
                .await
                .unwrap_err();
            assert!(
                refused.ends_with(&format!(
                    ": {} is not the top of a git worktree: it holds no .git",
                    inside.display()
                )),
                "{refused}"
            );
            for (worktree, branch, socket) in [
                (Path::new("w/change--x"), "change/x", s.as_path()),
                (w.as_path(), "change/x", Path::new("s.sock")),
                (w.as_path(), "", s.as_path()),
            ] {
                assert!(claims
                    .claim(&kernel, kit.tasks(), worktree, branch, socket)
                    .await
                    .is_err());
            }
            assert_eq!(held(&kit, &claims).await, []);
            stores.shut().await;
        });
    }

    #[test]
    fn a_release_by_its_submitter_ends_the_claim() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let kernel = Fake::sent_by(7, &[(&s, 7)]);
            claims
                .claim(&kernel, kit.tasks(), &w, "change/x", &s)
                .await
                .unwrap();
            claims.release(&kernel, kit.tasks(), &w, &s).await.unwrap();
            assert_eq!(held(&kit, &claims).await, []);
            let read = stores.clone();
            let events = kit
                .tasks()
                .core(move || read.events(&Drive::local()))
                .await
                .unwrap();
            assert_eq!(
                events
                    .last()
                    .map(|(name, args)| (name.as_str(), args["why"].clone())),
                Some(("v5.WorktreeReleased", serde_json::json!("released")))
            );
            stores.shut().await;
        });
    }

    #[test]
    fn a_release_by_another_process_is_refused() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            claims
                .claim(
                    &Fake::sent_by(7, &[(&s, 7)]),
                    kit.tasks(),
                    &w,
                    "change/x",
                    &s,
                )
                .await
                .unwrap();
            let refused = claims
                .release(&Fake::sent_by(8, &[(&s, 7)]), kit.tasks(), &w, &s)
                .await
                .unwrap_err();
            assert!(
                refused.ends_with(&format!(
                    ": the process that sent it does not serve {}",
                    s.display()
                )),
                "{refused}"
            );
            assert_eq!(held(&kit, &claims).await.len(), 1);
            stores.shut().await;
        });
    }
}
