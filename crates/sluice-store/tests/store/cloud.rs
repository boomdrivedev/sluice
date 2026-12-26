//! sluice's store against the cloud, served in its local stage from a
//! checkout of the cloud by `cloud.sh`, which `store:cloud` runs: a landing
//! reaches the cloud, and a second host's store holds it. The test is
//! ignored unless named, and reads the cloud's origin from
//! `SLUICE_STORE_ORIGIN` and the id of a drive made on it from
//! `SLUICE_STORE_DRIVE`. The stage's stand-in member takes two attach codes
//! through the cloud's own routes, and each host's key is kept in a store in
//! memory, so the run needs no credential and touches no keychain.
//!
//! It keeps a harness of its own, its runtime and its temporary folders,
//! and does not take weir's test kit, as sluice's other tests do
//! (`weir-residents-kit-makes-a-unit-test-the-easy-test`): it needs real
//! time and a store that syncs with the cloud over real sockets, and the
//! kit's clock is paused and its store never syncs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rand_core::{OsRng, RngCore};
use serde_json::{json, Value};
use sluice_core::records::State;
use sluice_core::Peer;
use sluice_seams::State as _;
use sluice_store::branch::branches;
use sluice_store::drive::{
    host_calls, store_folders, Accounts, Drive, KeyRead, Stores, HOST_TOML, SPOKEN, STORE,
};
use sluice_store::files::HostFiles;
use sluice_store::{read, tables, StoreState};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use weir_attach::{
    attach, write_attachment, CallError, HostKey, KeyError, KeyName, KeyStore, SyncToken,
};
use weir_bounded::Halt;
use weir_resident::store::{open, Build, OpenStore, Opening};
use weir_resident::sync::{Attached, AttachedTokens, Backend, Tokens};

use crate::git::FakeGit;
use crate::lives::{sluice, submit, work, world, LIFE};

const BRANCH: &str = "main";
const REPOSITORY: &str = "o/r";

/// main's gate: the `gate` checks, each combination of one submission.
const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

/// The name of the first host. The cloud keeps it from the attach, and takes
/// what a host says of itself only under it.
const FIRST: &str = "studio";

/// How long the first host has to land: the cloud orders each decision
/// before the next is made on it.
const LANDED_WITHIN: Duration = Duration::from_secs(60);

/// How long the second host waits for the landing to reach it.
const REACHED_WITHIN: Duration = Duration::from_secs(30);

/// A store of hosts' keys in memory: each key by its name's account.
#[derive(Default)]
pub(super) struct MemoryKeys(Mutex<BTreeMap<String, HostKey>>);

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

/// The tokens of an attached host, each token given kept in the test's
/// memory, so the test can look for it in the store's files.
struct Keeping {
    attached: AttachedTokens,
    given: Mutex<Vec<String>>,
}

impl Tokens for Keeping {
    fn token<'a>(
        &'a self,
        store_id: &'a str,
        held: Option<SyncToken>,
        halt: &'a Halt,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<SyncToken, CallError>> + Send + 'a>,
    > {
        Box::pin(async move {
            let token = self.attached.token(store_id, held, halt).await?;
            self.given.lock().unwrap().push(token.token().to_string());
            Ok(token)
        })
    }
}

/// The cloud's origin, which `cloud.sh` sets.
fn origin() -> String {
    std::env::var("SLUICE_STORE_ORIGIN")
        .unwrap_or_else(|_| panic!("SLUICE_STORE_ORIGIN is not set: cloud.sh sets it"))
}

/// A random UUID of version 4, for the id of a member's message.
fn message_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// A request of the stand-in member's page to the cloud's own route
/// `path`, from its origin, which must answer 201.
fn as_member(path: &str, body: Value) -> Value {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let origin = origin();
    let mut response = agent
        .post(&format!("{origin}{path}"))
        .header("content-type", "application/json")
        .header("origin", &origin)
        .send(body.to_string().as_bytes())
        .unwrap();
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap();
    assert_eq!(status, 201, "{path} answered {status}: {text}");
    serde_json::from_str(&text).unwrap()
}

/// The drive that `cloud.sh` had made on the stage, by its id: a make takes
/// the member's signed start, which the cloud's own signer gives.
fn drive() -> String {
    std::env::var("SLUICE_STORE_DRIVE")
        .unwrap_or_else(|_| panic!("SLUICE_STORE_DRIVE is not set: cloud.sh sets it"))
}

