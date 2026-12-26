//! Each drive's store on the host, which sluice host alone opens.
//!
//! A submission's events go to the store of the drive its submit named,
//! and a submission that named none to the host's own drive, `local`
//! (`a-submissions-drive-is-the-one-its-caller-names` and
//! `a-host-that-is-not-attached-serves-one-drive-named-local`). Each store
//! opens through weir's one way for a tool to open its store for a drive
//! (`a-tool-opens-its-store-for-a-drive-through-weir-resident`): named by
//! the store's name, an underscore and the drive's id
//! (`a-store-of-a-drive-is-named-by-its-store-and-its-drive`), and kept in
//! the host process's folder, `stores/sluice_<drive>/`, whose
//! `leader.lock` keeps one leader beside the process's `host/lock`, and
//! whose `client-id` keeps its client id.
//!
//! A drive's store syncs with its object in the cloud while an account's
//! `host.toml` in flume's accounts folder names the drive and lists
//! `sluice` among the drive's stores, and has no backend otherwise: a drive
//! whose table lists no stores keeps its store on the host alone
//! (`a-store-syncs-with-its-object-while-host-toml-names-its-drive` and
//! `a-hosts-attachment-lies-in-flumes-configuration-folder`). The first
//! `host.toml`, in the order of the accounts' ids, that reads and names
//! the drive gives its backend
//! (`a-drives-store-syncs-through-the-first-accounts-host-toml-that-names-it`).
//! The drive `local` never syncs, and reads no `host.toml`.
//!
//! Beside each drive's store, sluice keeps its store of the host,
//! `sluice_host` in `stores/sluice_host/`, which holds the host's own
//! facts, each worktree's claim among them
//! (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`). It
//! belongs to no drive: it opens through weir's same one way, with
//! [`HOST`] in the place of a drive's id
//! (`a-tool-opens-its-store-for-a-drive-through-weir-resident@fc50793fcba9`),
//! but with no attachment, so it reads no `host.toml`, whatever drives the
//! host's files name, has no backend, and never syncs
//! (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
//!
//! sluice host serves the store of each drive that a `host.toml` names
//! from its start, not only from its first commit, so the cloud's ask of a
//! preview reaches it (`flume-host-serves-each-drive-an-attachment-or-a-held-place-names`
//! is flume's rule for its own store, held here for sluice's); each such
//! drive is served with the host's id that its `host.toml` gives, which
//! the asks name. A watch of a served drive's open asks follows their rows
//! and wakes on each commit and each minute
//! (`a-wait-follows-one-things-rows-and-wakes-on-its-commits-and-each-minute`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use livestore::live_queries::Decoder;
use livestore::{query_db, DbQueryDef, QueryInput};
use livestore_schema::{EventInput, SqlValue};
use serde::Deserialize;
use tokio::runtime::Handle;
use tokio_util::sync::CancellationToken;
use weir_attach::{
    read_attachment, Attachment, CallLabels, HostKey, KeyError, KeyName, KeyStore, Runs,
};
use weir_bounded::Halt;
use weir_resident::check::{check, Fields, Spoken};
use weir_resident::store::{Build, Folders, OpenStore, Opening};
use weir_resident::sync::{Attached, AttachedTokens, Backend};
use weir_resident::tasks::Tasks;
use weir_resident::wait::{Ended, Watch};

use crate::{host_events, identifiers, tables};
use weir_resident::queues::Tables;

use crate::files::HostFiles;
use crate::live::{self, Links, Live, Tells};
use crate::news::{News, Told};
use crate::previewed::{lacking, reason, say, Act, OfPreview, Says};
use crate::queues::{BranchQueues, Clock};
use crate::state::{locked, Memory};
use sluice_core::preview::{shown, Keeps};
use sluice_events::{v8, Event};
use sluice_seams::{PreviewEnd, PreviewPlace};

/// The name of sluice's store, which each drive's store is named by.
pub const STORE: &str = "sluice";

/// How long the stores' own tasks get to end, once each store is shut.
pub const STOPS_WITHIN: Duration = Duration::from_secs(10);

/// The word that sluice's store of the host takes in the place of a
/// drive's id, so that its name is `sluice_host`. The store of the host
/// belongs to no drive, reads no `host.toml` and never syncs
/// (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`,
/// `a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
pub const HOST: &str = "host";

/// sluice's store as the cloud speaks it, against which weir checks each
/// event before it commits it: the names of the events it offers, the
/// check weir writes for them, and no event that names its maker
/// (`a-tool-opens-its-store-for-a-drive-through-weir-resident`). The
/// versions are those of the published set that `devenv.yaml` pins, as the
/// Rust weir writes from it lists them
/// (`a-tool-builds-each-schema-only-from-its-pinned-set`): each is one the
/// cloud speaks (`each-tool-offers-only-schema-versions-the-cloud-speaks`),
/// since the set's `marks.json` marks it stable.
pub const SPOKEN: Spoken = Spoken {
    names: sluice_events::NAMES,
    check: sluice_events::check,
    makers: &[],
};

/// The fields that hold an identifier, those of `OLDER` with them.
static IDENTIFIERS: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| identifiers::with(OLDER));

/// The fields of the older events that hold one: a digest, a key, a signature
/// or a test's name.
const OLDER: &[(&str, &str)] = &[
    ("v1.Blamed", "/branch"),
    ("v1.Combined", "/branch"),
    ("v1.Judged", "/branch"),
    ("v1.Landed", "/branch"),
    ("v1.Submitted", "/branch"),
    ("v4.Confirmation", "/key"),
    ("v4.Confirmation", "/reader"),
    ("v4.Delivery", "/key"),
    ("v4.Delivery", "/readers/*"),
    ("v4.Handover", "/key"),
    ("v4.Handover", "/reader"),
    ("v4.Known", "/reader"),
    ("v5.WorktreeClaimed", "/branch"),
    ("v5.WorktreeClaimed", "/socket"),
    ("v5.WorktreeClaimed", "/worktree"),
    ("v5.WorktreeReleased", "/socket"),
    ("v5.WorktreeReleased", "/worktree"),
    ("v7.QuarantinedTestRan", "/branch"),
    ("v7.QuarantinedTestRan", "/task"),
    ("v7.QuarantinedTestRan", "/test"),
    ("v7.TestFlaky", "/branch"),
    ("v7.TestFlaky", "/task"),
    ("v7.TestFlaky", "/test"),
    ("v7.TestQuarantined", "/approvals/*/signature"),
    ("v7.TestQuarantined", "/task"),
    ("v7.TestQuarantined", "/test"),
    ("v7.TestReleased", "/task"),
    ("v7.TestReleased", "/test"),
];

/// What sluice says of the fields of a drive's events: none holds a path of
/// this computer, since every copy of the store gets them.
pub(crate) fn fields() -> Fields {
    Fields {
        identifiers: &IDENTIFIERS,
        ..Fields::default()
    }
}

/// What it says of those of the store of the host, which never leaves this
/// computer: a submitter's clone and worktree, and a claimed worktree, are
/// paths.
pub(crate) fn host_fields() -> Fields {
    Fields {
        paths: &[
            ("v5.WorktreeClaimed", "/socket"),
            ("v5.WorktreeClaimed", "/worktree"),
            ("v5.WorktreeReleased", "/socket"),
            ("v5.WorktreeReleased", "/worktree"),
        ],
        ..fields()
    }
}

/// The first word of host calls version 1, as flume's attach names it.
pub const HOST_CALLS_WORD: &str = "boomdrive";

/// The scheme of host calls version 1's header, as flume's attach names
/// it.
pub const HOST_CALLS_SCHEME: &str = "BoomdriveHost";

/// The folders sluice gives weir at each opening: the host process's folder
/// `host` as both its data folder and its state folder, so the store of the
/// host and of every drive, synced or not, lies in `host/stores/`, where
/// sluice has always kept it. sluice keeps no store in its data folder yet,
/// as `a-history-that-only-its-host-holds-lives-in-the-data-folder` asks of
/// a store with no backend.
pub fn store_folders(host: &Path) -> Folders {
    Folders {
        data: host.to_path_buf(),
        state: host.to_path_buf(),
    }
}

/// The file of each account's folder that attaches the host to it.
pub const HOST_TOML: &str = "host.toml";

/// The words of host calls version 1, by which a store's sync asks the
/// cloud for its tokens.
pub fn host_calls() -> CallLabels {
    CallLabels::new(HOST_CALLS_WORD, HOST_CALLS_SCHEME)
        .expect("host calls version 1's words are words")
}

/// The host's credential store, reached through
/// `weir_attach::credential_store` at each ask and at no other time: only
/// a store's sync that asks for a token reads it, so no opening, and no
/// store with no backend, does. It is read through the host process's
/// children, so a read is one of them and ends with it
/// (`no-wait-on-another-tool-holds-a-resident-past-its-bounds`).
pub struct HostCredentials {
    runs: Arc<dyn Runs>,
}

impl HostCredentials {
    /// The host's credential store, each read of which runs its program
    /// through `runs`.
    pub fn new(runs: Arc<dyn Runs>) -> HostCredentials {
        HostCredentials { runs }
    }
}

impl KeyStore for HostCredentials {
    /// sluice keeps no host's key: flume does, as it attaches the host.
    fn keep(&self, _: &KeyName, _: &HostKey) -> Result<(), KeyError> {
        Err(KeyError::Store {
            run: "keeping a host's key".into(),
            why: "sluice reads the key that flume keeps, and keeps none".into(),
        })
    }

    fn read<'a>(&'a self, name: &'a KeyName, halt: &'a Halt) -> KeyRead<'a> {
        Box::pin(async move {
            weir_attach::credential_store(self.runs.clone(), halt)
                .await?
                .read(name, halt)
                .await
        })
    }
}

/// A read of a host's key.
pub type KeyRead<'a> =
    Pin<Box<dyn Future<Output = std::result::Result<Option<HostKey>, KeyError>> + Send + 'a>>;

/// Where the host's attachments lie, and what signs a store's sync tokens
/// and a repository's forge tokens: flume's accounts folder, each account's
/// `host.toml` in a folder of its own, the store that keeps each host's
/// key, and the calls' words.
#[derive(Clone)]
pub struct Accounts {
    pub folder: PathBuf,
    pub keys: Arc<dyn KeyStore + Send + Sync>,
    pub words: CallLabels,
}

/// The top-level table of an account's `host.toml` in which flume host
/// keeps each drive's registered repositories, keyed by the drive's id
/// (`flume-host-keeps-each-drives-registered-repositories-in-host-toml`).
pub const REGISTERED_REPOSITORIES: &str = "registered_repositories";

/// The `host.toml` through which the cloud is asked for a repository's
/// forge token, whose key signs the ask
/// (`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account`).
#[derive(Clone, Debug, PartialEq)]
pub struct Holding {
    pub host_toml: PathBuf,
    pub attachment: Attachment,
    /// The drive of the file that holds the repository.
    pub drive: String,
    /// The repository's name now, as the drive registers it, or as it was
    /// asked for where the file holds no word of it.
    pub name: String,
    /// Whether the file says the drive registers the repository; `false`
    /// where the file holds no word of the drive's repositories, which the
    /// cloud has not sent, so the cloud judges the ask.
    pub registers: bool,
}

/// A repository that a `host.toml` registers to a drive its `drives` names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registration {
    /// The file that registers it.
    pub host_toml: PathBuf,
    /// Its name now, `<owner>/<name>`.
    pub name: String,
    /// Its earlier names, in the file's order.
    pub was: Vec<String>,
}

/// A `host.toml` that does not read, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub host_toml: PathBuf,
    pub why: String,
}

/// Each file of a folder that reads, by its path, beside each that does
/// not.
type Files = (Vec<(PathBuf, Attachment)>, Vec<Unread>);

impl Accounts {
    /// Each `<account>/host.toml` of the accounts folder that reads, in the
    /// order of the accounts' ids, by its path, beside the refusals of each
    /// that does not read; none where the folder is not there.
    pub fn attachments(&self) -> Result<(Vec<(PathBuf, Attachment)>, Vec<String>)> {
        let (read, unread) = self.files()?;
        Ok((read, unread.into_iter().map(|u| u.why).collect()))
    }

    /// [`Accounts::attachments`], each refusal with its file's path.
    fn files(&self) -> Result<Files> {
        let mut folders: Vec<PathBuf> = match std::fs::read_dir(&self.folder) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| path.is_dir())
                .collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Default::default())
            }
            Err(error) => bail!(
                "the accounts folder {} could not be read: {error}",
                self.folder.display()
            ),
        };
        folders.sort();
        let (mut read, mut unread) = (Vec::new(), Vec::new());
        for folder in folders {
            let path = folder.join(HOST_TOML);
            match read_attachment(&path) {
                Ok(Some(attachment)) => read.push((path, attachment)),
                Ok(None) => {}
                Err(error) => unread.push(Unread {
                    why: error.to_string(),
                    host_toml: path,
                }),
            }
        }
        Ok((read, unread))
    }

    /// Each repository that a `host.toml` registers to a drive its `drives`
    /// names, in the order of the accounts' ids, each file's drives and each
    /// drive's repositories, beside each file that does not read. A drive
    /// whose repositories the cloud has not sent registers none.
    pub fn registrations(&self) -> Result<(Vec<Registration>, Vec<Unread>)> {
        let (read, unread) = self.files()?;
        let mut all = Vec::new();
        for (host_toml, attachment) in &read {
            for drive in &attachment.drives {
                let given = registered(attachment, &drive.id).unwrap_or_default();
                all.extend(given.into_iter().map(|(name, was)| Registration {
                    host_toml: host_toml.clone(),
                    name,
                    was,
                }));
            }
        }
        Ok((all, unread))
    }

    /// The `host.toml` whose drive holds `repository`, `<owner>/<name>` in
    /// any case, beside the refusals of each file that does not read: the
    /// first, in the order of the accounts' ids, whose
    /// `registered_repositories` gives a drive that its `drives` names the
    /// repository; else the first that names a drive whose repositories it
    /// holds no word of, which the cloud has not sent; else none. A drive's
    /// repositories are the array of their names, as flume host writes
    /// them, or a table of each name to its GitHub id and its earlier names
    /// `was`, each of which names the repository too
    /// (`the-host-link-carries-each-repositorys-id-and-earlier-names`).
    pub fn holding(&self, repository: &str) -> Result<(Option<Holding>, Vec<String>)> {
        let (read, unread) = self.attachments()?;
        let mut unsent = None;
        for (host_toml, attachment) in read {
            for drive in &attachment.drives {
                let given = registered(&attachment, &drive.id);
                let known = given.is_some();
                let named = given.into_iter().flatten().find(|(name, was)| {
                    std::iter::once(name)
                        .chain(was)
                        .any(|n| n.eq_ignore_ascii_case(repository))
                });
                match named {
                    Some((name, _)) => {
                        let drive = drive.id.clone();
                        let holding = Holding {
                            host_toml,
                            attachment,
                            drive,
                            name,
                            registers: true,
                        };
                        return Ok((Some(holding), unread));
                    }
                    None if known => {}
                    None => {
                        unsent.get_or_insert_with(|| Holding {
                            host_toml: host_toml.clone(),
                            attachment: attachment.clone(),
                            drive: drive.id.clone(),
                            name: repository.into(),
                            registers: false,
                        });
                    }
                }
            }
        }
        Ok((unsent, unread))
    }
}

