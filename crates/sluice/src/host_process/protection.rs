//! `sluice host` puts back branch protection's
//! hook (`residents-do-the-network-and-git-work@a2d68cf95ffe`).
//!
//! Each time it binds a repository for a change, it puts back sluice's
//! hook where the hook in place stands for another sluice, by its own
//! executable's path; where a submit, a wait, a step or `sluice run` names
//! the repository, it installs the hook where none stands
//! (`the-hook-runs-the-sluice-that-installed-it`). As it starts it writes
//! anew each hook of its own in the repositories it serves ([`renew`]), and a
//! hook of another service on this computer stays. A read has it do
//! neither (`a-read-of-sluice-changes-nothing`). No command puts back the
//! hook in its own process. The hooks folder of a
//! request's folder is found once, by git, and kept for the host
//! process's life, so a request after the first runs no git for it, and
//! a request that comes while it is found waits for that finding.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::protocol::{FollowKind, Request};
use super::Hosting;
use crate::protect::Service;

/// The hooks folder of each folder a request named, as git found it. A
/// request that names a folder while its finding goes waits for that
/// finding and starts no git of its own, so no git of a finding starts
/// after the requests that name its folder are answered.
#[derive(Default)]
pub(crate) struct Hooks {
    folders: Mutex<BTreeMap<PathBuf, Arc<tokio::sync::Mutex<Option<PathBuf>>>>>,
}

/// What a request has `sluice host` do with the hook of its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Put {
    /// Install it where none stands, or put it back.
    Install,
    /// Put it back where it stands for another sluice.
    Back,
}

/// The folders `request` names and what it has done with their hooks: a
/// submit, a wait, a step and `sluice run` install it; every other change
/// that names a folder puts it back. A read, a status, an overview, the
/// home view, a forecast, an inbox, `sluice submit --status`, `sluice check
/// --status` and a watch's folder, has nothing done (`a-read-of-sluice-changes-nothing`). `sluice
/// protect` does its own, the hook's own request puts back nothing, nor
/// does a submitter's claim or its release or a refresh, which binds the
/// repository's branches alone, a
/// worktree's release writes nothing, and a pass, which only a follower
/// whose subscription installed the hook asks, waits on nothing for it.
fn asked(request: &Request) -> Vec<(PathBuf, Put)> {
    match request {
        Request::Submit { submit, .. } | Request::SubmitCommit { submit, .. } if submit.status => {
            Vec::new()
        }
        Request::Submit { folder, .. }
        | Request::SubmitCommit { folder, .. }
        | Request::Wait { folder, .. }
        | Request::Step { folder, .. } => vec![(folder.clone(), Put::Install)],
        Request::Status { .. }
        | Request::Overview { .. }
        | Request::Home { .. }
        | Request::Forecast { .. }
        | Request::Inbox { .. }
        | Request::Outcomes { .. }
        | Request::Checks { .. }
        | Request::CheckStatus { .. } => Vec::new(),
        Request::Exec { folder, .. }
        | Request::Preview { folder, .. }
        | Request::Equip { folder, .. }
        | Request::Previews { folder, .. }
        | Request::Amend { folder, .. }
        | Request::Withdraw { folder, .. }
        | Request::Confirm { folder, .. }
        | Request::Release { folder, .. }
        | Request::Check { folder, .. }
        | Request::Branch { folder, .. } => vec![(folder.clone(), Put::Back)],
        Request::Subscribe { folders, .. } => folders
            .iter()
            .filter(|added| added.kind != FollowKind::Watch)
            .map(|added| (added.folder.clone(), Put::Install))
            .collect(),
        Request::Protect { .. }
        | Request::ForgeCheck { .. }
        | Request::Init { .. }
        | Request::PoolCheck { .. }
        | Request::MarkEarlier { .. }
        | Request::Guard { .. }
        | Request::Protected { .. }
        | Request::ReferenceTransaction { .. }
        | Request::Pass { .. }
        | Request::ReleaseWorktree { .. }
        | Request::Serve { .. }
        | Request::Results { .. }
        | Request::Measured { .. }
        | Request::Claim { .. }
        | Request::ReleaseClaim { .. }
        | Request::Refresh { .. }
        | Request::HandOver { .. }
        | Request::Drain { .. }
        | Request::Undrain { .. } => Vec::new(),
    }
}