/// An attach code that the stand-in member takes for their first account.
fn code() -> String {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let origin = origin();
    let mut response = agent
        .get(&format!("{origin}/session/accounts"))
        .header("origin", &origin)
        .call()
        .unwrap();
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap();
    assert_eq!(status, 200, "/session/accounts answered {status}: {text}");
    let listed: Value = serde_json::from_str(&text).unwrap();
    let account = listed["accounts"][0]["id"].as_str().unwrap();
    let issued = as_member(
        &format!("/api/accounts/{account}/attach-codes"),
        json!({"messageId": message_id()}),
    );
    issued["code"].as_str().unwrap().to_string()
}

/// A host attached by `code`, its `host.toml` in an accounts folder of its
/// own, as flume's attach writes it, its key kept in memory, and its state
/// folder of its own.
struct Host {
    accounts: tempfile::TempDir,
    state: tempfile::TempDir,
    host_toml: PathBuf,
    keys: Arc<MemoryKeys>,
}

fn attached_host(code: &str, machine: &str) -> Host {
    let accounts = tempfile::tempdir().unwrap();
    let host_toml = accounts.path().join("account").join(HOST_TOML);
    std::fs::create_dir_all(host_toml.parent().unwrap()).unwrap();
    let keys = Arc::new(MemoryKeys::default());
    let key = HostKey::make().unwrap();
    keys.keep(&KeyName::of(&host_toml).unwrap(), &key).unwrap();
    let attachment = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(attach(
            &host_calls(),
            &origin(),
            code,
            &key,
            machine,
            &Halt::default(),
        ))
        .unwrap();
    write_attachment(&host_toml, &attachment).unwrap();
    Host {
        accounts,
        state: tempfile::tempdir().unwrap(),
        host_toml,
        keys,
    }
}

/// Registers the repository to `drive` in the `host.toml` of `host`, as
/// flume's host writes what the cloud says of the drive.
fn register(host: &Host, drive: &str) {
    let mut attached = std::fs::read_to_string(&host.host_toml).unwrap();
    attached.push_str(&format!(
        "\n[registered_repositories]\n\"{drive}\" = [\"{REPOSITORY}\"]\n"
    ));
    std::fs::write(&host.host_toml, attached).unwrap();
}

/// A life through sluice's core over the fakes, on a branch with a remote
/// whose state is in the first host's stores: work submitted, tested in a
/// combination that passes, and landed. The host leads the branch once it is
/// connected, so a round that changes nothing may be one that waits.
fn land(stores: &Arc<Stores>, clone: &Path) -> u64 {
    let fakes = world(POLICY);
    let git = Arc::new(FakeGit::on_a_remote());
    let state = StoreState::new(stores.clone(), git, REPOSITORY, clone, FIRST);
    let peer = Peer {
        name: FIRST.into(),
        repository: REPOSITORY.into(),
        ..Peer::default()
    };
    let sluice = || sluice(&fakes, &state, peer.clone());
    work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
    let id = submit(&sluice(), "unit/a", None);
    let deadline = Instant::now() + LANDED_WITHIN;
    loop {
        sluice().step(BRANCH).expect("a round runs");
        let record = sluice().state_on(BRANCH, id).unwrap().expect("its record");
        if record.state == State::Landed {
            return id;
        }
        assert!(
            Instant::now() < deadline,
            "#{id} is {:?} after {} seconds, with who is connected {:?}",
            record.state,
            LANDED_WITHIN.as_secs(),
            state.connected(BRANCH)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The events of `store`'s event log, each by its name and its arguments.
fn events(store: &OpenStore) -> Vec<(String, Value)> {
    let events = store.events(sluice_events::NAMES).unwrap();
    let events = events.into_iter().map(|event| (event.name, event.args));
    events.collect()
}

/// Those of `events` that say a submission's life, in their order.
fn said(events: &[(String, Value)]) -> Vec<(String, Value)> {
    let of_a_life = |(name, _): &&(String, Value)| LIFE.contains(&name.as_str());
    events.iter().filter(of_a_life).cloned().collect()
}

/// Every file under `folder`, read whole.
fn files(folder: &Path, read: &mut Vec<(PathBuf, Vec<u8>)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, read);
        } else {
            read.push((path.clone(), std::fs::read(&path).unwrap()));
        }
    }
}

/// The secret of a sync token: what follows its scheme's dot.
fn secret(token: &str) -> &str {
    token.split_once('.').map_or(token, |(_, secret)| secret)
}

/// The build that opens the stores.
fn build() -> Build {
    Build::new("a test", "a test")
}