/// Each repository that `attachment`'s `registered_repositories` gives the
/// drive `drive`: its name, and its earlier names; none where the table
/// gives the drive no value it reads.
fn registered(attachment: &Attachment, drive: &str) -> Option<Vec<(String, Vec<String>)>> {
    let value = attachment
        .tools
        .get(REGISTERED_REPOSITORIES)?
        .as_table()?
        .get(drive)?;
    if let Some(names) = value.as_array() {
        return names
            .iter()
            .map(|name| Some((name.as_str()?.to_owned(), Vec::new())))
            .collect();
    }
    let given = value.as_table()?.iter().map(|(name, about)| {
        let was = about.get("was").and_then(|was| was.as_array());
        let was = was
            .into_iter()
            .flatten()
            .filter_map(|earlier| earlier.as_str().map(str::to_owned))
            .collect();
        (name.clone(), was)
    });
    Some(given.collect())
}

/// A drive, by its id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Drive(String);

impl Drive {
    /// The drive of a host that is not attached: the host's own, and the
    /// drive of a submission that names none.
    pub fn local() -> Drive {
        Drive(sluice_core::deliveries::LOCAL.into())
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

/// What a store of [`Stores`] is of: the host itself, whose store belongs
/// to no drive, reads no `host.toml` and never syncs
/// (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`),
/// or a drive.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Of {
    Host,
    Drive(Drive),
}

impl Of {
    /// The word that names the store after sluice's name: [`HOST`] for the
    /// host, else the drive's id.
    fn id(&self) -> &str {
        match self {
            Of::Host => HOST,
            Of::Drive(drive) => drive.id(),
        }
    }

    /// The store's name: `sluice_host`, or `sluice_<drive>`.
    fn store(&self) -> String {
        format!("{STORE}_{}", self.id())
    }
}

/// sluice's store of the host, `sluice_host`, in
/// `stores/sluice_host/`: the host's own facts, each worktree's claim among
/// them (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`).
/// It belongs to no drive, reads no `host.toml`, whatever drives the
/// host's files name, has no backend and never syncs
/// (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`);
/// it opens through weir-resident as every store does
/// (`a-tool-opens-its-store-for-a-drive-through-weir-resident@fc50793fcba9`).
/// Each call is the call of the same name of a drive's store, and blocks
/// the calling thread as it does.
pub struct HostStore<'a> {
    stores: &'a Stores,
}

impl HostStore<'_> {
    /// Commits `events` to the store of the host, as [`Stores::commit`]
    /// does to a drive's.
    pub fn commit(&self, events: Vec<Event>) -> Result<()> {
        self.stores.commit_of(&Of::Host, events)
    }

    /// Commits `events` of this computer alone to the store of the host, in
    /// one commit.
    pub fn keep(&self, events: Vec<sluice_events::host::Event>) -> Result<()> {
        let inputs = events.iter().map(sluice_events::host::Event::input);
        let inputs = inputs.collect::<Result<Vec<EventInput>, _>>();
        self.stores
            .commit_inputs(&Of::Host, inputs.map_err(|refused| anyhow!("{refused}"))?)
    }

    /// Commits what the store takes of `events`, in one commit: those that it
    /// refuses, and why; an error where it takes nothing now. An event that it refuses for what it says is
    /// refused each time, so it holds back only what follows it of its own
    /// branch. A submitter follows nothing, and nothing follows it.
    pub(crate) fn take(
        &self,
        events: &[sluice_events::host::Event],
    ) -> Result<(Vec<sluice_events::host::Event>, Option<String>)> {
        use sluice_events::host::Event as HostEvent;
        let store = self.stores.store(&Of::Host)?;
        let (spoken, fields) = (host_events::spoken(), host_events::fields(host_fields()));
        let client = store.client_id();
        let mut why = None;
        let mut held = BTreeSet::new();
        // Whether each of them waits.
        let waits = events.iter().map(|event| {
            let place = host_events::place_of(event);
            let alone = matches!(event, HostEvent::SubmitterRecorded(_));
            if !alone && held.contains(&place) {
                return true;
            }
            let (name, args) = (event.name(), event.args());
            let checked = check(&spoken, &fields, None, client, None, name, &args);
            let Err(refused) = checked else {
                return false;
            };
            why = Some(refused.to_string());
            if !alone {
                held.insert(place);
            }
            true
        });
        let waits: Vec<bool> = waits.collect();
        let of = |waiting: bool| {
            let all = events.iter().zip(&waits);
            let of = all.filter(move |(_, waits)| **waits == waiting);
            of.map(|(event, _)| event.clone()).collect::<Vec<_>>()
        };
        self.keep(of(false))?;
        Ok((of(true), why))
    }

    /// The rows `sql` reads from the store of the host, as
    /// [`Stores::rows`] reads a drive's: what `sluice host` reads the
    /// claims by, keeping no copy.
    pub fn rows(&self, sql: &str) -> Result<Vec<serde_json::Map<String, serde_json::Value>>> {
        self.stores.rows_of(&Of::Host, sql)
    }

    /// The events of the store of the host, as [`Stores::events`] gives a
    /// drive's.
    pub fn events(&self) -> Result<Vec<(String, serde_json::Value)>> {
        self.stores.events_of(&Of::Host)
    }

    /// The backend of the store of the host: always [`Backend::None`].
    pub fn backend(&self) -> Result<Backend> {
        self.stores.backend_of(&Of::Host)
    }

    /// The folder of the store of the host, `stores/sluice_host/`.
    pub fn folder(&self) -> PathBuf {
        self.stores.folder_of(&Of::Host)
    }
}

/// An event of a store's log.
pub(crate) struct Logged {
    pub number: u64,
    /// The copy of the store that wrote it, by its client id.
    pub client: String,
    /// The store's order up to it is settled.
    pub settled: bool,
    pub name: String,
    pub args: serde_json::Value,
}

/// A drive that sluice host serves from its start: one that an account's
/// `host.toml` names, with the host's id that the file gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Served {
    pub drive: Drive,
    /// The host's id, `hst-` and 32 hexadecimal digits, as the cloud names
    /// the host for this drive.
    pub host: String,
}

/// The most characters that the words of a decline hold.
pub const ERROR_MESSAGE: usize = 500;

/// An open ask of a preview, as the store's row of it holds it: one with
/// no decline and no end.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct PreviewAsk {
    /// The id the preview is made under.
    pub preview: String,
    /// The id of its `v8.PreviewRequested`.
    pub event_id: String,
    pub repository: String,
    pub branch: String,
    /// Whether the branch is on a remote, as the ask says.
    #[serde(deserialize_with = "flag")]
    pub branch_has_remote: bool,
    pub revision: String,
    pub host: String,
    pub asked_at: String,
    /// The end of the preview's lease.
    pub expires_at: String,
    /// When its stop was asked, where it was.
    pub stop_asked_at: Option<String>,
    /// The id of its `v8.PreviewStopRequested`, where there is one.
    pub stop_event_id: Option<String>,
    /// When its preview started, where it did.
    pub started_at: Option<String>,
}

/// How long a store that refused a preview's event, or that LiveStore shut by
/// itself, twice in a row is left, in seconds; each further time waits twice
/// as long.
const FIRST_WAIT: i64 = 5;

/// The longest such wait, in seconds.
const LONGEST_WAIT: i64 = 600;

/// The refusals in a row of a preview's events, or a store's ends by itself,
/// and when the last was.
#[derive(Clone, Copy, Default)]
struct Refused {
    times: u32,
    at: chrono::DateTime<chrono::Utc>,
}

impl Refused {
    /// One more, at `now`.
    fn again(self, now: chrono::DateTime<chrono::Utc>) -> Refused {
        Refused {
            times: self.times.saturating_add(1),
            at: now,
        }
    }

    /// Whether nothing is tried again yet at `now`: it is at once after the
    /// first in a row, and then after a wait that doubles up to
    /// [`LONGEST_WAIT`]. A clock that goes back ends the wait.
    fn waits(self, now: chrono::DateTime<chrono::Utc>) -> bool {
        if self.times < 2 {
            return false;
        }
        let doubled = FIRST_WAIT.saturating_mul(1 << (self.times - 2).min(16));
        let until = self.at + chrono::TimeDelta::seconds(doubled.min(LONGEST_WAIT));
        (self.at..until).contains(&now)
    }
}

/// A store that LiveStore shut by itself, or that did not open again since.
#[derive(Clone, Default)]
struct Closes {
    ends: Refused,
    why: String,
}

/// A store that LiveStore shut by itself, and that is not opened again yet.
#[derive(Debug)]
struct StillClosed {
    store: String,
    why: String,
}

impl fmt::Display for StillClosed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "LiveStore shut the store {} by itself, and it is opened again in a while: {}",
            self.store, self.why
        )
    }
}

impl std::error::Error for StillClosed {}

/// A release that goes on, until dropped.
pub(crate) struct Releases<'a> {
    stores: &'a Stores,
    preview: String,
}

impl Drop for Releases<'_> {
    fn drop(&mut self) {
        locked(&self.stores.releasing).remove(&self.preview);
    }
}

/// What a drive's store holds of a preview before its next event, each empty
/// where no event said it.
#[derive(Deserialize)]
pub(crate) struct Known {
    /// The id of the member's ask.
    pub request: Option<String>,
    /// The id of the member's ask for its stop.
    pub stop: Option<String>,
    /// 1 where its branch is on a remote, as its ask or its start said. The
    /// branch can be deleted before the preview ends.
    pub has_remote: Option<i64>,
    pub declined_at: Option<String>,
    pub started_at: Option<String>,
    pub ready_at: Option<String>,
    pub ended_at: Option<String>,
}

/// The query of [`Known`], one row for any preview.
const KNOWN: &str = "select a.event_id as request, a.stop_event_id as stop, \
     coalesce(a.branch_has_remote, p.branch_has_remote) as has_remote, \
     a.declined_at as declined_at, p.started_at as started_at, \
     p.ready_at as ready_at, coalesce(a.ended_at, p.ended_at) as ended_at \
     from (select ? as preview) as one left join \"preview_asks\" as a using (preview) \
     left join \"previews\" as p on p.preview = one.preview";

/// A row's 0 or 1, which SQLite holds a boolean as.
fn flag<'de, D: serde::Deserializer<'de>>(held: D) -> std::result::Result<bool, D::Error> {
    Ok(i64::deserialize(held)? != 0)
}

/// The query of the open asks naming a host, in the order they were
/// asked.
const OPEN_ASKS: &str = "select preview, event_id, repository, branch, branch_has_remote, \
     revision, host, asked_at, expires_at, stop_asked_at, stop_event_id, started_at \
     from \"preview_asks\" where host = ? and \
     declined_at is null and ended_at is null order by asked_at, preview";

/// A watch of the open asks of a served drive's store that name one host:
/// it follows their rows, and wakes on each commit that changes them,
/// local or synced, and each minute.
pub struct AsksWatch {
    watch: Watch<DbQueryDef<Vec<PreviewAsk>>>,
}

impl AsksWatch {
    /// Marks the open asks as they stand now seen, and gives them, so a
    /// commit during the read that follows still wakes the next
    /// [`AsksWatch::changed`].
    pub fn seen(&mut self) -> Vec<PreviewAsk> {
        self.watch.seen()
    }

    /// Returns at the first commit that changed the open asks since they
    /// were last seen, or at the minute; ends, saying why, at `stop` or
    /// where the store shut.
    pub async fn changed(&mut self, stop: &CancellationToken) -> Result<(), Ended> {
        self.watch.changed(stop).await
    }
}

/// A store that is open, with the queues of a drive's branches.
#[derive(Clone)]
struct Opened {
    store: Arc<OpenStore>,
    queues: Option<Arc<BranchQueues>>,
    /// Who is connected to the store's object in the cloud; none for a store
    /// that no cloud orders.
    live: Option<Arc<Live>>,
}

impl Opened {
    /// Shuts the store, once its queues have ended.
    async fn shut(&self) -> Result<()> {
        if let Some(queues) = &self.queues {
            queues.shut().await;
        }
        Ok(self.store.shut().await?)
    }
}