/// The service the hook asks: this one, its executable resolved through every
/// link.
fn service(hosting: &Hosting) -> anyhow::Result<Service> {
    let program = match hosting.named.program.clone() {
        Some(program) => program,
        None => std::env::current_exe().and_then(std::fs::canonicalize)?,
    };
    Service::here(&program)
}

/// Write anew, as the host process starts, the hook of each repository that
/// it serves, where the hook is this service's: `last` is the executable of
/// the host process before it. It installs none, and leaves another
/// service's as it is ([`crate::protect::renew_at`]). What fails is said in
/// the host process's log, and holds no start.
pub(crate) async fn renew(hosting: &Hosting, last: Option<PathBuf>) {
    let repositories = hosting.index().list().unwrap_or_default();
    let service = match service(hosting) {
        Ok(service) => service,
        Err(e) => {
            super::log_again(&format!("sluice host: branch protection: {e:#}"));
            return;
        }
    };
    let renewed = hosting
        .connected
        .core_caught(move |_| {
            for repository in repositories {
                // A tracked hooks folder holds no hook that sluice wrote.
                let Ok(hooks) = crate::protect::hooks_of(&repository) else {
                    continue;
                };
                match crate::protect::renew_at(&hooks, &service, last.as_deref()) {
                    Ok(true) => super::log(&format!(
                        "sluice host: {}: branch protection's hook written anew",
                        hooks.display()
                    )),
                    Ok(false) => {}
                    Err(e) => super::log_again(&format!(
                        "sluice host: {}: branch protection's hook not written: {e:#}",
                        hooks.display()
                    )),
                }
            }
        })
        .await;
    if let Err(panicked) = renewed {
        super::log_again(&format!(
            "sluice host: branch protection: writing the hooks: {panicked}"
        ));
    }
}

/// Put back, or install, the hook of each folder `request` names, before
/// the request is answered, so what the request says reads the hook as it
/// stands after. What fails is said in the host process's log; it holds
/// no request.
pub(crate) async fn put(hosting: &Hosting, request: &Request) {
    let asked = asked(request);
    if asked.is_empty() {
        return;
    }
    let service = match service(hosting) {
        Ok(service) => service,
        Err(e) => {
            super::log_again(&format!("sluice host: branch protection: {e:#}"));
            return;
        }
    };
    for (folder, put) in asked {
        let hooks = hosting
            .hooks
            .found(&hosting.connected, &folder, |folder| {
                crate::protect::hooks_of(&folder)
            })
            .await;
        let hooks = match hooks {
            Ok(hooks) => hooks,
            // A folder in no repository is the request's to report, and a
            // tracked hooks folder holds no hook sluice wrote; it is found
            // again at the next request, since either may change.
            Err(e) => {
                if put == Put::Install {
                    super::log_again(&format!(
                        "sluice host: {}: branch protection not installed: {e:#}",
                        folder.display()
                    ));
                }
                continue;
            }
        };
        let (writing, naming) = (hooks.clone(), service.clone());
        let written = hosting
            .connected
            .core_caught(move |_| match put {
                Put::Install => crate::protect::install_at(&writing, &naming),
                Put::Back => crate::protect::reinstall_at(&writing, &naming),
            })
            .await
            .unwrap_or_else(|panicked| Err(anyhow::anyhow!("writing the hook: {panicked}")));
        match written {
            Ok(true) => super::log(&format!(
                "sluice host: {}: branch protection's hook names {}",
                hooks.display(),
                service.program().display()
            )),
            Ok(false) => {}
            Err(e) => super::log_again(&format!(
                "sluice host: {}: branch protection's hook not written: {e:#}",
                hooks.display()
            )),
        }
    }
}