#[test]
#[ignore = "needs the cloud in its local stage: cloud.sh runs it"]
fn a_landing_reaches_a_second_host() {
    let drive = drive();
    let first = attached_host(&code(), FIRST);
    let second = attached_host(&code(), "annex");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();

    // The second host's store of the drive, opened through weir-resident,
    // attached, its tokens kept.
    let tokens = Arc::new(Keeping {
        attached: AttachedTokens::new(&second.host_toml, second.keys.clone(), host_calls()),
        given: Mutex::default(),
    });
    let tasks = TaskTracker::new();
    let mut opening = Opening::new(
        &store_folders(second.state.path()),
        STORE,
        &drive,
        branches(
            tables::schema(),
            HostFiles::new(second.state.path().join("files")),
        ),
        SPOKEN,
        build(),
    );
    opening.attached = Some(Attached {
        host_toml: second.host_toml.clone(),
        tokens: tokens.clone(),
    });
    let reader = runtime
        .block_on(open(opening, &tasks, CancellationToken::new()))
        .unwrap();
    assert!(
        matches!(reader.backend(), Backend::Cloud { .. }),
        "{:?}",
        reader.backend()
    );

    // The first host's stores, attached through its accounts folder, back
    // the branch of a life that lands a submission to a repository that the
    // drive registers.
    register(&first, &drive);
    let stores = Arc::new(
        {
            let _entered = runtime.enter();
            Stores::new(
                first.state.path(),
                &weir_resident::tasks::Tasks::new(),
                SPOKEN,
                build(),
            )
        }
        .named(FIRST.into())
        .saying(|line| eprintln!("the first host: {line}"))
        .attached(Accounts {
            folder: first.accounts.path().to_path_buf(),
            keys: first.keys.clone(),
            words: host_calls(),
        }),
    );
    let id = land(&stores, first.state.path());
    let named = Drive::named(&drive);
    assert!(
        matches!(stores.backend(&named).unwrap(), Backend::Cloud { .. }),
        "the first host's store of the drive syncs"
    );

    let deadline = Instant::now() + REACHED_WITHIN;
    let wanted = [
        "v8.WorkSubmitted",
        "v8.CombinationFormed",
        "v8.RunFinished",
        "v8.LandingStarted",
        "v8.LandingCompleted",
    ];
    let reached = loop {
        let said = said(&events(&reader));
        let names: Vec<&str> = said.iter().map(|(name, _)| name.as_str()).collect();
        if names == wanted {
            break true;
        }
        if Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let held = events(&reader);
    assert!(
        reached,
        "the landing did not reach the second host within {} seconds: {held:?}",
        REACHED_WITHIN.as_secs()
    );
    let said = said(&held);
    let submission = &said[0].1["submission_id"];
    assert_eq!(said[3].1["commits"][0]["submission_id"], *submission);
    // Its tables give the branch, with the submission among those finished.
    let rows = reader.tables().expect("the store is open");
    let branches = read::branches(&rows, REPOSITORY).unwrap();
    assert_eq!(branches.len(), 1);
    assert_eq!((&*branches[0].branch, &branches[0].owner), (BRANCH, &None));
    let number = read::number_of(&rows, &branches[0], submission.as_str().unwrap());
    assert_eq!(number.unwrap(), i64::try_from(id).ok());
    let landed = read::document(&rows, &branches[0], &format!(".finished/{id}.json")).unwrap();
    let landed: Value = serde_json::from_slice(&landed.expect("its document")).unwrap();
    assert_eq!(landed["state"], json!("landed"));
    // A read that is kept holds the store open past its shut.
    drop(rows);

    let folders = [stores.folder(&named), reader.folder().to_path_buf()];
    runtime.block_on(async {
        stores.shut().await;
        reader
            .shut()
            .await
            .expect("the reader's store lets its locks go");
    });
    let given = tokens.given.lock().unwrap().clone();
    assert!(!given.is_empty(), "the second host was given no token");
    let mut read = Vec::new();
    for folder in &folders {
        files(folder, &mut read);
    }
    for token in &given {
        let secret = secret(token).as_bytes();
        for (path, bytes) in &read {
            assert!(
                !bytes.windows(secret.len()).any(|window| window == secret),
                "{} holds a sync token",
                path.display()
            );
        }
    }
    // The first host's tokens never leave its stores' memory, so the test
    // looks for the form every sync token of the cloud takes, `bds1.` and
    // its secret, in its store's files.
    for (path, bytes) in &read {
        assert!(
            !bytes.windows(5).any(|window| window == b"bds1."),
            "{} holds a sync token",
            path.display()
        );
    }
}
