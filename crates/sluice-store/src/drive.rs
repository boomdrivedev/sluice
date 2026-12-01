//! Each drive's store on the host (design D5 and D6 of the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`, and design
//! decision 4 of `sluices-store-syncs-a-landing-live`).
//!
//! A submission's events go to the store of the drive its submit named,
//! and a submission that named none to the host's own drive, `local` (the
//! proposed decision
//! `a-host-that-is-not-attached-serves-one-drive-named-local`). Each store
//! opens through weir's one way for a tool to open its store for a drive
//! (`a-tool-opens-its-store-for-a-drive-through-weir-resident`): named by
//! the store's name, an underscore and the drive's id (the proposed
//! `a-store-of-a-drive-is-named-by-its-store-and-its-drive`), and kept in
//! the host process's folder, `stores/sluice_<drive>/`, whose
//! `leader.lock` keeps one leader beside the process's `host/lock`, and
//! whose `client-id` keeps its client id.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use livestore_schema::EventInput;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use weir_resident::store::{OpenStore, Opening};

use crate::tables;
use crate::written::Event;

/// The name of sluice's store, which each drive's store is named by.
pub const STORE: &str = "sluice";

/// A drive, by its id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Drive(String);

impl Drive {
    /// The drive of a host that is not attached: the host's own, and the
    /// drive of a submission that names none.
    pub fn local() -> Drive {
        Drive(weir_resident::store::LOCAL.into())
    }

    /// The drive `id`, as a submission's record names it.
    pub fn named(id: &str) -> Drive {
        Drive(id.to_owned())
    }

    pub fn id(&self) -> &str {
        &self.0
    }

    /// The name of sluice's store of this drive: `sluice_<drive>`.
    pub fn store(&self) -> String {
        format!("{STORE}_{}", self.0)
    }
}

impl fmt::Display for Drive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Each drive's store on the host, kept under `<host folder>/stores/` and
/// opened by the host process alone, through `weir-resident`: each opened
/// at its first commit, and held open until [`Stores::shut`]. A commit
/// after a shut opens the store again: the host process goes on where it
/// could not hand over. Every store's end runs on one tracker, under one
/// stop token, which a drop of the stores cancels.
pub struct Stores {
    host: PathBuf,
    runtime: Handle,
    tasks: TaskTracker,
    stop: CancellationToken,
    open: Mutex<BTreeMap<Drive, Arc<OpenStore>>>,
    say: Box<dyn Fn(&str) + Send + Sync>,
}

impl Stores {
    /// The stores kept under `host/stores/`, `host` the host process's
    /// folder, each booted on `runtime`. What fails of them is said
    /// through `tracing::warn!`.
    pub fn new(host: &Path, runtime: Handle) -> Stores {
        Stores {
            host: host.to_path_buf(),
            runtime,
            tasks: TaskTracker::new(),
            stop: CancellationToken::new(),
            open: Mutex::default(),
            say: Box::new(|line| tracing::warn!("{line}")),
        }
    }

    /// The same stores, what fails of them said through `say`: the host
    /// process's, which writes it on its log and through
    /// `tracing::warn!`.
    pub fn saying(mut self, say: impl Fn(&str) + Send + Sync + 'static) -> Stores {
        self.say = Box::new(say);
        self
    }

    /// Says `line`, a failure of a store, once.
    pub fn say(&self, line: &str) {
        (self.say)(line)
    }

    /// The folder of `drive`'s store.
    pub fn folder(&self, drive: &Drive) -> PathBuf {
        self.host
            .join(weir_resident::store::STORES)
            .join(drive.store())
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
        let inputs: Vec<EventInput> = events.into_iter().map(EventInput::from).collect();
        Ok(self.runtime.block_on(store.commit(inputs))?)
    }

