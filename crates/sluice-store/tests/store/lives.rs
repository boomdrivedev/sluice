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
use sluice_events::Event;
use sluice_fakes::Fakes;
use sluice_seams::{
    Brought, Deliveries as _, Outcome, Quarantine as _, QuarantineState, ResultAsk, Rev, State,
    StoreCommit, StoreEvent, TaskProgress, TaskState, TaskTests, Written,
};
use sluice_store::drive::{Drive, Stores};
use sluice_store::{Git as _, StoreDeliveries, StoreQuarantine, StoreState};
use weir_resident::kit::Kit;

use crate::decided::printed;
use crate::events::{but, claimed, finished, formed, lead, passed, planned, submitted};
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

/// The events that say a submission's life. None says that a combination
/// passed: the ends of its runs do.
pub(super) const LIFE: [&str; 7] = [
    "v8.WorkSubmitted",
    "v8.CombinationFormed",
    "v8.RunFinished",
    "v8.CombinationFailed",
    "v8.LandingStarted",
    "v8.LandingCompleted",
    "v8.SubmissionRejected",
];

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

    /// Each event of the store, by its name, in its log's order.
    fn events(&self) -> Vec<(String, Value)> {
        let events = self.stores.events(&Drive::local()).unwrap();
        for (name, args) in &events {
            assert!(name.starts_with("v8."), "the store holds {name}");
            assert_eq!(args["repository"], json!(REPOSITORY));
            assert_eq!(args["branch"], json!(BRANCH));
        }
        events
    }

    /// Each event that says a submission's life, in the store's order.
    fn said(&self) -> Vec<(String, Value)> {
        let mut said = self.events();
        said.retain(|(name, _)| LIFE.contains(&name.as_str()));
        said
    }

    /// [`Life::said`], each by its name and the numbers of the submissions it
    /// names.
    fn named(&self) -> Vec<(String, Vec<u64>)> {
        let number = |id: &Value| {
            let number = self.state.number_of(BRANCH, id.as_str().unwrap());
            number.unwrap().expect("the submission has a number")
        };
        let said = self.said().into_iter().map(|(name, args)| {
            let commits = args["commits"].as_array().into_iter().flatten();
            let ids = args["submission_ids"].as_array().into_iter().flatten();
            let one = args.get("submission_id").into_iter();
            let all = commits.map(|c| &c["submission_id"]).chain(ids).chain(one);
            (name, all.map(number).collect())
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

/// The event `name` of a life, which names `submissions`.
fn pair(name: &str, submissions: &[u64]) -> (String, Vec<u64>) {
    (format!("v8.{name}"), submissions.to_vec())
}

/// `args` with none of the ids that sluice makes, the ids taken out of it
/// checked to be there.
fn without_ids(mut args: Value, ids: &[&str]) -> Value {
    let fields = args.as_object_mut().unwrap();
    for id in ids {
        assert!(fields.remove(*id).is_some_and(|id| !id.is_null()), "{id}");
    }
    args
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
                pair("WorkSubmitted", &[one]),
                pair("WorkSubmitted", &[two]),
                pair("CombinationFormed", &[one]),
                pair("CombinationFormed", &[one, two]),
                pair("RunFinished", &[]),
                pair("LandingStarted", &[one, two]),
                pair("LandingCompleted", &[]),
            ]
        );
        for (_, submitted) in &life.said()[..2] {
            assert_eq!(submitted["drive_id"], json!("d1"));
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
                pair("WorkSubmitted", &[one]),
                pair("WorkSubmitted", &[two]),
                pair("CombinationFormed", &[one]),
                pair("CombinationFormed", &[one, two]),
                pair("RunFinished", &[]),
                pair("LandingStarted", &[one, two]),
                pair("LandingCompleted", &[]),
            ]
        );
        let said = life.said();
        assert_eq!(said[0].1["drive_id"], json!("d1"));
        assert_eq!(said[1].1["drive_id"], Value::Null);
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
        let names: Vec<&str> = said.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "v8.WorkSubmitted",
                "v8.CombinationFormed",
                "v8.RunFinished",
                "v8.LandingStarted",
                "v8.LandingCompleted",
            ]
        );
        let times: Vec<&str> = said
            .iter()
            .map(|(_, e)| e["at"].as_str().unwrap())
            .collect();
        let judged_at = at(&log, |e| matches!(e, Line::Result { .. }));
        let landed_at = at(&log, |e| matches!(e, Line::Landed { .. }));
        assert_eq!(
            times,
            [
                at(&log, |e| matches!(e, Line::Submitted { .. })),
                at(&log, |e| matches!(e, Line::Testing { .. })),
                judged_at.clone(),
                // The turn that reads the pass begins the landing.
                judged_at,
                landed_at,
            ]
        );
        assert_eq!(
            without_ids(
                said[0].1.clone(),
                // Its cause is the request that asked for it.
                &["event_id", "cause", "submission_id"],
            ),
            json!({
                "repository": REPOSITORY, "branch": BRANCH, "branch_has_remote": false,
                "host": HOST, "at": times[0], "source_branch": "unit/a",
                "pull_request": null, "head_revision": landed.head.0, "title": "a's work",
                "submitted_by": "agent-a", "launch_id": null, "lease_number": null,
                "drive_id": null, "launch_event_number": null, "promotion_policy": "auto",
                "land_after_submission_ids": [], "priority": 0, "merges_base_branch": null,
                "group_id": null, "group_size": 1,
            })
        );
        let submission = &said[0].1["submission_id"];
        let formed = &said[1].1;
        assert_eq!(formed["branch_revision"], json!(base.0));
        assert_eq!(formed["combined_revision"], json!(combination.0));
        assert_eq!(formed["submission_ids"], json!([submission]));
        let results = said[2].1["check_results"].as_array().unwrap();
        let results: Vec<(&Value, &Value)> = results
            .iter()
            .map(|c| (&c["check"], &c["outcome_for_gate"]))
            .collect();
        // The tag that the gate requires, and the check that it names.
        let each = [json!("#gate"), json!("a:test")];
        let passed = json!("passed");
        assert_eq!(results, each.each_ref().map(|check| (check, &passed)));
        let landing = &said[3].1;
        assert_eq!(landing["from_revision"], json!(base.0));
        assert_eq!(landing["to_revision"], json!(to.0));
        assert_eq!(
            landing["commits"],
            json!([{
                "submission_id": submission, "landed_revision": to.0,
                "combination_id": formed["combination_id"],
            }])
        );
        assert_eq!(said[4].1["landing_id"], landing["landing_id"]);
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
        let names: Vec<&str> = said.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "v8.WorkSubmitted",
                "v8.CombinationFormed",
                "v8.RunFinished",
                "v8.CombinationFailed",
                "v8.SubmissionRejected",
            ]
        );
        let submission = &said[0].1["submission_id"];
        let formed = &said[1].1;
        assert_eq!(formed["combined_revision"], json!(combination.0));
        assert_eq!(formed["submission_ids"], json!([submission]));
        let judged = &said[3].1;
        let judged_at = at(&log, |e| matches!(e, Line::Result { .. }));
        assert_eq!(judged["at"], json!(judged_at));
        assert_eq!(judged["combination_id"], formed["combination_id"]);
        assert_eq!(judged["reason"], json!("checks_failed"));
        assert_eq!(judged["blames_submission"], json!(true));
        assert_eq!(judged["failed_checks"], json!(["a:test"]));
        let blamed = &said[4].1;
        let blamed_at = at(&log, |e| matches!(e, Line::Blamed { .. }));
        assert_eq!(blamed["at"], json!(blamed_at));
        assert_eq!(blamed["submission_id"], *submission);
        assert_eq!(blamed["combination_id"], formed["combination_id"]);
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
        for (name, args) in life.events() {
            assert_eq!(args["branch_has_remote"], json!(true), "{name}");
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
        assert_eq!(another.next_number(BRANCH).unwrap().number, id + 1);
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

/// Commits `events` and `files` to `main` as `state`, as decided at
/// `read_at`, under the branch's lock.
pub(super) fn put(state: &StoreState, read_at: u64, events: Vec<Event>, files: Brought) -> Written {
    let _lock = state.wait_lock(BRANCH).unwrap();
    let commit = StoreCommit {
        read_at,
        events,
        files,
        ..StoreCommit::default()
    };
    state.commit(BRANCH, commit).unwrap()
}

#[test]
fn a_commit_is_refused_where_another_wrote_since_it_read() {
    in_life_on(FakeGit::on_a_remote(), POLICY, |life| {
        // Two clones of one repository on one remote share its queue.
        let another = life.clone_of("two");
        let read_at = life.version();
        assert_eq!(read_at, 0);
        let submits = |n: u32, work: &str| vec![submitted(n, &format!("s{n}"), work)];
        let first = put(&another, read_at, submits(1, "b"), Brought::default());
        assert_eq!(first, Written::Written(1));

        let before = life.state.read(BRANCH).unwrap();
        let late = put(&life.state, read_at, submits(2, "a"), Brought::default());
        assert_eq!(late, Written::Refused);
        // It left nothing in the store.
        assert_eq!(life.state.read(BRANCH).unwrap(), before);
        assert_eq!(life.events().len(), 1);

        // Read again, and decided on what it read, it stands.
        let again = put(&life.state, 1, submits(2, "a"), Brought::default());
        assert_eq!(again, Written::Written(2));
        assert_eq!(another.read(BRANCH).unwrap().version, 2);
    });
}

#[test]
fn a_first_number_follows_the_highest_landing() {
    in_life(POLICY, |life| {
        let next = || {
            let next = life.state.next_number(BRANCH).unwrap();
            (next.number, next.starts)
        };
        assert_eq!(next(), (1, true));
        life.git.landed(330);
        assert_eq!(next(), (331, true));
        assert_eq!(life.submit(&[("a/lib", Some("a2"))]), 331);
        // From then on the store alone counts.
        life.git.landed(400);
        assert_eq!(next(), (332, false));
        assert_eq!(
            life.submit_from("unit/b", &[("a/other", Some("b"))], None),
            332
        );
    });
}

/// Nor does it name a submission that an outcome told of before the count
/// started: the new one's outcome would have its key, and read as told.
#[test]
fn a_first_number_is_above_each_one_that_an_outcome_was_told_of() {
    in_life(POLICY, |life| {
        life.git.landed(340);
        let kept = StoreDeliveries::new(life.stores.clone());
        let next = || life.state.next_number(BRANCH).unwrap().number;
        for (repository, number, first) in [
            ("another/one", 900, 341),
            ("O/R", 341, 342),
            (REPOSITORY, 345, 346),
        ] {
            let told = StoreEvent {
                name: "Delivery".into(),
                args: json!({
                    "key": format!("{repository}:main:{number}:failed"),
                    "readers": [format!("{repository}:unit/a")],
                    "message": "it failed",
                    "format": "weir-delivery/3",
                    "recorded_at": "2026-12-26T09:00:00Z",
                    "expires_at": "2027-01-02T09:00:00Z",
                }),
            };
            kept.add("local", &[told]).unwrap();
            assert_eq!(next(), first);
        }
    });
}

/// The count starts at what the remote holds as it is asked, and where the
/// remote does not answer, a submit writes nothing and says why.
#[test]
fn a_first_number_is_read_at_the_remote() {
    in_life_on(FakeGit::on_a_remote(), SIGNED, |life| {
        life.fakes.world.on_remote(BRANCH);
        life.git.landed_at_the_remote(330);
        life.git.silent(Some("origin does not answer"));
        let why = life.state.next_number(BRANCH).unwrap_err().to_string();
        assert!(why.contains("origin does not answer"), "{why}");
        work(&life.fakes, "unit/a", &[("a/lib", Some("a2"))]);
        let request = SubmitRequest {
            head: SubmitHead::Worktree("unit/a".into()),
            branch: BRANCH.into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        assert!(life.sluice().submit(&request).is_err());
        assert!(life.events().is_empty(), "{:?}", life.events());
        life.git.silent(None);
        assert_eq!(life.state.next_number(BRANCH).unwrap().number, 331);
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
        let events = json!(life.events()).to_string();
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
        let led = put(&life.state, 0, vec![lead(1, 1)], Brought::default());
        assert_eq!(led, Written::Written(1));
        for n in 1..=23 {
            let (named, output) = printed(&text(n));
            let (combination, run) = (format!("c{n}"), format!("c{n}/0"));
            // The first ran on another computer.
            let host = if n == 1 { "annex" } else { HOST };
            let (submission, at) = (format!("s{n}"), n * 5);
            let end = finished(at + 4, &run, at + 3, &[passed("a:test", "k1")]);
            let end = but(end, json!({"output_sha256": named, "file_host": host}));
            let events = vec![
                submitted(at, &submission, &format!("w{n}")),
                formed(at + 1, &combination, &[&submission]),
                planned(at + 2, &run, &combination, 1, &["a:test"]),
                claimed(at + 3, &run),
                end,
            ];
            let brought = Brought {
                outputs: BTreeMap::from([(named, output)]),
                folder: life.state.outputs(),
                ..Brought::default()
            };
            let read_at = u64::from(n) * 5 - 4;
            let written = put(&life.state, read_at, events, brought);
            assert_eq!(written, Written::Written(read_at + 5));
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

/// What no event says of a branch with no remote is this process's memory of
/// one clone: another clone of the same name has none of it, and the same clone
/// has all of it.
#[test]
fn what_memory_keeps_is_of_one_clone() {
    in_life_on(FakeGit::alone(), POLICY, |life| {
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
        assert!(life.events().is_empty());
    });
}

/// The results of a branch with no remote are this store's own, and none
/// claims a signature.
#[test]
fn a_branch_with_no_remote_counts_its_own_results_unsigned() {
    in_life(POLICY, |life| {
        let events = vec![
            lead(1, 1),
            submitted(2, "s1", "a"),
            formed(3, "c1", &["s1"]),
            planned(4, "c1/0", "c1", 1, &["a:test"]),
            claimed(5, "c1/0"),
            finished(6, "c1/0", 5, &[passed("a:test", "k1")]),
        ];
        // They are one commit, and each rests on those before it.
        let written = put(&life.state, 0, events, Brought::default());
        assert_eq!(written, Written::Written(6));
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

/// Twenty submissions land one after another on a remote, then a day of
/// rounds passes with nothing queued. No event says that a host is there: the
/// live connection alone does.
#[test]
fn a_quiet_day_writes_no_event() {
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    in_life_on(git, SIGNED, |life| {
        life.fakes.world.signs_as("box");
        life.fakes.world.on_remote(BRANCH);
        let kinds = |from: usize| -> BTreeMap<String, usize> {
            let mut kinds = BTreeMap::new();
            for (name, _) in &life.events()[from..] {
                *kinds.entry(name.clone()).or_default() += 1;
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
        let worked = life.events().len();
        assert!(worked <= 20 * 15, "{worked}: {:?}", kinds(0));
        for _ in 0..288 {
            life.fakes.world.advance(chrono::Duration::minutes(5));
            life.sluice().step(BRANCH).expect("a round runs");
        }
        assert_eq!(kinds(worked), BTreeMap::new());
    });
}

/// The store of this computer alone does not open until this file is gone.
fn shut_out(life: &Life) -> PathBuf {
    let folder = life.stores.host_store().folder();
    std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
    std::fs::write(&folder, "in the way").unwrap();
    folder
}

/// The store of this computer alone opens again, and has taken what waited.
fn let_in(life: &Life, in_the_way: PathBuf) {
    std::fs::remove_file(in_the_way).unwrap();
    // It is left alone for a while after it failed.
    for _ in 0..1000 {
        life.state
            .keep_facts(BRANCH, Vec::new(), BTreeMap::new())
            .unwrap();
        if life.state.facts_refused().is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{:?}", life.state.facts_refused());
}

/// How many events `named` the store of this computer alone has.
fn kept_here(life: &Life, named: &str) -> usize {
    let events = life.stores.host_store().events().unwrap();
    events.iter().filter(|(name, _)| name == named).count()
}

/// Rule 44a: where the store of this computer alone neither opens nor takes
/// an event, a submit from a worktree is written, and lands, with its
/// submitter in memory. The next write puts it in the store.
#[test]
fn work_goes_on_while_this_computers_own_store_does_not_open() {
    in_life(POLICY, |life| {
        let in_the_way = shut_out(life);
        let submit = |change: &str| {
            work(&life.fakes, "unit/a", &[("a/lib", Some(change))]);
            life.fakes.world.at_path("unit/a", "/work/unit-a");
            submit(&life.sluice(), "unit/a", None)
        };
        let id = submit("a2");
        let from = life.submission(id).from.path;
        assert_eq!(from.as_deref(), Some("/work/unit-a"));
        assert!(life.state.facts_refused().is_some());
        assert_eq!(life.state.branches().unwrap(), [BRANCH]);
        life.settle();
        assert_eq!(life.submission(id).state, Stage::Landed);

        let_in(life, in_the_way);
        assert_eq!(kept_here(life, "v1.SubmitterRecorded"), 1);
        submit("a3");
        assert_eq!(life.state.facts_refused(), None);
        assert_eq!(kept_here(life, "v1.SubmitterRecorded"), 2);
    });
}

/// Rules 44a and 44b: the tries of a release that fails are counted while the
/// store of this computer alone takes nothing, so the checkout is held after
/// its last one, and other work goes on. The store has each try later.
#[test]
fn a_failed_release_is_held_while_this_computers_own_store_does_not_open() {
    in_life(POLICY, |life| {
        life.fakes.world.release_fails(Some("the volume is busy"));
        let in_the_way = shut_out(life);
        let id = life.submit(&[("a/lib", Some("a2"))]);
        for _ in 0..16 {
            life.sluice().step(BRANCH).unwrap();
        }
        assert_eq!(life.submission(id).state, Stage::Landed);
        // The first try, and the three more of a branch that names none.
        let tried = life.fakes.world.release_attempts();
        assert_eq!(tried.len(), 4, "{tried:?}");
        let held = life.sluice().status(BRANCH).unwrap().failed_releases;
        let held: Vec<_> = held.iter().map(|f| (f.tries, f.stopped)).collect();
        assert_eq!(held, [(4, true)]);

        life.fakes.world.release_fails(None);
        let_in(life, in_the_way);
        let next = life.submit(&[("a/lib", Some("a3"))]);
        life.settle();
        assert_eq!(life.submission(next).state, Stage::Landed);
        assert_eq!(kept_here(life, "v1.CheckoutReleaseFailed"), 4);
    });
}

/// A quarantined test's life in the events of one store, its name with a path
/// of a computer in it: a round finds it flaky and quarantines it, its failure
/// then fails no check, the ends of two runs in a row release it, and its next
/// failure sends the work back. No event has the path.
#[test]
fn a_quarantined_test_passes_over_its_failure_until_its_runs_release_it() {
    const GATE: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
        [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
        flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n\n\
        [quarantine]\npasses_to_release = 2\n";
    const TEST: &str = "reads[/Users/ann/x.csv]";
    in_life(GATE, |life| {
        let main = Some(BRANCH.into());
        let list = StoreQuarantine::new(life.stores.clone(), |_| Ok(false), REPOSITORY, HOST, main);
        let sluice = || {
            let f = &life.fakes;
            let seams = Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &life.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &list,
            };
            let peer = Peer {
                repository: REPOSITORY.into(),
                ..Peer::default()
            };
            Sluice::new(seams, &f.clock).as_peer(peer)
        };
        // Work whose run gives the test in the first, second or third list of
        // its report: failed, flaky or passed.
        let ends = |n: usize, of: usize| {
            let named = |at: usize| match at == of {
                true => vec![TEST.to_string()],
                false => Vec::new(),
            };
            let report = TaskTests::Read {
                failed: named(0),
                flaky: named(1),
                passed: named(2),
            };
            if of == 0 {
                life.fakes.world.flaky("a:test", &[Outcome::Fail]);
            }
            life.fakes.world.tests_next("a:test", &[report]);
            let worktree = format!("unit/{n}");
            work(&life.fakes, &worktree, &[("a/lib", Some(&worktree))]);
            let id = submit(&sluice(), &worktree, None);
            for _ in 0..64 {
                let version = life.version();
                sluice().step(BRANCH).expect("a round runs");
                if version == life.version() {
                    break;
                }
            }
            let row = list.list().unwrap().remove(0);
            (life.submission(id).state, row.state, row.passes)
        };
        assert_eq!(ends(1, 1), (Stage::Landed, QuarantineState::Quarantined, 0));
        assert_eq!(ends(2, 2), (Stage::Landed, QuarantineState::Quarantined, 1));
        assert_eq!(ends(3, 0), (Stage::Landed, QuarantineState::Quarantined, 0));
        assert_eq!(ends(4, 2), (Stage::Landed, QuarantineState::Quarantined, 1));
        // A flake starts the count again too.
        assert_eq!(ends(5, 1), (Stage::Landed, QuarantineState::Quarantined, 0));
        assert_eq!(ends(6, 2), (Stage::Landed, QuarantineState::Quarantined, 1));
        assert_eq!(ends(7, 2), (Stage::Landed, QuarantineState::Released, 2));
        assert_eq!(ends(8, 0).0, Stage::Failed);
        let events = life.events();
        for (name, follows) in [
            ("FlakyTestFound", "RunClaimed"),
            ("TestQuarantined", "FlakyTestFound"),
            ("TestReleased", "RunFinished"),
        ] {
            let mut told = events.iter().filter(|(of, _)| *of == format!("v8.{name}"));
            let (_, body) = told.next().expect(name);
            assert!(told.next().is_none(), "{name}");
            let cause = events.iter().find(|(_, e)| e["event_id"] == body["cause"]);
            let (cause, _) = cause.expect("the cause is an event of the log");
            assert_eq!(*cause, format!("v8.{follows}"), "{name}");
        }
        for (name, body) in &events {
            assert!(!body.to_string().contains("/Users/ann"), "{name}: {body}");
        }
    });
}

/// The work of the worktree `unit/a`, in a folder as each worktree is, so
/// this computer keeps who submitted it; its number.
fn submit_in_a_folder(life: &Life, change: &str) -> u64 {
    work(&life.fakes, "unit/a", &[("a/lib", Some(change))]);
    life.fakes.world.at_path("unit/a", "/work/unit-a");
    submit(&life.sluice(), "unit/a", None)
}

/// A round of the clone `another`, with the same name as the first and a
/// branch of its own, takes nothing of the first one's queue.
fn takes_nothing(life: &Life, another: &StoreState, id: u64) {
    let before = life.events();
    let peer = Peer {
        repository: REPOSITORY.into(),
        ..Peer::default()
    };
    let round = sluice(&life.fakes, another, peer).step(BRANCH);
    let why = format!("{:#}", round.expect_err("it is refused"));
    assert_eq!(life.events(), before);
    assert!(why.contains("has no remote"), "{why}");
    let which = format!("Which of them made #{id} is not known");
    assert!(why.contains(&which), "{why}");
}

/// Two clones of one name have one queue. While the store of this computer
/// alone does not open, the submitter of the first one's work is in memory,
/// and after a stop nobody knows it: the second takes nothing of it. One
/// clone alone goes on.
#[test]
fn a_clone_takes_no_work_whose_submitter_its_own_store_lost() {
    crate::run(|kit| async move {
        let first = stores(&kit);
        let one = life(&kit, &first, FakeGit::alone(), world(POLICY));
        let in_life = move || {
            let in_the_way = shut_out(&one);
            let id = submit_in_a_folder(&one, "a2");
            let another = one.clone_of("two");
            let why = another.read(BRANCH).unwrap_err().to_string();
            assert!(why.contains("the clone at"), "it is in memory: {why}");
            assert!(one.state.read(BRANCH).is_ok());
            (one.fakes, id, in_the_way)
        };
        let (fakes, id, in_the_way) = kit.tasks().core(move |_| in_life()).await;
        first.shut().await;
        drop(first);

        let second = stores(&kit);
        let two = life(&kit, &second, FakeGit::alone(), fakes);
        let test = move || {
            // Still not open, and then open with nothing of it.
            let another = two.clone_of("two");
            takes_nothing(&two, &another, id);
            let why = another.read(BRANCH).unwrap_err().to_string();
            assert!(why.contains("could not be read"), "{why}");
            std::fs::remove_file(&in_the_way).unwrap();
            let opens = || {
                let why = another.read(BRANCH).unwrap_err().to_string();
                why.contains("does not say it")
            };
            for _ in 0..1000 {
                if opens() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(opens());
            takes_nothing(&two, &another, id);

            std::fs::remove_dir_all(two.clones.join("two")).unwrap();
            two.settle();
            assert_eq!(two.submission(id).state, Stage::Landed);
        };
        kit.tasks().core(move |_| test()).await;
        second.shut().await;
    });
}

/// The same where the store had taken the submitter, and is not read after.
#[test]
fn a_clone_takes_no_work_while_its_submitter_is_not_read() {
    crate::run(|kit| async move {
        let first = stores(&kit);
        let one = life(&kit, &first, FakeGit::alone(), world(POLICY));
        let submits = move || (submit_in_a_folder(&one, "a2"), one.fakes);
        let (id, fakes) = kit.tasks().core(move |_| submits()).await;
        let folder = first.host_store().folder();
        first.shut().await;
        drop(first);

        let aside = folder.with_file_name("aside");
        std::fs::rename(&folder, &aside).unwrap();
        std::fs::write(&folder, "in the way").unwrap();
        let second = stores(&kit);
        let two = life(&kit, &second, FakeGit::alone(), fakes);
        let test = move || {
            let another = two.clone_of("two");
            takes_nothing(&two, &another, id);
            std::fs::remove_file(&folder).unwrap();
            std::fs::rename(&aside, &folder).unwrap();
            // Once it is read again, the first goes on, and the second not.
            for _ in 0..1000 {
                if two.state.read(BRANCH).is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(another.read(BRANCH).is_err());
            two.settle();
            assert_eq!(two.submission(id).state, Stage::Landed);
        };
        kit.tasks().core(move |_| test()).await;
        second.shut().await;
    });
}

/// One run of `main`, which goes in the first clone, on a remote that two
/// clones of this computer share; the second clone's state, and the run's
/// combination.
fn a_run_of_the_first_clone(life: &Life) -> (StoreState, Rev) {
    life.fakes.world.signs_as("box");
    life.fakes.world.on_remote(BRANCH);
    life.fakes.world.hold_runs(true);
    life.fakes.world.be_clone(&life.clones.join("one"));
    life.submit(&[("a/lib", Some("a2"))]);
    for _ in 0..16 {
        life.sluice().step(BRANCH).expect("a round runs");
        if !life.fakes.world.requests().is_empty() {
            break;
        }
    }
    let requests = life.fakes.world.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    (life.clone_of("two"), requests[0].revision.clone())
}

/// Two rounds of the clone `name`, whose state is `state`.
fn rounds_of(life: &Life, name: &str, state: &StoreState) {
    life.fakes.world.be_clone(&life.clones.join(name));
    let peer = Peer {
        repository: REPOSITORY.into(),
        signer: Some("box".into()),
        ..Peer::default()
    };
    for _ in 0..2 {
        sluice(&life.fakes, state, peer.clone())
            .step(BRANCH)
            .expect("a round runs");
    }
}

fn lost(life: &Life) -> usize {
    let events = life.events();
    events.iter().filter(|(n, _)| n == "v8.RunLost").count()
}

/// Two clones of one repository on one computer share a branch on its remote,
/// and a claim names the computer alone. A round of one leaves alone the run
/// that goes in the other, and what ended there.
#[test]
fn a_clone_leaves_the_run_of_another_clone_alone() {
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    in_life_on(git, SIGNED, |life| {
        let (two, revision) = a_run_of_the_first_clone(life);
        rounds_of(life, "two", &two);
        assert_eq!(lost(life), 0);
        assert_eq!(life.fakes.world.requests().len(), 1);
        assert!(life.fakes.world.release_attempts().is_empty());

        life.fakes.world.complete(&revision);
        rounds_of(life, "two", &two);
        let ended = |life: &Life| {
            let events = life.events();
            events.iter().filter(|(n, _)| n == "v8.RunFinished").count()
        };
        assert_eq!(ended(life), 0, "the clone that has it writes its end");
        rounds_of(life, "one", &life.state);
        rounds_of(life, "one", &life.state);
        assert_eq!((ended(life), lost(life)), (1, 0));
        assert_eq!(life.submission(1).state, Stage::Landed);
        assert!(life.fakes.world.live_places().is_empty());
    });
}

/// A clone that can not fetch any more has no round that reads its run, and
/// so writes no end of it. The other leaves the run alone while it can still
/// go, and ends it 10 minutes after its time limit.
#[test]
fn a_run_whose_clone_has_no_round_is_ended_after_its_time_limit() {
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    in_life_on(git, SIGNED, |life| {
        let (two, _) = a_run_of_the_first_clone(life);
        // The policy names 20 minutes.
        life.fakes.world.advance(chrono::Duration::minutes(29));
        rounds_of(life, "two", &two);
        assert_eq!(lost(life), 0);
        life.fakes.world.advance(chrono::Duration::minutes(2));
        life.fakes.world.hold_runs(false);
        rounds_of(life, "two", &two);
        assert_eq!(lost(life), 1);
        for _ in 0..4 {
            rounds_of(life, "two", &two);
        }
        assert_eq!(life.submission(1).state, Stage::Landed);
        assert_eq!(lost(life), 1);
    });
}

/// The run of a clone whose folder is gone is ended by the other's round.
#[test]
fn a_run_of_a_clone_that_is_gone_is_ended() {
    let git = FakeGit::on_a_remote().signing_as("box");
    git.trust(&["box"]);
    in_life_on(git, SIGNED, |life| {
        let (two, _) = a_run_of_the_first_clone(life);
        std::fs::remove_dir_all(life.clones.join("one")).unwrap();
        rounds_of(life, "two", &two);
        assert_eq!(lost(life), 1);
    });
}

/// A clone that the host has on its list is known before it is opened.
#[test]
fn a_listed_clone_is_known_before_it_is_opened() {
    in_life(POLICY, |life| {
        assert!(!life.state.has_another_clone().unwrap());
        let two = life.clones.join("two");
        std::fs::create_dir_all(&two).unwrap();
        life.stores.knows_clone(REPOSITORY, &two);
        assert_eq!(
            life.state.other_clones().unwrap(),
            std::slice::from_ref(&two)
        );
        // One that can not be read is there too.
        use std::os::unix::fs::PermissionsExt as _;
        let shut = life.clones.join("shut");
        std::fs::create_dir_all(shut.join("three")).unwrap();
        let may = |mode| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&shut, mode).unwrap();
        };
        may(0o000);
        life.stores.knows_clone(REPOSITORY, &shut.join("three"));
        let others = life.state.other_clones();
        may(0o700);
        assert_eq!(others.unwrap(), [shut.join("three"), two]);
        // The same folder by another path is no other clone.
        let same = life.clones.join("two/../one");
        life.stores.knows_clone(REPOSITORY, &same);
        assert_eq!(life.state.other_clones().unwrap().len(), 2);
    });
}
