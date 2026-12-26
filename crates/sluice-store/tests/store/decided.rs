//! Each decision of a branch as one event of its drive's store, through the
//! tables of an open store: which decisions stand, what they give a reader,
//! and what is refused before its commit
//! (`each-decision-of-a-branch-is-one-event@034eacc11e84`,
//! `a-decision-stands-only-if-nothing-that-it-read-has-changed@9321e3199972`).
//!
//! A test of one host opens its store in the kit, with no backend. A test of
//! two hosts syncs one store with the kit's fake cloud on 127.0.0.1, which
//! writes the other host's events itself and holds the store's pushes, so
//! the test forces the order. Those run on a real clock.

use std::cell::Cell;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use livestore_schema::{Schema, SchemaBuilder, SqlValue};
use serde_json::{json, Value};
use sluice_core::line::Line;
use sluice_core::machine::{output_digest, Files, Printed};
use sluice_core::records::CandidateState;
use sluice_events::v8;
use sluice_seams::{ResultAsk, Rev};
use sluice_store::decided::read::{self, Row, Rows};
use sluice_store::decided::{
    commit, decided, stands, write, BranchKey, Changed, HostFiles, NotWritten, Thing, Written,
};
use sluice_store::drive::{SPOKEN, STORE};
use weir_attach::{write_attachment, Attachment, Origin};
use weir_resident::kit::cloud::{HOST, TOKEN};
use weir_resident::kit::Cloud;
use weir_resident::queues::Confirm;
use weir_resident::store::{open, Build, Folders, OpenStore, Opening};
use weir_resident::tasks::Tasks;

const DRIVE: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
const REPOSITORY: &str = "o/r";
const AT: &str = "2026-12-25T09:26:00Z";

/// How long a test on a real clock waits for a step of its order.
const STEP: Duration = Duration::from_secs(10);

/// How long a test on a real clock looks that nothing comes.
const HELD: Duration = Duration::from_millis(100);

fn schema(files: &Path) -> SchemaBuilder {
    decided(Schema::builder(), HostFiles::new(files))
}

/// The id of a test's `n`th event.
pub(super) fn id(n: u32) -> String {
    format!("0190b1c2-{n:04x}-7c3e-9e21-4f0d6b7c8a91")
}

pub(super) fn revision(n: u32) -> String {
    format!("{n:040x}")
}

/// The decision `n` of `branch`, with what it read and what it changes.
pub(super) fn decision(
    n: u32,
    branch: &BranchKey,
    read: Vec<v8::Read>,
    changes: Value,
) -> v8::Decided {
    serde_json::from_value(json!({
        "id": id(n), "repository": branch.repository, "branch": branch.branch,
        "owner": branch.owner, "computer": "studio", "at": AT, "read": read,
        "changes": changes,
    }))
    .unwrap()
}

/// Facts of a computer and of no branch.
fn facts(n: u32, changes: Value) -> v8::Decided {
    serde_json::from_value(json!({
        "id": id(n), "repository": REPOSITORY, "branch": null, "owner": null,
        "computer": "studio", "at": AT, "read": [], "changes": changes,
    }))
    .unwrap()
}

pub(super) fn main_branch() -> BranchKey {
    BranchKey::with_remote(REPOSITORY, "main")
}

pub(super) fn submitted(submission: i64, work: &str) -> Value {
    json!({
        "change": "Submitted", "submission": submission, "head": revision(7), "work": work,
        "agent": "wrap-lines", "from_head": null, "host": null, "subject": null,
        "submitted_at": AT, "attempt": 1, "after": [], "priority": 0, "group": null,
        "drive": null, "promotion_policy": "auto", "takes": null,
    })
}

fn withdrawn(submission: i64) -> Value {
    json!({
        "change": "Withdrawn", "submission": submission, "by": "wrap-lines",
        "handed_over_to": null,
    })
}

pub(super) fn combined(combination: &str, submissions: &[i64]) -> Value {
    json!({
        "change": "Combined", "combination": combination, "on": revision(1),
        "revision": revision(2), "submissions": submissions, "every_check": false, "runs": [],
    })
}

pub(super) fn opened(run: &str, combination: &str, checks: &[&str]) -> Value {
    json!({
        "change": "RunOpened", "run": run, "combination": combination, "system": null,
        "checks": checks, "follows": null, "no_replay": false,
    })
}

fn claimed(run: &str, by: &str) -> Value {
    json!({"change": "RunClaimed", "run": run, "by": by, "place": null})
}

pub(super) fn passed(check: &str, key: &str, combination: &str) -> Value {
    json!({
        "change": "ResultRecorded", "check": check, "key": key, "outcome": "pass",
        "kind": "ran", "host": "studio", "executor": null, "combination": combination,
        "system": null, "signer": null, "took_ms": 100, "attempts": 1, "tests": null,
        "figures": null,
    })
}

pub(super) fn run_ended(run: &str, checks: &[&str], output: Value) -> Value {
    let outcomes: Vec<Value> = checks
        .iter()
        .map(|check| {
            json!({
                "check": check, "outcome": "passed", "why": null, "failed_by": null,
                "failed_by_left_out": 0,
            })
        })
        .collect();
    json!({
        "change": "RunEnded", "run": run, "outcomes": outcomes, "timed_out": false,
        "why": null, "untaken": false, "never_cached": [], "kept_out": [], "detail": null,
        "output": output, "page": null,
    })
}

