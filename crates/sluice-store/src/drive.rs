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
//!
//! A drive's store syncs with its object in the cloud while an account's
//! `host.toml` in flume's accounts folder names the drive, and has no
//! backend otherwise (the proposed
//! `a-store-syncs-with-its-object-while-host-toml-names-its-drive` and
//! `a-hosts-attachment-lies-in-flumes-configuration-folder`; design
//! decision 5 of `sluices-store-syncs-a-landing-live`). The drive `local`
//! never syncs, and reads no `host.toml`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Result};
use livestore_schema::EventInput;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use weir_attach::{read_attachment, HostKey, KeyError, KeyName, KeyStore, Words};
use weir_resident::store::{OpenStore, Opening};
use weir_resident::sync::{Attached, AttachedTokens, Backend};

use crate::tables;
use crate::written::Event;

/// The name of sluice's store, which each drive's store is named by.
pub const STORE: &str = "sluice";

/// The first word of host calls version 1, as flume's attach names it.
pub const HOST_CALLS_WORD: &str = "boomdrive";

/// The scheme of host calls version 1's header, as flume's attach names
/// it.
pub const HOST_CALLS_SCHEME: &str = "BoomdriveHost";

/// The file of each account's folder that attaches the host to it.
pub const HOST_TOML: &str = "host.toml";

/// The words of host calls version 1, by which a store's sync asks the
/// cloud for its tokens.
pub fn host_calls() -> Words {
    Words::new(HOST_CALLS_WORD, HOST_CALLS_SCHEME).expect("host calls version 1's words are words")
}

/// The host's credential store, reached through
/// `weir_attach::credential_store` at each ask and at no other time: only
/// a store's sync that asks for a token reads it, so no opening, and no
/// store with no backend, does.
pub struct HostCredentials;

impl KeyStore for HostCredentials {
    fn keep(&self, name: &KeyName, key: &HostKey) -> Result<(), KeyError> {
        weir_attach::credential_store()?.keep(name, key)
    }

    fn read(&self, name: &KeyName) -> Result<Option<HostKey>, KeyError> {
        weir_attach::credential_store()?.read(name)
    }
}

/// Where the host's attachments lie, and what signs a store's sync tokens:
/// flume's accounts folder, each account's `host.toml` in a folder of its
/// own, the store that keeps each host's key, and the calls' words.
#[derive(Clone)]
pub struct Accounts {
    pub folder: PathBuf,
    pub keys: Arc<dyn KeyStore + Send + Sync>,
    pub words: Words,
}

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
    accounts: Option<Accounts>,
    runtime: Handle,
    tasks: TaskTracker,
    stop: CancellationToken,
    open: Mutex<BTreeMap<Drive, Arc<OpenStore>>>,
    say: Box<dyn Fn(&str) + Send + Sync>,
}

