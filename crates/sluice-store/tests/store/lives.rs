//! Whole lives of submissions through sluice's core over the fakes, the
//! state of the branch a `StoreState` over the stores of a host folder in the
//! kit's state folder, on the kit's tasks. The events of the store are the
//! branch's one record: they hold each life in its order, and the core reads
//! each life back from them, also in another process and after the stores
//! opened again. Beside the lives, what the state itself decides at a commit
//! and at a read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};
use sluice_core::machine::Files as _;
use sluice_core::records::{
    parse_lines, Event as Line, LogLine, ResultLine, State as Stage, Submission, LOG_FILE,
};
use sluice_core::{Peer, Seams, Sluice, SubmitHead, SubmitRequest};
use sluice_events::v8;
use sluice_fakes::Fakes;
use sluice_seams::{Brought, ResultAsk, Rev, State, StoreCommit, TaskProgress, TaskState, Written};
use sluice_store::decided::Thing;
use sluice_store::drive::{Drive, Stores};
use sluice_store::{Git as _, StoreState};
use weir_resident::kit::Kit;

use crate::decided::{
    combined, decision, main_branch, opened, passed, printed, run_ended, submitted,
};
use crate::git::FakeGit;

const BRANCH: &str = "main";
const REPOSITORY: &str = "o/r";

/// This computer, by the name that the core gives it.
const HOST: &str = "this-host";

/// main's gate: the `gate` checks, each combination of one submission.
pub(super) const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

/// main's gate, its one combination the deepest: every submission queued
/// tested together.
const BATCHED: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\nbatch = true\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

/// main's gate on the remote `origin`, which counts what `box` signed.
pub(super) const SIGNED: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"box\"]\nremote = \"origin\"\n\n\
    [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";

/// The changes that say a submission's life.
const LIFE: [&str; 5] = ["Submitted", "Combined", "Judged", "Landed", "Blamed"];

/// `main` in a world of the fakes, holding the project `a/` under the policy
/// `policy`, whose check `a:test` is tagged `gate`.
pub(super) fn world(policy: &str) -> Fakes {
    let fakes = Fakes::new();
    fakes
        .world
        .init(BRANCH, &[(".config/sluice.toml", policy), ("a/lib", "a1")]);
    fakes.world.task("a:test", "a/");
    fakes
}

/// `peer`'s sluice over `fakes`, its state `state`.
pub(super) fn sluice<'a>(fakes: &'a Fakes, state: &'a StoreState, peer: Peer) -> Sluice<'a> {
    let seams = Seams {
        checkout: &fakes.checkout,
        tests: &fakes.tests,
        branch: &fakes.branch,
        driver: &fakes.driver,
        state,
        deliveries: &fakes.deliveries,
        approvals: &fakes.approvals,
        quarantine: &sluice_seams::NoQuarantine,
    };
    Sluice::new(seams, &fakes.clock).as_peer(peer)
}

/// The agent `agent-a`'s work on `main` in the worktree `worktree`.
pub(super) fn work(fakes: &Fakes, worktree: &str, changes: &[(&str, Option<&str>)]) -> Rev {
    let head = fakes.world.work(&fakes.world.tip(BRANCH), changes);
    fakes.world.session(worktree, "agent-a", &head);
    head
}

/// The submission of the worktree `worktree` to `main` through `sluice`,
/// naming the drive `drive`; its number.
pub(super) fn submit(sluice: &Sluice<'_>, worktree: &str, drive: Option<&str>) -> u64 {
    sluice
        .submit(&SubmitRequest {
            head: SubmitHead::Worktree(worktree.into()),
            branch: BRANCH.into(),
            after: Vec::new(),
            priority: 0,
            subject: Some("a's work".into()),
            trace: None,
            drive: drive.map(str::to_owned),
        })
        .expect("submit runs")
        .expect("accepted")
        .id
}

/// The stores of the host folder in `kit`'s state folder.
fn stores(kit: &Kit) -> Arc<Stores> {
    let host = kit.state().join("host");
    std::fs::create_dir_all(&host).unwrap();
    Arc::new(Stores::new(
        &host,
        kit.tasks(),
        sluice_store::drive::SPOKEN,
        weir_resident::store::Build::new("a test", "a test"),
    ))
}