fn judged(combination: &str) -> Value {
    json!({
        "change": "Judged", "combination": combination, "result": "passed", "failed": [],
        "unsigned": [], "unproven": [], "uncounted": [], "quarantined": [],
        "quarantine_unread": null, "window": 2,
    })
}

/// The change `change`, `StartFailed` or `StartedAgain`, of this host.
fn start(change: &str) -> Value {
    json!({
        "change": change, "host": "studio", "system": null, "step": "fetch",
        "words": "no space left", "since_at": AT, "runs": 2, "asked": false,
    })
}

/// The rows of an open store, counted as they are read.
struct Counted<'a> {
    store: &'a OpenStore,
    read: Cell<usize>,
}

impl Counted<'_> {
    fn of(store: &OpenStore) -> Counted<'_> {
        Counted {
            store,
            read: Cell::new(0),
        }
    }
}

impl Rows for Counted<'_> {
    fn rows(&self, sql: &str, binds: &[SqlValue]) -> Result<Vec<Row>, String> {
        let rows = self
            .store
            .tables()
            .expect("the store is open")
            .rows(sql, binds)?;
        self.read.set(self.read.get() + rows.len());
        Ok(rows)
    }
}

/// What a decision of `branch` that rests on `things` read of `store`.
fn reads(store: &OpenStore, branch: &BranchKey, things: &[Thing]) -> Vec<v8::Read> {
    read::reads(&Counted::of(store), branch, things).unwrap()
}

/// Writes the decision `n` of `branch` on the last events of `things`.
async fn decide(
    store: &OpenStore,
    n: u32,
    branch: &BranchKey,
    things: &[Thing],
    changes: Value,
) -> Written {
    let decided = decision(n, branch, reads(store, branch, things), changes);
    write(store, decided).await.unwrap()
}

/// The state of `branch` as the core loads it.
fn line(store: &OpenStore, branch: &BranchKey) -> Line {
    let snapshot = read::snapshot(&Counted::of(store), branch).unwrap();
    Line::load(&branch.branch, snapshot).unwrap()
}

/// Runs `test` with a store that has no backend.
fn with_store<F: Future<Output = ()>>(test: impl FnOnce(OpenStore) -> F) {
    crate::run(|kit| async move {
        let files = kit.state().join("files");
        test(kit.store(schema(&files), SPOKEN).await).await;
    });
}

/// Opens the store of [`DRIVE`] with the folders of `root`, synced with
/// `cloud` through a `host.toml` that names the drive.
async fn synced(root: &Path, cloud: &Cloud, tasks: &Tasks) -> OpenStore {
    let attached = cloud.attached(root, "acct-1");
    let attachment = Attachment {
        host_id: HOST.into(),
        account_id: "acct-1".into(),
        cloud_origin: Origin::of_address(&cloud.origin).unwrap(),
        drives: vec![weir_attach::Drive {
            id: DRIVE.into(),
            name: None,
            stores: vec![STORE.into()],
        }],
        tools: Default::default(),
    };
    write_attachment(&attached.host_toml, &attachment).unwrap();
    let folders = Folders {
        data: root.join("data"),
        state: root.join("state"),
    };
    let mut opening = Opening::new(
        &folders,
        STORE,
        DRIVE,
        schema(&root.join("files")),
        SPOKEN,
        Build::new("a test", "a test"),
    );
    opening.attached = Some(attached);
    open(opening, tasks.tracker(), tasks.token().clone())
        .await
        .expect("the store opens")
}

/// Runs `test` with a store that syncs with a fake cloud, whose pushes the
/// cloud holds from the start.
fn with_cloud<F: Future<Output = ()>>(
    test: impl FnOnce(std::sync::Arc<Cloud>, std::sync::Arc<OpenStore>) -> F,
) {
    let root = tempfile::tempdir().unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let cloud = std::sync::Arc::new(Cloud::serve().await);
        cloud.hold_pushes_of(TOKEN);
        let store = std::sync::Arc::new(synced(root.path(), &cloud, &Tasks::new()).await);
        within(|| !cloud.pulls_of(TOKEN).is_empty(), "the first pull").await;
        test(cloud, store.clone()).await;
        // A store that stopped by itself has nothing left to write.
        let _ = store.shut().await;
    });
}

async fn within(done: impl Fn() -> bool, what: &str) {
    tokio::time::timeout(STEP, async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what} did not come within {STEP:?}"));
}

/// The cloud writes `decided` as another host's event.
fn another_writes(cloud: &Cloud, decided: &v8::Decided) {
    cloud.write("v8.Decided", json!(decided));
}

fn holds(store: &OpenStore, id: &str) -> bool {
    read::became(&Counted::of(store), id).unwrap().is_some()
}

// 9.2

#[test]
fn one_host_and_several_write_one_form_of_record() {
    let main = main_branch();
    let first = decision(
        1,
        &main,
        vec![
            Thing::Numbers.read(None),
            Thing::Work("w".into()).read(None),
        ],
        json!([submitted(1, "w")]),
    );
    let events = |store: &OpenStore| -> Vec<Value> {
        let events = store.events(&["v8.Decided"]).unwrap();
        events.into_iter().map(|event| event.args).collect()
    };
    let (send, states) = std::sync::mpsc::channel();
    let (one, sent) = (first.clone(), send.clone());
    with_store(|store| async move {
        assert_eq!(write(&store, one).await, Ok(Written::Stands));
        let state = read::snapshot(&Counted::of(&store), &main_branch()).unwrap();
        sent.send((events(&store), state)).unwrap();
    });
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        assert_eq!(write(&store, first).await, Ok(Written::Stands));
        let state = read::snapshot(&Counted::of(&store), &main).unwrap();
        send.send((events(&store), state)).unwrap();
    });
    let (alone, several) = (states.recv().unwrap(), states.recv().unwrap());
    assert_eq!(alone.0.len(), 1);
    assert_eq!(alone, several);
}

