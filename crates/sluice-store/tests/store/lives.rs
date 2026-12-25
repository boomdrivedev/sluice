//! Whole lives of submissions through sluice's core over the fakes, its
//! records `Recorded` with the stores of a host folder in the kit's state
//! folder, on the kit's tasks: the store holds each life's events in order,
//! each as the branch's records hold it, and each drive's store the events
//! of the submissions that name it, a combination's events in the store of
//! each drive its submissions name.

use std::sync::Arc;

use serde_json::{json, Value};
use sluice_core::records::{Event as Line, LogLine, LOG_FILE};
use sluice_core::{Seams, Sluice, SubmitHead, SubmitRequest};
use sluice_fakes::{FakeState, Fakes};
use sluice_store::drive::{Drive, Stores};
use sluice_store::Recorded;
use weir_resident::kit::{self, Setup};

const BRANCH: &str = "main";

/// main's gate: the `gate` checks, each combination of one submission.
const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

/// main's gate, its one combination the deepest: every submission queued
/// tested together.
const BATCHED: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequire = [\"#gate\"]\nparallel = 4\nbatch = true\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

struct Life {
    fakes: Fakes,
    recorded: Recorded<FakeState>,
    stores: Arc<Stores>,
}

/// `test` run in the kit, off its runtime as sluice's core runs, over
/// `main` holding the project `a/` under the policy `policy`, whose check
/// `a:test` is tagged `gate`, in the repository `o/r`. The stores are a
/// host folder's in the kit's state folder, and shut at the test's end.
fn in_life(policy: &'static str, test: impl FnOnce(&Life) + Send + 'static) {
    kit::run(Setup::default(), |kit| async move {
        let host = kit.state().join("host");
        std::fs::create_dir_all(&host).unwrap();
        let stores = Arc::new(Stores::new(
            &host,
            kit.tasks(),
            sluice_store::drive::SPOKEN,
            weir_resident::store::Build::new("a test", "a test"),
        ));
        let fakes = Fakes::new();
        fakes
            .world
            .init(BRANCH, &[(".config/sluice.toml", policy), ("a/lib", "a1")]);
        fakes.world.task("a:test", "a/");
        let records = Fakes::of(fakes.world.clone()).state;
        let life = Life {
            recorded: Recorded::new(records, "o/r", stores.clone()),
            fakes,
            stores: stores.clone(),
        };
        kit.tasks().core(move |_| test(&life)).await;
        stores.shut().await;
    });
}

impl Life {
    fn sluice(&self) -> Sluice<'_> {
        Sluice::new(
            Seams {
                checkout: &self.fakes.checkout,
                tests: &self.fakes.tests,
                branch: &self.fakes.branch,
                driver: &self.fakes.driver,
                state: &self.recorded,
                deliveries: &self.fakes.deliveries,
                approvals: &self.fakes.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &self.fakes.clock,
        )
    }

    /// The agent `agent-a`'s work on `main`, in the worktree `unit/a`,
    /// submitted with no drive; its number.
    fn submit(&self, changes: &[(&str, Option<&str>)]) -> u64 {
        self.submit_from("unit/a", changes, None)
    }

    /// Work on `main` in the worktree `worktree`, submitted naming the
    /// drive `drive`; its number.
    fn submit_from(
        &self,
        worktree: &str,
        changes: &[(&str, Option<&str>)],
        drive: Option<&str>,
    ) -> u64 {
        let tip = self.fakes.world.tip(BRANCH);
        let head = self.fakes.world.work(&tip, changes);
        self.fakes.world.session(worktree, "agent-a", &head);
        self.sluice()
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

    /// Rounds until one changes nothing.
    fn settle(&self) {
        for _ in 0..64 {
            let version = self.fakes.world.version(BRANCH);
            self.sluice().step(BRANCH).expect("a round runs");
            if version == self.fakes.world.version(BRANCH) {
                return;
            }
        }
        panic!("{BRANCH} never settled");
    }

    /// The branch's log, as its records hold it.
    fn log(&self) -> Vec<LogLine> {
        let files = self.fakes.world.files(BRANCH);
        String::from_utf8(files[LOG_FILE].clone())
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// The store's events, by name and arguments, in its log's order.
    fn events(&self) -> Vec<(String, Value)> {
        self.stores.events(&Drive::local()).unwrap()
    }

    /// The events of `drive`'s store, each by its name and the submissions
    /// it names, in its log's order; none where its store was never made.
    fn named(&self, drive: &str) -> Vec<(String, Value)> {
        let drive = Drive::named(drive);
        if !self.stores.folder(&drive).exists() {
            return Vec::new();
        }
        self.stores
            .events(&drive)
            .unwrap()
            .into_iter()
            .map(|(name, args)| {
                let named = args
                    .get("submissions")
                    .or_else(|| args.get("submission"))
                    .cloned()
                    .unwrap_or_default();
                (name, named)
            })
            .collect()
    }

    /// The landing of the log, by its submissions; it panics where none.
    fn landed(&self) -> Vec<u64> {
        self.log()
            .into_iter()
            .find_map(|l| match l.event {
                Line::Landed { ids, .. } => Some(ids),
                _ => None,
            })
            .expect("a landing")
    }
}

fn pair(name: &str, named: Value) -> (String, Value) {
    (name.to_string(), named)
}

/// Two submissions that name the drive `d1`, tested together and landed,
/// put each one's `v1.Submitted`, then one `v1.Combined`, one `v1.Judged`
/// and one `v1.Landed`, in `sluice_d1`, and nothing in `sluice_local`.
#[test]
fn two_submissions_of_one_drive_land_in_its_store() {
    in_life(BATCHED, |life| {
        let one = life.submit_from("unit/a", &[("a/lib", Some("a2"))], Some("d1"));
        let two = life.submit_from("unit/b", &[("a/other", Some("b"))], Some("d1"));
        life.settle();
        assert_eq!(life.landed(), [one, two]);
        assert_eq!(
            life.named("d1"),
            [
                pair("v1.Submitted", json!(one)),
                pair("v1.Submitted", json!(two)),
                pair("v1.Combined", json!([one, two])),
                pair("v1.Judged", Value::Null),
                pair("v1.Landed", json!([one, two])),
            ]
        );
        assert_eq!(life.named("local"), []);
    });
}

/// A submission that names `d1` and one that names none, tested together
/// and landed, put each one's `v1.Submitted` in its own drive's store, and
/// the combination's three events once in each.
#[test]
fn a_combination_of_two_drives_lands_in_both_stores() {
    in_life(BATCHED, |life| {
        let one = life.submit_from("unit/a", &[("a/lib", Some("a2"))], Some("d1"));
        let two = life.submit_from("unit/b", &[("a/other", Some("b"))], None);
        life.settle();
        assert_eq!(life.landed(), [one, two]);
        for (drive, own) in [("d1", one), ("local", two)] {
            assert_eq!(
                life.named(drive),
                [
                    pair("v1.Submitted", json!(own)),
                    pair("v1.Combined", json!([one, two])),
                    pair("v1.Judged", Value::Null),
                    pair("v1.Landed", json!([one, two])),
                ],
                "{drive}"
            );
        }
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
        let id = life.submit(&[("a/lib", Some("a2"))]);
        life.settle();
        let log = life.log();
        let Some(Line::Landed { to, .. }) = log
            .iter()
            .map(|l| l.event.clone())
            .find(|e| matches!(e, Line::Landed { .. }))
        else {
            panic!("{id} never landed: {log:?}");
        };
        let Some(Line::Testing { combination, .. }) = log
            .iter()
            .map(|l| l.event.clone())
            .find(|e| matches!(e, Line::Testing { .. }))
        else {
            panic!("{id} was never under test");
        };
        let head = life
            .fakes
            .world
            .files(BRANCH)
            .iter()
            .find(|(path, _)| path.ends_with(&format!("{id}.json")))
            .map(|(_, doc)| serde_json::from_slice::<Value>(doc).unwrap()["head"].clone())
            .expect("its document");
        let events = life.events();
        let names: Vec<&str> = events.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["v1.Submitted", "v1.Combined", "v1.Judged", "v1.Landed"]
        );
        assert_eq!(
            events[0].1,
            json!({
                "repository": "o/r",
                "branch": "main",
                "submission": id,
                "head": head,
                "work": "unit/a",
                "agent": "agent-a",
                "subject": "a's work",
                "after": [],
                "priority": 0,
                "attempt": 1,
                "submitted_at": at(&log, |e| matches!(e, Line::Submitted { .. })),
            })
        );
        assert_eq!(
            events[1].1,
            json!({
                "repository": "o/r",
                "branch": "main",
                "combination": combination.0,
                "submissions": [id],
                "combined_at": at(&log, |e| matches!(e, Line::Testing { .. })),
            })
        );
        assert_eq!(
            events[2].1,
            json!({
                "repository": "o/r",
                "branch": "main",
                "combination": combination.0,
                "result": "passed",
                "failed": [],
                "judged_at": at(&log, |e| matches!(e, Line::Result { .. })),
            })
        );
        assert_eq!(
            events[3].1,
            json!({
                "repository": "o/r",
                "branch": "main",
                "submissions": [id],
                "revision": to.0,
                "how": "tested",
                "landed_at": at(&log, |e| matches!(e, Line::Landed { .. })),
            })
        );
    });
}

#[test]
fn a_blamed_life_is_in_the_store_in_order() {
    in_life(POLICY, |life| {
        life.fakes.world.fails_with("a:test", "a/lib", "broken");
        let id = life.submit(&[("a/lib", Some("broken"))]);
        life.settle();
        let log = life.log();
        let Some(Line::Blamed { combination, .. }) = log
            .iter()
            .map(|l| l.event.clone())
            .find(|e| matches!(e, Line::Blamed { .. }))
        else {
            panic!("{id} was never blamed: {log:?}");
        };
        let events = life.events();
        let names: Vec<&str> = events.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["v1.Submitted", "v1.Combined", "v1.Judged", "v1.Blamed"]
        );
        assert_eq!(events[1].1["combination"], json!(combination.0));
        assert_eq!(events[1].1["submissions"], json!([id]));
        assert_eq!(
            events[2].1,
            json!({
                "repository": "o/r",
                "branch": "main",
                "combination": combination.0,
                "result": "failed",
                "failed": ["a:test"],
                "judged_at": at(&log, |e| matches!(e, Line::Result { .. })),
            })
        );
        assert_eq!(
            events[3].1,
            json!({
                "repository": "o/r",
                "branch": "main",
                "submission": id,
                "combination": combination.0,
                "blamed_at": at(&log, |e| matches!(e, Line::Blamed { .. })),
            })
        );
    });
}