/// Each drive's store on the host, and the store of the host
/// ([`HostStore`]), kept under `<host folder>/stores/` and
/// opened by the host process alone, through `weir-resident`: each opened
/// at its first commit, and held open until [`Stores::shut`]. A commit
/// after a shut opens the store again: the host process goes on where it
/// could not hand over. Every store opens under one scope of the
/// resident's tasks, which a shut stops and a drop of the stores cancels,
/// and a commit after a shut opens its store under a new scope
/// (`a-resident-tracks-its-tasks-with-tokio-util-and-uses-no-actor-crate@c8571790c0d3`).
pub struct Stores {
    host: PathBuf,
    accounts: Option<Accounts>,
    /// The runtime of the resident's tasks, which a call from its pool for
    /// blocking work blocks on.
    runtime: Handle,
    /// The resident's tasks, of which each scope of the stores is one.
    tasks: Tasks,
    /// The scope the stores open under now.
    scope: Mutex<Tasks>,
    open: Mutex<BTreeMap<Of, Opened>>,
    /// The stores that LiveStore shut by itself.
    closes: Mutex<BTreeMap<Of, Closes>>,
    /// The versions every store opens speaking, one list for every store,
    /// against which weir checks each event before it commits it: the
    /// host process gives [`SPOKEN`].
    spoken: Spoken,
    /// The build of the sluice that opens the stores, which weir names each
    /// store's tables by, so a store that another build filled is filled
    /// again from its own log at its opening
    /// (`every-copy-of-a-stores-tables-names-the-build-that-filled-them`).
    build: Build,
    say: Box<dyn Fn(&str) + Send + Sync>,
    /// This computer, by the name that its peers know it by.
    name: String,
    /// Held while the events that the store lacks of a preview are read and
    /// committed, so that no two threads write one.
    writing_preview: Mutex<()>,
    /// The previews whose event a store refused last.
    refused: Mutex<BTreeMap<String, Refused>>,
    /// The previews that this process releases now.
    releasing: Mutex<std::collections::BTreeSet<String>>,
    /// The time a decline or an ask's end names when it is committed.
    clock: Clock,
    /// What a test has in place of each store's own connection.
    links: Option<Links>,
    /// Who is told of a change of who is connected to any of the stores.
    tells: Tells,
    /// What came of other computers.
    news: Arc<News>,
    /// The drives whose deliveries are held for one act, and the wait for a
    /// hold to be let go: one for the host process, whichever binding holds
    /// it ([`crate::deliveries::StoreDeliveries`]).
    pub(crate) holds: Arc<(
        Mutex<std::collections::BTreeSet<String>>,
        std::sync::Condvar,
    )>,
    /// What the host process keeps of the branches while it runs
    /// ([`crate::state::StoreState`]).
    pub(crate) memory: Memory,
}

impl Stores {
    /// The stores kept under `host/stores/`, `host` the host process's
    /// folder, each opened under a scope of `tasks`, the resident's tasks,
    /// speaking `spoken`, which the host process gives as [`SPOKEN`], their
    /// tables named by `build`, the build of the sluice that opens them, on
    /// the runtime this is called in, reading no `host.toml`: a host that was
    /// never attached. What fails of them is said through `tracing::warn!`.
    pub fn new(host: &Path, tasks: &Tasks, spoken: Spoken, build: Build) -> Stores {
        let news = Arc::new(News::default());
        let told = news.clone();
        let connected: Arc<dyn Fn() + Send + Sync> = Arc::new(move || told.connected());
        Stores {
            host: host.to_path_buf(),
            accounts: None,
            runtime: Handle::current(),
            tasks: tasks.clone(),
            scope: Mutex::new(tasks.scope()),
            open: Mutex::default(),
            closes: Mutex::default(),
            spoken,
            build,
            say: Box::new(|line| tracing::warn!("{line}")),
            name: String::new(),
            writing_preview: Mutex::default(),
            refused: Mutex::default(),
            releasing: Mutex::default(),
            clock: Arc::new(chrono::Utc::now),
            links: None,
            tells: Arc::new(Mutex::new(vec![connected])),
            news,
            holds: Arc::default(),
            memory: Memory::default(),
        }
    }

    /// The same stores, the times they commit read from `clock`: the host
    /// process's, so its clock decides an ask's times.
    pub fn clocked(
        mut self,
        clock: impl Fn() -> chrono::DateTime<chrono::Utc> + Send + Sync + 'static,
    ) -> Stores {
        self.clock = Arc::new(clock);
        self
    }

    /// The same stores, on the computer that its peers know as `name`, which
    /// each event of a preview names as its writer.
    pub fn named(mut self, name: String) -> Stores {
        self.name = name;
        self
    }

    /// The same stores, what fails of them said through `say`: the host
    /// process's, which writes it on its log and through
    /// `tracing::warn!`.
    pub fn saying(mut self, say: impl Fn(&str) + Send + Sync + 'static) -> Stores {
        self.say = Box::new(say);
        self
    }

    /// The same stores, for a test, each that syncs reading who is connected
    /// to its object in the cloud as `links` says, and not over its own
    /// connection at the pace of a computer.
    pub fn linked(mut self, links: Links) -> Stores {
        self.links = Some(links);
        self
    }

    /// Calls `tell` after each change of who is connected to any store of
    /// these, now or opened later, as
    /// [`sluice_seams::connected::Connections::on_change`] says.
    pub fn on_change(&self, tell: Arc<dyn Fn() + Send + Sync>) {
        locked(&self.tells).push(tell);
    }

    /// The clones here, by their common git directories, of each repository
    /// that an event of another computer named since the last call, and where
    /// who is connected changed, of every one that a drive in the cloud
    /// registers. A burst is one answer, and this computer's own events are
    /// none. One task waits for it.
    pub async fn news(self: &Arc<Self>) -> BTreeSet<PathBuf> {
        loop {
            let (stores, told) = (self.clone(), self.news.next().await);
            let clones = self.tasks.core_caught(move |_| stores.clones_told(&told));
            match clones.await {
                Ok(clones) if clones.is_empty() => {}
                Ok(clones) => return clones,
                Err(why) => (self.say)(&format!("other hosts' news was not read: {why}")),
            }
        }
    }

