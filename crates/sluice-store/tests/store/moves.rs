//! A repository that moves from one drive to another on one computer: the
//! drive that a `host.toml` registers it to is the one whose store holds its
//! queues, and no record moves with it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sluice_core::records::State as Stage;
use sluice_core::Peer;
use sluice_events::{v1, Event};
use sluice_fakes::Fakes;
use sluice_seams::State as _;
use sluice_store::drive::{host_calls, Accounts, Drive, Stores, HOST_TOML, SPOKEN};
use sluice_store::StoreState;
use weir_attach::{write_attachment, Attachment, Origin};
use weir_resident::store::Build;

use crate::cloud::MemoryKeys;
use crate::git::FakeGit;
use crate::lives::{sluice, submit, work, world, POLICY};

const BRANCH: &str = "main";
const REPOSITORY: &str = "o/r";
const HOST: &str = "this-host";

/// Writes the `host.toml` of one account in `accounts`, which names the
/// drives `d1` and `d2`, whose stores sync nowhere, and holds no word of
/// their repositories, as before the cloud sends them. It gives its path.
fn attach(accounts: &Path) -> PathBuf {
    let host_toml = accounts.join("acct-1").join(HOST_TOML);
    std::fs::create_dir_all(host_toml.parent().unwrap()).unwrap();
    let drives = ["d1", "d2"].map(|id| weir_attach::Drive {
        id: id.into(),
        name: None,
        stores: vec!["boom".into()],
    });
    let attachment = Attachment {
        host_id: "hst-21fe31dfa154a261626bf854046fd227".into(),
        account_id: "acct-1".into(),
        cloud_origin: Origin::of_address("http://127.0.0.1:9").unwrap(),
        drives: drives.to_vec(),
        tools: Default::default(),
    };
    write_attachment(&host_toml, &attachment).unwrap();
    host_toml
}

/// [`attach`], the file registering the repository to `drive`.
fn register(accounts: &Path, drive: &str) {
    let host_toml = attach(accounts);
    let mut written = std::fs::read_to_string(&host_toml).unwrap();
    written.push_str(&format!(
        "\n[registered_repositories]\n{drive} = [\"{REPOSITORY}\"]\n"
    ));
    std::fs::write(&host_toml, written).unwrap();
}

fn peer() -> Peer {
    Peer {
        repository: REPOSITORY.into(),
        ..Peer::default()
    }
}

/// Rounds until one changes nothing.
fn settle(fakes: &Fakes, state: &StoreState) {
    for _ in 0..64 {
        let version = state.read(BRANCH).unwrap().version;
        sluice(fakes, state, peer()).step(BRANCH).unwrap();
        if version == state.read(BRANCH).unwrap().version {
            return;
        }
    }
    panic!("{BRANCH} never settled");
}

/// record-start's "A submission is open" and "An older number"
/// (`a-repository-moves-to-another-drive-only-with-empty-queues@4d604cbacd3e`):
/// while `#1` is open in the drive `d1`, a move to `d2` is refused and names
/// it, for a read and a write alike, also by a process started since, and
/// the store of `d2` is not made. Once `#1` landed in `d1`, the repository is
/// in `d2` with no record of it, and moves back as freely.
#[test]
fn a_repository_moves_only_with_empty_queues() {
    crate::run(|kit| async move {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        let clone = kit.state().join("clone");
        for folder in [&host, &clone] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let build = Build::new("a test", "a test");
        let stores = Stores::new(&host, kit.tasks(), SPOKEN, build).attached(Accounts {
            folder: accounts.clone(),
            keys: Arc::new(MemoryKeys::default()),
            words: host_calls(),
        });
        let stores = Arc::new(stores);
        let given = stores.clone();
        let test = move || {
            let git = Arc::new(FakeGit::alone());
            let state = StoreState::new(given.clone(), git, REPOSITORY, &clone, HOST);
            let fakes = world(POLICY);
            register(&accounts, "d1");
            work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
            let id = submit(&sluice(&fakes, &state, peer()), "unit/a", None);
            assert_eq!(id, 1);

            register(&accounts, "d2");
            let refused = "o/r does not move to the drive d2: its queue in the drive d1 still \
                           holds #1. Have the drive d1 hold the repository again, and move it \
                           once each is done or withdrawn there";
            for _ in 0..2 {
                assert_eq!(state.read(BRANCH).unwrap_err().to_string(), refused);
                assert_eq!(state.next_number(BRANCH).unwrap_err().to_string(), refused);
            }
            assert!(!given.folder(&Drive::named("d2")).exists());

            register(&accounts, "d1");
            settle(&fakes, &state);
            let landed = sluice(&fakes, &state, peer()).state_on(BRANCH, id);
            assert_eq!(landed.unwrap().unwrap().state, Stage::Landed);

            register(&accounts, "d2");
            let there = sluice(&fakes, &state, peer()).state_on(BRANCH, id);
            assert!(there.unwrap().is_none(), "no record moves with it");
            work(&fakes, "unit/b", &[("a/lib", Some("a3"))]);
            submit(&sluice(&fakes, &state, peer()), "unit/b", None);

            // The way back is a move too.
            register(&accounts, "d1");
            let why = state.read(BRANCH).unwrap_err().to_string();
            assert!(why.contains("does not move to the drive d1"), "{why}");
        };
        kit.tasks().core(move |_| test()).await;
        stores.shut().await;
    });
}