#[test]
fn an_event_of_a_branch_with_no_remote_stands_at_its_commit() {
    with_cloud(|cloud, store| async move {
        let own = BranchKey::with_no_remote(REPOSITORY, store.client_id(), "try");
        assert_eq!(stands(&own), Confirm::OnCommit);
        let on = [Thing::Numbers];
        let written = decide(&store, 1, &own, &on, json!([submitted(1, "w")]));
        let written = tokio::time::timeout(STEP, written).await;
        assert_eq!(written.expect("no wait for the cloud"), Written::Stands);
        assert!(cloud.log().is_empty(), "the cloud holds the push");

        // One of a branch with a remote waits for the store's order.
        let main = main_branch();
        assert_eq!(stands(&main), Confirm::OnSync);
        let mut waits = Box::pin(decide(&store, 2, &main, &on, json!([submitted(1, "w")])));
        assert!(tokio::time::timeout(HELD, waits.as_mut()).await.is_err());
        cloud.let_pushes_go(TOKEN);
        assert_eq!(waits.await, Written::Stands);
    });
}

#[test]
fn an_event_passed_over_stays_with_why() {
    with_store(|store| async move {
        let main = main_branch();
        let stale = reads(&store, &main, &[Thing::Numbers]);
        decide(
            &store,
            1,
            &main,
            &[Thing::Numbers],
            json!([submitted(1, "a")]),
        )
        .await;
        let state = read::snapshot(&Counted::of(&store), &main).unwrap();
        let why = vec![Changed {
            entity: "numbers".into(),
            name: String::new(),
            read: None,
            last: Some(id(1)),
        }];
        let late = decision(2, &main, stale, json!([submitted(1, "b")]));
        assert_eq!(
            write(&store, late).await,
            Ok(Written::PassedOver(why.clone()))
        );
        // It changed nothing, and it is still in the store.
        let rows = Counted::of(&store);
        assert_eq!(read::snapshot(&rows, &main).unwrap(), state);
        assert_eq!(state.version, 1);
        let passed = read::passed_over(&rows, &main).unwrap();
        assert_eq!(passed.len(), 1);
        assert_eq!((passed[0].id.clone(), passed[0].why.clone()), (id(2), why));
        assert_eq!(store.events(&["v8.Decided"]).unwrap().len(), 2);
        assert!(read::applied(&rows, [id(1).as_str()]).unwrap());
        assert!(!read::applied(&rows, [id(1).as_str(), id(2).as_str()]).unwrap());
        assert!(!read::applied(&rows, [id(3).as_str()]).unwrap());
    });
}

#[test]
fn an_event_seen_before_changes_nothing() {
    with_store(|store| async move {
        let main = main_branch();
        let first = decision(1, &main, Vec::new(), json!([submitted(1, "a")]));
        assert_eq!(write(&store, first.clone()).await, Ok(Written::Stands));
        let state = read::snapshot(&Counted::of(&store), &main).unwrap();
        assert_eq!(write(&store, first).await, Ok(Written::Stands));
        assert_eq!(read::snapshot(&Counted::of(&store), &main).unwrap(), state);
    });
}

#[test]
fn a_state_is_worked_out_at_the_read() {
    with_store(|store| async move {
        let main = main_branch();
        let (sub, comb) = (Thing::Submission(1), Thing::Combination("c".into()));
        decide(
            &store,
            1,
            &main,
            &[Thing::Numbers],
            json!([submitted(1, "a")]),
        )
        .await;
        let on = [Thing::Queue, sub, comb];
        decide(&store, 2, &main, &on[..2], json!([combined("c", &[1])])).await;
        decide(&store, 3, &main, &on, json!([judged("c")])).await;
        // The three decisions are the only events, and none says that the
        // submission is tested.
        assert_eq!(store.events(sluice_events::NAMES).unwrap().len(), 3);
        let line = line(&store, &main);
        let candidate = line.candidate("c").expect("the combination");
        assert_eq!(candidate.submissions, [1]);
        assert!(candidate.state == CandidateState::Passed);
        assert_eq!(line.version, 3);
    });
}

// 9.3

#[test]
fn of_two_decisions_from_one_state_one_stands() {
    with_cloud(|cloud, store| async move {
        let main = main_branch();
        let on = [Thing::Numbers];
        let theirs = decision(
            1,
            &main,
            reads(&store, &main, &on),
            json!([submitted(1, "a")]),
        );
        let ours = decision(
            2,
            &main,
            reads(&store, &main, &on),
            json!([submitted(1, "b")]),
        );
        // This host commits first, and the other's event is ordered first.
        commit(&store, ours).await.unwrap();
        within(|| !cloud.pushes_of(TOKEN).is_empty(), "the push").await;
        another_writes(&cloud, &theirs);
        within(|| holds(&store, &id(1)), "the other host's event").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        let rows = Counted::of(&store);
        assert!(read::became(&rows, &id(1)).unwrap().unwrap().applied());
        let ours = read::became(&rows, &id(2)).unwrap().unwrap();
        assert_eq!(ours.why.len(), 1);
        assert_eq!(ours.why[0].last, Some(id(1)));
        let line = line(&store, &main);
        assert_eq!(line.subs[&1].from.worktree, "a");
    });
}

