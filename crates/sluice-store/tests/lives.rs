//! Whole lives of submissions through sluice's core over the fakes, its
//! records `Recorded` with a store in a temporary folder: the store holds
//! each life's events in order, each as the branch's records hold it (the
//! change `sluice-keeps-a-store-for-each-drive-its-host-serves`, spec "A
//! whole life in order" and each event's requirement).

use std::sync::Arc;

use serde_json::{json, Value};
use sluice_core::records::{Event as Line, LogLine, LOG_FILE};
use sluice_core::{Seams, Sluice, SubmitHead, SubmitRequest};
use sluice_fakes::{FakeState, Fakes};
use sluice_store::drive::{Drive, Stores};
use sluice_store::Recorded;

const BRANCH: &str = "main";

/// main's gate: the `gate` checks, each combination of one submission.
const POLICY: &str = "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
    [branches.main]\nrequired = [\"#gate\"]\nparallel = 1\nbatch = false\n\
    flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

struct Life {
    fakes: Fakes,
    recorded: Recorded<FakeState>,
    stores: Arc<Stores>,
    runtime: tokio::runtime::Runtime,
    _host: tempfile::TempDir,
}

impl Life {
    /// `main` holding the project `a/`, whose check `a:test` is tagged
    /// `gate`, in the repository `o/r`.
    fn new() -> Life {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Arc::new(Stores::new(host.path(), "deneb", runtime.handle().clone()));
        let fakes = Fakes::new();
        fakes
            .world
            .init(BRANCH, &[(".config/sluice.toml", POLICY), ("a/lib", "a1")]);
        fakes.world.task("a:test", "a/");
        let records = Fakes::of(fakes.world.clone()).state;
        Life {
            recorded: Recorded::new(records, "o/r", stores.clone()),
            fakes,
            stores,
            runtime,
            _host: host,
        }
    }

    fn sluice(&self) -> Sluice<'_> {
        Sluice::new(
            Seams {
                checkout: &self.fakes.checkout,
                tests: &self.fakes.tests,
                branch: &self.fakes.branch,
                driver: &self.fakes.driver,
                state: &self.recorded,
            },
            &self.fakes.clock,
        )
    }

    /// The agent `agent-a`'s work on `main`, in the worktree `unit/a`,
    /// submitted; its number.
    fn submit(&self, changes: &[(&str, Option<&str>)]) -> u64 {
        let tip = self.fakes.world.tip(BRANCH);
        let head = self.fakes.world.work(&tip, changes);
        self.fakes.world.session("unit/a", "agent-a", &head);
        self.sluice()
            .submit(&SubmitRequest {
                head: SubmitHead::Worktree("unit/a".into()),
                branch: BRANCH.into(),
                after: Vec::new(),
                priority: 0,
                subject: Some("a's work".into()),
                trace: None,
                drive: None,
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
        let events = self.stores.events(&Drive::local()).unwrap();
        self.runtime.block_on(self.stores.shut());
        events
    }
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
    let life = Life::new();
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
}

#[test]
fn a_blamed_life_is_in_the_store_in_order() {
    let life = Life::new();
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
}