/// The first number in a drive is above each one that an older sluice gave,
/// which kept what was submitted with no drive in the store of `local`.
#[test]
fn a_first_number_is_above_what_an_older_sluice_recorded_with_no_drive() {
    crate::run(|kit| async move {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        let clone = kit.state().join("clone");
        for folder in [&host, &clone] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let build = Build::new("a test", "a test");
        let stores = Stores::new(&host, kit.tasks(), SPOKEN, build).attached(Accounts {
            folder: accounts.clone(),
            keys: Arc::new(MemoryKeys::default()),
            words: host_calls(),
        });
        let stores = Arc::new(stores);
        let given = stores.clone();
        let test = move || {
            let old = |drive: &Drive, submission| {
                let event = Event::Submitted(v1::Submitted {
                    repository: v1::Repository("O/r".into()),
                    branch: v1::Branch(BRANCH.into()),
                    submission: v1::Submission(submission),
                    head: v1::Revision("3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a".into()),
                    work: "unit/a".into(),
                    agent: "claude".into(),
                    subject: None,
                    after: Vec::new(),
                    priority: 0,
                    attempt: 1,
                    submitted_at: "2026-11-30T09:15:00Z".into(),
                });
                given.commit(drive, vec![event]).unwrap();
            };
            let state = StoreState::new(
                given.clone(),
                Arc::new(FakeGit::alone()),
                REPOSITORY,
                &clone,
                HOST,
            );
            register(&accounts, "d1");
            old(&Drive::named("d1"), 341);
            assert_eq!(state.next_number(BRANCH).unwrap().number, 342);
            old(&Drive::local(), 345);
            assert_eq!(state.next_number(BRANCH).unwrap().number, 346);
        };
        kit.tasks().core(move |_| test()).await;
        stores.shut().await;
    });
}

/// While the drive that holds the repository is not known, since its
/// `host.toml` does not read or the cloud has not sent the drive's
/// repositories, a read and a submission are refused with the file and why,
/// and the store of `local` is not made: what it took would be left behind
/// there. Once the file registers the repository, its drive takes the work.
#[test]
fn a_repository_whose_drive_is_not_known_goes_to_no_store() {
    crate::run(|kit| async move {
        let (host, accounts) = (kit.state().join("host"), kit.state().join("accounts"));
        let clone = kit.state().join("clone");
        for folder in [&host, &clone] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let build = Build::new("a test", "a test");
        let stores = Stores::new(&host, kit.tasks(), SPOKEN, build).attached(Accounts {
            folder: accounts.clone(),
            keys: Arc::new(MemoryKeys::default()),
            words: host_calls(),
        });
        let stores = Arc::new(stores);
        let given = stores.clone();
        let test = move || {
            let git = Arc::new(FakeGit::alone());
            let state = StoreState::new(given.clone(), git, REPOSITORY, &clone, HOST);
            let refused = |file: &Path, why: &str| {
                let read = state.read(BRANCH).unwrap_err().to_string();
                let submitted = state.next_number(BRANCH).unwrap_err().to_string();
                for said in [read, submitted] {
                    assert!(said.contains(&file.display().to_string()), "{said}");
                    assert!(said.contains(why), "{said}");
                }
                assert!(!given.folder(&Drive::local()).exists());
            };

            let host_toml = attach(&accounts);
            refused(&host_toml, "has not sent yet");
            std::fs::write(&host_toml, "not [toml").unwrap();
            refused(&host_toml, "does not read");

            // weir writes over no file that is not an attach's own.
            std::fs::remove_file(&host_toml).unwrap();
            register(&accounts, "d1");
            let fakes = world(POLICY);
            work(&fakes, "unit/a", &[("a/lib", Some("a2"))]);
            let id = submit(&sluice(&fakes, &state, peer()), "unit/a", None);
            settle(&fakes, &state);
            let landed = sluice(&fakes, &state, peer()).state_on(BRANCH, id);
            assert_eq!(landed.unwrap().unwrap().state, Stage::Landed);
            assert!(given.folder(&Drive::named("d1")).is_dir());
        };
        kit.tasks().core(move |_| test()).await;
        stores.shut().await;
    });
}