#[test]
fn claims_of_two_runs_both_stand() {
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        let main = main_branch();
        let formed = json!([
            submitted(1, "a"),
            combined("c", &[1]),
            opened("c/0", "c", &["cli:test"]),
            opened("c/1", "c", &["ui:test"]),
        ]);
        decide(&store, 1, &main, &[Thing::Numbers, Thing::Queue], formed).await;
        cloud.hold_pushes_of(TOKEN);
        let claim = |n: u32, run: &str, by: &str| {
            let on = [Thing::Run(run.into()), Thing::Claim(run.into())];
            decision(
                n,
                &main,
                reads(&store, &main, &on),
                json!([claimed(run, by)]),
            )
        };
        let (theirs, ours) = (claim(2, "c/0", "deneb"), claim(3, "c/1", "studio"));
        let both = claim(4, "c/0", "studio");
        commit(&store, ours).await.unwrap();
        commit(&store, both).await.unwrap();
        another_writes(&cloud, &theirs);
        within(|| holds(&store, &id(2)), "the other host's claim").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        let rows = Counted::of(&store);
        assert!(read::applied(&rows, [id(2).as_str(), id(3).as_str()]).unwrap());
        // Two claims of one run never both stand.
        assert!(!read::became(&rows, &id(4)).unwrap().unwrap().applied());
    });
}

// 9.4

/// What a run printed, and the digest that it is kept under.
pub(super) fn printed(text: &str) -> (String, Printed) {
    let printed = Printed {
        run: Some(text.into()),
        ..Printed::default()
    };
    (output_digest(&printed), printed)
}

#[test]
fn what_one_host_needs_never_reaches_the_drives_store() {
    let root = tempfile::tempdir().unwrap();
    let files = HostFiles::new(root.path());
    let (digest, output) = printed("it failed\n");
    files.keep_output(&digest, &output).unwrap();
    let kept = files.output(&digest, Some("studio")).unwrap();
    let path = kept.run.expect("where the run's output is read");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "it failed\n");
    // Neither a path of this host nor a name that leaves the folder is a
    // digest.
    for name in [path.as_str(), "../x", ""] {
        assert_eq!(files.read(name), None);
        assert!(files.keep(name, b"x").is_err());
        assert!(files.keep_output(name, &output).is_err());
        assert!(files.drop_output(name).is_err());
    }
    // Made here, so that no file holds a word of a token's form.
    let secret = format!("{}_{}", "ghp", "a1B2".repeat(9));
    with_store(|store| async move {
        let main = main_branch();
        let declined = |why: String| json!({"change": "RunDeclined", "run": "c/0", "host": "studio", "why": why});
        let refused = |n: u32, change: Value| {
            write(
                &store,
                decision(n, &main_branch(), Vec::new(), json!([change])),
            )
        };
        // The schema takes no path of a host as a name, a place or a place
        // of a run.
        let started = json!({
            "change": "RunStarted", "run": "c/0", "handle": path, "started_at": AT,
        });
        let nameless = [submitted(1, &path), claimed("c/0", &path), started];
        for (n, change) in (1..).zip(nameless) {
            let refused = refused(n, change).await;
            assert!(matches!(refused, Err(NotWritten::Schema(_))), "{refused:?}");
        }
        // Words are free, so the store looks in them for what no other
        // computer may read.
        let told = [
            (format!("no room in {path}"), "a path of the computer"),
            (format!("the forge refused {secret}"), "a secret"),
        ];
        for (n, (why, holds)) in (4..).zip(told) {
            let refused = refused(n, declined(why)).await;
            let Err(NotWritten::Store(said)) = &refused else {
                panic!("{refused:?}");
            };
            assert!(said.contains(holds), "{said}");
            assert!(!said.contains(&secret) && !said.contains(&path), "{said}");
        }
        assert!(store.events(&["v8.Decided"]).unwrap().is_empty());
        // The same change in words that hold neither is taken.
        let plain = write(
            &store,
            decision(6, &main, Vec::new(), json!([declined("no room".into())])),
        );
        assert_eq!(plain.await, Ok(Written::Stands));
    });
}

#[test]
fn a_long_text_is_named_by_digest_and_place() {
    crate::run(|kit| async move {
        let folder = kit.state().join("files");
        let files = HostFiles::new(&folder);
        let store = kit.store(schema(&folder), SPOKEN).await;
        let long = "it failed\n".repeat(10_000);
        let (digest, output) = printed(&long);
        files.keep_output(&digest, &output).unwrap();
        let main = main_branch();
        let named = json!({"digest": digest, "host": "studio"});
        let ended = json!([
            submitted(1, "a"),
            combined("c", &[1]),
            opened("c/0", "c", &["cli:test"]),
            run_ended("c/0", &["cli:test"], named.clone()),
        ]);
        decide(&store, 1, &main, &[Thing::Numbers, Thing::Queue], ended).await;
        let event = &store.events(&["v8.Decided"]).unwrap()[0].args;
        assert_eq!(event["changes"][3]["output"], named);
        let said = event.to_string();
        assert!(!said.contains("it failed"));
        assert!(!said.contains(&*folder.to_string_lossy()));
        // The digest gives the text back, in a file that a person reads.
        let kept = files.output(&digest, Some("studio")).expect("it is kept");
        let at = kept.run.expect("where the run's output is read");
        assert!(at.starts_with(&*folder.to_string_lossy()));
        assert_eq!(std::fs::read_to_string(at).unwrap(), long);
        // A file that this computer lacks answers none.
        assert_eq!(files.read(&"6".repeat(64)), None);
        assert_eq!(files.output(&"6".repeat(64), Some("deneb")), None);
    });
}