struct Life {
    fakes: Fakes,
    git: FakeGit,
    state: StoreState,
    stores: Arc<Stores>,
    /// The folder that holds the clones.
    clones: PathBuf,
}

/// The life of `main` under the policy `policy` in the repository `o/r`, in
/// the first clone of `kit`'s state folder, over `stores`.
fn life(kit: &Kit, stores: &Arc<Stores>, git: FakeGit, fakes: Fakes) -> Life {
    let clones = kit.state().join("clones");
    Life {
        state: clone_in(stores, &git, &clones.join("one")),
        fakes,
        git,
        stores: stores.clone(),
        clones,
    }
}

/// The branches of the clone in the folder `at`, which this makes.
fn clone_in(stores: &Arc<Stores>, git: &FakeGit, at: &Path) -> StoreState {
    std::fs::create_dir_all(at).unwrap();
    StoreState::new(stores.clone(), Arc::new(git.clone()), REPOSITORY, at, HOST)
}

/// `test` run in the kit, off its runtime as sluice's core runs, over `main`
/// under the policy `policy`, whose clone has the Git side `git`. The stores
/// are shut at the test's end.
fn in_life_on(git: FakeGit, policy: &'static str, test: impl FnOnce(&Life) + Send + 'static) {
    crate::run(|kit| async move {
        let stores = stores(&kit);
        let life = life(&kit, &stores, git, world(policy));
        kit.tasks().core(move |_| test(&life)).await;
        stores.shut().await;
    });
}

/// [`in_life_on`], of a branch with no remote.
fn in_life(policy: &'static str, test: impl FnOnce(&Life) + Send + 'static) {
    in_life_on(FakeGit::alone(), policy, test);
}

impl Life {
    fn sluice(&self) -> Sluice<'_> {
        let peer = Peer {
            repository: REPOSITORY.into(),
            signer: self.signer(),
            ..Peer::default()
        };
        assert_eq!(peer.name, HOST);
        sluice(&self.fakes, &self.state, peer)
    }

    /// The name that this computer signs by: on a remote alone.
    fn signer(&self) -> Option<String> {
        let signed = self.git.counts_signed(BRANCH).unwrap();
        signed.then(|| "box".into())
    }

    /// The branches of the clone `name`, over the same stores.
    fn clone_of(&self, name: &str) -> StoreState {
        clone_in(&self.stores, &self.git, &self.clones.join(name))
    }

    /// The agent `agent-a`'s work in the worktree `unit/a`, submitted with
    /// no drive; its number.
    fn submit(&self, changes: &[(&str, Option<&str>)]) -> u64 {
        self.submit_from("unit/a", changes, None)
    }

    fn submit_from(
        &self,
        worktree: &str,
        changes: &[(&str, Option<&str>)],
        drive: Option<&str>,
    ) -> u64 {
        work(&self.fakes, worktree, changes);
        submit(&self.sluice(), worktree, drive)
    }

    fn version(&self) -> u64 {
        self.state.read(BRANCH).unwrap().version
    }

    /// Rounds until one changes nothing.
    fn settle(&self) {
        for _ in 0..64 {
            let version = self.version();
            self.sluice().step(BRANCH).expect("a round runs");
            if version == self.version() {
                return;
            }
        }
        panic!("{BRANCH} never settled");
    }

    /// The submission `id` as the core reads it.
    fn submission(&self, id: u64) -> Submission {
        let read = self.sluice().state_on(BRANCH, id).unwrap();
        read.expect("its record")
    }

    /// The branch's log, as the store's events give it.
    fn log(&self) -> Vec<LogLine> {
        parse_lines(&self.state.read(BRANCH).unwrap().files[LOG_FILE]).unwrap()
    }

    /// Each decision in the store, in its log's order.
    fn decided(&self) -> Vec<Value> {
        let events = self.stores.events(&Drive::local()).unwrap();
        let mut decided = Vec::new();
        for (name, args) in events {
            assert_eq!(name, "v8.Decided", "the store holds decisions alone");
            assert_eq!(args["repository"], json!(REPOSITORY));
            decided.push(args);
        }
        decided
    }

    /// Each change that says a submission's life, with the time of its
    /// decision, in the store's order.
    fn said(&self) -> Vec<(String, Value)> {
        let mut said = Vec::new();
        for decided in self.decided() {
            for change in decided["changes"].as_array().unwrap() {
                if LIFE.contains(&change["change"].as_str().unwrap()) {
                    assert_eq!(decided["branch"], json!(BRANCH));
                    said.push((decided["at"].as_str().unwrap().into(), change.clone()));
                }
            }
        }
        said
    }

    /// [`Life::said`], each by its name and the submissions it names.
    fn named(&self) -> Vec<(String, Value)> {
        let said = self.said().into_iter().map(|(_, change)| {
            let numbers = change["commits"].as_array().map(|commits| {
                let numbers = commits.iter().map(|c| c["submission"].clone());
                Value::Array(numbers.collect())
            });
            let named = numbers
                .or_else(|| change.get("submissions").cloned())
                .or_else(|| change.get("submission").cloned());
            pair(
                change["change"].as_str().unwrap(),
                named.unwrap_or_default(),
            )
        });
        said.collect()
    }

    /// The landing of the log, by its submissions; it panics where none.
    fn landed(&self) -> Vec<u64> {
        let mut log = self.log().into_iter();
        log.find_map(|l| match l.event {
            Line::Landed { ids, .. } => Some(ids),
            _ => None,
        })
        .expect("a landing")
    }
}