    /// `drive`'s store, opened where it is not.
    fn store(&self, drive: &Drive) -> Result<Arc<OpenStore>> {
        let mut open = self.open.lock().expect("no thread panics holding it");
        if let Some(store) = open.get(drive) {
            return Ok(store.clone());
        }
        let opening = Opening::new(&self.host, STORE, drive.id(), tables::schema());
        let store = Arc::new(self.runtime.block_on(weir_resident::store::open(
            opening,
            &self.tasks,
            self.stop.clone(),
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
        let leader = self.leader(drive)?;
        Ok(leader.query(sql)?)
    }

    /// The events of `drive`'s store, in its event log's order, each by its
    /// name and its arguments, the store opened where it is not.
    pub fn events(&self, drive: &Drive) -> Result<Vec<(String, serde_json::Value)>> {
        let leader = self.leader(drive)?;
        let db = leader.db().lock().expect("no thread panics holding it");
        Ok(db
            .query_events(&Default::default())?
            .into_iter()
            .map(|event| (event.name, event.args))
            .collect())
    }

    /// The leader of `drive`'s store, opened where it is not.
    fn leader(&self, drive: &Drive) -> Result<livestore_sync::Leader> {
        self.store(drive)?
            .leader()
            .ok_or_else(|| anyhow!("the store {} is shut", drive.store()))
    }

    /// Shuts each store opened, once its commits have returned, then waits
    /// for every store's end on the tracker: what the host process does
    /// before it ends or hands over, after every task's last round, so the
    /// process after it finds every event committed.
    pub async fn shut(&self) {
        let stores = std::mem::take(&mut *self.open.lock().expect("no thread panics holding it"));
        for store in stores.values() {
            store.shut().await;
        }
        drop(stores);
        self.tasks.close();
        self.tasks.wait().await;
        self.tasks.reopen();
    }
}

impl Drop for Stores {
    /// Stores dropped end every store still open, so each lock goes.
    fn drop(&mut self) {
        self.stop.cancel();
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

    /// Spec "A submission with no drive goes to the drive local": each
    /// drive's store is `sluice_<drive>`, in the host process's folder,
    /// opened at its first commit, and again at a commit after a shut.
    #[test]
    fn the_store_of_a_drive_is_sluice_and_the_drive_in_the_host_folder() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Stores::new(host.path(), runtime.handle().clone());
        assert_eq!(Drive::local().store(), "sluice_local");
        for drive in [Drive::local(), Drive::named("d1")] {
            let folder = host.path().join(format!("stores/sluice_{drive}"));
            assert_eq!(stores.folder(&drive), folder);
            assert!(!folder.exists(), "a store is opened at its first commit");
            stores.commit(&drive, vec![landed("o/r")]).unwrap();
            assert!(folder.join("eventlog.db").is_file(), "{drive}");
            assert!(folder.join("leader.lock").is_file(), "{drive}");
        }
        runtime.block_on(stores.shut());
        stores
            .commit(&Drive::local(), vec![landed("o/r")])
            .expect("a shut store opens again at its next commit");
        runtime.block_on(stores.shut());
    }

    /// Spec "A hand-over keeps every event": a store shut and opened again,
    /// as the stores open it, holds every event committed before.
    #[test]
    fn a_store_reopened_holds_what_was_committed() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Stores::new(host.path(), runtime.handle().clone());
        stores
            .commit(&Drive::named("d1"), vec![landed("o/a"), landed("o/b")])
            .unwrap();
        runtime.block_on(stores.shut());
        drop(stores);

        let reopened = Stores::new(host.path(), runtime.handle().clone());
        let rows = reopened
            .rows(
                &Drive::named("d1"),
                "select repository from landings order by repository",
            )
            .unwrap();
        let repositories: Vec<&str> = rows
            .iter()
            .map(|row| row["repository"].as_str().unwrap())
            .collect();
        assert_eq!(repositories, ["o/a", "o/b"]);
        runtime.block_on(reopened.shut());
    }

    /// Design decision 4: a store's folder keeps its client id, one made
    /// at its first opening, or one written there before, which every
    /// opening after takes; and while it is open its lock refuses a
    /// second leader.
    #[test]
    fn a_stores_folder_keeps_its_client_id() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Stores::new(host.path(), runtime.handle().clone());
        stores.commit(&Drive::local(), vec![landed("o/r")]).unwrap();
        let file = stores.folder(&Drive::local()).join("client-id");
        let made = std::fs::read_to_string(&file).unwrap();
        assert_eq!(made.trim().len(), 32, "{made:?}");

        let second = Stores::new(host.path(), runtime.handle().clone());
        let held = second
            .commit(&Drive::local(), vec![landed("o/r")])
            .unwrap_err();
        assert!(format!("{held:#}").contains("another leader"), "{held:#}");
        runtime.block_on(stores.shut());

        second.commit(&Drive::local(), vec![landed("o/r")]).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), made);
        runtime.block_on(second.shut());

        let kept = stores.folder(&Drive::named("d1"));
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("client-id"), "deneb\n").unwrap();
        stores
            .commit(&Drive::named("d1"), vec![landed("o/r")])
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(kept.join("client-id")).unwrap(),
            "deneb\n"
        );
        runtime.block_on(stores.shut());
    }
}