// 9.5

#[test]
fn the_largest_decision_fits_the_stores_limit() {
    with_store(|store| async move {
        let main = main_branch();
        let name = |n: usize| format!("{n:0>128}");
        let checks = |count: usize| (0..count).map(name).collect::<Vec<_>>();
        // The end of a run of as many checks as a run holds, with the result
        // of each and every text at its bound.
        let end = |count: usize| {
            let outcomes: Vec<Value> = checks(count)
                .iter()
                .map(|check| {
                    json!({
                        "check": check, "outcome": "none", "why": "w".repeat(200),
                        "failed_by": null, "failed_by_left_out": 0,
                    })
                })
                .collect();
            let mut changes = vec![json!({
                "change": "RunEnded", "run": "c/0", "outcomes": outcomes, "timed_out": true,
                "why": "w".repeat(2000), "untaken": false, "never_cached": checks(count),
                "kept_out": checks(count), "detail": null, "output": null, "page": null,
            })];
            changes.extend(checks(count).iter().map(|check| {
                let mut result = passed(check, &"k".repeat(128), &"c".repeat(64));
                result["host"] = json!("h".repeat(100));
                result["system"] = json!("s".repeat(100));
                result["tests"] = json!({"digest": "6".repeat(64), "host": "h".repeat(100)});
                result
            }));
            json!(changes)
        };
        let claim = [Thing::Claim("c/0".into())];
        let largest = decision(1, &main, reads(&store, &main, &claim), end(200));
        assert_eq!(write(&store, largest).await, Ok(Written::Stands));

        // A list past its bound is refused whole, never cut.
        let past = decision(2, &main, Vec::new(), end(201));
        let refused = write(&store, past).await;
        assert!(matches!(refused, Err(NotWritten::Schema(_))), "{refused:?}");

        // So is a sum that the schema says in words alone.
        let mut planned = combined("c", &[1]);
        planned["runs"] = json!([0, 1].map(|n| json!({
            "run": format!("c/{n}"), "system": null, "checks": checks(101),
            "no_replay": false, "follows": null,
        })));
        let refused = write(&store, decision(3, &main, Vec::new(), json!([planned]))).await;
        let sum = NotWritten::Checks {
            of: "c".into(),
            checks: 202,
        };
        assert_eq!(refused, Err(sum));

        let mut verdict = judged("c");
        verdict["uncounted"] = json!([{"check": "cli:test", "host": "deneb"}]);
        verdict["unproven"] = json!([{"check": "cli:test", "key": "k", "why": "no signature"}]);
        let refused = write(&store, decision(4, &main, Vec::new(), json!([verdict]))).await;
        assert!(
            matches!(refused, Err(NotWritten::Twice { .. })),
            "{refused:?}"
        );

        let nowhere = facts(5, json!([withdrawn(1)]));
        assert_eq!(write(&store, nowhere).await, Err(NotWritten::NoBranch));
        assert_eq!(store.events(&["v8.Decided"]).unwrap().len(), 1);
    });
}

#[test]
fn a_version_it_does_not_know_stops_sluice() {
    with_cloud(|cloud, store| async move {
        let main = main_branch();
        let before = decision(1, &main, Vec::new(), json!([submitted(1, "a")]));
        let after = decision(2, &main, Vec::new(), json!([submitted(2, "b")]));
        another_writes(&cloud, &before);
        within(|| holds(&store, &id(1)), "the event before it").await;
        cloud.write("v9.Decided", json!({"id": id(9)}));
        another_writes(&cloud, &after);
        // A commit is taken until the store reads the event, and refused
        // from then on, with why. Each is a fact of a new id, so none stands
        // for another.
        let why = tokio::time::timeout(STEP, async {
            for n in 100.. {
                let probe = facts(n, json!([start("StartFailed")]));
                match commit(&store, probe).await {
                    Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
                    Err(refused) => return refused,
                }
            }
            unreachable!("the numbers do not end")
        });
        let why = why.await.expect("the store stops");
        assert!(
            matches!(&why, NotWritten::Store(said) if said.contains("v9.Decided")),
            "{why:?}"
        );
        // Nothing after it was applied.
        let tables = store.tables();
        let held = tables.and_then(|tables| read::became(&tables, &id(2)).ok().flatten());
        assert!(held.is_none());
    });
}

// 9.9

/// The last number of `branch` in `store`.
fn last(store: &OpenStore, branch: &BranchKey) -> Option<i64> {
    read::last_number(&Counted::of(store), branch).unwrap()
}