fn pair(name: &str, named: Value) -> (String, Value) {
    (name.to_string(), named)
}

/// Whether the drive `named` has a store of its own.
fn made(life: &Life, named: &str) -> bool {
    life.stores.folder(&Drive::named(named)).exists()
}

/// Two submissions that name the drive `d1`, tested together and landed, are
/// in the one store that holds the repository's branches, each with the
/// drive that it names. The drive that they name has no store of its own.
#[test]
fn two_submissions_of_one_drive_land_in_the_repositorys_store() {
    in_life(BATCHED, |life| {
        let one = life.submit_from("unit/a", &[("a/lib", Some("a2"))], Some("d1"));
        let two = life.submit_from("unit/b", &[("a/other", Some("b"))], Some("d1"));
        life.settle();
        assert_eq!((one, two), (1, 2));
        assert_eq!(life.landed(), [one, two]);
        assert_eq!(
            life.named(),
            [
                pair("Submitted", json!(one)),
                pair("Submitted", json!(two)),
                pair("Combined", json!([one])),
                pair("Combined", json!([one, two])),
                pair("Judged", Value::Null),
                pair("Landed", json!([one, two])),
            ]
        );
        for (_, submitted) in &life.said()[..2] {
            assert_eq!(submitted["drive"], json!("d1"));
        }
        for id in [one, two] {
            assert_eq!(life.submission(id).drive.as_deref(), Some("d1"));
        }
        assert!(!made(life, "d1"));
    });
}

/// A submission that names `d1` and one that names none, tested together and
/// landed, are one combination in one store, said once.
#[test]
fn a_combination_of_two_drives_is_said_once() {
    in_life(BATCHED, |life| {
        let one = life.submit_from("unit/a", &[("a/lib", Some("a2"))], Some("d1"));
        let two = life.submit_from("unit/b", &[("a/other", Some("b"))], None);
        life.settle();
        assert_eq!(life.landed(), [one, two]);
        assert_eq!(
            life.named(),
            [
                pair("Submitted", json!(one)),
                pair("Submitted", json!(two)),
                pair("Combined", json!([one])),
                pair("Combined", json!([one, two])),
                pair("Judged", Value::Null),
                pair("Landed", json!([one, two])),
            ]
        );
        let said = life.said();
        assert_eq!(said[0].1["drive"], json!("d1"));
        assert_eq!(said[1].1["drive"], Value::Null);
        assert!(!made(life, "d1"));
    });
}

/// The time of the log's first line of the kind `of` picks out.
fn at(log: &[LogLine], of: impl Fn(&Line) -> bool) -> String {
    log.iter()
        .find(|l| of(&l.event))
        .expect("the log holds it")
        .at
        .clone()
}