    /// The clones here that `told` is of. An event names its repository as
    /// the drive registers it, which a clone's origin can have an earlier
    /// name for. Of a repository whose drive is not known now, each change of
    /// who is connected can be.
    fn clones_told(&self, told: &Told) -> BTreeSet<PathBuf> {
        let mut here = self.memory.repositories_here(|_| false);
        here.retain(|name| match self.drive_of(name) {
            Ok((drive, registered)) => {
                told.named.contains(&registered.to_ascii_lowercase())
                    || (told.connected && drive != Drive::local())
            }
            Err(_) => told.connected || told.named.contains(name),
        });
        self.memory.clones_of(&here)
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
    /// store, as weir gives it: the cloud's object at its `host.toml`'s
    /// origin where the file lists sluice's store among the drive's, or
    /// none
    /// (`a-store-syncs-with-its-object-while-host-toml-names-its-drive`).
    fn attaching(&self, drive: &Drive) -> Result<Option<(Attached, Backend)>> {
        let Some(accounts) = self.accounts.as_ref().filter(|_| *drive != Drive::local()) else {
            return Ok(None);
        };
        let (read, unread) = self.attachments()?;
        if let Some((path, attachment)) = read
            .into_iter()
            .find(|(_, attachment)| attachment.drives.iter().any(|d| d.id == drive.id()))
        {
            let tokens = AttachedTokens::new(&path, accounts.keys.clone(), accounts.words.clone());
            let backend = match attachment.syncs(STORE, drive.id()) {
                true => Backend::Cloud {
                    origin: attachment.cloud_origin,
                    host: attachment.host_id,
                },
                false => Backend::None,
            };
            let attached = Attached {
                host_toml: path,
                tokens: Arc::new(tokens),
            };
            return Ok(Some((attached, backend)));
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

    /// Each `<account>/host.toml` of the accounts folder that reads, in the
    /// order of the accounts' ids, by its path, beside the refusals of each
    /// that does not read; none with no accounts folder.
    fn attachments(&self) -> Result<(Vec<(PathBuf, Attachment)>, Vec<String>)> {
        match self.accounts.as_ref() {
            Some(accounts) => accounts.attachments(),
            None => Ok(Default::default()),
        }
    }

    /// Where the host's attachments lie, where these stores sync through
    /// them.
    pub fn accounts(&self) -> Option<&Accounts> {
        self.accounts.as_ref()
    }

    /// Each drive that an account's `host.toml` names, but `local` and
    /// [`HOST`], in the order of its id, with the host's id that the file
    /// gives: the first `host.toml` that reads and names it, in the order
    /// of the accounts' ids, as gives the drive its backend. None with no
    /// accounts folder. No drive is named `host`, since `sluice_host` is
    /// the store of the host and each store id names one object
    /// (`a-store-of-a-drive-is-named-by-its-store-and-its-drive@6595f01b25ab`),
    /// so it is served for none.
    pub fn served(&self) -> Result<Vec<Served>> {
        let (read, _) = self.attachments()?;
        let mut served: BTreeMap<Drive, String> = BTreeMap::new();
        for (_, attachment) in read {
            for drive in &attachment.drives {
                let drive = Drive::named(&drive.id);
                if drive != Drive::local() && drive.id() != HOST {
                    served
                        .entry(drive)
                        .or_insert_with(|| attachment.host_id.clone());
                }
            }
        }
        Ok(served
            .into_iter()
            .map(|(drive, host)| Served { drive, host })
            .collect())
    }

    /// Opens the store of each drive [`Stores::served`] gives that is not
    /// open, with its backend, and opens again with its own backend a store
    /// open with another, as its next commit would; and gives each drive
    /// served whose store is open. It drops no store open: a drive no
    /// longer named keeps its store, whose backend goes at its next commit.
    /// A store that does not open is said, naming it, and tried again at
    /// the next call. It blocks the calling thread, which is not one of the
    /// runtime's.
    pub fn serve(&self) -> Vec<Served> {
        let served = match self.served() {
            Ok(served) => served,
            Err(error) => {
                (self.say)(&format!("sluice host serves no drive's store: {error:#}"));
                return Vec::new();
            }
        };
        served
            .into_iter()
            .filter(
                |served| match self.store(&Of::Drive(served.drive.clone())) {
                    Ok(_) => true,
                    // Said once, as it closed.
                    Err(error) if error.is::<StillClosed>() => false,
                    Err(error) => {
                        (self.say)(&format!(
                            "sluice host does not serve the store {}: {error:#}",
                            served.drive.store()
                        ));
                        false
                    }
                },
            )
            .collect()
    }

    /// A watch of the open asks in `drive`'s store that name the host
    /// `host`: those with no decline and no end, in the order they were
    /// asked. The store opens where it is not. It blocks the calling
    /// thread, which is not one of the runtime's.
    pub fn open_asks(&self, drive: &Drive, host: &str) -> Result<AsksWatch> {
        let decode: Decoder<Vec<PreviewAsk>> = Arc::new(|rows| {
            rows.into_iter()
                .map(|row| {
                    serde_json::from_value(serde_json::Value::Object(row))
                        .map_err(|error| format!("an ask's row does not read: {error}"))
                })
                .collect()
        });
        let query = query_db(QueryInput::new(
            OPEN_ASKS,
            vec![SqlValue::Text(host.to_owned())],
            decode,
        ));
        let watch = self
            .store(&Of::Drive(drive.clone()))?
            .watch(query)
            .map_err(|ended| anyhow!("the store {}: {ended}", drive.store()))?;
        Ok(AsksWatch { watch })
    }

    /// Commits the decline of `ask` to `drive`'s store, `v8.PreviewDeclined`:
    /// the host's own words are `words`, cleaned and cut to [`ERROR_MESSAGE`]
    /// characters. A commit that fails is said once, naming the store and the ask's
    /// id; it gives whether the store holds it.
    pub fn decline(&self, drive: &Drive, ask: &PreviewAsk, words: &str) -> bool {
        let error_message = shown(words, ERROR_MESSAGE, Keeps::First)
            .unwrap_or_else(|| "the host cannot make this preview".into());
        let says = Says {
            at: self.now(),
            branch: ask.branch.clone(),
            branch_has_remote: ask.branch_has_remote,
            cause: Some(ask.event_id.clone()),
            host: self.name.clone(),
            preview_id: ask.preview.clone(),
            repository: ask.repository.clone(),
        };
        let event = Event::V8PreviewDeclined(say!(says, PreviewDeclined { error_message }));
        let committed = self.commit(drive, vec![event]);
        self.answered(&ask.preview, committed.is_ok());
        if let Err(error) = &committed {
            self.say_refused(drive, &ask.preview, "decline", error);
        }
        committed.is_ok()
    }

    /// Commits the end that `ask` still lacks to `drive`'s store, where no
    /// record of its preview is left that says why: of an ask stopped before
    /// its preview started, and of one whose preview is not on this host any
    /// more. `kept` is the record of a preview whose command failed. It ends
    /// for what that record, the ask's stop or its lease says; else it went
    /// with a host process. One that the store holds ended already is left. A
    /// commit that fails is said once, naming the store and the ask's id; it
    /// gives whether the store holds an end.
    pub fn end_ask(&self, drive: &Drive, ask: &PreviewAsk, kept: Option<&PreviewPlace>) -> bool {
        let leased = chrono::DateTime::parse_from_rfc3339(&ask.expires_at);
        let failed = kept.and_then(|p| p.failed.clone());
        let end = match failed {
            // It was cut before it was cleaned, so no event may hold it.
            Some(output) => PreviewEnd::CommandFailed {
                output,
                words: None,
            },
            None if ask.stop_asked_at.is_some() => PreviewEnd::StopRequested,
            None if leased.map_or(true, |ends| (self.clock)() >= ends) => PreviewEnd::Expired,
            None => PreviewEnd::HostRestarted(String::new()),
        };
        let of = OfPreview {
            drive,
            id: &ask.preview,
            branch: &ask.branch,
            repository: &ask.repository,
            started: kept,
            end: Some(&end),
        };
        let written = self.write_preview(&of, || Ok(ask.branch_has_remote));
        self.answered(&ask.preview, written.is_ok());
        if let Err(error) = &written {
            self.say_refused(drive, &ask.preview, "end", error);
        }
        written.is_ok()
    }

    /// Whether a preview may start for the ask `preview`: `drive`'s store
    /// holds it open and not started, whatever an earlier read of it said.
    pub fn may_start(&self, drive: &Drive, preview: &str) -> Result<bool> {
        let known = self.known(drive, preview);
        if known.is_err() {
            self.answered(preview, false);
        }
        let known = known?;
        let over = [&known.declined_at, &known.started_at, &known.ended_at];
        Ok(known.request.is_some() && over.into_iter().all(Option::is_none))
    }

    /// Notes whether a store took what was asked of it for the preview
    /// `preview`.
    pub(crate) fn answered(&self, preview: &str, taken: bool) {
        let mut refused = locked(&self.refused);
        if taken {
            refused.remove(preview);
            return;
        }
        let row = refused.entry(preview.into()).or_default();
        *row = row.again((self.clock)());
    }

    /// Whether a store refused what was last asked of it for the preview
    /// `preview`.
    pub(crate) fn refuses(&self, preview: &str) -> bool {
        locked(&self.refused).contains_key(preview)
    }

    /// Whether the store that refused the preview `preview` is not asked
    /// again yet ([`Refused::waits`]).
    pub fn waits(&self, preview: &str) -> bool {
        let refused = locked(&self.refused).get(preview).copied();
        refused.is_some_and(|refused| refused.waits((self.clock)()))
    }

    /// Notes that this process releases the preview `preview`, until what it
    /// gives is dropped.
    pub(crate) fn releasing(&self, preview: &str) -> Releases<'_> {
        locked(&self.releasing).insert(preview.into());
        Releases {
            stores: self,
            preview: preview.into(),
        }
    }

    /// Whether this process releases the preview `preview` now.
    pub(crate) fn releases(&self, preview: &str) -> bool {
        locked(&self.releasing).contains(preview)
    }

    /// Whether `drive`'s store lacks an event of the preview `of`.
    pub(crate) fn owes(&self, of: &OfPreview<'_>) -> Result<bool> {
        Ok(!lacking(of, &self.known(of.drive, of.id)?).is_empty())
    }

    /// Commits each event that the store lacks of the preview `of`, once.
    /// `on_a_remote` says where its branch is where no event of it did.
    pub(crate) fn write_preview(
        &self,
        of: &OfPreview<'_>,
        on_a_remote: impl FnOnce() -> Result<bool>,
    ) -> Result<()> {
        let _one = locked(&self.writing_preview);
        let known = self.known(of.drive, of.id)?;
        let lacking = lacking(of, &known);
        if lacking.is_empty() {
            return Ok(());
        }
        let branch_has_remote = match known.has_remote {
            Some(said) => said != 0,
            None => on_a_remote()?,
        };
        let says = |cause: Option<&String>| Says {
            at: self.now(),
            branch: of.branch.into(),
            branch_has_remote,
            cause: cause.cloned(),
            host: self.name.clone(),
            preview_id: of.id.into(),
            repository: of.repository.into(),
        };
        let request = known.request.as_ref();
        let events = lacking.into_iter().map(|act| match act {
            Act::Started(p) => {
                let addresses = p.addresses.iter();
                let addresses = addresses.map(|(label, url)| v8::PreviewStartedAddressesItem {
                    label: label.clone(),
                    url: url.clone(),
                });
                Event::V8PreviewStarted(say!(
                    says(request),
                    PreviewStarted {
                        revision: p.revision.0.clone(),
                        addresses: addresses.collect(),
                    }
                ))
            }
            Act::Ready => Event::PreviewReady(say!(says(request), PreviewReady {})),
            Act::Ended(end) => {
                // What a host finds, or a person does by name, no event made.
                let cause = match end {
                    PreviewEnd::StopRequested => known.stop.as_ref(),
                    PreviewEnd::Expired => request,
                    _ => None,
                };
                let error_message = match end {
                    PreviewEnd::CommandFailed { words, .. } => words.clone(),
                    _ => None,
                };
                let reason = reason(end);
                Event::V8PreviewEnded(say!(
                    says(cause),
                    PreviewEnded {
                        reason,
                        error_message
                    }
                ))
            }
        });
        self.commit(of.drive, events.collect())
    }

    /// What `drive`'s store holds already of the preview `preview`.
    fn known(&self, drive: &Drive, preview: &str) -> Result<Known> {
        let store = self.open(drive)?;
        let tables = store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store {} is shut", drive.store()))?;
        let rows = tables.rows(KNOWN, &[SqlValue::Text(preview.to_owned())]);
        let row = rows.map_err(|why| anyhow!("{why}"))?.pop();
        Ok(serde_json::from_value(row.unwrap_or_default().into())?)
    }

    /// Says that `drive`'s store refused the `what` of the ask `preview`.
    fn say_refused(&self, drive: &Drive, preview: &str, what: &str, error: &anyhow::Error) {
        (self.say)(&format!(
            "the store {} holds no {what} of the ask {preview}: {error:#}",
            drive.store()
        ));
    }

    /// The drive whose store holds the branches of `repository`, and the
    /// repository's name there: the one whose `host.toml` registers it, by
    /// [`Accounts::holding`], under the name that it registers, else
    /// `local`, as for a host that is not attached, under the name asked for.
    ///
    /// Where none registers it, and a file does not read or the cloud has not
    /// sent a drive's repositories, a drive could still hold it, so it fails
    /// naming the file and why: a submission taken into `local` meanwhile
    /// would stay there once the file says which drive has the repository.
    pub fn drive_of(&self, repository: &str) -> Result<(Drive, String)> {
        let (holding, unread) = match &self.accounts {
            Some(accounts) => accounts.holding(repository)?,
            None => Default::default(),
        };
        match holding {
            Some(h) if h.registers => Ok((Drive::named(&h.drive), h.name)),
            _ if !unread.is_empty() => bail!(
                "which drive holds {repository} is not known: no host.toml that reads registers \
                 it, and one does not read: {}",
                unread.join("; ")
            ),
            Some(h) => bail!(
                "which drive holds {repository} is not known: {} names the drive {}, whose \
                 repositories the cloud has not sent yet",
                h.host_toml.display(),
                h.drive
            ),
            None => Ok((Drive::local(), repository.into())),
        }
    }

    /// The store of `drive`, opened where it is not.
    pub(crate) fn open(&self, drive: &Drive) -> Result<Arc<OpenStore>> {
        self.store(&Of::Drive(drive.clone()))
    }

    /// Who is connected to `drive`'s store, opened where it is not; none for
    /// a store that no cloud orders.
    pub(crate) fn live(&self, drive: &Drive) -> Result<Option<Arc<Live>>> {
        Ok(self.opened(&Of::Drive(drive.clone()))?.live)
    }

    /// The queues of the branches of `drive`'s store, opened where it is not.
    pub(crate) fn queues(&self, drive: &Drive) -> Result<Arc<BranchQueues>> {
        let opened = self.opened(&Of::Drive(drive.clone()))?;
        let queues = opened.queues;
        queues.ok_or_else(|| anyhow!("the store {} has no branches", drive.store()))
    }

    /// The files that the stores' events name by their digest.
    pub fn files(&self) -> HostFiles {
        HostFiles::new(self.host.join("files"))
    }

    /// Opens the store of the host, where it is not open.
    pub(crate) fn open_host(&self) -> Result<()> {
        self.store(&Of::Host).map(drop)
    }

    /// What `read` reads of the tables of the store of the host.
    pub(crate) fn host_tables<T>(&self, read: impl FnOnce(&Tables) -> Result<T>) -> Result<T> {
        let store = self.store(&Of::Host)?;
        let tables = store.tables();
        read(&tables.ok_or_else(|| anyhow!("the store {} is shut", Of::Host.store()))?)
    }

    /// `work`, on the resident's runtime, from a thread that is not one of
    /// its own.
    pub(crate) fn block_on<T>(&self, work: impl std::future::Future<Output = T>) -> T {
        self.runtime.block_on(work)
    }

    /// The stores' clock now, as a store's time: what each event committed
    /// to them names as its time.
    pub fn now(&self) -> String {
        crate::queues::now(&self.clock)
    }

    /// The stores' clock as it was `long` ago, as a store's time.
    pub(crate) fn ago(&self, long: Duration) -> String {
        let clock = self.clock.clone();
        crate::queues::now(&(Arc::new(move || clock() - long) as Clock))
    }

    /// This computer has the clone `clone` of `repository`, by its common git
    /// directory, whether or not it was opened yet.
    pub fn knows_clone(&self, repository: &str, clone: &Path) {
        self.memory.knows_clone(repository, clone);
    }

    /// Whether this process knows the clone `clone`, of whatever repository.
    pub fn is_known_clone(&self, clone: &Path) -> bool {
        self.memory.is_known_clone(clone)
    }

    /// Ends each run that this computer holds of a repository of which it has
    /// no clone left, on a branch with a remote: no round here would read the
    /// run again, and while this computer is connected no other host takes it.
    /// A clone is left where this process knows it and it is not `gone`, and
    /// `unread` names the repositories of those that are there and do not read.
    /// One failure that passes ends nothing: each call for ten minutes until
    /// `at` found no clone. Only stores that are open are read, and nothing is
    /// ended where the drive of a clone is not known.
    pub fn end_with_no_clone(
        &self,
        gone: impl Fn(&Path) -> bool,
        unread: &[String],
        at: Instant,
    ) -> Result<()> {
        let mut served: BTreeMap<Drive, BTreeSet<String>> = BTreeMap::new();
        let mut here = self.memory.repositories_here(gone);
        here.extend_from_slice(unread);
        for repository in here {
            let of = self.drive_of(&repository);
            let (drive, name) = of.inspect_err(|_| self.clones_unread())?;
            served.entry(drive).or_default().insert(name);
        }
        for (drive, queues) in self.synced() {
            let served = served.remove(&drive).unwrap_or_default();
            queues.end_with_no_clone(&self.name, &served, at)?;
        }
        Ok(())
    }

    /// Which clones are here is not known now, so the ten minutes of
    /// [`Stores::end_with_no_clone`] begin again.
    pub fn clones_unread(&self) {
        for (_, queues) in self.synced() {
            queues.clones_unread();
        }
    }

    /// The queues of each drive's store that is open and syncs.
    fn synced(&self) -> Vec<(Drive, Arc<BranchQueues>)> {
        let open = locked(&self.open);
        let drives = open.iter().filter_map(|(of, opened)| match of {
            Of::Drive(drive) if opened.live.is_some() => {
                Some((drive.clone(), opened.queues.clone()?))
            }
            _ => None,
        });
        drives.collect()
    }

    /// Whether this process asks of `what` for the first time, for what it
    /// says once.
    pub fn first(&self, what: &str) -> bool {
        locked(&self.memory.asked).insert(what.into())
    }

    /// Says `line`, a failure of a store, once.
    pub fn say(&self, line: &str) {
        (self.say)(line)
    }

    /// The folder of `drive`'s store.
    pub fn folder(&self, drive: &Drive) -> PathBuf {
        self.folder_of(&Of::Drive(drive.clone()))
    }

    /// The folder of the store of `of`.
    fn folder_of(&self, of: &Of) -> PathBuf {
        self.host
            .join(weir_resident::store::STORES)
            .join(of.store())
    }

    /// sluice's store of the host, `sluice_host`, which belongs to no
    /// drive, reads no `host.toml` and never syncs
    /// (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`,
    /// `a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`):
    /// opened at its first use, as every store of these is, and shut with
    /// them.
    pub fn host_store(&self) -> HostStore<'_> {
        HostStore { stores: self }
    }

    /// Commits `events` to `drive`'s store, in order, opening it at its
    /// first commit, and returns once its leader holds them on disk. A
    /// store that does not open fails this commit, and is tried again at
    /// the next. It blocks the calling thread, which is not one of the
    /// runtime's: a write's core call on the pool for blocking work.
    pub fn commit(&self, drive: &Drive, events: Vec<Event>) -> Result<()> {
        self.commit_of(&Of::Drive(drive.clone()), events)
    }

    /// [`Stores::commit`] to the store of `of`.
    fn commit_of(&self, of: &Of, events: Vec<Event>) -> Result<()> {
        let inputs = events.iter().map(Event::input);
        let inputs = inputs.collect::<Result<Vec<EventInput>, _>>();
        self.commit_inputs(of, inputs.map_err(|refused| anyhow!("{refused}"))?)
    }

    fn commit_inputs(&self, of: &Of, inputs: Vec<EventInput>) -> Result<()> {
        if inputs.is_empty() {
            return Ok(());
        }
        let store = self.store(of)?;
        Ok(self.runtime.block_on(store.commit(inputs))?)
    }

    /// The store of `of`, the host or a drive, opened where it is not.
    ///
    /// The store of the host opens with no attachment: it reads no accounts
    /// folder and no `host.toml`, so its backend is always
    /// [`Backend::None`], and it never opens again for a change of backend
    /// (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
    /// A drive whose id is [`HOST`] opens nothing and fails the call, since
    /// its store id would be `sluice_host`, the store of the host's, and
    /// each store id names one object
    /// (`a-store-of-a-drive-is-named-by-its-store-and-its-drive@6595f01b25ab`).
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
    /// store opens on a held lock.
    ///
    /// A store that LiveStore shut by itself, the store of the host too, is
    /// said with its cause, and opened again at the next call; the host
    /// process looks at each drive's store once a minute ([`Stores::serve`]).
    /// Where it closes again, or does not open, each call fails at once with
    /// the cause until a wait that grows is over, so that it holds no other
    /// store's calls, and one cause is said once. `weir-resident` fixes a
    /// store's backend while it is open, so this check is sluice's; flume
    /// meets the same need, and where it does, the check moves into
    /// `weir-resident`, one owner that both call.
    fn store(&self, of: &Of) -> Result<Arc<OpenStore>> {
        Ok(self.opened(of)?.store)
    }

    /// [`Stores::store`], with its queues.
    fn opened(&self, of: &Of) -> Result<Opened> {
        if matches!(of, Of::Drive(drive) if drive.id() == HOST) {
            bail!(
                "the drive {HOST} is not a drive's id: {} is sluice's store of the host, \
                 which belongs to no drive",
                Of::Host.store()
            );
        }
        let mut open = self.open.lock().expect("no thread panics holding it");
        let attaching = match of {
            Of::Host => Ok(None),
            Of::Drive(drive) => self.attaching(drive),
        };
        let attaching = match attaching {
            Ok(attaching) => attaching,
            Err(error) => {
                if let Some(opened) = open.remove(of) {
                    if let Err(held) = self.runtime.block_on(opened.shut()) {
                        (self.say)(&held.to_string());
                    }
                }
                return Err(error);
            }
        };
        let backend = attaching
            .as_ref()
            .map_or(Backend::None, |(_, backend)| backend.clone());
        if let Some(opened) = open.get(of) {
            // LiveStore shut it by itself, so it answers nothing more.
            let closed = opened.store.closed();
            if let Some(closed) = closed {
                self.closes_by_itself(of, &closed.cause);
            }
            if closed.is_none() && *opened.store.backend() == backend {
                return Ok(opened.clone());
            }
            let opened = open.remove(of).expect("just found");
            self.runtime.block_on(opened.shut())?;
        }
        let closes = locked(&self.closes).get(of).cloned();
        if let Some(closes) = closes.filter(|closes| closes.ends.waits((self.clock)())) {
            bail!(StillClosed {
                store: of.store(),
                why: closes.why,
            });
        }
        let schema = crate::branch::branches(tables::schema(), self.files());
        let (schema, spoken) = match of {
            Of::Host => (host_events::host_events(schema), host_events::spoken()),
            Of::Drive(_) => (schema, self.spoken),
        };
        let mut opening = Opening::new(
            &store_folders(&self.host),
            STORE,
            of.id(),
            schema,
            spoken,
            self.build.clone(),
        );
        opening.attached = attaching.map(|(attached, _)| attached);
        // A computer with no name says nothing of itself, nor does one whose
        // connection has a stand-in: its connects are as they were.
        let stands_in = self.links.as_ref().is_some_and(|links| links.of.is_some());
        let says = !stands_in && !self.name.is_empty() && matches!(of, Of::Drive(_));
        opening.facts = says.then(|| live::wire::first(&self.name));
        opening.fields = match of {
            Of::Host => host_events::fields(host_fields()),
            Of::Drive(_) => fields(),
        };
        let scope = self
            .scope
            .lock()
            .expect("no thread panics holding it")
            .clone();
        let store = self.runtime.block_on(weir_resident::store::open(
            opening,
            scope.tracker(),
            scope.token().child_token(),
        ));
        let store = Arc::new(store.inspect_err(|why| {
            if locked(&self.closes).contains_key(of) {
                self.closes_by_itself(of, &why.to_string());
            }
        })?);
        let queues = match of {
            Of::Host => None,
            Of::Drive(_) => {
                let queues = BranchQueues::open(
                    store.clone(),
                    self.clock.clone(),
                    self.news.clone(),
                    &scope,
                );
                match self.runtime.block_on(queues) {
                    Ok(queues) => Some(Arc::new(queues)),
                    Err(why) => {
                        // No store stays open that nothing here holds.
                        self.runtime.block_on(store.shut())?;
                        return Err(why);
                    }
                }
            }
        };
        let synced = queues.as_ref().filter(|_| backend != Backend::None);
        let live = synced.map(|queues| {
            let links = self.links.as_ref();
            let every = links.map_or(live::EVERY, |links| links.every);
            // What it spawns runs on the resident's runtime.
            let _entered = self.runtime.enter();
            let link = match links.and_then(|links| links.of.as_ref()) {
                Some(stand_in) => stand_in(of.id(), &store),
                None => says.then(|| live::wire::over(&store, &scope)),
            };
            let live = Arc::new(Live::new(link, every, self.tells.clone()));
            queues.follow(&live);
            live
        });
        let opened = Opened {
            store,
            queues,
            live,
        };
        open.insert(of.clone(), opened.clone());
        Ok(opened)
    }

    /// Notes that LiveStore shut the store of `of` by itself, or that it did
    /// not open since, for `why`, and says it where the cause is new. After
    /// a long time open, it is a first time again.
    fn closes_by_itself(&self, of: &Of, why: &str) {
        let now = (self.clock)();
        let mut closes = locked(&self.closes);
        let long = chrono::TimeDelta::seconds(2 * LONGEST_WAIT);
        let last = closes.get(of).filter(|last| now - last.ends.at < long);
        if last.is_none_or(|last| last.why != why) {
            (self.say)(&format!(
                "LiveStore shut the store {} by itself, and it is opened again: {why}",
                of.store()
            ));
        }
        let next = Closes {
            ends: last.map(|last| last.ends).unwrap_or_default().again(now),
            why: why.into(),
        };
        closes.insert(of.clone(), next);
    }

    /// The rows `sql` reads from `drive`'s store, opened where it is not:
    /// what `sluice host` reads the claims of the drive `local` by, keeping
    /// no copy, and what a test reads the store's tables by.
    pub fn rows(
        &self,
        drive: &Drive,
        sql: &str,
    ) -> Result<Vec<serde_json::Map<String, serde_json::Value>>> {
        self.rows_of(&Of::Drive(drive.clone()), sql)
    }

    /// [`Stores::rows`] of the store of `of`.
    fn rows_of(
        &self,
        of: &Of,
        sql: &str,
    ) -> Result<Vec<serde_json::Map<String, serde_json::Value>>> {
        let store = self.store(of)?;
        let tables = store.tables();
        let tables = tables.ok_or_else(|| anyhow!("the store {} is shut", of.store()))?;
        tables.rows(sql, &[]).map_err(|why| anyhow!("{why}"))
    }

    /// The events of `drive`'s store, in its event log's order, each by its
    /// name and its arguments, the store opened where it is not.
    pub fn events(&self, drive: &Drive) -> Result<Vec<(String, serde_json::Value)>> {
        self.events_of(&Of::Drive(drive.clone()))
    }

    /// [`Stores::events`] of the store of `of`.
    fn events_of(&self, of: &Of) -> Result<Vec<(String, serde_json::Value)>> {
        Ok(self
            .log_of(of, None)?
            .into_iter()
            .map(|event| (event.name, event.args))
            .collect())
    }

    /// Every event of `drive`'s store, or each named in `names`, in its
    /// log's order, each with its number there and its writer, the store opened where it is not. The log is
    /// read whole, not in LiveStore's batch of a stream.
    pub(crate) fn log(&self, drive: &Drive, names: Option<&[&str]>) -> Result<Vec<Logged>> {
        self.log_of(&Of::Drive(drive.clone()), names)
    }

    /// [`Stores::log`] of the store of `of`.
    fn log_of(&self, of: &Of, names: Option<&[&str]>) -> Result<Vec<Logged>> {
        let store = self.store(of)?;
        let log = store.log();
        let log = log.ok_or_else(|| anyhow!("the store {} is shut", of.store()))?;
        // Read before the events, so that no event it does not know of reads
        // as settled.
        let ordered = match store.backend() {
            Backend::None => i64::MAX,
            _ => log.sync_state().borrow().upstream_head.global,
        };
        let query = livestore_sqlite::EventQuery {
            filter: names.map(|names| names.iter().map(|name| name.to_string()).collect()),
            batch_size: Some(usize::MAX),
            ..Default::default()
        };
        let events = log.events(&query);
        let events = events.map_err(|why| anyhow!("{} does not read: {why}", of.store()))?;
        let events = events.into_iter().map(|event| {
            let number = event.seq_num.global;
            Ok(Logged {
                number: u64::try_from(number).map_err(|_| {
                    anyhow!(
                        "{}'s event {} has the number {number}, below 0",
                        of.store(),
                        event.name,
                    )
                })?,
                client: event.client_id,
                settled: number <= ordered,
                name: event.name,
                args: event.args,
            })
        });
        events.collect()
    }

    /// The backend of `drive`'s store, opened where it is not.
    pub fn backend(&self, drive: &Drive) -> Result<Backend> {
        self.backend_of(&Of::Drive(drive.clone()))
    }

    /// [`Stores::backend`] of the store of `of`.
    fn backend_of(&self, of: &Of) -> Result<Backend> {
        Ok(self.store(of)?.backend().clone())
    }

    /// Shuts each store opened, the store of the host among them, once its
    /// commits have returned, each shut
    /// returning once its store's end is done, then stops the stores'
    /// scope: what the host process does before it ends or hands over,
    /// after every task's last round, so the process after it finds every
    /// event committed. A store whose end let its lock go with LiveStore's
    /// still held is said. A commit after it opens its store under a new
    /// scope.
    pub async fn shut(&self) {
        let stores = std::mem::take(&mut *self.open.lock().expect("no thread panics holding it"));
        for opened in stores.values() {
            if let Err(held) = opened.shut().await {
                (self.say)(&held.to_string());
            }
        }
        drop(stores);
        let scope = std::mem::replace(
            &mut *self.scope.lock().expect("no thread panics holding it"),
            self.tasks.scope(),
        );
        if let Err(running) = scope.stop(STOPS_WITHIN).await {
            (self.say)(&running.to_string());
        }
    }
}

impl Drop for Stores {
    /// Stores dropped end every store still open, so each lock goes.
    fn drop(&mut self) {
        let scope = self.scope.get_mut().unwrap_or_else(|e| e.into_inner());
        scope.token().cancel();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use weir_attach::{write_attachment, Attachment, HostKey, KeyError, KeyName, Origin};

    use weir_resident::kit::{self, Kit, Setup};

    use super::*;
    use sluice_events::{v1, v4, v5};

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

        fn read<'a>(&'a self, name: &'a KeyName, _: &'a Halt) -> KeyRead<'a> {
            let key = self.0.lock().unwrap().get(name.account()).cloned();
            Box::pin(async move { Ok(key) })
        }
    }

    /// Runs `test` with weir's kit, as each test of a store takes it.
    pub(crate) fn run<F: std::future::Future<Output = ()>>(test: impl FnOnce(Kit) -> F) {
        kit::run(Setup::default(), test);
    }

    /// The build that opens a test's stores.
    pub(crate) fn build() -> Build {
        Build::new("a test", "a test")
    }

    /// An origin of this machine that refuses every connection.
    const REFUSING: &str = "http://127.0.0.1:9";

    /// Writes the account `account`'s `host.toml` in `accounts`, attaching
    /// the host to the cloud at `origin` for `drives`; its path.
    pub(crate) fn attach(accounts: &Path, account: &str, origin: &str, drives: &[&str]) -> PathBuf {
        attach_as(accounts, account, HOST_ID, origin, drives)
    }

    /// The host's id that [`attach`] writes.
    const HOST_ID: &str = "hst-21fe31dfa154a261626bf854046fd227";

    /// [`attach`], the file naming the host's id `host`.
    fn attach_as(
        accounts: &Path,
        account: &str,
        host: &str,
        origin: &str,
        drives: &[&str],
    ) -> PathBuf {
        let folder = accounts.join(account);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(HOST_TOML);
        let attachment = Attachment {
            host_id: host.into(),
            account_id: account.into(),
            cloud_origin: Origin::of_address(origin).unwrap(),
            drives: drives
                .iter()
                .map(|id| weir_attach::Drive {
                    id: id.to_string(),
                    name: None,
                    stores: vec![STORE.into()],
                })
                .collect(),
            tools: Default::default(),
        };
        write_attachment(&path, &attachment).unwrap();
        path
    }

    /// The stores of the host folder `host`, attached through the
    /// accounts folder `accounts`, with keys in memory, on `tasks`.
    fn attached(host: &Path, accounts: &Path, tasks: &Tasks) -> Stores {
        Stores::new(host, tasks, SPOKEN, build()).attached(Accounts {
            folder: accounts.to_path_buf(),
            keys: Arc::new(MemoryKeys::default()),
            words: host_calls(),
        })
    }

    /// The kit's state folder's folders for a host and its accounts,
    /// made.
    fn folders(kit: &Kit) -> (PathBuf, PathBuf) {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        std::fs::create_dir_all(&host).unwrap();
        std::fs::create_dir_all(&accounts).unwrap();
        (host, accounts)
    }

    fn cloud(origin: &str) -> Backend {
        Backend::Cloud {
            origin: Origin::of_address(origin).unwrap(),
            host: HOST_ID.into(),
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

    /// Each drive's store, `local`'s among them, is `sluice_<drive>`, in
    /// the host process's folder, opened at its first commit, and again at
    /// a commit after a shut.
    #[test]
    fn the_store_of_a_drive_is_sluice_and_the_drive_in_the_host_folder() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            assert_eq!(Drive::local().store(), "sluice_local");
            let (s, at) = (stores.clone(), host.clone());
            kit.tasks()
                .core(move |_| {
                    for drive in [Drive::local(), Drive::named("d1")] {
                        let folder = at.join(format!("stores/sluice_{drive}"));
                        assert_eq!(s.folder(&drive), folder);
                        assert!(!folder.exists(), "a store is opened at its first commit");
                        s.commit(&drive, vec![landed("o/r")]).unwrap();
                        assert!(folder.join("eventlog.db").is_file(), "{drive}");
                        assert!(folder.join("leader.lock").is_file(), "{drive}");
                    }
                })
                .await;
            stores.shut().await;
            let s = stores.clone();
            kit.tasks()
                .core(move |_| s.commit(&Drive::local(), vec![landed("o/r")]))
                .await
                .expect("a shut store opens again at its next commit");
            stores.shut().await;
        });
    }

    /// `stores` with a store of `of` open that LiveStore shut by itself.
    async fn broken(kit: &Kit, stores: &Arc<Stores>, of: &Of) {
        let opened = locked(&stores.open).remove(of);
        if let Some(opened) = opened {
            opened.shut().await.unwrap();
        }
        let opening = Opening::new(
            &store_folders(&stores.host),
            STORE,
            of.id(),
            tables::schema().materialize::<v1::Landed, _>(|e, _| {
                let breaks = livestore_schema::MaterializeError::Other("it breaks".into());
                match e.repository.0.as_str() {
                    "o/b" => Err(breaks),
                    _ => Ok(Vec::<livestore_schema::SqlStatement>::new()),
                }
            }),
            SPOKEN,
            build(),
        );
        let scope = kit.tasks().scope();
        let token = scope.token().child_token();
        let store = weir_resident::store::open(opening, scope.tracker(), token).await;
        let store = Arc::new(store.unwrap());
        let breaks = Opened {
            store: store.clone(),
            queues: None,
            live: None,
        };
        locked(&stores.open).insert(of.clone(), breaks);
        let event = landed("o/b").input().unwrap();
        store.commit(vec![event]).await.unwrap_err();
        let closes = move |_: &Halt| while store.closed().is_none() {};
        kit.tasks().core(closes).await;
    }

    /// A store that LiveStore shuts by itself, a drive's or the host's, is said
    /// with its cause and opened again at the next call, and holds what was
    /// committed before. One that closes again waits longer each time, with
    /// its cause said once.
    #[test]
    fn a_store_that_livestore_shut_by_itself_is_opened_again() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let said: Arc<Mutex<Vec<String>>> = Arc::default();
            let lines = said.clone();
            let now = Arc::new(Mutex::new(chrono::Utc::now()));
            let at = now.clone();
            let stores = Stores::new(&host, kit.tasks(), SPOKEN, build())
                .clocked(move || *locked(&at))
                .saying(move |line| locked(&lines).push(line.into()));
            let stores = Arc::new(stores);
            let commit = |of: &Of, event: Event| {
                let (s, of) = (stores.clone(), of.clone());
                kit.tasks().core(move |_| s.commit_of(&of, vec![event]))
            };
            for of in [Of::Drive(Drive::named("d1")), Of::Host] {
                commit(&of, landed("o/a")).await.unwrap();
                broken(&kit, &stores, &of).await;
                commit(&of, landed("o/c")).await.unwrap();
                let (s, at) = (stores.clone(), of.clone());
                let held = kit.tasks().core(move |_| s.events_of(&at));
                assert!(held.await.unwrap().len() >= 2);
                assert_eq!(locked(&said).len(), 1);

                for wait in [5, 10] {
                    broken(&kit, &stores, &of).await;
                    let refused = commit(&of, landed("o/c")).await.unwrap_err();
                    assert!(refused.to_string().contains("it breaks"), "{refused}");
                    *locked(&now) += chrono::TimeDelta::seconds(wait - 1);
                    commit(&of, landed("o/c")).await.unwrap_err();
                    *locked(&now) += chrono::TimeDelta::seconds(1);
                    commit(&of, landed("o/c")).await.unwrap();
                }
                let said = std::mem::take(&mut *locked(&said));
                assert_eq!(said.len(), 1, "{said:?}");
                assert!(said[0].contains("it breaks"), "{said:?}");
            }
            stores.shut().await;
        });
    }

    /// A hand-over keeps every event: a store shut and opened again, as
    /// the stores open it, holds every event committed before.
    #[test]
    fn a_store_reopened_holds_what_was_committed() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| s.commit(&Drive::named("d1"), vec![landed("o/a"), landed("o/b")]))
                .await
                .unwrap();
            stores.shut().await;
            drop(stores);

            let reopened = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let r = reopened.clone();
            let rows = kit
                .tasks()
                .core(move |_| {
                    r.rows(
                        &Drive::named("d1"),
                        "select repository from landings order by repository",
                    )
                })
                .await
                .unwrap();
            let repositories: Vec<&str> = rows
                .iter()
                .map(|row| row["repository"].as_str().unwrap())
                .collect();
            assert_eq!(repositories, ["o/a", "o/b"]);
            reopened.shut().await;
        });
    }

    /// A store's folder keeps its client id, one made at its first
    /// opening, or one written there before, which every opening after
    /// takes; and while it is open its lock refuses a second leader.
    #[test]
    fn a_stores_folder_keeps_its_client_id() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let second = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let (s, t) = (stores.clone(), second.clone());
            let (file, made) = kit
                .tasks()
                .core(move |_| {
                    s.commit(&Drive::local(), vec![landed("o/r")]).unwrap();
                    let file = s.folder(&Drive::local()).join("client-id");
                    let made = std::fs::read_to_string(&file).unwrap();
                    assert_eq!(made.trim().len(), 32, "{made:?}");
                    let held = t.commit(&Drive::local(), vec![landed("o/r")]).unwrap_err();
                    assert!(format!("{held:#}").contains("another leader"), "{held:#}");
                    (file, made)
                })
                .await;
            stores.shut().await;

            let t = second.clone();
            let kept = kit
                .tasks()
                .core(move |_| {
                    t.commit(&Drive::local(), vec![landed("o/r")]).unwrap();
                    std::fs::read_to_string(&file).unwrap()
                })
                .await;
            assert_eq!(kept, made);
            second.shut().await;

            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let kept = s.folder(&Drive::named("d1"));
                    std::fs::create_dir_all(&kept).unwrap();
                    std::fs::write(kept.join("client-id"), "deneb\n").unwrap();
                    s.commit(&Drive::named("d1"), vec![landed("o/r")]).unwrap();
                    assert_eq!(
                        std::fs::read_to_string(kept.join("client-id")).unwrap(),
                        "deneb\n"
                    );
                })
                .await;
            stores.shut().await;
        });
    }

    /// A drive that an account's `host.toml` names has the cloud's object
    /// at its origin as its store's backend.
    #[test]
    fn a_drive_that_host_toml_names_has_the_clouds_backend() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            let path = attach(&accounts, "acct-1", REFUSING, &["d0", "d1"]);
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let given = s.attachment(&Drive::named("d1")).unwrap().unwrap();
                    assert_eq!(given.host_toml, path);
                    assert_eq!(s.backend(&Drive::named("d1")).unwrap(), cloud(REFUSING));
                    s.commit(&Drive::named("d1"), vec![landed("o/r")]).unwrap();
                })
                .await;
            stores.shut().await;
        });
    }

    /// A `host.toml` whose drives give their `stores`, as flume writes it
    /// from v0.60.1, and one whose drive gives none, as it wrote it before,
    /// are each read and their drives found and served. The store of a
    /// drive that lists `sluice` has the cloud's backend. The store of a
    /// drive that lists other stores, none, or gives no `stores` stays on
    /// the host: it opens, takes each commit with no opening between them,
    /// and refuses nothing.
    #[test]
    fn a_host_toml_is_read_with_its_drives_stores_and_without() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            let write = |account: &str, drives: &str| {
                std::fs::create_dir_all(accounts.join(account)).unwrap();
                let text = format!(
                    "format = \"weir-attachment/1\"\nhost_id = \"{HOST_ID}\"\n\
                     account_id = \"{account}\"\ncloud_origin = \"{REFUSING}\"\n{drives}"
                );
                std::fs::write(accounts.join(account).join(HOST_TOML), text).unwrap();
            };
            write(
                "acct-1",
                "[[drives]]\nid = \"listed\"\nstores = [\"flume\", \"sluice\"]\n\
                 [[drives]]\nid = \"other\"\nstores = [\"flume\"]\n\
                 [[drives]]\nid = \"empty\"\nstores = []\n",
            );
            write("acct-2", "[[drives]]\nid = \"before\"\n");
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let (read, unread) = s.attachments().unwrap();
                    assert_eq!((read.len(), unread), (2, vec![]));
                    let served: Vec<String> = s
                        .serve()
                        .into_iter()
                        .map(|served| served.drive.id().to_owned())
                        .collect();
                    assert_eq!(served, ["before", "empty", "listed", "other"]);
                    for (drive, backend) in [
                        ("listed", cloud(REFUSING)),
                        ("other", Backend::None),
                        ("empty", Backend::None),
                        ("before", Backend::None),
                    ] {
                        let drive = Drive::named(drive);
                        let open = s.store(&Of::Drive(drive.clone())).unwrap();
                        assert_eq!(*open.backend(), backend, "{drive}");
                        s.commit(&drive, vec![landed("o/a")]).unwrap();
                        s.commit(&drive, vec![landed("o/b")]).unwrap();
                        let still = s.store(&Of::Drive(drive.clone())).unwrap();
                        assert!(Arc::ptr_eq(&open, &still), "{drive} opened again");
                        assert_eq!(s.events(&drive).unwrap().len(), 2, "{drive}");
                    }
                })
                .await;
            stores.shut().await;
        });
    }

    /// A drive that no account's `host.toml` names, or a host with no
    /// accounts folder, or stores given none, has no backend.
    #[test]
    fn a_drive_that_no_host_toml_names_has_no_backend() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-1", REFUSING, &["d0"]);
            for stores in [
                attached(&host, &accounts, kit.tasks()),
                attached(&host, &accounts.join("none"), kit.tasks()),
                Stores::new(&host, kit.tasks(), SPOKEN, build()),
            ] {
                let stores = Arc::new(stores);
                let s = stores.clone();
                kit.tasks()
                    .core(move |_| {
                        let d1 = Drive::named("d1");
                        assert!(s.attachment(&d1).unwrap().is_none());
                        assert_eq!(s.backend(&d1).unwrap(), Backend::None);
                        s.commit(&d1, vec![landed("o/r")]).unwrap();
                    })
                    .await;
                stores.shut().await;
            }
        });
    }

    /// The drive `local` never syncs, and reads no `host.toml`: not one
    /// that names it, and not one that does not read.
    #[test]
    fn local_reads_no_host_toml() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-1", REFUSING, &["local"]);
            std::fs::create_dir_all(accounts.join("acct-2")).unwrap();
            std::fs::write(accounts.join("acct-2/host.toml"), "not [toml").unwrap();
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    assert!(s.attachment(&Drive::local()).unwrap().is_none());
                    s.commit(&Drive::local(), vec![landed("o/r")]).unwrap();
                    assert_eq!(s.backend(&Drive::local()).unwrap(), Backend::None);
                })
                .await;
            stores.shut().await;
        });
    }

    /// A submitter in a folder whose name is long and mixes capitals, small
    /// letters and digits is no secret: neither its clone nor its worktree has
    /// its submit refused.
    #[test]
    fn a_submitter_in_a_folder_with_a_long_mixed_name_is_taken() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let folder = "/w/fix--PROJ-1234-the-queue-forgets-a-branch";
                    let example = |path: &str| {
                        let schemas = concat!(env!("CARGO_MANIFEST_DIR"), "/../sluice-events/");
                        let file = std::fs::read(format!("{schemas}{path}.schema.json")).unwrap();
                        let file: serde_json::Value = serde_json::from_slice(&file).unwrap();
                        file["examples"][0].clone()
                    };
                    let mut new = example("schemas-host/v1/SubmitterRecorded");
                    new["repository_path"] = folder.into();
                    new["worktree_path"] = folder.into();
                    let new = sluice_events::host::Event::write("v1.SubmitterRecorded", new);
                    s.host_store().keep(vec![new.unwrap()]).unwrap();
                })
                .await;
            stores.shut().await;
        });
    }

    /// The store of the host never syncs, and reads no `host.toml`: not
    /// one that names the drives `d1` and `host`, and not one that does not
    /// read. Its claim stands in `stores/sluice_host/`, and `d1`'s store,
    /// beside it, holds no claim.
    #[test]
    fn the_store_of_the_host_reads_no_host_toml() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-1", REFUSING, &["d1", HOST]);
            std::fs::create_dir_all(accounts.join("acct-2")).unwrap();
            std::fs::write(accounts.join("acct-2/host.toml"), "not [toml").unwrap();
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let (s, at) = (stores.clone(), host.clone());
            kit.tasks()
                .core(move |_| {
                    let claimed = Event::WorktreeClaimed(v5::WorktreeClaimed {
                        worktree: v5::Path("/w/change--x".into()),
                        branch: v5::Branch("change/x".into()),
                        socket: v5::Path("/s/s.sock".into()),
                        claimed_at: "2026-12-14T09:00:00Z".into(),
                    });
                    let ours = s.host_store();
                    ours.commit(vec![claimed]).unwrap();
                    assert_eq!(ours.backend().unwrap(), Backend::None);
                    assert_eq!(ours.folder(), at.join("stores/sluice_host"));
                    assert!(ours.folder().join("eventlog.db").is_file());
                    let names: Vec<String> =
                        ours.events().unwrap().into_iter().map(|(n, _)| n).collect();
                    assert_eq!(names, ["v5.WorktreeClaimed"]);

                    let d1 = Drive::named("d1");
                    s.commit(&d1, vec![landed("o/r")]).unwrap();
                    let names: Vec<String> =
                        s.events(&d1).unwrap().into_iter().map(|(n, _)| n).collect();
                    assert!(!names.iter().any(|n| n.starts_with("v5.")), "{names:?}");
                })
                .await;
            stores.shut().await;
        });
    }

    /// No drive is named `host`: a commit to it fails naming `sluice_host`,
    /// the store of the host, and opens nothing, and no `host.toml` that
    /// names it serves it.
    #[test]
    fn the_drive_host_is_no_drive() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-1", REFUSING, &["d1", HOST]);
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let (s, at) = (stores.clone(), host.clone());
            kit.tasks()
                .core(move |_| {
                    let failed = s.commit(&Drive::named(HOST), vec![landed("o/r")]);
                    let failed = format!("{:#}", failed.unwrap_err());
                    for named in ["the drive host", "sluice_host", "store of the host"] {
                        assert!(failed.contains(named), "{named} in {failed}");
                    }
                    assert!(!at.join("stores/sluice_host").exists(), "no store opened");
                    let served: Vec<String> = s
                        .served()
                        .unwrap()
                        .into_iter()
                        .map(|served| served.drive.id().to_owned())
                        .collect();
                    assert_eq!(served, ["d1"]);
                })
                .await;
            stores.shut().await;
        });
    }

    /// Where several accounts' `host.toml` name the drive, the first in
    /// the order of the accounts' ids gives it.
    #[test]
    fn the_first_account_that_names_the_drive_gives_it() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-c", "http://127.0.0.1:7", &["d1"]);
            attach(&accounts, "acct-a", "http://127.0.0.1:5", &["d0"]);
            let first = attach(&accounts, "acct-b", REFUSING, &["d1"]);
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let given = s.attachment(&Drive::named("d1")).unwrap().unwrap();
                    assert_eq!(given.host_toml, first);
                    assert_eq!(s.backend(&Drive::named("d1")).unwrap(), cloud(REFUSING));
                })
                .await;
            stores.shut().await;
        });
    }

    /// A `host.toml` that does not read holds a drive's store closed:
    /// where no `host.toml` that reads names the drive and one does not
    /// read, the store does not open, the commit fails naming the file and
    /// the store, and the next commit tries again. A `host.toml` that reads
    /// and names the drive opens it all the same.
    #[test]
    fn a_host_toml_that_does_not_read_opens_no_store() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-1", REFUSING, &["d0"]);
            let later = accounts.join("acct-2/host.toml");
            std::fs::create_dir_all(later.parent().unwrap()).unwrap();
            let text = std::fs::read_to_string(accounts.join("acct-1/host.toml"))
                .unwrap()
                .replace("weir-attachment/1", "weir-attachment/2");
            std::fs::write(&later, &text).unwrap();
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    let failed = format!("{:#}", s.commit(&d1, vec![landed("o/r")]).unwrap_err());
                    for named in [later.display().to_string(), "sluice_d1".to_string()] {
                        assert!(failed.contains(&named), "{named} in {failed}");
                    }
                    assert!(!s.folder(&d1).exists(), "no store of d1 opened");
                    let failed = s.commit(&d1, vec![landed("o/r")]).unwrap_err();
                    assert!(
                        format!("{failed:#}").contains("weir-attachment/2"),
                        "{failed:#}"
                    );

                    attach(&accounts, "acct-0", REFUSING, &["d1"]);
                    s.commit(&d1, vec![landed("o/r")]).unwrap();
                    assert_eq!(s.backend(&d1).unwrap(), cloud(REFUSING));
                })
                .await;
            stores.shut().await;
        });
    }

    /// The host attaches while sluice host runs: a drive's store open with
    /// no backend takes the cloud's object as its backend at its first
    /// commit after a `host.toml` names the drive, and holds the events
    /// committed before and after.
    #[test]
    fn a_store_takes_its_new_backend_at_its_next_commit() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    s.commit(&d1, vec![landed("o/a")]).unwrap();
                    assert_eq!(s.backend(&d1).unwrap(), Backend::None);

                    attach(&accounts, "acct-1", REFUSING, &["d1"]);
                    s.commit(&d1, vec![landed("o/b")]).unwrap();
                    assert_eq!(s.backend(&d1).unwrap(), cloud(REFUSING));
                    let rows = s
                        .rows(&d1, "select repository from landings order by repository")
                        .unwrap();
                    let repositories: Vec<&str> = rows
                        .iter()
                        .map(|row| row["repository"].as_str().unwrap())
                        .collect();
                    assert_eq!(repositories, ["o/a", "o/b"]);
                })
                .await;
            stores.shut().await;
        });
    }

    /// A store that a sluice of version 1 made, with its five tables,
    /// opens with the table of previews added: LiveStore makes its tables
    /// again from its event log, and every row stays.
    #[test]
    fn a_store_of_version_1_opens_with_the_previews_table() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let submitted = Event::Submitted(v1::Submitted {
                repository: v1::Repository("o/r".into()),
                branch: v1::Branch("main".into()),
                submission: v1::Submission(4),
                head: v1::Revision("3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a".into()),
                work: "feature/store".into(),
                agent: "claude".into(),
                subject: None,
                after: Vec::new(),
                priority: 0,
                attempt: 1,
                submitted_at: "2026-11-30T09:15:00Z".into(),
            });
            let scope = kit.tasks().scope();
            let earlier = weir_resident::store::open(
                Opening::new(
                    &store_folders(&host),
                    STORE,
                    "d1",
                    tables::schema_of_version_1(),
                    SPOKEN,
                    build(),
                ),
                scope.tracker(),
                scope.token().child_token(),
            )
            .await
            .unwrap();
            earlier
                .commit(vec![
                    submitted.input().unwrap(),
                    landed("o/r").input().unwrap(),
                ])
                .await
                .unwrap();
            earlier.shut().await.unwrap();
            drop(earlier);
            scope.stop(STOPS_WITHIN).await.unwrap();

            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            let read = kit
                .tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    let count = |table: &str| {
                        s.rows(&d1, &format!("select count(*) as n from \"{table}\""))
                            .map(|rows| rows[0]["n"].as_i64().unwrap())
                    };
                    Ok::<_, anyhow::Error>((
                        count("submissions")?,
                        count("landings")?,
                        count("previews")?,
                    ))
                })
                .await
                .unwrap();
            assert_eq!(read, (1, 1, 0), "submissions, landings and previews");
            stores.shut().await;
        });
    }

    /// A store that a sluice of versions 1 and 2 made, with the tables of
    /// a branch's records and of previews, opens with the table of asks
    /// added: LiveStore makes its tables again from its event log, every
    /// row stays, and no ask is made up.
    #[test]
    fn a_store_of_versions_1_and_2_opens_with_the_asks_table() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let example = &crate::published::file(8, "PreviewStarted")["examples"][0];
            let started = serde_json::from_value(example.clone()).unwrap();
            let started = Event::V8PreviewStarted(started);
            let scope = kit.tasks().scope();
            let earlier = weir_resident::store::open(
                Opening::new(
                    &store_folders(&host),
                    STORE,
                    "d1",
                    tables::schema_of_version_2(),
                    SPOKEN,
                    build(),
                ),
                scope.tracker(),
                scope.token().child_token(),
            )
            .await
            .unwrap();
            earlier
                .commit(vec![
                    landed("o/r").input().unwrap(),
                    started.input().unwrap(),
                ])
                .await
                .unwrap();
            earlier.shut().await.unwrap();
            drop(earlier);
            scope.stop(STOPS_WITHIN).await.unwrap();

            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            let read = kit
                .tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    let count = |table: &str| {
                        s.rows(&d1, &format!("select count(*) as n from \"{table}\""))
                            .map(|rows| rows[0]["n"].as_i64().unwrap())
                    };
                    Ok::<_, anyhow::Error>((
                        count("landings")?,
                        count("previews")?,
                        count("preview_asks")?,
                    ))
                })
                .await
                .unwrap();
            assert_eq!(read, (1, 1, 0), "landings, previews and asks");
            stores.shut().await;
        });
    }

    /// A store that a sluice of versions 1 to 3 made takes a delivery: the
    /// store opens with version 4's events named, keeps what it held, and
    /// reads the delivery after it in its log's order.
    #[test]
    fn a_store_of_versions_1_to_3_takes_a_delivery() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let scope = kit.tasks().scope();
            let earlier = weir_resident::store::open(
                Opening::new(
                    &store_folders(&host),
                    STORE,
                    "d1",
                    tables::schema_of_version_3(),
                    SPOKEN,
                    build(),
                ),
                scope.tracker(),
                scope.token().child_token(),
            )
            .await
            .unwrap();
            earlier
                .commit(vec![landed("o/r").input().unwrap()])
                .await
                .unwrap();
            earlier.shut().await.unwrap();
            drop(earlier);
            scope.stop(STOPS_WITHIN).await.unwrap();

            let delivery = v4::Delivery {
                format: v4::DeliveryFormat::WeirDelivery3,
                key: v4::Key("o/r:main:12:landed".into()),
                readers: vec![v4::Reader("o/r:unit-a".into())],
                message: "[sluice] #12 landed on main as abc1234.".into(),
                recorded_at: v4::Time("2026-12-08T10:00:00Z".into()),
                expires_at: v4::Time("2026-12-15T10:00:00Z".into()),
            };
            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            let names = kit
                .tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    s.commit(&d1, vec![Event::Delivery(delivery)])?;
                    Ok::<_, anyhow::Error>(
                        s.events(&d1)?
                            .into_iter()
                            .map(|(name, _)| name)
                            .collect::<Vec<_>>(),
                    )
                })
                .await
                .unwrap();
            assert_eq!(names, ["v1.Landed", "v4.Delivery"]);
            stores.shut().await;
        });
    }

    /// A store that a sluice of versions 1 to 4 made opens with the table of
    /// claims: it keeps the rows and the events it held, and its `claims`
    /// is empty.
    #[test]
    fn a_store_of_versions_1_to_4_opens_with_the_claims_table() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let scope = kit.tasks().scope();
            let earlier = weir_resident::store::open(
                Opening::new(
                    &store_folders(&host),
                    STORE,
                    "d1",
                    tables::schema_of_version_4(),
                    SPOKEN,
                    build(),
                ),
                scope.tracker(),
                scope.token().child_token(),
            )
            .await
            .unwrap();
            let example =
                |version, event| crate::published::file(version, event)["examples"][0].clone();
            let started: v8::PreviewStarted =
                serde_json::from_value(example(8, "PreviewStarted")).unwrap();
            let asked: v8::PreviewRequested =
                serde_json::from_value(example(8, "PreviewRequested")).unwrap();
            let delivery: v4::Delivery = serde_json::from_value(example(4, "Delivery")).unwrap();
            earlier
                .commit(vec![
                    landed("o/r").input().unwrap(),
                    Event::V8PreviewStarted(started).input().unwrap(),
                    Event::PreviewRequested(asked).input().unwrap(),
                    Event::Delivery(delivery).input().unwrap(),
                ])
                .await
                .unwrap();
            earlier.shut().await.unwrap();
            drop(earlier);
            scope.stop(STOPS_WITHIN).await.unwrap();

            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            let (counts, names) = kit
                .tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    let mut counts = Vec::new();
                    for table in ["landings", "previews", "preview_asks", "claims"] {
                        counts.push((table, s.rows(&d1, &format!("select * from {table}"))?.len()));
                    }
                    let names: Vec<String> =
                        s.events(&d1)?.into_iter().map(|(name, _)| name).collect();
                    Ok::<_, anyhow::Error>((counts, names))
                })
                .await
                .unwrap();
            assert_eq!(
                counts,
                [
                    ("landings", 1),
                    ("previews", 1),
                    ("preview_asks", 1),
                    ("claims", 0)
                ]
            );
            assert_eq!(
                names,
                [
                    "v1.Landed",
                    "v8.PreviewStarted",
                    "v8.PreviewRequested",
                    "v4.Delivery"
                ]
            );
            stores.shut().await;
        });
    }

    /// A store that a sluice of versions 1 to 5 made opens with the table of
    /// the quarantine: it keeps the rows and the events it held, and its
    /// `quarantine` is empty.
    #[test]
    fn a_store_of_versions_1_to_5_opens_with_the_quarantine_table() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let scope = kit.tasks().scope();
            let mut opening = Opening::new(
                &store_folders(&host),
                STORE,
                "d1",
                tables::schema_of_version_5(),
                SPOKEN,
                build(),
            );
            // That sluice kept its claims, with their paths, in this store.
            opening.fields = host_fields();
            let earlier =
                weir_resident::store::open(opening, scope.tracker(), scope.token().child_token())
                    .await
                    .unwrap();
            let example =
                |version, event| crate::published::file(version, event)["examples"][0].clone();
            let started: v8::PreviewStarted =
                serde_json::from_value(example(8, "PreviewStarted")).unwrap();
            let asked: v8::PreviewRequested =
                serde_json::from_value(example(8, "PreviewRequested")).unwrap();
            let delivery: v4::Delivery = serde_json::from_value(example(4, "Delivery")).unwrap();
            let claimed: v5::WorktreeClaimed =
                serde_json::from_value(example(5, "WorktreeClaimed")).unwrap();
            earlier
                .commit(vec![
                    landed("o/r").input().unwrap(),
                    Event::V8PreviewStarted(started).input().unwrap(),
                    Event::PreviewRequested(asked).input().unwrap(),
                    Event::Delivery(delivery).input().unwrap(),
                    Event::WorktreeClaimed(claimed).input().unwrap(),
                ])
                .await
                .unwrap();
            earlier.shut().await.unwrap();
            drop(earlier);
            scope.stop(STOPS_WITHIN).await.unwrap();

            let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
            let s = stores.clone();
            let (counts, names) = kit
                .tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    let mut counts = Vec::new();
                    for table in [
                        "landings",
                        "previews",
                        "preview_asks",
                        "claims",
                        "quarantine",
                    ] {
                        counts.push((table, s.rows(&d1, &format!("select * from {table}"))?.len()));
                    }
                    let names: Vec<String> =
                        s.events(&d1)?.into_iter().map(|(name, _)| name).collect();
                    Ok::<_, anyhow::Error>((counts, names))
                })
                .await
                .unwrap();
            assert_eq!(
                counts,
                [
                    ("landings", 1),
                    ("previews", 1),
                    ("preview_asks", 1),
                    ("claims", 1),
                    ("quarantine", 0)
                ]
            );
            assert_eq!(
                names,
                [
                    "v1.Landed",
                    "v8.PreviewStarted",
                    "v8.PreviewRequested",
                    "v4.Delivery",
                    "v5.WorktreeClaimed"
                ]
            );
            stores.shut().await;
        });
    }

    /// Each drive an account's `host.toml` names is served, but `local`,
    /// with the host's id of the first file in the order of the accounts'
    /// ids that reads and names it; a file that does not read serves none.
    #[test]
    fn served_names_each_drive_a_host_toml_names_with_its_host() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            const A: &str = "hst-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
            const B: &str = "hst-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
            attach_as(&accounts, "acct-b", B, REFUSING, &["d1", "d2"]);
            attach_as(&accounts, "acct-a", A, REFUSING, &["d1", "d0", "local"]);
            std::fs::create_dir_all(accounts.join("acct-0")).unwrap();
            std::fs::write(accounts.join("acct-0/host.toml"), "not [toml").unwrap();
            let served = |stores: Stores| {
                stores
                    .served()
                    .unwrap()
                    .into_iter()
                    .map(|s| (s.drive.id().to_owned(), s.host))
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                served(attached(&host, &accounts, kit.tasks())),
                [
                    ("d0".to_owned(), A.to_owned()),
                    ("d1".to_owned(), A.to_owned()),
                    ("d2".to_owned(), B.to_owned()),
                ]
            );
            assert_eq!(served(Stores::new(&host, kit.tasks(), SPOKEN, build())), []);
            assert_eq!(
                served(attached(&host, &accounts.join("none"), kit.tasks())),
                []
            );
        });
    }

    /// Each repository that a `host.toml` registers to a drive its `drives`
    /// names is given with the file and its earlier names, from both forms
    /// of the table; one of a drive the file does not name, or whose
    /// repositories the cloud has not sent, is not; and a file that does not
    /// read is given beside them.
    #[test]
    fn each_registration_of_the_hosts_drives_is_given() {
        let scratch = tempfile::tempdir().unwrap();
        let folder = scratch.path().join("accounts");
        let accounts = Accounts {
            folder: folder.clone(),
            keys: Arc::new(MemoryKeys::default()),
            words: host_calls(),
        };
        assert_eq!(accounts.registrations().unwrap(), (vec![], vec![]));
        let with = |path: &Path, table: &str| {
            let mut text = std::fs::read_to_string(path).unwrap();
            text.push_str(table);
            std::fs::write(path, text).unwrap();
        };
        let a = attach(&folder, "acct-a", REFUSING, &["d1", "unsent"]);
        with(
            &a,
            "\n[registered_repositories]\nd1 = [\"acme/atlas\", \"acme/new\"]\n\
             unnamed = [\"acme/other\"]\n",
        );
        let b = attach(&folder, "acct-b", REFUSING, &["d2"]);
        with(
            &b,
            "\n[registered_repositories.d2]\n\
             \"acme/charts\" = { id = 7, was = [\"acme/maps\", \"old/maps\"] }\n",
        );
        attach(&folder, "acct-c", REFUSING, &["d3"]);
        let unread = folder.join("acct-d/host.toml");
        std::fs::create_dir_all(unread.parent().unwrap()).unwrap();
        std::fs::write(&unread, "not [toml").unwrap();

        let given = |host_toml: &Path, name: &str, was: &[&str]| Registration {
            host_toml: host_toml.to_path_buf(),
            name: name.into(),
            was: was.iter().map(|w| w.to_string()).collect(),
        };
        let (registrations, refused) = accounts.registrations().unwrap();
        assert_eq!(
            registrations,
            [
                given(&a, "acme/atlas", &[]),
                given(&a, "acme/new", &[]),
                given(&b, "acme/charts", &["acme/maps", "old/maps"]),
            ]
        );
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert_eq!(refused[0].host_toml, unread);
        assert!(!refused[0].why.is_empty());
    }

    /// A served drive's store opens with its backend at the serve, with no
    /// commit, and holds no event.
    #[test]
    fn a_served_drive_opens_with_no_commit() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            attach(&accounts, "acct-1", REFUSING, &["d1"]);
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    assert!(!s.folder(&d1).exists());
                    let served = s.serve();
                    assert_eq!(
                        served,
                        [Served {
                            drive: d1.clone(),
                            host: HOST_ID.into()
                        }]
                    );
                    assert!(s.folder(&d1).exists(), "the store of d1 is open");
                    assert_eq!(s.backend(&d1).unwrap(), cloud(REFUSING));
                    assert_eq!(s.events(&d1).unwrap(), []);
                })
                .await;
            stores.shut().await;
        });
    }

    /// A `host.toml` written while the host runs serves its drive at the
    /// next serve: a store open with no backend takes the cloud's object as
    /// its backend with no commit after the file.
    #[test]
    fn a_host_toml_written_later_serves_its_drive_with_its_backend() {
        run(|kit| async move {
            let (host, accounts) = folders(&kit);
            let stores = Arc::new(attached(&host, &accounts, kit.tasks()));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    s.commit(&d1, vec![landed("o/a")]).unwrap();
                    assert_eq!(s.serve(), []);
                    assert_eq!(s.backend(&d1).unwrap(), Backend::None);

                    attach(&accounts, "acct-1", REFUSING, &["d1"]);
                    assert_eq!(s.serve().len(), 1);
                    let open = s.open.lock().unwrap();
                    assert_eq!(
                        *open[&Of::Drive(d1.clone())].store.backend(),
                        cloud(REFUSING)
                    );
                    drop(open);
                    assert_eq!(s.events(&d1).unwrap().len(), 1, "no commit after the file");
                })
                .await;
            stores.shut().await;
        });
    }

    /// The preview id of the asks the tests commit.
    const ASKED: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

    /// The id of the event of each ask the tests commit.
    const REQUEST: &str = "0190b1c2-0060-7c3e-9e21-4f0d6b7c8a91";

    /// An ask of the preview `preview` naming the host `host`.
    fn asked(preview: &str, host: &str) -> Event {
        Event::PreviewRequested(v8::PreviewRequested {
            at: "2026-12-08T10:00:00Z".into(),
            branch: "main".into(),
            branch_has_remote: true,
            cause: Some("the cloud's request".into()),
            event_id: REQUEST.into(),
            expires_at: "2026-12-08T12:00:00Z".into(),
            host: None,
            preview_id: preview.into(),
            repository: "o/r".into(),
            requested_by_member_id: "mbr-3f2b8c1e-5d4a-4c6b-9e7f-1a2b3c4d5e6f".into(),
            requested_host_id: host.into(),
            revision: "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into(),
        })
    }

    /// The open ask of [`ASKED`] in `d1`'s store, as the watch reads it.
    fn open_ask(stores: &Stores, preview: &str) -> PreviewAsk {
        let mut watch = stores.open_asks(&Drive::named("d1"), HOST_ID).unwrap();
        let open = watch.seen().into_iter().find(|ask| ask.preview == preview);
        open.expect("the ask is open")
    }

    /// The stores of the kit's host folder, `d1`'s watch of its open asks
    /// naming [`HOST_ID`], and `d1`.
    async fn watching(kit: &Kit) -> (Arc<Stores>, AsksWatch) {
        let (host, _) = folders(kit);
        let stores = Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()));
        let s = stores.clone();
        let watch = kit
            .tasks()
            .core(move |_| s.open_asks(&Drive::named("d1"), HOST_ID))
            .await
            .unwrap();
        (stores, watch)
    }

    /// Commits `events` to `d1`'s store of `stores`.
    async fn commit_d1(kit: &Kit, stores: &Arc<Stores>, events: Vec<Event>) {
        let s = stores.clone();
        kit.tasks()
            .core(move |_| s.commit(&Drive::named("d1"), events))
            .await
            .unwrap();
    }

    /// Whether `watch` wakes before half the minute passes.
    async fn wakes(watch: &mut AsksWatch) -> bool {
        let stop = CancellationToken::new();
        let half = std::time::Duration::from_secs(30);
        let woke = tokio::time::timeout(half, watch.changed(&stop)).await;
        woke.map(|ended| ended.unwrap()).is_ok()
    }

    /// An ask committed that names the watch's host wakes the watch, which
    /// then holds it.
    #[test]
    fn the_watch_of_open_asks_wakes_on_an_ask_for_its_host() {
        run(|kit| async move {
            let (stores, mut watch) = watching(&kit).await;
            assert_eq!(watch.seen(), []);
            commit_d1(&kit, &stores, vec![asked(ASKED, HOST_ID)]).await;
            assert!(wakes(&mut watch).await, "the ask wakes the watch");
            let seen = watch.seen();
            assert_eq!(
                seen.iter().map(|a| a.preview.as_str()).collect::<Vec<_>>(),
                [ASKED]
            );
            assert_eq!(seen[0].expires_at, "2026-12-08T12:00:00Z");
            assert_eq!(seen[0].started_at, None);
            // With no commit, it wakes at the minute.
            let stop = CancellationToken::new();
            let at = tokio::time::Instant::now();
            watch.changed(&stop).await.unwrap();
            // The clock's timers go by whole milliseconds.
            let past = at.elapsed().checked_sub(weir_resident::wait::BACKSTOP);
            assert!(past.is_some_and(|past| past.as_millis() <= 1), "{past:?}");
            drop(watch);
            stores.shut().await;
        });
    }

    /// An ask that names another host neither wakes the watch nor is in
    /// it.
    #[test]
    fn an_ask_for_another_host_is_not_watched() {
        run(|kit| async move {
            let (stores, mut watch) = watching(&kit).await;
            commit_d1(
                &kit,
                &stores,
                vec![asked(ASKED, "hst-ffffffffffffffffffffffffffffffff")],
            )
            .await;
            assert!(!wakes(&mut watch).await, "another host's ask wakes nothing");
            assert_eq!(watch.seen(), []);
            drop(watch);
            stores.shut().await;
        });
    }

    /// An ask declined, or ended, leaves the watch's open asks.
    #[test]
    fn an_ask_declined_or_ended_leaves_the_watch() {
        run(|kit| async move {
            const OTHER: &str = "f47ac10b-58cc-4372-a567-0e02b2c3d479";
            let (stores, mut watch) = watching(&kit).await;
            commit_d1(
                &kit,
                &stores,
                vec![asked(ASKED, HOST_ID), asked(OTHER, HOST_ID)],
            )
            .await;
            assert!(wakes(&mut watch).await);
            assert_eq!(watch.seen().len(), 2);
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let ask = open_ask(&s, ASKED);
                    assert!(s.decline(&Drive::named("d1"), &ask, "no table"));
                })
                .await;
            assert!(wakes(&mut watch).await);
            assert_eq!(
                watch
                    .seen()
                    .iter()
                    .map(|a| a.preview.as_str())
                    .collect::<Vec<_>>(),
                [OTHER]
            );
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let ask = open_ask(&s, OTHER);
                    assert!(s.end_ask(&Drive::named("d1"), &ask, None));
                })
                .await;
            assert!(wakes(&mut watch).await);
            assert_eq!(watch.seen(), []);
            drop(watch);
            stores.shut().await;
        });
    }

    /// A decline's words are cut to 500 characters at a character's end, with
    /// how many were left out, and its time is the stores' clock.
    #[test]
    fn a_decline_is_cut_at_500_characters() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let at: chrono::DateTime<chrono::Utc> = "2026-12-08T10:00:02Z".parse().unwrap();
            let stores = Arc::new(
                Stores::new(&host, kit.tasks(), SPOKEN, build())
                    .clocked(move || at)
                    .named("studio".into()),
            );
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    s.commit(&d1, vec![asked(ASKED, HOST_ID)]).unwrap();
                    let words = "é".repeat(600);
                    assert!(s.decline(&d1, &open_ask(&s, ASKED), &words));
                    let events = s.events(&d1).unwrap();
                    let (name, args) = events.last().unwrap();
                    assert_eq!(name, "v8.PreviewDeclined");
                    let words = args["error_message"].as_str().unwrap();
                    assert_eq!(words, format!("{}… (120 more)", "é".repeat(480)));
                    assert_eq!(args["at"], "2026-12-08T10:00:02Z");
                    assert_eq!(args["preview_id"], ASKED);
                    assert_eq!(args["cause"], REQUEST);
                    assert_eq!(args["host"], "studio");
                    assert_eq!(args["branch_has_remote"], true);
                    let rows = s.rows(&d1, "select declined_at from preview_asks").unwrap();
                    assert_eq!(rows[0]["declined_at"], "2026-12-08T10:00:02Z");
                })
                .await;
            stores.shut().await;
        });
    }

    /// The end of an ask whose preview never started is `v8.PreviewEnded`,
    /// `stopped`, whose cause is the ask's stop. It closes the ask's row and
    /// writes no preview.
    #[test]
    fn an_unstarted_asks_end_closes_its_row() {
        run(|kit| async move {
            let (host, _) = folders(&kit);
            let at: chrono::DateTime<chrono::Utc> = "2026-12-08T10:30:01Z".parse().unwrap();
            let stores =
                Arc::new(Stores::new(&host, kit.tasks(), SPOKEN, build()).clocked(move || at));
            let s = stores.clone();
            kit.tasks()
                .core(move |_| {
                    let d1 = Drive::named("d1");
                    let stop = &crate::published::file(8, "PreviewStopRequested")["examples"][0];
                    let mut stop: v8::PreviewStopRequested =
                        serde_json::from_value(stop.clone()).unwrap();
                    stop.preview_id = ASKED.into();
                    let stopped = stop.event_id.clone();
                    let events = vec![asked(ASKED, HOST_ID), Event::PreviewStopRequested(stop)];
                    s.commit(&d1, events).unwrap();
                    assert!(s.end_ask(&d1, &open_ask(&s, ASKED), None));
                    let events = s.events(&d1).unwrap();
                    let (name, args) = events.last().unwrap();
                    assert_eq!(name, "v8.PreviewEnded");
                    assert_eq!(args["reason"], "stopped");
                    assert_eq!(args["cause"], stopped);
                    assert_eq!(args["at"], "2026-12-08T10:30:01Z");
                    let rows = s
                        .rows(&d1, "select started_at, ended_at from preview_asks")
                        .unwrap();
                    assert_eq!(rows[0]["ended_at"], "2026-12-08T10:30:01Z");
                    assert_eq!(rows[0]["started_at"], serde_json::Value::Null);
                    assert_eq!(s.rows(&d1, "select * from previews").unwrap(), []);
                })
                .await;
            stores.shut().await;
        });
    }
}