#[test]
fn the_branches_of_a_repository_with_a_remote_share_one_count() {
    with_store(|store| async move {
        let main = main_branch();
        // The store says nothing before the first, whose number then follows
        // the highest landing.
        assert_eq!(last(&store, &main), None);
        let first = json!([submitted(331, "a")]);
        decide(&store, 1, &main, &[Thing::Numbers], first).await;
        assert_eq!(last(&store, &main), Some(331));
        let bolt = BranchKey::with_remote(REPOSITORY, "bolt/x");
        assert_eq!(last(&store, &bolt), Some(331));
        let other = BranchKey::with_remote("o/other", "main");
        assert_eq!(last(&store, &other), None);
    });
}

#[test]
fn two_hosts_never_give_one_number() {
    with_cloud(|cloud, store| async move {
        // Two branches of one repository, from one state of the count.
        let (main, bolt) = (main_branch(), BranchKey::with_remote(REPOSITORY, "bolt/x"));
        let on = [Thing::Numbers];
        let theirs = decision(
            1,
            &main,
            reads(&store, &main, &on),
            json!([submitted(1, "a")]),
        );
        let ours = decision(
            2,
            &bolt,
            reads(&store, &bolt, &on),
            json!([submitted(1, "b")]),
        );
        commit(&store, ours).await.unwrap();
        another_writes(&cloud, &theirs);
        within(|| holds(&store, &id(1)), "the other host's event").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        let ours = read::became(&Counted::of(&store), &id(2)).unwrap().unwrap();
        assert!(!ours.applied());
        // This host decides again, on what the other made.
        assert_eq!(last(&store, &bolt), Some(1));
        let again = decide(&store, 3, &bolt, &on, json!([submitted(2, "b")])).await;
        assert_eq!(again, Written::Stands);
        assert_eq!(last(&store, &main), Some(2));
    });
}

#[test]
fn a_branch_with_no_remote_counts_apart() {
    with_store(|store| async move {
        let main = main_branch();
        decide(
            &store,
            1,
            &main,
            &[Thing::Numbers],
            json!([submitted(41, "a")]),
        )
        .await;
        let own = BranchKey::with_no_remote(REPOSITORY, store.client_id(), "try");
        assert_eq!(last(&store, &own), None);
        decide(
            &store,
            2,
            &own,
            &[Thing::Numbers],
            json!([submitted(1, "b")]),
        )
        .await;
        assert_eq!(
            (last(&store, &own), last(&store, &main)),
            (Some(1), Some(41))
        );

        // No host writes a branch that another keeps.
        let theirs = BranchKey::with_no_remote(REPOSITORY, "k3v9x2", "try");
        assert_eq!(last(&store, &theirs), None);
        let refused = write(
            &store,
            decision(3, &theirs, Vec::new(), json!([submitted(1, "c")])),
        );
        assert!(matches!(refused.await, Err(NotWritten::Owner { .. })));
        let branches = read::branches(&Counted::of(&store), REPOSITORY).unwrap();
        assert_eq!(branches, [main, own]);
    });
}

#[test]
fn a_branch_with_no_remote_in_two_stores_is_two_branches() {
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        // Two computers keep a branch of one name, and one store holds both.
        let own = BranchKey::with_no_remote(REPOSITORY, store.client_id(), "try");
        let theirs = BranchKey::with_no_remote(REPOSITORY, "k3v9x2", "try");
        let on = [Thing::Numbers];
        let first = decide(&store, 1, &own, &on, json!([submitted(1, "a")])).await;
        assert_eq!(first, Written::Stands);
        store.settled().await.unwrap();
        // The other read nothing of this one, whose numbers are its own.
        let read = reads(&store, &theirs, &on);
        assert!(matches!(&read[0], v8::Read::Numbers { event } if event.0.is_none()));
        let other = decision(2, &theirs, read, json!([submitted(1, "b")]));
        another_writes(&cloud, &other);
        within(|| holds(&store, &id(2)), "the other host's event").await;
        let second = decide(&store, 3, &own, &on, json!([submitted(2, "c")])).await;
        assert_eq!(second, Written::Stands);

        let rows = Counted::of(&store);
        assert!(read::applied(&rows, [id(1).as_str(), id(2).as_str(), id(3).as_str()]).unwrap());
        assert_eq!(
            (last(&store, &own), last(&store, &theirs)),
            (Some(2), Some(1))
        );
        let works = |branch: &BranchKey| -> Vec<String> {
            let subs = line(&store, branch).subs;
            subs.into_values().map(|s| s.from.worktree).collect()
        };
        assert_eq!(works(&own), ["a", "c"]);
        assert_eq!(works(&theirs), ["b"]);
        let mut both = vec![own, theirs];
        both.sort();
        let mut found = read::branches(&rows, REPOSITORY).unwrap();
        found.sort();
        assert_eq!(found, both);
        assert!(last(&store, &main_branch()).is_none());
    });
}

// 9.11

/// Finishes the submissions `from..=to` of `main`, a hundred to a decision,
/// from the event `n` on; the number of the next event.
async fn finish(store: &OpenStore, mut n: u32, from: i64, to: i64) -> u32 {
    let numbers: Vec<i64> = (from..=to).collect();
    for some in numbers.chunks(100) {
        let changes: Vec<Value> = some
            .iter()
            .flat_map(|s| [submitted(*s, &format!("w{s}")), withdrawn(*s)])
            .collect();
        let on = [Thing::Numbers];
        assert_eq!(
            decide(store, n, &main_branch(), &on, json!(changes)).await,
            Written::Stands
        );
        n += 1;
    }
    n
}