#[test]
fn a_landed_life_is_in_the_store_in_order() {
    in_life(POLICY, |life| {
        let base = life.fakes.world.tip(BRANCH);
        let id = life.submit(&[("a/lib", Some("a2"))]);
        life.settle();
        let log = life.log();
        let mut lines = log.iter().map(|l| l.event.clone());
        let testing = lines.find(|e| matches!(e, Line::Testing { .. }));
        let Some(Line::Testing { combination, .. }) = testing else {
            panic!("{id} was never under test: {log:?}");
        };
        let landing = lines.find(|e| matches!(e, Line::Landed { .. }));
        let Some(Line::Landed { to, .. }) = landing else {
            panic!("{id} never landed: {log:?}");
        };
        let landed = life.submission(id);
        assert_eq!(landed.state, Stage::Landed);
        assert_eq!(life.fakes.world.tip(BRANCH), to);

        let said = life.said();
        let names: Vec<&str> = said
            .iter()
            .map(|(_, c)| c["change"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Submitted", "Combined", "Judged", "Landed"]);
        let times: Vec<String> = said.iter().map(|(at, _)| at.clone()).collect();
        assert_eq!(
            times,
            [
                at(&log, |e| matches!(e, Line::Submitted { .. })),
                at(&log, |e| matches!(e, Line::Testing { .. })),
                at(&log, |e| matches!(e, Line::Result { .. })),
                at(&log, |e| matches!(e, Line::Landed { .. })),
            ]
        );
        assert_eq!(
            said[0].1,
            json!({
                "change": "Submitted", "submission": id, "head": landed.head.0,
                "work": "unit/a", "agent": "agent-a", "from_head": null, "host": null,
                "subject": "a's work", "submitted_at": times[0], "attempt": 1, "after": [],
                "priority": 0, "group": null, "drive": null, "promotion_policy": "auto",
                "takes": null,
            })
        );
        let formed = &said[1].1;
        assert_eq!(formed["on"], json!(base.0));
        assert_eq!(formed["revision"], json!(combination.0));
        assert_eq!(formed["submissions"], json!([id]));
        assert_eq!(
            said[2].1,
            json!({
                "change": "Judged", "combination": formed["combination"], "result": "passed",
                "failed": [], "unsigned": [], "unproven": [], "uncounted": [],
                "quarantined": [], "quarantine_unread": null, "window": 1,
            })
        );
        assert_eq!(
            said[3].1,
            json!({
                "change": "Landed", "how": "tested",
                "commits": [{"commit": to.0, "submission": id, "tested": null}],
            })
        );
    });
}

#[test]
fn a_blamed_life_is_in_the_store_in_order() {
    in_life(POLICY, |life| {
        life.fakes.world.fails_with("a:test", "a/lib", "broken");
        let base = life.fakes.world.tip(BRANCH);
        let id = life.submit(&[("a/lib", Some("broken"))]);
        life.settle();
        let log = life.log();
        let mut lines = log.iter().map(|l| l.event.clone());
        let blamed = lines.find(|e| matches!(e, Line::Blamed { .. }));
        let Some(Line::Blamed { combination, .. }) = blamed else {
            panic!("{id} was never blamed: {log:?}");
        };
        let failed = life.submission(id);
        assert_eq!(failed.state, Stage::Failed);
        assert_eq!(life.fakes.world.tip(BRANCH), base);

        let said = life.said();
        let names: Vec<&str> = said
            .iter()
            .map(|(_, c)| c["change"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Submitted", "Combined", "Judged", "Blamed"]);
        let formed = &said[1].1;
        assert_eq!(formed["revision"], json!(combination.0));
        assert_eq!(formed["submissions"], json!([id]));
        let (judged_at, judged) = &said[2];
        assert_eq!(*judged_at, at(&log, |e| matches!(e, Line::Result { .. })));
        assert_eq!(judged["combination"], formed["combination"]);
        assert_eq!(judged["result"], json!("failed"));
        let failed = judged["failed"].as_array().unwrap();
        let tasks: Vec<&Value> = failed.iter().map(|f| &f["task"]).collect();
        assert_eq!(tasks, [&json!("a:test")]);
        let (blamed_at, blamed) = &said[3];
        assert_eq!(*blamed_at, at(&log, |e| matches!(e, Line::Blamed { .. })));
        assert_eq!(
            *blamed,
            json!({
                "change": "Blamed", "submission": id, "combination": formed["combination"],
            })
        );
    });
}

/// A life on a remote that counts signed results: they are read back from
/// the store by their signatures alone. This host alone forms combinations of
/// the head, so it stays in its clone.
#[test]
fn a_life_on_a_remote_lands_on_its_signed_results() {
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    in_life_on(git, SIGNED, |life| {
        life.fakes.world.signs_as("box");
        life.fakes.world.on_remote(BRANCH);
        let id = life.submit(&[("a/lib", Some("a2"))]);
        let head = life.submission(id).head;
        assert!(!life.git.heads().contains(&head));
        for _ in 0..64 {
            if life.submission(id).state == Stage::Landed {
                break;
            }
            life.sluice().step(BRANCH).expect("a round runs");
        }
        assert_eq!(life.submission(id).state, Stage::Landed);
        // No branch of a remote is of one store alone.
        for decided in life.decided() {
            assert_eq!(decided["owner"], Value::Null);
        }
        let results = || -> Vec<ResultLine> {
            let found = life.state.results_for(BRANCH, &ResultAsk::every());
            parse_lines(&found.unwrap()).unwrap()
        };
        let counted = results();
        assert!(counted.iter().any(|line| line.task == "a:test"));
        assert!(counted
            .iter()
            .all(|line| line.signer.as_deref() == Some("box")));
        // Of a signer that the policy names no more, nothing counts.
        life.git.trust(&["another"]);
        assert_eq!(results(), []);
    });
}

/// Another process over the same stores reads what the first wrote.
#[test]
fn another_state_on_the_same_stores_reads_the_same_branch() {
    in_life(POLICY, |life| {
        let id = life.submit(&[("a/lib", Some("a2"))]);
        life.settle();
        let another = life.clone_of("one");
        let (first, again) = (life.state.read(BRANCH), another.read(BRANCH));
        assert_eq!(first.unwrap(), again.unwrap());
        assert_eq!(another.branches().unwrap(), [BRANCH]);
        assert_eq!(another.client(), life.state.client());
        assert_eq!(another.next_number(BRANCH).unwrap(), id + 1);
        let name = format!("{id}.json");
        let finished = another.read_finished(BRANCH, &name).unwrap();
        assert!(finished.is_some());
        assert_eq!(finished, life.state.read_finished(BRANCH, &name).unwrap());
        let all = another.read_all_finished(BRANCH).unwrap();
        assert_eq!(all, BTreeMap::from([(name, finished.unwrap())]));
    });
}

/// The stores shut and opened again, as a host that restarts does: the
/// branch stands where it was, and the queue goes on.
#[test]
fn a_branch_goes_on_after_its_stores_open_again() {
    crate::run(|kit| async move {
        let first = stores(&kit);
        let one = life(&kit, &first, FakeGit::alone(), world(POLICY));
        let (fakes, before, client) = kit
            .tasks()
            .core(move |_| {
                assert_eq!(one.submit(&[("a/lib", Some("a2"))]), 1);
                one.settle();
                assert_eq!(one.submission(1).state, Stage::Landed);
                // This one waits in the queue through the restart.
                assert_eq!(one.submit(&[("a/lib", Some("a3"))]), 2);
                let read = one.state.read(BRANCH).unwrap();
                (one.fakes, read, one.state.client())
            })
            .await;
        first.shut().await;
        drop(first);

        let second = stores(&kit);
        let two = life(&kit, &second, FakeGit::alone(), fakes);
        kit.tasks()
            .core(move |_| {
                assert_eq!(two.state.client(), client);
                assert_eq!(two.state.read(BRANCH).unwrap(), before);
                two.settle();
                for id in [1, 2] {
                    assert_eq!(two.submission(id).state, Stage::Landed);
                }
                assert_eq!(two.submit(&[("a/lib", Some("a4"))]), 3);
            })
            .await;
        second.shut().await;
    });
}

/// Commits `decided` and `files` to `main` as `state`, as decided at
/// `read_at`, under the branch's lock.
pub(super) fn put(
    state: &StoreState,
    read_at: u64,
    decided: Vec<v8::Decided>,
    files: Brought,
) -> Written {
    let _lock = state.wait_lock(BRANCH).unwrap();
    let commit = StoreCommit {
        read_at,
        decided,
        files,
        submitters: Vec::new(),
    };
    state.commit(BRANCH, commit).unwrap()
}

/// The decision `n`, which submits `work` as the submission `number`.
fn submits(n: u32, number: i64, work: &str) -> Vec<v8::Decided> {
    let read = vec![Thing::Numbers.read(None), Thing::Queue.read(None)];
    vec![decision(
        n,
        &main_branch(),
        read,
        json!([submitted(number, work)]),
    )]
}

#[test]
fn a_commit_is_refused_where_another_wrote_since_it_read() {
    in_life_on(FakeGit::on_a_remote(), POLICY, |life| {
        // Two clones of one repository on one remote share its queue.
        let another = life.clone_of("two");
        let read_at = life.version();
        assert_eq!(read_at, 0);
        let first = put(&another, read_at, submits(1, 1, "b"), Brought::default());
        assert_eq!(first, Written::Written(1));

        let before = life.state.read(BRANCH).unwrap();
        let late = put(&life.state, read_at, submits(2, 1, "a"), Brought::default());
        assert_eq!(late, Written::Refused);
        // So is one of the present version with a number that is taken.
        let taken = put(&life.state, 1, submits(3, 1, "a"), Brought::default());
        assert_eq!(taken, Written::Refused);
        // Neither left anything in the store.
        assert_eq!(life.state.read(BRANCH).unwrap(), before);
        assert_eq!(life.decided().len(), 1);

        // Read again, and decided on what it read, it stands.
        let again = put(&life.state, 1, submits(4, 2, "a"), Brought::default());
        assert_eq!(again, Written::Written(2));
        assert_eq!(another.read(BRANCH).unwrap().version, 2);
    });
}

#[test]
fn a_first_number_follows_the_highest_landing() {
    in_life(POLICY, |life| {
        assert_eq!(life.state.next_number(BRANCH).unwrap(), 1);
        life.git.landed(330);
        assert_eq!(life.state.next_number(BRANCH).unwrap(), 331);
        let first = put(&life.state, 0, submits(1, 1, "a"), Brought::default());
        assert_eq!(first, Written::Refused);
        let follows = put(&life.state, 0, submits(2, 331, "a"), Brought::default());
        assert_eq!(follows, Written::Written(1));
        // From then on the store alone counts.
        life.git.landed(400);
        assert_eq!(life.state.next_number(BRANCH).unwrap(), 332);
    });
}

/// Two clones of one name and no remote, on one computer: their branches
/// would share one queue, though neither has the other's commits.
#[test]
fn a_clone_is_refused_where_another_of_its_name_has_live_work() {
    in_life(POLICY, |life| {
        let submit = |change: &str| {
            work(&life.fakes, "unit/a", &[("a/lib", Some(change))]);
            // The session has a path, so this computer keeps the submitter.
            life.fakes.world.at_path("unit/a", "/work/unit-a");
            submit(&life.sluice(), "unit/a", None)
        };
        let id = submit("a2");
        let kept = life.submission(id).from.path;
        assert_eq!(kept.as_deref(), Some("/work/unit-a"));
        // No event of the drive's store holds that path.
        let events = json!(life.decided()).to_string();
        assert!(!events.contains("/work/unit-a"), "{events}");

        let another = life.clone_of("two");
        let why = another.read(BRANCH).unwrap_err().to_string();
        let first = life.clones.join("one");
        assert!(why.contains("has no remote"), "{why}");
        assert!(why.contains(&*first.to_string_lossy()), "{why}");
        assert!(life.state.read(BRANCH).is_ok(), "the clone reads its own");

        // Work that is over holds the name no more.
        life.settle();
        assert_eq!(life.submission(id).state, Stage::Landed);
        assert!(another.read(BRANCH).is_ok());

        // Nor does a clone that is gone.
        submit("a3");
        assert!(another.read(BRANCH).is_err());
        std::fs::remove_dir_all(&first).unwrap();
        assert!(another.read(BRANCH).is_ok());
    });
}

/// What runs printed is kept for the last twenty combinations that this
/// computer ran, and no file that a kept one shares is dropped.
#[test]
fn old_output_is_dropped_past_the_last_twenty_combinations() {
    in_life(POLICY, |life| {
        let files = life.stores.files();
        // The third printed what the last one prints.
        let text = |n: u32| match n {
            3 | 23 => "it failed as before\n".to_string(),
            n => format!("it failed, {n}\n"),
        };
        let digest = |n: u32| printed(&text(n)).0;
        for n in 1..=23 {
            let (named, output) = printed(&text(n));
            let (combination, run) = (format!("c{n}"), format!("c{n}/0"));
            // The first ran on another computer.
            let host = if n == 1 { "annex" } else { HOST };
            let changes = json!([
                submitted(n.into(), &format!("w{n}")),
                combined(&combination, &[n.into()]),
                opened(&run, &combination, &["a:test"]),
                run_ended(&run, &["a:test"], json!({"digest": named, "host": host})),
            ]);
            let read = vec![Thing::Numbers.read(None), Thing::Queue.read(None)];
            let decided = decision(n, &main_branch(), read, changes);
            let brought = Brought {
                outputs: BTreeMap::from([(named, output)]),
                folder: life.state.outputs(),
                ..Brought::default()
            };
            let written = put(&life.state, u64::from(n) - 1, vec![decided], brought);
            assert_eq!(written, Written::Written(n.into()));
            if n == 21 {
                assert!(files.output(&digest(2), None).is_some(), "twenty are kept");
            }
        }
        let gone: BTreeSet<u32> = (1..=23)
            .filter(|n| files.output(&digest(*n), None).is_none())
            .collect();
        assert_eq!(gone, BTreeSet::from([2]));
        let parts = Path::new(&life.state.outputs()).join(format!("{}.d", digest(2)));
        assert!(!parts.exists(), "its parts are gone with it");
    });
}

/// What no event says is this process's memory of one clone: another clone
/// of the same branch has none of it, and the same clone has all of it.
#[test]
fn what_memory_keeps_is_of_one_clone() {
    in_life_on(FakeGit::on_a_remote(), POLICY, |life| {
        let (same, another) = (life.clone_of("one"), life.clone_of("two"));
        let running = TaskProgress {
            target: "a:test".into(),
            state: TaskState::Running,
            started: Some("2026-12-25T09:26:00Z".into()),
            ended: None,
            exit: None,
        };
        let state = &life.state;
        state.keep_refusal(BRANCH, Some(b"refused")).unwrap();
        state
            .put_progress(BRANCH, "c1", Some(std::slice::from_ref(&running)))
            .unwrap();
        state.observe(BRANCH, 7, "2026-12-25T09:26:00Z").unwrap();

        assert_eq!(same.refusal(BRANCH).unwrap(), Some(b"refused".to_vec()));
        let progress = BTreeMap::from([("c1".to_string(), vec![running])]);
        assert_eq!(same.progress(BRANCH).unwrap(), progress);
        assert_eq!(same.observed(BRANCH).unwrap().unwrap().0, 7);

        assert_eq!(another.refusal(BRANCH).unwrap(), None);
        assert!(another.progress(BRANCH).unwrap().is_empty());
        assert_eq!(another.observed(BRANCH).unwrap(), None);
        assert_eq!(same.refusal("bolt/x").unwrap(), None, "it is of one branch");

        // The lock is of the clone's branch too.
        let held = state.lock(BRANCH).unwrap();
        assert!(held.is_some());
        assert!(same.lock(BRANCH).unwrap().is_none());
        assert!(another.lock(BRANCH).unwrap().is_some());
        drop(held);
        assert!(same.lock(BRANCH).unwrap().is_some());

        same.keep_refusal(BRANCH, None).unwrap();
        same.put_progress(BRANCH, "c1", None).unwrap();
        assert_eq!(state.refusal(BRANCH).unwrap(), None);
        assert!(state.progress(BRANCH).unwrap().is_empty());
        // None of it is an event.
        assert!(life.decided().is_empty());
    });
}

/// The results of a branch with no remote are this store's own, and none
/// claims a signature.
#[test]
fn a_branch_with_no_remote_counts_its_own_results_unsigned() {
    in_life(POLICY, |life| {
        let changes = json!([
            submitted(1, "a"),
            combined("c1", &[1]),
            opened("c1/0", "c1", &["a:test"]),
        ]);
        let read = vec![Thing::Numbers.read(None), Thing::Queue.read(None)];
        let formed = decision(1, &main_branch(), read, changes);
        let ended = decision(
            2,
            &main_branch(),
            vec![Thing::Claim("c1/0".into()).read(None)],
            json!([
                passed("a:test", "k1", "c1"),
                run_ended("c1/0", &["a:test"], Value::Null),
            ]),
        );
        // The two are one commit, and the second rests on the first.
        let written = put(&life.state, 0, vec![formed, ended], Brought::default());
        assert_eq!(written, Written::Written(2));
        let ask = ResultAsk::default().key("a:test", "k1");
        let found = life.state.results_for(BRANCH, &ask).unwrap();
        let lines: Vec<ResultLine> = parse_lines(&found).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].signer, None);
        let signed = life.state.signed(BRANCH, &found).unwrap();
        assert!(signed.runs.is_empty());
        assert_eq!(signed.counted, found);
    });
}

/// [`SIGNED`], two combinations tested at once.
const SIGNED_TWO: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\nbatch = false\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"box\"]\nremote = \"origin\"\n\n\
    [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";

/// landing-proof's "A changed result": the second combination passed on its
/// signed results while the first was under test. Those results were changed
/// before its turn to land, so the landing, which verifies each signature
/// again, counts them as missing and lands the first alone.
#[test]
fn a_landing_verifies_each_signature_again() {
    for changed in [false, true] {
        let git = FakeGit::on_a_remote().signing_as("box");
        git.trust(&["box"]);
        in_life_on(git, SIGNED_TWO, move |life| {
            let world = &life.fakes.world;
            world.signs_as("box");
            world.on_remote(BRANCH);
            world.hold_runs(true);
            let one = life.submit_from("unit/a", &[("a/lib", Some("a2"))], None);
            let two = life.submit_from("unit/b", &[("a/other", Some("b"))], None);
            let round = || life.sluice().step(BRANCH).expect("a round runs");
            let stage = |id| life.submission(id).state;
            let rounds_until = |done: &dyn Fn() -> bool| {
                for _ in 0..16 {
                    if done() {
                        break;
                    }
                    round();
                }
                assert!(done(), "#1 {:?}, #2 {:?}", stage(one), stage(two));
            };
            rounds_until(&|| world.live_runs() == 2);
            let tested = life.submission(two).tested.expect("tested");
            world.complete(&tested.combination);
            rounds_until(&|| stage(two) == Stage::Passed);
            assert_ne!(stage(one), Stage::Landed);

            if changed {
                life.git.change_results_on(&tested.combination);
            }
            world.complete_all();
            rounds_until(&|| stage(one) == Stage::Landed);
            let ends = [Stage::Landed, Stage::Failed];
            rounds_until(&|| ends.contains(&stage(two)));
            let read = life.submission(two);
            if !changed {
                assert_eq!(read.state, Stage::Landed);
                return;
            }
            assert_eq!(read.state, Stage::Failed, "{read:?}");
            assert!(!read.failed.is_empty());
            assert!(read.failed.iter().all(|f| f.unsigned_pass.is_some()));
        });
    }
}

/// satisfies: "A quiet store gains signs of life alone". Twenty submissions
/// land one after another on a remote, then a day of rounds passes with
/// nothing queued.
#[test]
fn a_quiet_day_writes_signs_of_life_alone() {
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    in_life_on(git, SIGNED, |life| {
        life.fakes.world.signs_as("box");
        life.fakes.world.on_remote(BRANCH);
        let kinds = |from: usize| -> BTreeMap<String, usize> {
            let mut kinds = BTreeMap::new();
            for decided in &life.decided()[from..] {
                let changes = decided["changes"].as_array().unwrap();
                let named: BTreeSet<&str> = changes
                    .iter()
                    .map(|c| c["change"].as_str().unwrap())
                    .collect();
                let named: Vec<&str> = named.into_iter().collect();
                *kinds.entry(named.join("+")).or_default() += 1;
            }
            kinds
        };
        for n in 0..20 {
            let id = life.submit(&[("a/lib", Some(&format!("work {n}")))]);
            for _ in 0..64 {
                if life.submission(id).state == Stage::Landed {
                    break;
                }
                life.sluice().step(BRANCH).expect("a round runs");
            }
            assert_eq!(life.submission(id).state, Stage::Landed);
        }
        life.sluice().step(BRANCH).expect("a round runs");
        let worked = life.decided().len();
        // About fourteen for each landing, its signs of life among them.
        assert!(worked <= 20 * 15, "{worked}: {:?}", kinds(0));
        for _ in 0..288 {
            life.fakes.world.advance(chrono::Duration::minutes(5));
            life.sluice().step(BRANCH).expect("a round runs");
        }
        assert_eq!(kinds(worked).into_keys().collect::<Vec<_>>(), ["HostAlive"]);
    });
}
