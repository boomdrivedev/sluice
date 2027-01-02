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
//! A claim and its end are events of sluice's store of the host,
//! `sluice_host`, which belongs to no drive and never syncs
//! (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`,
//! `a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`),
//! committed through weir-resident's commit as every event is
//! (`weir-residents-commit-checks-each-event-as-the-cloud-speaks-its-store`):
//! a claim is recorded only where the store speaks version 5, and a commit
//! the store refuses refuses the claim with the store's words. Each
//! decision reads the standing claims from the store's table of claims
//! through [`HostStore::rows`](sluice_store::drive::HostStore::rows), and
//! keeps no copy
//! (`tables-are-livestores-wherever-they-are-read`,
//! `the-host-process-keeps-nothing-the-records-do-not-hold`). Its store
//! work runs on the pool for blocking work
//! (`a-residents-core-stays-synchronous-behind-a-tokio-edge`).

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use serde_json::json;
use sluice_events::v5;
use sluice_store::drive::Stores;
use sluice_store::Event;
use tokio::net::UnixStream;
use weir_resident::tasks::Tasks as Resident;

use super::protocol::{Output, SubmitAsk};
use crate::told::{self, Kind};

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

/// The claims of sluice's store of the host that stand, those whose row
/// holds no end, read from its table of claims: the store that belongs to
/// no drive and never syncs
/// (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`,
/// `a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
pub fn standing(stores: &Stores) -> Result<Vec<Claim>> {
    let rows = stores.host_store().rows(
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

/// The top of the worktree that holds `folder`, resolved through every
/// link: the nearest folder from it up that holds `.git`.
fn worktree_top(folder: &Path) -> Option<PathBuf> {
    resolved(folder)
        .ancestors()
        .find(|at| std::fs::symlink_metadata(at.join(".git")).is_ok())
        .map(Path::to_path_buf)
}

/// The common git directory of the repository that holds `folder`, as gix
/// finds it, resolved through every link.
fn common_dir(folder: &Path) -> Option<PathBuf> {
    let repo = gix::discover(folder).ok()?;
    std::fs::canonicalize(repo.common_dir()).ok()
}

/// The standing claims that a submit from `folder` names, among
/// `standing` (design.md, decision 4): the claim of the worktree that holds
/// `folder`, whatever the submit names; the claim of each worktree it
/// names with `--worktree`, resolved from `folder` as the submit resolves
/// it; and with `--head`, each claim of that branch whose worktree is one
/// of the repository's that holds `folder`, read with gix, so a branch of
/// the same name in another repository is not taken for it. Each path is
/// compared resolved through every link. A `--status`, a read, names none.
pub fn gathered(standing: &[Claim], folder: &Path, submit: &SubmitAsk) -> Vec<Claim> {
    if submit.status || standing.is_empty() {
        return Vec::new();
    }
    let mut tops: Vec<PathBuf> = worktree_top(folder).into_iter().collect();
    for named in &submit.worktree {
        let named = Path::new(named);
        let at = match named.is_absolute() {
            true => named.to_path_buf(),
            false => folder.join(named),
        };
        tops.extend(worktree_top(&at));
    }
    let mut gathered: Vec<Claim> = Vec::new();
    let mut take = |claim: &Claim| {
        if !gathered.contains(claim) {
            gathered.push(claim.clone());
        }
    };
    for top in &tops {
        standing
            .iter()
            .filter(|c| &c.worktree == top)
            .for_each(&mut take);
    }
    if let Some(head) = &submit.head {
        let ours = common_dir(folder);
        standing
            .iter()
            .filter(|c| &c.branch == head)
            .filter(|c| ours.is_some() && common_dir(&c.worktree) == ours)
            .for_each(&mut take);
    }
    gathered
}

/// The refusal of a submit that names the claims `gathered`, sent by
/// `kernel`'s sender, as `sluice submit` prints it, with `json` its error
/// document; or none where the sender serves the socket of every claim
/// gathered, which takes the submit as any other. Each claim's socket is
/// compared with the sender while every connection opened to them is open.
/// The refusal names each claim refused, a line for each, and exits
/// [`crate::CLAIMED`]; its document is of kind `claimed`, with no next
/// step, `submitter` naming the first claim refused, and under several
/// worktrees `worktrees`, as a group's refusal names them.
pub async fn refusal(
    kernel: &impl Kernel,
    gathered: &[Claim],
    several: bool,
    json: bool,
) -> Option<Output> {
    let mut held = Vec::new();
    let mut refused: Vec<(&Claim, Sent)> = Vec::new();
    for claim in gathered {
        match sent(kernel, &claim.socket).await {
            Sent::Serves(open) => held.push(open),
            other => refused.push((claim, other)),
        }
    }
    drop(held);
    let (first, _) = refused.first()?;
    let lines: Vec<String> = refused
        .iter()
        .map(|(claim, sent)| {
            let socket = claim.socket.display();
            let unserved = match sent {
                Sent::Unserved => format!(", and no process serves {socket} now"),
                _ => String::new(),
            };
            format!(
                "refused: only the submitter at {socket} submits {}, from {}; nothing was submitted{unserved}",
                claim.branch,
                claim.worktree.display()
            )
        })
        .collect();
    let stdout = match json {
        true => {
            let message: Vec<&str> = lines
                .iter()
                .map(|line| line.strip_prefix("refused: ").unwrap_or(line))
                .collect();
            let mut doc = told::document(Kind::Claimed, &message.join("\n"), &[]);
            doc["error"]["submitter"] = json!({
                "socket": first.socket,
                "worktree": first.worktree,
                "branch": first.branch,
            });
            if several {
                let worktrees: Vec<&Path> =
                    refused.iter().map(|(c, _)| c.worktree.as_path()).collect();
                doc["error"]["worktrees"] = json!(worktrees);
            }
            format!("{}\n", crate::json::line(&doc))
        }
        false => lines.iter().map(|line| format!("{line}\n")).collect(),
    };
    Some(Output {
        stdout,
        stderr: Vec::new(),
        code: crate::CLAIMED,
        pass: None,
    })
}

/// The claim among `standing` of the worktree that holds `folder`, its
/// paths resolved through every link.
pub fn of_folder(standing: &[Claim], folder: &Path) -> Option<Claim> {
    let top = worktree_top(folder)?;
    standing.iter().find(|c| c.worktree == top).cloned()
}

/// `doc`, the document of `sluice protect --list --json`, with the claim of
/// its folder's worktree as `submitter`, its socket and its branch, where
/// one stands: what the session note reads to name the submitter
/// (design.md, decision 6). Where none stands, `doc` is as it was.
pub fn protected_document(mut doc: serde_json::Value, claim: Option<&Claim>) -> serde_json::Value {
    if let (Some(claim), Some(fields)) = (claim, doc.as_object_mut()) {
        fields.insert(
            "submitter".into(),
            json!({ "socket": claim.socket, "branch": claim.branch }),
        );
    }
    doc
}

/// The claims of the host process: each decided over the kernel's reports
/// and sluice's store of the host, which belongs to no drive
/// (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`), one at
/// a time, so two claims of one worktree are never both taken.
#[derive(Clone)]
pub struct Claims {
    stores: Arc<Stores>,
    deciding: Arc<Mutex<()>>,
}

impl Claims {
    /// The claims kept in `stores`' store of the host, which never syncs
    /// (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
    pub fn new(stores: Arc<Stores>) -> Claims {
        Claims {
            stores,
            deciding: Arc::default(),
        }
    }

    /// The claims that stand now. It blocks the calling thread, one of the
    /// pool for blocking work.
    pub fn standing_now(&self) -> Result<Vec<Claim>> {
        standing(&self.stores)
    }

    /// The claims that stand now, read on `core`'s pool for blocking work.
    pub async fn standing(&self, core: &Resident) -> Result<Vec<Claim>> {
        let stores = self.stores.clone();
        core.core(move |_| standing(&stores)).await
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
            .core(move |_| -> std::result::Result<(), String> {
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
                    .host_store()
                    .commit(vec![Event::WorktreeClaimed(claimed)])
                    .map_err(|e| format!("{e:#}"))
            })
            .await;
        drop(held);
        decided.map_err(refused)
    }

    /// Drops each standing claim whose worktree no longer exists, its top
    /// holding no `.git`, committing `v5.WorktreeReleased` naming `removed`
    /// for each: the claims it dropped. It blocks the calling thread, one
    /// of the pool for blocking work.
    pub fn drop_gone(&self) -> Result<Vec<Claim>> {
        let _one = self.deciding.lock().unwrap_or_else(|e| e.into_inner());
        let gone: Vec<Claim> = standing(&self.stores)?
            .into_iter()
            .filter(|c| std::fs::symlink_metadata(c.worktree.join(".git")).is_err())
            .collect();
        if gone.is_empty() {
            return Ok(gone);
        }
        let events = gone
            .iter()
            .map(|c| {
                Event::WorktreeReleased(v5::WorktreeReleased {
                    worktree: v5::Path(c.worktree.to_string_lossy().into_owned()),
                    socket: v5::Path(c.socket.to_string_lossy().into_owned()),
                    why: v5::WorktreeReleasedWhy::Removed,
                    released_at: self.stores.now(),
                })
            })
            .collect();
        self.stores.host_store().commit(events)?;
        Ok(gone)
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
            .core(move |_| -> std::result::Result<(), String> {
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
                    .host_store()
                    .commit(vec![Event::WorktreeReleased(released)])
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

    use sluice_events::v1;
    use sluice_store::drive::Drive;
    use weir_resident::kit::{self, Kit, Setup};
    use weir_resident::sync::Backend;

    use super::*;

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

    /// The kit's host folder's claims, its stores speaking what the host
    /// process's stores speak.
    pub(crate) fn claims(kit: &Kit) -> (Claims, Arc<Stores>) {
        let host = kit.state().join("host");
        std::fs::create_dir_all(&host).unwrap();
        let stores = Arc::new(Stores::new(
            &host,
            kit.tasks(),
            sluice_store::drive::SPOKEN,
            crate::store_build(),
        ));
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

    /// A submit of `branch` from its folder, naming `worktree` and `head`
    /// as given.
    fn submit(worktree: &[&str], head: Option<&str>) -> SubmitAsk {
        SubmitAsk {
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            no_wait: true,
            subject: Vec::new(),
            drive: None,
            head: head.map(str::to_owned),
            match_head_commit: Vec::new(),
            status: false,
            worktree: worktree.iter().map(|w| w.to_string()).collect(),
            json: false,
            confirm: false,
            confirm_landing: false,
            launch: None,
        }
    }

    /// The claim of `worktree` on `branch` for `socket`.
    fn claim_of(worktree: &Path, branch: &str, socket: &Path) -> Claim {
        Claim {
            worktree: worktree.to_path_buf(),
            branch: branch.into(),
            socket: socket.to_path_buf(),
        }
    }

    #[test]
    fn a_submit_from_a_claimed_worktree_gathers_its_claim_whatever_it_names() {
        kit::run(Setup::default(), |kit| async move {
            let (w, a) = (worktree(&kit, "change--x"), worktree(&kit, "unit--a"));
            let inside = w.join("src");
            std::fs::create_dir_all(&inside).unwrap();
            let claimed = claim_of(&w, "change/x", &socket(&kit, "s.sock"));
            let standing = [claimed.clone()];
            let a = a.to_string_lossy().into_owned();
            for names in [
                submit(&[], None),
                submit(&[a.as_str()], None),
                submit(&[], Some("unit/a")),
            ] {
                assert_eq!(
                    gathered(&standing, &inside, &names),
                    std::slice::from_ref(&claimed)
                );
            }
        });
    }

    #[test]
    fn a_submit_naming_a_claimed_worktree_gathers_its_claim() {
        kit::run(Setup::default(), |kit| async move {
            let (w, a) = (worktree(&kit, "change--x"), worktree(&kit, "unit--a"));
            let claimed = claim_of(&w, "change/x", &socket(&kit, "s.sock"));
            let standing = [claimed.clone()];
            assert_eq!(
                gathered(&standing, &a, &submit(&["../change--x"], None)),
                std::slice::from_ref(&claimed)
            );
            let both = submit(&[".", w.to_str().unwrap()], None);
            assert_eq!(gathered(&standing, &a, &both), [claimed]);
        });
    }

    #[test]
    fn a_submit_of_a_head_gathers_the_claim_of_that_branch_in_its_repository_alone() {
        kit::run(Setup::default(), |kit| async move {
            let ours = crate::scratch_repo::ScratchRepo::new(kit.state(), "ours");
            let theirs = crate::scratch_repo::ScratchRepo::new(kit.state(), "theirs");
            // A worktree of ours on change/x, linked as git links one.
            let admin = ours.git_dir().join("worktrees").join("x");
            let linked = kit.state().join("ours--x");
            std::fs::create_dir_all(&admin).unwrap();
            std::fs::create_dir_all(&linked).unwrap();
            std::fs::write(admin.join("HEAD"), "ref: refs/heads/change/x\n").unwrap();
            std::fs::write(admin.join("commondir"), "../..\n").unwrap();
            std::fs::write(
                admin.join("gitdir"),
                format!("{}\n", linked.join(".git").display()),
            )
            .unwrap();
            std::fs::write(
                linked.join(".git"),
                format!("gitdir: {}\n", admin.display()),
            )
            .unwrap();
            let s = socket(&kit, "s.sock");
            let in_ours = claim_of(&std::fs::canonicalize(&linked).unwrap(), "change/x", &s);
            let in_theirs = claim_of(
                &std::fs::canonicalize(theirs.path()).unwrap(),
                "change/x",
                &s,
            );
            let standing = [in_ours.clone(), in_theirs];
            assert_eq!(
                gathered(&standing, ours.path(), &submit(&[], Some("change/x"))),
                [in_ours]
            );
            assert_eq!(
                gathered(&standing, ours.path(), &submit(&[], Some("change/y"))),
                []
            );
        });
    }

    #[test]
    fn a_submit_from_an_unclaimed_worktree_gathers_nothing() {
        kit::run(Setup::default(), |kit| async move {
            let (w, a) = (worktree(&kit, "change--x"), worktree(&kit, "unit--a"));
            let standing = [claim_of(&w, "change/x", &socket(&kit, "s.sock"))];
            assert_eq!(gathered(&standing, &a, &submit(&[], None)), []);
            // A `--status` is a read, and names no claim.
            let status = SubmitAsk {
                status: true,
                ..submit(&[], None)
            };
            assert_eq!(gathered(&standing, &w, &status), []);
        });
    }

    #[test]
    fn a_submit_by_the_submitter_is_taken() {
        kit::run(Setup::default(), |kit| async move {
            let s = socket(&kit, "s.sock");
            let claimed = [claim_of(&worktree(&kit, "change--x"), "change/x", &s)];
            let kernel = Fake::sent_by(7, &[(&s, 7)]);
            assert_eq!(refusal(&kernel, &claimed, false, false).await, None);
            assert_eq!(refusal(&kernel, &[], false, false).await, None);
        });
    }

    #[test]
    fn a_submit_refused_names_the_worktree_branch_and_socket() {
        kit::run(Setup::default(), |kit| async move {
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let claimed = [claim_of(&w, "change/x", &s)];
            let kernel = Fake::sent_by(8, &[(&s, 7)]);
            let refused = refusal(&kernel, &claimed, false, false).await.unwrap();
            assert_eq!(
                refused.stdout,
                format!(
                    "refused: only the submitter at {} submits change/x, from {}; nothing was submitted\n",
                    s.display(),
                    w.display()
                )
            );
            assert_eq!(refused.code, crate::CLAIMED);
            assert_eq!(refused.code, 7);
        });
    }

    #[test]
    fn a_submit_refused_where_no_process_serves_says_so() {
        kit::run(Setup::default(), |kit| async move {
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let claimed = [claim_of(&w, "change/x", &s)];
            let refused = refusal(&Fake::sent_by(8, &[]), &claimed, false, false)
                .await
                .unwrap();
            assert!(
                refused.stdout.ends_with(&format!(
                    "; nothing was submitted, and no process serves {} now\n",
                    s.display()
                )),
                "{}",
                refused.stdout
            );
        });
    }

    #[test]
    fn a_submit_of_several_worktrees_refused_names_each_claim() {
        kit::run(Setup::default(), |kit| async move {
            let (w, v) = (worktree(&kit, "change--x"), worktree(&kit, "change--y"));
            let (s, t) = (socket(&kit, "s.sock"), socket(&kit, "t.sock"));
            let claimed = [claim_of(&w, "change/x", &s), claim_of(&v, "change/y", &t)];
            let refused = refusal(
                &Fake::sent_by(8, &[(&s, 7), (&t, 9)]),
                &claimed,
                true,
                false,
            )
            .await
            .unwrap();
            let lines: Vec<&str> = refused.stdout.lines().collect();
            assert_eq!(lines.len(), 2, "{}", refused.stdout);
            assert!(lines[0].contains(&format!(
                "{} submits change/x, from {}",
                s.display(),
                w.display()
            )));
            assert!(lines[1].contains(&format!(
                "{} submits change/y, from {}",
                t.display(),
                v.display()
            )));
            // One claim the sender serves and one it does not: the act is
            // refused, naming the one.
            let one = refusal(
                &Fake::sent_by(7, &[(&s, 7), (&t, 9)]),
                &claimed,
                true,
                false,
            )
            .await
            .unwrap();
            assert_eq!(one.stdout.lines().count(), 1);
            assert!(one.stdout.contains("change/y"));
        });
    }

    #[test]
    fn a_submit_refused_under_json_is_of_kind_claimed() {
        kit::run(Setup::default(), |kit| async move {
            let (w, v) = (worktree(&kit, "change--x"), worktree(&kit, "change--y"));
            let s = socket(&kit, "s.sock");
            let claimed = [claim_of(&w, "change/x", &s), claim_of(&v, "change/y", &s)];
            let kernel = Fake::sent_by(8, &[(&s, 7)]);
            let one = refusal(&kernel, &claimed[..1], false, true).await.unwrap();
            let doc: serde_json::Value = serde_json::from_str(&one.stdout).unwrap();
            assert_eq!(doc["error"]["kind"], "claimed");
            assert_eq!(doc["error"]["next"], json!([]));
            assert_eq!(
                doc["error"]["submitter"],
                json!({"socket": s, "worktree": w, "branch": "change/x"})
            );
            assert!(doc["error"].get("worktrees").is_none());
            assert_eq!(one.code, 7);
            let several = refusal(&kernel, &claimed, true, true).await.unwrap();
            let doc: serde_json::Value = serde_json::from_str(&several.stdout).unwrap();
            assert_eq!(doc["error"]["worktrees"], json!([w, v]));
            assert_eq!(doc["error"]["submitter"]["branch"], "change/x");
        });
    }

    #[test]
    fn the_protected_document_names_its_submitter() {
        kit::run(Setup::default(), |kit| async move {
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let inside = w.join("src");
            std::fs::create_dir_all(&inside).unwrap();
            let standing = [claim_of(&w, "change/x", &s)];
            let claim = of_folder(&standing, &inside);
            let doc = protected_document(
                json!({"protected": ["bolt/*", "main"], "pull_requests": ["main"]}),
                claim.as_ref(),
            );
            assert_eq!(
                doc,
                json!({
                    "protected": ["bolt/*", "main"],
                    "pull_requests": ["main"],
                    "submitter": {"socket": s, "branch": "change/x"},
                })
            );
        });
    }

    #[test]
    fn an_unclaimed_worktrees_protected_document_has_no_submitter() {
        kit::run(Setup::default(), |kit| async move {
            let (w, a) = (worktree(&kit, "change--x"), worktree(&kit, "unit--a"));
            let standing = [claim_of(&w, "change/x", &socket(&kit, "s.sock"))];
            let claim = of_folder(&standing, &a);
            assert_eq!(claim, None);
            let listed = json!({"protected": ["main"], "pull_requests": []});
            assert_eq!(protected_document(listed.clone(), claim.as_ref()), listed);
        });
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
                .core(move |_| read.host_store().events())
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

    /// Names of the events of `drive`'s store.
    fn names_of(stores: &Stores, drive: &Drive) -> Vec<String> {
        let events = stores.events(drive).unwrap();
        events.into_iter().map(|(name, _)| name).collect()
    }

    /// On a host whose drives' stores hold its submissions' events, a
    /// claim and its release are events of the store of the host alone,
    /// which has no backend: neither `sluice_d1` nor `sluice_local` holds
    /// an event of a claim.
    #[test]
    fn a_claim_is_an_event_of_the_store_of_the_host_alone() {
        kit::run(Setup::default(), |kit| async move {
            let (claims, stores) = claims(&kit);
            let (w, s) = (worktree(&kit, "change--x"), socket(&kit, "s.sock"));
            let landed = Event::Landed(v1::Landed {
                repository: v1::Repository("o/r".into()),
                branch: v1::Branch("main".into()),
                submissions: vec![v1::Submission(4)],
                revision: v1::Revision("9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into()),
                how: v1::LandedHow::Tested,
                landed_at: "2026-12-14T09:25:07Z".into(),
            });
            let first = stores.clone();
            kit.tasks()
                .core(move |_| {
                    first.commit(&Drive::named("d1"), vec![landed.clone()])?;
                    first.commit(&Drive::local(), vec![landed])
                })
                .await
                .unwrap();
            let kernel = Fake::sent_by(7, &[(&s, 7)]);
            claims
                .claim(&kernel, kit.tasks(), &w, "change/x", &s)
                .await
                .unwrap();
            claims.release(&kernel, kit.tasks(), &w, &s).await.unwrap();
            let read = stores.clone();
            let (ours, backend, d1, local) = kit
                .tasks()
                .core(move |_| {
                    let ours = read.host_store();
                    let names: Vec<String> =
                        ours.events().unwrap().into_iter().map(|(n, _)| n).collect();
                    (
                        names,
                        ours.backend().unwrap(),
                        names_of(&read, &Drive::named("d1")),
                        names_of(&read, &Drive::local()),
                    )
                })
                .await;
            assert_eq!(ours, ["v5.WorktreeClaimed", "v5.WorktreeReleased"]);
            assert_eq!(backend, Backend::None);
            for names in [d1, local] {
                assert!(!names.iter().any(|n| n.starts_with("v5.")), "{names:?}");
            }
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