#[test]
fn a_status_reads_live_and_recent_rows_alone() {
    with_store(|store| async move {
        let main = main_branch();
        let status = || {
            let rows = Counted::of(&store);
            let status = read::recent(&rows, &main, 10).unwrap();
            (rows.read.get(), status.files.len())
        };
        let n = finish(&store, 1, 1, 10).await;
        decide(
            &store,
            n,
            &main,
            &[Thing::Numbers],
            json!([submitted(11, "live")]),
        )
        .await;
        let few = status();
        let n = finish(&store, n + 1, 12, 10_000).await;
        assert_eq!(status(), few);
        // The live submission is in it.
        let recent = read::recent(&Counted::of(&store), &main, 10).unwrap();
        assert!(recent.files.contains_key("submissions/11.json"));
        assert!(n > 100);
    });
}

#[test]
fn only_an_ask_for_history_reads_history() {
    with_store(|store| async move {
        let main = main_branch();
        finish(&store, 1, 1, 30).await;
        let rows = Counted::of(&store);
        let finished = |files: &std::collections::BTreeMap<String, Vec<u8>>| {
            let names = files.keys().filter(|name| name.starts_with(".finished/"));
            names.count()
        };
        let recent = read::recent(&rows, &main, 10).unwrap();
        assert_eq!(finished(&recent.files), 0);
        // What the core decides on knows which submissions are finished, and
        // holds none of their documents.
        let live = read::snapshot(&rows, &main).unwrap();
        assert_eq!(finished(&live.files), 0);
        assert_eq!(Line::load("main", live).unwrap().finished.len(), 30);
        let whole = read::finished(&rows, &main).unwrap();
        assert_eq!((whole.len(), finished(&whole)), (30, 30));
        let one = Counted::of(&store);
        let seven = read::document(&one, &main, ".finished/7.json").unwrap();
        assert!(seven.is_some());
        assert_eq!(one.read.get(), 1);
    });
}

// What the core reads beside the state.

#[test]
fn an_act_with_no_end_is_read_until_it_ends() {
    with_store(|store| async move {
        let main = main_branch();
        let started = json!([{
            "change": "ActStarted", "act": "act-1", "kind": "push_ref", "target": "refs/heads/main",
        }]);
        decide(&store, 1, &main, &[Thing::Lead], started).await;
        let open = read::open_acts(&Counted::of(&store), &main).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].act, "act-1");
        assert!(matches!(open[0].started, v8::Change::ActStarted { .. }));
        let ended = json!([{
            "change": "ActEnded", "act": "act-1", "outcome": "done", "why": null, "forge_id": null,
        }]);
        decide(&store, 2, &main, &[Thing::Act("act-1".into())], ended).await;
        assert!(read::open_acts(&Counted::of(&store), &main)
            .unwrap()
            .is_empty());
    });
}

#[test]
fn a_result_is_found_by_its_key_its_check_and_its_revision() {
    with_store(|store| async move {
        let main = main_branch();
        let formed = json!([
            submitted(1, "a"),
            combined("c", &[1]),
            opened("c/0", "c", &["cli:test"]),
            opened("c/1", "c", &["ui:test"]),
        ]);
        decide(&store, 1, &main, &[Thing::Numbers, Thing::Queue], formed).await;
        // The results of a decision are of the run whose claim it read.
        let first = json!([
            passed("cli:test", "k1", "c"),
            run_ended("c/0", &["cli:test"], Value::Null),
        ]);
        decide(&store, 2, &main, &[Thing::Claim("c/0".into())], first).await;
        let signed = json!({
            "change": "ResultSigned", "run": "c/1", "revision": null, "combination": "c",
            "system": null, "signer": "studio", "payload": "eyJ9",
            "payload_type": "application/json", "bundle": null,
            "signatures": [{"keyid": null, "sig": "c2ln"}],
        });
        let second = json!([
            passed("ui:test", "k2", "c"),
            run_ended("c/1", &["ui:test"], Value::Null),
            signed,
        ]);
        decide(&store, 3, &main, &[Thing::Claim("c/1".into())], second).await;
        let rows = Counted::of(&store);
        let find = |ask: ResultAsk| read::results(&rows, REPOSITORY, &ask).unwrap();
        let by_key = find(ResultAsk::default().key("cli:test", "k1"));
        assert_eq!(by_key.len(), 1);
        assert_eq!(by_key[0].run.as_deref(), Some("c/0"));
        assert_eq!(by_key[0].event, id(2));
        assert_eq!(by_key[0].branch, main);
        assert_eq!(by_key[0].client, store.client_id());
        assert!(read::signed(&rows, &by_key).unwrap().is_empty());
        let by_check = find(ResultAsk::default().task("ui:test"));
        assert_eq!(by_check.len(), 1);
        assert_eq!(by_check[0].run.as_deref(), Some("c/1"));
        let signed = read::signed(&rows, &by_check).unwrap();
        assert_eq!(signed.len(), 1);
        assert_eq!(
            (&*signed[0].signer, &*signed[0].payload),
            ("studio", "eyJ9")
        );
        let revision = Rev::new(revision(2));
        assert_eq!(find(ResultAsk::default().combination(&revision)).len(), 2);
        assert_eq!(find(ResultAsk::every()).len(), 2);
        assert!(find(ResultAsk::default().key("cli:test", "k3")).is_empty());
        // A key is of its own check alone.
        assert!(find(ResultAsk::default().key("ui:test", "k1")).is_empty());
    });
}