impl Stores {
    /// The stores kept under `host/stores/`, `host` the host process's
    /// folder, each booted on `runtime`, reading no `host.toml`: a host
    /// that was never attached. What fails of them is said through
    /// `tracing::warn!`.
    pub fn new(host: &Path, runtime: Handle) -> Stores {
        Stores {
            host: host.to_path_buf(),
            accounts: None,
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

    /// The same stores, each drive's but `local`'s synced while a
    /// `host.toml` of `accounts` names it.
    pub fn attached(mut self, accounts: Accounts) -> Stores {
        self.accounts = Some(accounts);
        self
    }

    /// What attaches `drive`'s store: the first `<account>/host.toml` of the
    /// accounts folder, in the order of the accounts' ids, that reads and
    /// names the drive, with the tokens its key signs; none where no file
    /// names it and every file reads, or for `local`, or with no accounts
    /// folder. Where none that reads names it and a file does not read, it
    /// fails naming each such file and its refusals: weir's rule that a
    /// `host.toml` that does not read refuses the opening, kept for the
    /// files that could name the drive.
    pub fn attachment(&self, drive: &Drive) -> Result<Option<Attached>> {
        Ok(self.attaching(drive)?.map(|(attached, _)| attached))
    }

    /// [`Stores::attachment`], beside the backend it gives the drive's
    /// store: the cloud's object at its `host.toml`'s origin, or none.
    fn attaching(&self, drive: &Drive) -> Result<Option<(Attached, Backend)>> {
        let Some(accounts) = self.accounts.as_ref().filter(|_| *drive != Drive::local()) else {
            return Ok(None);
        };
        let mut folders: Vec<PathBuf> = match std::fs::read_dir(&accounts.folder) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.is_dir())
                .collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => bail!(
                "the accounts folder {} could not be read: {error}",
                accounts.folder.display()
            ),
        };
        folders.sort();
        let mut unread = Vec::new();
        for folder in folders {
            let path = folder.join(HOST_TOML);
            match read_attachment(&path) {
                Ok(Some(attachment)) if attachment.drives.iter().any(|d| d.id == drive.id()) => {
                    let tokens =
                        AttachedTokens::new(&path, accounts.keys.clone(), accounts.words.clone());
                    let backend = Backend::Cloud {
                        origin: attachment.cloud_origin,
                    };
                    let attached = Attached {
                        host_toml: path,
                        tokens: Arc::new(tokens),
                    };
                    return Ok(Some((attached, backend)));
                }
                Ok(_) => {}
                Err(error) => unread.push(error.to_string()),
            }
        }
        match unread.is_empty() {
            true => Ok(None),
            false => bail!(
                "no host.toml that reads names the drive {drive}, so its store {} stays closed: {}",
                drive.store(),
                unread.join("; ")
            ),
        }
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
    ///
    /// For a drive other than `local`, each call reads the backend that the
    /// accounts' `host.toml` give the drive, and where it differs from the
    /// open store's, shuts the store and opens it again with the new one,
    /// so a host that attaches, or a drive that a `host.toml` adds or drops,
    /// takes effect at the drive's next commit, with no restart. A
    /// `host.toml` that does not read, where none that reads names the
    /// drive, shuts the store and fails the call. A store whose shut
    /// returns with LiveStore's lock still held fails the call where it
    /// would open again, and is said where it only shuts, so no second
    /// store opens on a held lock. `weir-resident` fixes a
    /// store's backend while it is open, so this check is sluice's; flume
    /// meets the same need, and where it does, the check moves into
    /// `weir-resident`, one owner that both call (design decision 6 of
    /// `sluices-store-syncs-a-landing-live`).
    fn store(&self, drive: &Drive) -> Result<Arc<OpenStore>> {
        let mut open = self.open.lock().expect("no thread panics holding it");
        let attaching = match *drive == Drive::local() {
            true => Ok(None),
            false => self.attaching(drive),
        };
        let attaching = match attaching {
            Ok(attaching) => attaching,
            Err(error) => {
                if let Some(store) = open.remove(drive) {
                    if let Err(held) = self.runtime.block_on(store.shut()) {
                        (self.say)(&held.to_string());
                    }
                }
                return Err(error);
            }
        };
        let backend = attaching
            .as_ref()
            .map_or(Backend::None, |(_, backend)| backend.clone());
        if let Some(store) = open.get(drive) {
            if *store.backend() == backend {
                return Ok(store.clone());
            }
            let store = open.remove(drive).expect("just found");
            self.runtime.block_on(store.shut())?;
        }
        let mut opening = Opening::new(&self.host, STORE, drive.id(), tables::schema());
        opening.attached = attaching.map(|(attached, _)| attached);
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

    /// The backend of `drive`'s store, opened where it is not.
    pub fn backend(&self, drive: &Drive) -> Result<Backend> {
        Ok(self.store(drive)?.backend().clone())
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
    /// process after it finds every event committed. A store whose end
    /// let its lock go with LiveStore's still held is said.
    pub async fn shut(&self) {
        let stores = std::mem::take(&mut *self.open.lock().expect("no thread panics holding it"));
        for store in stores.values() {
            if let Err(held) = store.shut().await {
                (self.say)(&held.to_string());
            }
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
    use weir_attach::{write_attachment, Attachment, HostKey, KeyError, KeyName, Origin};

    use super::*;
    use crate::events::v1;

    /// A store of hosts' keys in memory, so no test reads the host's
    /// credential store.
    #[derive(Default)]
    pub(crate) struct MemoryKeys(Mutex<BTreeMap<String, HostKey>>);

    impl KeyStore for MemoryKeys {
        fn keep(&self, name: &KeyName, key: &HostKey) -> Result<(), KeyError> {
            self.0
                .lock()
                .unwrap()
                .insert(name.account().to_string(), key.clone());
            Ok(())
        }

        fn read(&self, name: &KeyName) -> Result<Option<HostKey>, KeyError> {
            Ok(self.0.lock().unwrap().get(name.account()).cloned())
        }
    }

    /// An origin of this machine that refuses every connection.
    const REFUSING: &str = "http://127.0.0.1:9";

    /// Writes the account `account`'s `host.toml` in `accounts`, attaching
    /// the host to the cloud at `origin` for `drives`; its path.
    pub(crate) fn attach(accounts: &Path, account: &str, origin: &str, drives: &[&str]) -> PathBuf {
        let folder = accounts.join(account);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(HOST_TOML);
        let attachment = Attachment {
            host_id: "hst-21fe31dfa154a261626bf854046fd227".into(),
            account_id: account.into(),
            cloud_origin: Origin::of_address(origin).unwrap(),
            drives: drives
                .iter()
                .map(|id| weir_attach::Drive {
                    id: id.to_string(),
                    name: None,
                })
                .collect(),
            tools: Default::default(),
        };
        write_attachment(&path, &attachment).unwrap();
        path
    }

    /// The stores of a scratch host folder, attached through the accounts
    /// folder `accounts`, with keys in memory.
    fn attached(host: &Path, accounts: &Path, runtime: &tokio::runtime::Runtime) -> Stores {
        Stores::new(host, runtime.handle().clone()).attached(Accounts {
            folder: accounts.to_path_buf(),
            keys: Arc::new(MemoryKeys::default()),
            words: host_calls(),
        })
    }

    fn cloud(origin: &str) -> Backend {
        Backend::Cloud {
            origin: Origin::of_address(origin).unwrap(),
        }
    }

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

    /// Spec "A drive's store syncs while an account's host.toml names its
    /// drive": a drive that an account's `host.toml` names has the cloud's
    /// object at its origin as its store's backend.
    #[test]
    fn a_drive_that_host_toml_names_has_the_clouds_backend() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (host, accounts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let path = attach(accounts.path(), "acct-1", REFUSING, &["d0", "d1"]);
        let stores = attached(host.path(), accounts.path(), &runtime);
        let given = stores.attachment(&Drive::named("d1")).unwrap().unwrap();
        assert_eq!(given.host_toml, path);
        assert_eq!(
            stores.backend(&Drive::named("d1")).unwrap(),
            cloud(REFUSING)
        );
        stores
            .commit(&Drive::named("d1"), vec![landed("o/r")])
            .unwrap();
        runtime.block_on(stores.shut());
    }

    /// Spec "A drive that no host.toml names": a drive that no account's
    /// `host.toml` names, or a host with no accounts folder, or stores
    /// given none, has no backend.
    #[test]
    fn a_drive_that_no_host_toml_names_has_no_backend() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (host, accounts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        attach(accounts.path(), "acct-1", REFUSING, &["d0"]);
        let d1 = Drive::named("d1");
        for stores in [
            attached(host.path(), accounts.path(), &runtime),
            attached(host.path(), &accounts.path().join("none"), &runtime),
            Stores::new(host.path(), runtime.handle().clone()),
        ] {
            assert!(stores.attachment(&d1).unwrap().is_none());
            assert_eq!(stores.backend(&d1).unwrap(), Backend::None);
            stores.commit(&d1, vec![landed("o/r")]).unwrap();
            runtime.block_on(stores.shut());
        }
    }

    /// The drive `local` never syncs, and reads no `host.toml`: not one
    /// that names it, and not one that does not read.
    #[test]
    fn local_reads_no_host_toml() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (host, accounts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        attach(accounts.path(), "acct-1", REFUSING, &["local"]);
        std::fs::create_dir_all(accounts.path().join("acct-2")).unwrap();
        std::fs::write(accounts.path().join("acct-2/host.toml"), "not [toml").unwrap();
        let stores = attached(host.path(), accounts.path(), &runtime);
        assert!(stores.attachment(&Drive::local()).unwrap().is_none());
        stores.commit(&Drive::local(), vec![landed("o/r")]).unwrap();
        assert_eq!(stores.backend(&Drive::local()).unwrap(), Backend::None);
        runtime.block_on(stores.shut());
    }

    /// Where several accounts' `host.toml` name the drive, the first in
    /// the order of the accounts' ids gives it.
    #[test]
    fn the_first_account_that_names_the_drive_gives_it() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (host, accounts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        attach(accounts.path(), "acct-c", "http://127.0.0.1:7", &["d1"]);
        attach(accounts.path(), "acct-a", "http://127.0.0.1:5", &["d0"]);
        let first = attach(accounts.path(), "acct-b", REFUSING, &["d1"]);
        let stores = attached(host.path(), accounts.path(), &runtime);
        let given = stores.attachment(&Drive::named("d1")).unwrap().unwrap();
        assert_eq!(given.host_toml, first);
        assert_eq!(
            stores.backend(&Drive::named("d1")).unwrap(),
            cloud(REFUSING)
        );
        runtime.block_on(stores.shut());
    }

    /// Spec "A host.toml that does not read holds a drive's store closed":
    /// where no `host.toml` that reads names the drive and one does not
    /// read, the store does not open, the commit fails naming the file and
    /// the store, and the next commit tries again. A `host.toml` that reads
    /// and names the drive opens it all the same.
    #[test]
    fn a_host_toml_that_does_not_read_opens_no_store() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (host, accounts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        attach(accounts.path(), "acct-1", REFUSING, &["d0"]);
        let later = accounts.path().join("acct-2/host.toml");
        std::fs::create_dir_all(later.parent().unwrap()).unwrap();
        let text = std::fs::read_to_string(accounts.path().join("acct-1/host.toml"))
            .unwrap()
            .replace("weir-attachment/1", "weir-attachment/2");
        std::fs::write(&later, &text).unwrap();
        let stores = attached(host.path(), accounts.path(), &runtime);
        let d1 = Drive::named("d1");
        let failed = format!("{:#}", stores.commit(&d1, vec![landed("o/r")]).unwrap_err());
        for named in [later.display().to_string(), "sluice_d1".to_string()] {
            assert!(failed.contains(&named), "{named} in {failed}");
        }
        assert!(!stores.folder(&d1).exists(), "no store of d1 opened");
        let failed = stores.commit(&d1, vec![landed("o/r")]).unwrap_err();
        assert!(
            format!("{failed:#}").contains("weir-attachment/2"),
            "{failed:#}"
        );

        attach(accounts.path(), "acct-0", REFUSING, &["d1"]);
        stores.commit(&d1, vec![landed("o/r")]).unwrap();
        assert_eq!(stores.backend(&d1).unwrap(), cloud(REFUSING));
        runtime.block_on(stores.shut());
    }

    /// Spec "The host attaches while sluice host runs": a drive's store
    /// open with no backend takes the cloud's object as its backend at its
    /// first commit after a `host.toml` names the drive, and holds the
    /// events committed before and after.
    #[test]
    fn a_store_takes_its_new_backend_at_its_next_commit() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (host, accounts) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let stores = attached(host.path(), accounts.path(), &runtime);
        let d1 = Drive::named("d1");
        stores.commit(&d1, vec![landed("o/a")]).unwrap();
        assert_eq!(stores.backend(&d1).unwrap(), Backend::None);

        attach(accounts.path(), "acct-1", REFUSING, &["d1"]);
        stores.commit(&d1, vec![landed("o/b")]).unwrap();
        assert_eq!(stores.backend(&d1).unwrap(), cloud(REFUSING));
        let rows = stores
            .rows(&d1, "select repository from landings order by repository")
            .unwrap();
        let repositories: Vec<&str> = rows
            .iter()
            .map(|row| row["repository"].as_str().unwrap())
            .collect();
        assert_eq!(repositories, ["o/a", "o/b"]);
        runtime.block_on(stores.shut());
    }
}
