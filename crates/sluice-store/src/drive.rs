//! Which drive a repository belongs to, and each drive's store on the host
//! (design D5 and D6 of the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`).
//!
//! A host that is not attached serves one drive, its own, `local`
//! (the proposed decision
//! `a-host-that-is-not-attached-serves-one-drive-named-local`). A drive's
//! store is named by the store's name, an underscore and the drive's id
//! (the proposed `a-store-of-a-drive-is-named-by-its-store-and-its-drive`),
//! and kept in the host process's folder, `stores/<store>/`, which the
//! process's `host/lock` holds, so one process leads it.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use tokio::runtime::Handle;

use crate::open::OpenStore;
use crate::written::Event;

/// A drive, by its id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Drive(String);

impl Drive {
    /// The drive of a host that is not attached: the host's own.
    pub fn local() -> Drive {
        Drive("local".into())
    }

    pub fn id(&self) -> &str {
        &self.0
    }

    /// The name of sluice's store of this drive: `sluice_<drive>`.
    pub fn store(&self) -> String {
        format!("sluice_{}", self.0)
    }
}

impl fmt::Display for Drive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The drive `repository` belongs to: on a host that is not attached,
/// `local` for every repository, since a host with no cloud is one drive
/// (`a-store-syncs-only-through-boomdrive-cloud`).
pub fn of(_repository: &str) -> Drive {
    Drive::local()
}

/// Each drive's store on the host, kept under `<host folder>/stores/` and
/// opened by the host process alone: each opened at its first commit, and
/// held open until [`Stores::shut`]. A commit after a shut opens the store
/// again: the host process goes on where it could not hand over.
pub struct Stores {
    folder: PathBuf,
    client: String,
    runtime: Handle,
    open: Mutex<BTreeMap<Drive, Arc<OpenStore>>>,
    say: Box<dyn Fn(&str) + Send + Sync>,
}

impl Stores {
    /// The stores kept under `host/stores/`, `host` the host process's
    /// folder, with `client` the host as its peers name it, each booted on
    /// `runtime`. What fails of them is said through `tracing::warn!`.
    pub fn new(host: &Path, client: &str, runtime: Handle) -> Stores {
        Stores {
            folder: host.join("stores"),
            client: client.to_owned(),
            runtime,
            open: Mutex::default(),
            say: Box::new(|line| tracing::warn!("{line}")),
        }
    }

    /// The same stores, what fails of them said through `say`: the host
    /// process's, which writes it on its log and through
    /// `tracing::warn!`.
    pub fn saying(self, say: impl Fn(&str) + Send + Sync + 'static) -> Stores {
        Stores {
            say: Box::new(say),
            ..self
        }
    }

    /// Says `line`, a failure of a store, once.
    pub fn say(&self, line: &str) {
        (self.say)(line)
    }

    /// The folder of `drive`'s store.
    pub fn folder(&self, drive: &Drive) -> PathBuf {
        self.folder.join(drive.store())
    }

    /// Commits `events` to `drive`'s store, in order, opening it at its
    /// first commit, and returns once its leader holds them on disk. A
    /// store that does not open fails this commit, and is tried again at
    /// the next. It blocks the calling thread, which is not one of the
    /// runtime's: a write's call on the pool for blocking work.
    pub fn commit(&self, drive: &Drive, events: Vec<Event>) -> Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let store = self.store(drive)?;
        self.runtime.block_on(store.commit(events))
    }

    /// `drive`'s store, opened where it is not.
    fn store(&self, drive: &Drive) -> Result<Arc<OpenStore>> {
        let mut open = self.open.lock().expect("no thread panics holding it");
        if let Some(store) = open.get(drive) {
            return Ok(store.clone());
        }
        let store = Arc::new(self.runtime.block_on(OpenStore::open(
            &self.folder(drive),
            &drive.store(),
            &self.client,
        ))?);
        open.insert(drive.clone(), store.clone());
        Ok(store)
    }

    /// The rows `sql` reads from `drive`'s store, opened where it is not:
    /// what a test reads the store's tables by, since no command reads
    /// them yet.
    pub fn rows(
        &self,
        drive: &Drive,
        sql: &str,
    ) -> Result<Vec<serde_json::Map<String, serde_json::Value>>> {
        self.store(drive)?.rows(sql)
    }

    /// The events of `drive`'s store, in its event log's order, each by its
    /// name and its arguments, the store opened where it is not.
    pub fn events(&self, drive: &Drive) -> Result<Vec<(String, serde_json::Value)>> {
        self.store(drive)?.events()
    }

    /// Shuts each store opened, once its commits have returned: what the
    /// host process does before it ends or hands over, after every task's
    /// last round, so the process after it finds every event committed.
    pub async fn shut(&self) {
        let stores = std::mem::take(&mut *self.open.lock().expect("no thread panics holding it"));
        for (drive, store) in stores {
            match Arc::try_unwrap(store) {
                Ok(store) => store.shut().await,
                Err(_) => tracing::warn!(
                    store = drive.store(),
                    "the store is still committing as its host process ends, and is left to its leader"
                ),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::v1;

    fn landed(repository: &str) -> Event {
        Event::Landed(v1::Landed {
            repository: v1::Repository(repository.into()),
            branch: v1::Branch("main".into()),
            submissions: vec![v1::Submission(4)],
            revision: v1::Revision("9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into()),
            how: v1::LandedHow::Tested,
            landed_at: "2026-11-30T09:25:07Z".into(),
        })
    }

    #[test]
    fn every_repository_is_of_the_drive_local() {
        for repository in ["o/r", "o/other", "a-folder"] {
            assert_eq!(of(repository), Drive::local());
            assert_eq!(of(repository).id(), "local");
        }
    }

    #[test]
    fn the_store_of_local_is_sluice_local_in_the_host_folder() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Stores::new(host.path(), "deneb", runtime.handle().clone());
        assert_eq!(Drive::local().store(), "sluice_local");
        let folder = host.path().join("stores/sluice_local");
        assert_eq!(stores.folder(&Drive::local()), folder);
        assert!(!folder.exists(), "a store is opened at its first commit");
        stores.commit(&of("o/r"), vec![landed("o/r")]).unwrap();
        assert!(folder.join("eventlog.db").is_file());
        runtime.block_on(stores.shut());
        stores
            .commit(&of("o/r"), vec![landed("o/r")])
            .expect("a shut store opens again at its next commit");
        runtime.block_on(stores.shut());
    }

    #[test]
    fn a_store_reopened_holds_what_was_committed() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Stores::new(host.path(), "deneb", runtime.handle().clone());
        stores
            .commit(&Drive::local(), vec![landed("o/a"), landed("o/b")])
            .unwrap();
        runtime.block_on(stores.shut());

        let folder =
            Stores::new(host.path(), "deneb", runtime.handle().clone()).folder(&Drive::local());
        let reopened = runtime
            .block_on(OpenStore::open(&folder, "sluice_local", "deneb"))
            .unwrap();
        let rows = reopened
            .rows("select repository from landings order by repository")
            .unwrap();
        let repositories: Vec<&str> = rows
            .iter()
            .map(|row| row["repository"].as_str().unwrap())
            .collect();
        assert_eq!(repositories, ["o/a", "o/b"]);
        runtime.block_on(reopened.shut());
    }
}