#[test]
fn the_results_of_a_run_in_two_events_are_read_back_whole() {
    with_store(|store| async move {
        let main = main_branch();
        let checks: Vec<String> = (0..230).map(|n| format!("t:{n:03}")).collect();
        let named: Vec<&str> = checks.iter().map(String::as_str).collect();
        let formed = json!([
            submitted(1, "a"),
            combined("c", &[1]),
            opened("c/0", "c", &named[..200]),
        ]);
        decide(&store, 1, &main, &[Thing::Numbers, Thing::Queue], formed).await;
        let results = |some: &[&str]| -> Vec<Value> {
            let one = |check: &&str| passed(check, &format!("key of {check}"), "c");
            some.iter().map(one).collect()
        };
        // Both rest on the claim of the one run, and the last ends it.
        let claim = [Thing::Claim("c/0".into())];
        let before = decide(&store, 2, &main, &claim, json!(results(&named[..200]))).await;
        assert_eq!(before, Written::Stands);
        let mut rest = results(&named[200..]);
        rest.push(run_ended("c/0", &named[..200], Value::Null));
        let after = decide(&store, 3, &main, &claim, json!(rest)).await;
        assert_eq!(after, Written::Stands);

        let rows = Counted::of(&store);
        let ask = ResultAsk::default().combination(&Rev::new(revision(2)));
        let found = read::results(&rows, REPOSITORY, &ask).unwrap();
        let said = |result: &read::CheckResult| -> String {
            let line: Value = serde_json::from_str(&result.line).unwrap();
            line["task"].as_str().unwrap().into()
        };
        assert_eq!(found.iter().map(said).collect::<Vec<_>>(), checks);
        assert!(found.iter().all(|r| r.run.as_deref() == Some("c/0")));
        let of = |event: String| found.iter().filter(|r| r.event == event).count();
        assert_eq!((of(id(2)), of(id(3))), (200, 30));
    });
}

#[test]
fn a_fact_of_a_computer_stands_until_it_ends() {
    with_store(|store| async move {
        let alive = json!({
            "change": "HostAlive", "host": "studio", "signer": null, "system": "aarch64-darwin",
            "systems": ["aarch64-darwin"], "held": 1, "bound": 4, "drained": false,
            "allocation": {"cores": 12, "memory_bytes": 34_359_738_368_i64},
            "holds": {"cores": 3, "memory_bytes": 8_589_934_592_i64}, "share": 3,
        });
        let said = || read::computer_facts(&Counted::of(&store), REPOSITORY).unwrap();
        let begun = facts(1, json!([alive, start("StartFailed")]));
        assert_eq!(write(&store, begun).await, Ok(Written::Stands));
        assert_eq!(said().len(), 2);
        let over = facts(2, json!([start("StartedAgain")]));
        assert_eq!(write(&store, over).await, Ok(Written::Stands));
        let left = said();
        assert_eq!(left.len(), 1);
        assert!(matches!(left[0].said, v8::Change::HostAlive { .. }));
        assert_eq!((&*left[0].host, left[0].event.clone()), ("studio", id(1)));
        // No branch comes of a fact of a computer.
        let branches = read::branches(&Counted::of(&store), REPOSITORY).unwrap();
        assert!(branches.is_empty());
    });
}

/// landing-proof's "Two signers at once": two hosts record the signed
/// results of a run each from one state. Neither commit waits for the
/// other's or for the lead, and both results stand.
#[test]
fn two_signers_record_at_once() {
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        let main = main_branch();
        let formed = json!([
            submitted(1, "a"),
            combined("c", &[1]),
            opened("c/0", "c", &["cli:test"]),
            opened("c/1", "c", &["ui:test"]),
        ]);
        decide(&store, 1, &main, &[Thing::Numbers, Thing::Queue], formed).await;
        cloud.hold_pushes_of(TOKEN);
        let recorded = |n: u32, run: &str, check: &str, signer: &str| {
            let mut result = passed(check, "k", "c");
            result["signer"] = json!(signer);
            let signed = json!({
                "change": "ResultSigned", "run": run, "revision": null, "combination": "c",
                "system": null, "signer": signer, "payload": "eyJ9",
                "payload_type": "application/json", "bundle": null,
                "signatures": [{"keyid": null, "sig": "c2ln"}],
            });
            let changes = json!([result, run_ended(run, &[check], Value::Null), signed]);
            let on = [Thing::Claim(run.into())];
            decision(n, &main, reads(&store, &main, &on), changes)
        };
        let theirs = recorded(2, "c/0", "cli:test", "box");
        let ours = recorded(3, "c/1", "ui:test", "studio");
        // This host's commit returns while the cloud holds its push.
        commit(&store, ours).await.unwrap();
        another_writes(&cloud, &theirs);
        within(|| holds(&store, &id(2)), "the other signer's results").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        let rows = Counted::of(&store);
        assert!(read::applied(&rows, [id(2).as_str(), id(3).as_str()]).unwrap());
        for (check, signer) in [("cli:test", "box"), ("ui:test", "studio")] {
            let ask = ResultAsk::default().key(check, "k");
            let found = read::results(&rows, REPOSITORY, &ask).unwrap();
            assert_eq!(found.len(), 1, "{check}");
            let signed = read::signed(&rows, &found).unwrap();
            let signers: Vec<&str> = signed.iter().map(|run| &*run.signer).collect();
            assert_eq!(signers, [signer], "{check}");
        }
    });
}