impl Hooks {
    /// `folder`'s hooks folder: the one kept, or the one `find` finds as a
    /// core call of `tasks`, kept where it is found. One finding of a
    /// folder goes at a time, and a request that comes while it goes takes
    /// what it found. A panic of the finding answers its words, and the
    /// next request finds again.
    async fn found<F>(
        &self,
        tasks: &weir_resident::tasks::Tasks,
        folder: &Path,
        find: F,
    ) -> anyhow::Result<PathBuf>
    where
        F: FnOnce(PathBuf) -> anyhow::Result<PathBuf> + Send + 'static,
    {
        let slot = self
            .folders
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(folder.to_path_buf())
            .or_default()
            .clone();
        let mut kept = slot.lock().await;
        if let Some(hooks) = kept.as_ref() {
            return Ok(hooks.clone());
        }
        let finding = folder.to_path_buf();
        let hooks = tasks
            .core_caught(move |_| find(finding))
            .await
            .unwrap_or_else(|panicked| {
                Err(anyhow::anyhow!("finding the hooks folder: {panicked}"))
            })?;
        *kept = Some(hooks.clone());
        Ok(hooks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A folder's hooks folder is found once: two requests that name one
    /// folder at once find its hooks folder by one finding, the second
    /// waiting for the first's, so no git of the finding starts after
    /// either is answered. The first holds the folder's slot while its
    /// finding runs on the blocking pool, so the second waits however long
    /// the finding takes.
    #[tokio::test(start_paused = true)]
    async fn two_requests_for_one_folder_find_its_hooks_once() {
        let tasks = weir_resident::tasks::Tasks::new();
        let hooks = Hooks::default();
        let finds = Arc::new(AtomicUsize::new(0));
        let find = |finds: Arc<AtomicUsize>| {
            move |folder: PathBuf| {
                finds.fetch_add(1, Ordering::SeqCst);
                Ok(folder.join(".git/hooks"))
            }
        };
        let folder = Path::new("/w/x");
        let (a, b) = tokio::join!(
            hooks.found(&tasks, folder, find(finds.clone())),
            hooks.found(&tasks, folder, find(finds.clone())),
        );
        assert_eq!(a.unwrap(), Path::new("/w/x/.git/hooks"));
        assert_eq!(b.unwrap(), Path::new("/w/x/.git/hooks"));
        assert_eq!(finds.load(Ordering::SeqCst), 1, "found once");
        // A request after both finds nothing.
        hooks
            .found(&tasks, folder, find(finds.clone()))
            .await
            .unwrap();
        assert_eq!(finds.load(Ordering::SeqCst), 1, "kept");
    }

    /// A finding that fails is not kept: the next request finds it again,
    /// since the folder may become a repository, or its hooks folder an
    /// untracked one.
    #[tokio::test(start_paused = true)]
    async fn a_finding_that_fails_is_found_again() {
        let tasks = weir_resident::tasks::Tasks::new();
        let hooks = Hooks::default();
        let folder = Path::new("/w/x");
        let failed = hooks
            .found(&tasks, folder, |_| {
                Err(anyhow::anyhow!("not a git repository"))
            })
            .await;
        assert!(failed.is_err());
        let found = hooks
            .found(&tasks, folder, |f| Ok(f.join(".git/hooks")))
            .await
            .unwrap();
        assert_eq!(found, Path::new("/w/x/.git/hooks"));
    }

    /// A finding that panics answers its words, and the next request for
    /// the folder finds its hooks folder: the panic ends its own finding
    /// alone, and lets the folder's slot go.
    #[test]
    fn a_finding_that_panics_answers_its_words_and_is_found_again() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let hooks = Hooks::default();
            let folder = Path::new("/w/x");
            let panicked = hooks
                .found(kit.tasks(), folder, |_| panic!("a config git cannot read"))
                .await
                .expect_err("the finding panicked");
            assert_eq!(
                format!("{panicked:#}"),
                "finding the hooks folder: the core call panicked: a config git cannot read"
            );
            let found = hooks
                .found(kit.tasks(), folder, |f| Ok(f.join(".git/hooks")))
                .await
                .expect("found again");
            assert_eq!(found, Path::new("/w/x/.git/hooks"));
        });
    }

    /// A submit, a wait, a step and `sluice run` install the hook, and
    /// every other change puts it back; a read, a watch's folder and
    /// `sluice submit --status` among them, `sluice protect`, the hook's
    /// own request and a worktree's release do neither.
    #[test]
    fn what_each_request_does_with_the_hook() {
        let folder = PathBuf::from("/w/x");
        let step = Request::Step {
            folder: folder.clone(),
            branch: "main".into(),
        };
        assert_eq!(asked(&step), vec![(folder.clone(), Put::Install)]);
        let status = Request::Status {
            folder: folder.clone(),
            caller: Default::default(),
            target: None,
            all: false,
            json: false,
            branch: None,
        };
        assert!(asked(&status).is_empty(), "a status puts back no hook");
        let read = |request: Request| asked(&request);
        assert!(read(Request::Overview {
            folder: folder.clone(),
            caller: Default::default(),
            json: true,
        })
        .is_empty());
        assert!(read(Request::Home {
            folder: folder.clone(),
            caller: Default::default(),
            worktree: folder.clone(),
            json: false,
        })
        .is_empty());
        assert!(read(Request::Forecast {
            folder: folder.clone(),
            caller: Default::default(),
            branch: "main".into(),
            worktree: folder.clone(),
            head: None,
            after: Vec::new(),
            json: true,
        })
        .is_empty());
        assert!(read(Request::Inbox {
            folder: folder.clone(),
            caller: Default::default(),
            worktree: folder.clone(),
            json: false,
            confirm: false,
            new: false,
        })
        .is_empty());
        assert!(read(Request::CheckStatus {
            folder: folder.clone(),
            caller: Default::default(),
            branch: None,
            revision: "v0.42.0".into(),
            checks: vec!["#check-e2e".into()],
            json: false,
        })
        .is_empty());
        let submit = |status: bool| Request::Submit {
            folder: folder.clone(),
            caller: Default::default(),
            submit: super::super::protocol::SubmitAsk {
                branch: "main".into(),
                status,
                ..Default::default()
            },
        };
        assert!(asked(&submit(true)).is_empty(), "submit --status is a read");
        assert_eq!(asked(&submit(false)), vec![(folder.clone(), Put::Install)]);
        let withdraw = Request::Withdraw {
            folder: folder.clone(),
            caller: Default::default(),
            id: 1,
            by: "operator".into(),
            json: false,
            branch: None,
        };
        assert_eq!(asked(&withdraw), vec![(folder.clone(), Put::Back)]);
        let protect = Request::Protect {
            folder: folder.clone(),
            caller: Default::default(),
            remove: true,
            json: false,
        };
        assert!(asked(&protect).is_empty());
        let hook = Request::ReferenceTransaction {
            folder: folder.clone(),
            git_dir: None,
            by: "git commit".into(),
            lines: String::new(),
        };
        assert!(asked(&hook).is_empty());
        let run = Request::Subscribe {
            folders: vec![
                super::super::protocol::Added {
                    folder: folder.clone(),
                    kind: FollowKind::Run,
                },
                super::super::protocol::Added {
                    folder: "/w/y".into(),
                    kind: FollowKind::Watch,
                },
            ],
            alive: true,
        };
        assert_eq!(asked(&run), vec![(folder, Put::Install)]);
    }
}
