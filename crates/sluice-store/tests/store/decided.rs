//! The events of a branch through the tables of an open store: which of them
//! count, what they give a reader, and what is refused before its commit
//! (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`).
//!
//! A test of one host opens its store in the kit, with no backend. A test of
//! two hosts syncs one store with the kit's fake cloud on 127.0.0.1, which
//! writes the other host's events itself and holds the store's pushes, so
//! the test forces the order. Those run on a real clock.

use std::cell::Cell;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use livestore_schema::{EventInput, Schema, SchemaBuilder, SqlValue};
use serde_json::{json, Value};
use sluice_core::line::Line;
use sluice_core::machine::log::results::{agent_parts, agent_run, AgentRun};
use sluice_core::machine::{output_digest, Files, Printed};
use sluice_core::records::{CandidateState, RecordedTests, ResultKind, ResultLine, RESULT_SCHEMA};
use sluice_events::Event;
use sluice_seams::{ActKind, CheckFigures, Enforced, Outcome, ResultAsk, Rev};
use sluice_store::branch::{branch_of, branches, stands, BranchKey};
use sluice_store::drive::{SPOKEN, STORE};
use sluice_store::files::HostFiles;
use sluice_store::read::{self, Row, Rows};
use weir_attach::{write_attachment, Attachment, Origin};
use weir_resident::check::Unfit;
use weir_resident::kit::cloud::{CLIENT, HOST as CLOUD_HOST, TOKEN};
use weir_resident::kit::Cloud;
use weir_resident::queues::Confirm;
use weir_resident::store::{open, Build, CommitError, Folders, OpenStore, Opening};
use weir_resident::tasks::Tasks;

use crate::events::{
    but, claimed, event, finished, formed, id, lead, main_branch, on, passed, planned, revision,
    signed, submitted, two_runs, withdrawn, AT, HOST, REPOSITORY,
};

const DRIVE: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";

/// How long a test on a real clock waits for a step of its order.
const STEP: Duration = Duration::from_secs(10);

/// How long a test on a real clock looks that nothing comes.
const HELD: Duration = Duration::from_millis(100);

fn schema(files: &Path) -> SchemaBuilder {
    branches(Schema::builder(), HostFiles::new(files))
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

/// Commits `events` to `store` as one batch: they are then on this host's
/// disk.
async fn commit(store: &OpenStore, events: Vec<Event>) -> Result<(), CommitError> {
    let events = events.iter().map(|e| e.input().unwrap()).collect();
    store.commit(events).await
}

/// Commits `events`, waits until they stand, and says whether each counts.
async fn write(store: &OpenStore, events: Vec<Event>) -> bool {
    let of = events
        .iter()
        .map(|e| branch_of(e, store.client_id()).unwrap());
    let of: Vec<(BranchKey, String)> = of.collect();
    commit(store, events).await.unwrap();
    if of.iter().any(|(on, _)| stands(on) == Confirm::OnSync) {
        store.settled().await.unwrap();
    }
    counts(store, of.iter().map(|(_, id)| id.as_str()))
}

/// Whether `store` holds each event of `ids`, and each counts.
fn counts<'a>(store: &OpenStore, ids: impl IntoIterator<Item = &'a str>) -> bool {
    read::applied(&Counted::of(store), ids).unwrap()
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
        host_id: CLOUD_HOST.into(),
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

/// The cloud writes `event` as another host's.
fn another_writes(cloud: &Cloud, event: &Event) {
    let input = event.input().unwrap();
    cloud.write(input.name(), input.args().clone());
}

/// Whether the tables of `store` have the event `id`, one that counts for
/// nothing too.
fn holds(store: &OpenStore, id: &str) -> bool {
    let sql = r#"select "id" from "branch_events" where "id" = ?"#;
    let found = Counted::of(store).rows(sql, &[SqlValue::Text(id.into())]);
    !found.unwrap().is_empty()
}

// 9.2

#[test]
fn one_host_and_several_write_one_form_of_record() {
    let first = submitted(1, "s1", "w");
    let events = |store: &OpenStore| -> Vec<Value> {
        let events = store.events(&["v8.WorkSubmitted"]).unwrap();
        events.into_iter().map(|event| event.args).collect()
    };
    let (send, states) = std::sync::mpsc::channel();
    let (one, sent) = (first.clone(), send.clone());
    with_store(|store| async move {
        assert!(write(&store, vec![one]).await);
        let state = read::snapshot(&Counted::of(&store), &main_branch()).unwrap();
        sent.send((events(&store), state)).unwrap();
    });
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        assert!(write(&store, vec![first]).await);
        let state = read::snapshot(&Counted::of(&store), &main_branch()).unwrap();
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
        let written = write(&store, vec![on(&own, submitted(1, "s1", "w"))]);
        let written = tokio::time::timeout(STEP, written).await;
        assert!(written.expect("no wait for the cloud"));
        assert!(cloud.log().is_empty(), "the cloud holds the push");

        // One of a branch with a remote waits for the store's order.
        assert_eq!(stands(&main_branch()), Confirm::OnSync);
        let mut waits = Box::pin(write(&store, vec![submitted(2, "s2", "w")]));
        assert!(tokio::time::timeout(HELD, waits.as_mut()).await.is_err());
        cloud.let_pushes_go(TOKEN);
        assert!(waits.await);
    });
}

/// A second claim of a run counts for nothing. The event stays, and a reader
/// finds which ones were passed over.
#[test]
fn an_event_passed_over_stays_and_changes_nothing() {
    with_store(|store| async move {
        let main = main_branch();
        assert!(write(&store, two_runs()).await);
        assert!(write(&store, vec![claimed(6, "c/0")]).await);
        let state = read::snapshot(&Counted::of(&store), &main).unwrap();
        assert!(!write(&store, vec![claimed(7, "c/0")]).await);
        let rows = Counted::of(&store);
        assert_eq!(read::snapshot(&rows, &main).unwrap(), state);
        assert_eq!(state.version, 6);
        assert_eq!(read::last_passed_over(&rows, &main).unwrap(), [id(7)]);
        assert_eq!(store.events(&["v8.RunClaimed"]).unwrap().len(), 2);
        assert!(counts(&store, [id(6).as_str()]));
        assert!(!counts(&store, [id(6).as_str(), id(7).as_str()]));
        assert!(!counts(&store, [id(8).as_str()]), "it holds no such event");
    });
}

#[test]
fn an_event_seen_before_changes_nothing() {
    with_store(|store| async move {
        let main = main_branch();
        let first = submitted(1, "s1", "a");
        assert!(write(&store, vec![first.clone()]).await);
        let state = read::snapshot(&Counted::of(&store), &main).unwrap();
        assert!(write(&store, vec![first]).await);
        assert_eq!(read::snapshot(&Counted::of(&store), &main).unwrap(), state);
        assert_eq!(last(&store, &main), Some(1));
    });
}

#[test]
fn a_state_is_worked_out_at_the_read() {
    with_store(|store| async move {
        let main = main_branch();
        let begun = vec![
            lead(1, 1),
            submitted(2, "s1", "a"),
            formed(3, "c", &["s1"]),
            planned(4, "c/0", "c", 1, &["cli:test"]),
            claimed(5, "c/0"),
        ];
        assert!(write(&store, begun).await);
        let state = || line(&store, &main).candidate("c").expect("it").state;
        assert!(state() != CandidateState::Passed);
        let end = finished(6, "c/0", 5, &[passed("cli:test", "k1")]);
        assert!(write(&store, vec![end]).await);
        // These are the only events, and none says that the combination
        // passed.
        assert_eq!(store.events(sluice_events::NAMES).unwrap().len(), 6);
        let line = line(&store, &main);
        let candidate = line.candidate("c").expect("the combination");
        assert_eq!(candidate.submissions, [1]);
        assert!(candidate.state == CandidateState::Passed);
        assert_eq!(line.version, 6);
    });
}

// 9.3

/// Two hosts take one term of the lead from one state. The first in the
/// store's order leads, and nothing that the other decided in the term
/// counts.
#[test]
fn of_two_decisions_from_one_state_one_stands() {
    with_cloud(|cloud, store| async move {
        let main = main_branch();
        // This host commits first, and the other's event is ordered first.
        let ours = vec![submitted(2, "s1", "a"), lead(3, 1), formed(4, "c", &["s1"])];
        commit(&store, ours).await.unwrap();
        assert!(counts(&store, [id(3).as_str(), id(4).as_str()]));
        within(|| !cloud.pushes_of(TOKEN).is_empty(), "the push").await;
        another_writes(&cloud, &lead(1, 1));
        within(|| holds(&store, &id(1)), "the other host's event").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        assert!(counts(&store, [id(1).as_str(), id(2).as_str()]));
        let passed = read::last_passed_over(&Counted::of(&store), &main).unwrap();
        assert_eq!(passed, [id(4), id(3)]);
        let line = line(&store, &main);
        assert!(line.doc.named.leads(CLIENT, 1));
        assert!(line.candidate("c").is_none());
        assert_eq!(line.subs[&1].from.worktree, "a");
    });
}

#[test]
fn claims_of_two_runs_both_stand() {
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        assert!(write(&store, two_runs()).await);
        cloud.hold_pushes_of(TOKEN);
        let theirs = but(claimed(6, "c/0"), json!({ "host": "deneb" }));
        let ours = vec![claimed(7, "c/1"), claimed(8, "c/0")];
        commit(&store, ours).await.unwrap();
        another_writes(&cloud, &theirs);
        within(|| holds(&store, &id(6)), "the other host's claim").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        assert!(counts(&store, [id(6).as_str(), id(7).as_str()]));
        // Two claims of one run never both stand.
        assert!(holds(&store, &id(8)));
        assert!(!counts(&store, [id(8).as_str()]));
        let line = line(&store, &main_branch());
        let holders = line.candidate("c").unwrap().runs.iter();
        let holders: Vec<_> = holders.map(|run| run.holder()).collect();
        assert_eq!(holders, [Some("deneb"), Some(HOST)]);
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
        assert!(write(&store, two_runs()).await);
        let declined = |why: String| {
            let with = json!({ "run_id": "c/0", "error_message": why });
            event(6, "RunDeclined", with)
        };
        // Neither a name nor free words may hold a path of the computer, and
        // no words a secret.
        let told = [
            (submitted(6, "s2", &path), "/source_branch", "a path"),
            (claimed(6, &path), "/run_id", "a path"),
            (
                but(claimed(6, "c/0"), json!({ "host": path })),
                "/host",
                "a path",
            ),
            (
                declined(format!("no room in {path}")),
                "/error_message",
                "a path",
            ),
            (
                declined(format!("the forge refused {secret}")),
                "/error_message",
                "a secret",
            ),
        ];
        for (event, at, holds) in told {
            let refused = commit(&store, vec![event]).await.unwrap_err();
            let said = refused.to_string();
            let CommitError::Unfit { why, .. } = refused else {
                panic!("{said}");
            };
            let found = match &why {
                Unfit::Path { field } => (field.as_str(), "a path"),
                Unfit::Secret { field } => (field.as_str(), "a secret"),
                why => panic!("{why:?}"),
            };
            assert_eq!(found, (at, holds));
            assert!(!said.contains(&secret) && !said.contains(&path), "{said}");
        }
        assert_eq!(
            store.events(sluice_events::NAMES).unwrap().len(),
            two_runs().len()
        );
        // The same event in words that hold neither is taken.
        assert!(write(&store, vec![declined("no room".into())]).await);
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
        assert!(write(&store, two_runs()).await);
        let end = finished(7, "c/0", 6, &[passed("cli:test", "k1")]);
        let end = but(end, json!({ "output_sha256": digest, "file_host": HOST }));
        assert!(write(&store, vec![claimed(6, "c/0"), end]).await);
        let event = &store.events(&["v8.RunFinished"]).unwrap()[0].args;
        assert_eq!(event["output_sha256"], json!(digest));
        assert_eq!(event["file_host"], json!(HOST));
        let said = event.to_string();
        assert!(!said.contains("it failed"));
        assert!(!said.contains(&*folder.to_string_lossy()));
        let outputs = read::outputs(&Counted::of(&store), &main_branch(), HOST).unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!((&*outputs[0].run, &outputs[0].digest), ("c/0", &digest));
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

/// The results of a run go into as many events as they need, each of which
/// the store takes. An event past the store's limit is refused whole, never
/// cut.
#[test]
fn the_largest_event_fits_the_stores_limit() {
    with_store(|store| async move {
        let name = |n: usize| format!("{n:0>128}");
        let result = |n: usize, failed: usize| ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: AT.into(),
            kind: ResultKind::Ran,
            task: name(n),
            hash: "k".repeat(128),
            outcome: Outcome::Fail,
            host: Some(HOST.into()),
            executor: None,
            branch: "main".into(),
            combination: Rev::new(revision(2)),
            worktree: Some(String::new()),
            system: Some("s".repeat(100)),
            signer: None,
            took_ms: Some(100),
            attempts: Some(1),
            tests: Some(RecordedTests::Read {
                failed: (0..failed).map(name).collect(),
                flaky: Vec::new(),
            }),
            figures: CheckFigures::default(),
        };
        let mut found = 0;
        let mut largest = 0;
        let open = Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        };
        // Many short results, and results with every text at its bound.
        for (of, failed) in [("short", 0), ("long", 60)] {
            let lines: Vec<ResultLine> = (0..450).map(|n| result(n, failed)).collect();
            let parts = agent_parts(&lines);
            assert!(parts.len() > 1);
            assert!(parts.iter().all(|part| part.len() <= 200));
            for (n, part) in parts.iter().enumerate() {
                let id = format!("{of} {n}");
                let run = AgentRun {
                    repository: REPOSITORY,
                    branch: "main",
                    has_remote: true,
                    host: HOST,
                    id: &id,
                    executor: &open,
                    never_cached: &[],
                };
                let (events, _) = agent_run(run, part, &[]);
                for event in &events {
                    largest = largest.max(event.input().unwrap().args().to_string().len());
                }
                assert!(write(&store, events).await);
            }
            found += lines.len();
            let all = read::results(&Counted::of(&store), REPOSITORY, &ResultAsk::every());
            assert_eq!(all.unwrap().len(), found);
        }
        assert!(largest > 390_000, "{largest}");

        let mut long = passed("cli:test", "k1");
        long["error_message"] = json!("w ".repeat(2_500));
        let held = store.events(sluice_events::NAMES).unwrap().len();
        let refused = commit(&store, vec![finished(1, "c/0", 2, &vec![long; 200])]).await;
        assert!(
            matches!(
                refused,
                Err(CommitError::Unfit {
                    why: Unfit::Oversize { .. },
                    ..
                })
            ),
            "{refused:?}"
        );
        let now = store.events(sluice_events::NAMES).unwrap().len();
        assert_eq!(now, held);
    });
}

#[test]
fn a_version_it_does_not_know_stops_sluice() {
    with_cloud(|cloud, store| async move {
        another_writes(&cloud, &submitted(1, "s1", "a"));
        within(|| holds(&store, &id(1)), "the event before it").await;
        cloud.write("v9.Decided", json!({"id": id(9)}));
        another_writes(&cloud, &submitted(2, "s2", "b"));
        // A commit is taken until the store reads the event, and refused
        // from then on, with why. Each has a new id, so none stands for
        // another.
        let why = tokio::time::timeout(STEP, async {
            for n in 100.. {
                match commit(&store, vec![claimed(n, "c/0")]).await {
                    Ok(()) => tokio::time::sleep(Duration::from_millis(10)).await,
                    Err(refused) => return refused.to_string(),
                }
            }
            unreachable!("the numbers do not end")
        });
        let why = why.await.expect("the store stops");
        assert!(why.contains("v9.Decided"), "{why}");
        // Nothing after it was applied.
        let tables = store.tables();
        let held = tables.and_then(|tables| {
            let sql = r#"select "id" from "branch_events" where "id" = ?"#;
            tables.rows(sql, &[SqlValue::Text(id(2))]).ok()
        });
        assert!(held.is_none_or(|rows| rows.is_empty()));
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
        let starts = json!({ "first_submission_number": 331 });
        let first = vec![
            event(1, "SubmissionNumberingStarted", starts),
            submitted(2, "s1", "a"),
        ];
        assert!(write(&store, first).await);
        assert_eq!(last(&store, &main), Some(331));
        let bolt = BranchKey::with_remote(REPOSITORY, "bolt/x");
        assert_eq!(last(&store, &bolt), Some(331));
        let other = BranchKey::with_remote("o/other", "main");
        assert_eq!(last(&store, &other), None);
        // The next one is on whichever branch it comes to.
        assert!(write(&store, vec![on(&bolt, submitted(3, "s2", "b"))]).await);
        assert_eq!(last(&store, &main), Some(332));
        assert!(line(&store, &bolt).subs.contains_key(&332));
    });
}

/// The store's order gives the numbers
/// (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`), so two
/// submissions made from one state of the count both stand, and nobody
/// decides again.
#[test]
fn two_hosts_never_give_one_number() {
    with_cloud(|cloud, store| async move {
        // Two branches of one repository, from one state of the count.
        let (main, bolt) = (main_branch(), BranchKey::with_remote(REPOSITORY, "bolt/x"));
        let number = |of: &str| read::number_of(&Counted::of(&store), &main, of).unwrap();
        commit(&store, vec![on(&bolt, submitted(2, "ours", "b"))])
            .await
            .unwrap();
        assert_eq!(number("ours"), Some(1));
        another_writes(&cloud, &submitted(1, "theirs", "a"));
        within(|| holds(&store, &id(1)), "the other host's event").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        assert!(counts(&store, [id(1).as_str(), id(2).as_str()]));
        assert_eq!((number("theirs"), number("ours")), (Some(1), Some(2)));
        let live =
            |branch: &BranchKey| -> Vec<u64> { line(&store, branch).subs.into_keys().collect() };
        assert_eq!((live(&main), live(&bolt)), (vec![1], vec![2]));
        assert_eq!(
            (last(&store, &main), last(&store, &bolt)),
            (Some(2), Some(2))
        );
    });
}

#[test]
fn a_branch_with_no_remote_counts_apart() {
    with_store(|store| async move {
        let main = main_branch();
        let starts = json!({ "first_submission_number": 41 });
        let first = vec![
            event(1, "SubmissionNumberingStarted", starts),
            submitted(2, "s1", "a"),
        ];
        assert!(write(&store, first).await);
        let own = BranchKey::with_no_remote(REPOSITORY, store.client_id(), "try");
        assert_eq!(last(&store, &own), None);
        assert!(write(&store, vec![on(&own, submitted(3, "s2", "b"))]).await);
        assert_eq!(
            (last(&store, &own), last(&store, &main)),
            (Some(1), Some(41))
        );

        // An event of a branch with no remote is of the copy that wrote it,
        // so no host writes a branch that another keeps.
        let theirs = BranchKey::with_no_remote(REPOSITORY, "k3v9x2", "try");
        assert!(write(&store, vec![on(&theirs, submitted(4, "s3", "c"))]).await);
        assert_eq!(last(&store, &theirs), None);
        assert_eq!(last(&store, &own), Some(2));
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
        let theirs = BranchKey::with_no_remote(REPOSITORY, CLIENT, "try");
        assert!(write(&store, vec![on(&own, submitted(1, "s1", "a"))]).await);
        store.settled().await.unwrap();
        // The other has nothing of this one, whose numbers are its own.
        assert_eq!(last(&store, &theirs), None);
        another_writes(&cloud, &on(&theirs, submitted(2, "s2", "b")));
        within(|| holds(&store, &id(2)), "the other host's event").await;
        assert!(write(&store, vec![on(&own, submitted(3, "s3", "c"))]).await);

        assert!(counts(
            &store,
            [id(1).as_str(), id(2).as_str(), id(3).as_str()]
        ));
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
        let mut found = read::branches(&Counted::of(&store), REPOSITORY).unwrap();
        found.sort();
        assert_eq!(found, both);
        assert!(last(&store, &main_branch()).is_none());
    });
}

// 9.11

/// Finishes the submissions `from..=to` of `main`, which this host leads, a
/// hundred to a commit, from the event `n` on; the number of the next event.
/// The store alone checks each event, since a check takes some milliseconds.
async fn finish(store: &OpenStore, mut n: u32, from: u32, to: u32) -> u32 {
    let (Event::WorkSubmitted(came), Event::SubmissionWithdrawn(went)) =
        (submitted(0, "s", "w"), withdrawn(0, "s"))
    else {
        unreachable!("they have these names");
    };
    let numbers: Vec<u32> = (from..=to).collect();
    for some in numbers.chunks(100) {
        let mut ids = Vec::new();
        let mut events: Vec<EventInput> = Vec::new();
        for s in some {
            let (mut came, mut went) = (came.clone(), went.clone());
            (came.event_id, went.event_id) = (id(n), id(n + 1));
            came.submission_id = format!("s{s}");
            went.submission_id.clone_from(&came.submission_id);
            came.source_branch = format!("w{s}");
            ids.extend([came.event_id.clone(), went.event_id.clone()]);
            events.extend([came.into(), went.into()]);
            n += 2;
        }
        store.commit(events).await.unwrap();
        assert!(counts(store, ids.iter().map(String::as_str)));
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
        assert!(write(&store, vec![lead(1, 1)]).await);
        let n = finish(&store, 2, 1, 10).await;
        assert!(write(&store, vec![submitted(n, "s11", "live")]).await);
        let few = status();
        // Fifty times what a status reads: each costs some milliseconds.
        finish(&store, n + 1, 12, 500).await;
        assert_eq!(status(), few);
        // The live submission is in it.
        let recent = read::recent(&Counted::of(&store), &main, 10).unwrap();
        assert!(recent.files.contains_key("submissions/11.json"));
        let whole = read::finished(&Counted::of(&store), &main).unwrap();
        assert_eq!(whole.len(), 499);
    });
}

#[test]
fn only_an_ask_for_history_reads_history() {
    with_store(|store| async move {
        let main = main_branch();
        assert!(write(&store, vec![lead(1, 1)]).await);
        finish(&store, 2, 1, 30).await;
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
        let started = json!({
            "call_id": "act-1", "call_type": "push_ref", "target": "refs/heads/x",
            "from_revision": revision(1), "to_revision": revision(2), "lead_term": 1,
        });
        let begun = vec![lead(1, 1), event(2, "ExternalCallStarted", started)];
        assert!(write(&store, begun).await);
        let open = read::open_acts(&Counted::of(&store), &main).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!((&*open[0].id, open[0].kind), ("act-1", ActKind::PushRef));
        let ended = json!({
            "call_id": "act-1", "outcome": "done", "created_id": null, "lead_term": 1,
        });
        assert!(write(&store, vec![event(3, "ExternalCallFinished", ended)]).await);
        assert!(read::open_acts(&Counted::of(&store), &main)
            .unwrap()
            .is_empty());
    });
}

#[test]
fn a_result_is_found_by_its_key_its_check_and_its_revision() {
    with_store(|store| async move {
        let main = main_branch();
        assert!(write(&store, two_runs()).await);
        let first = vec![
            claimed(6, "c/0"),
            finished(7, "c/0", 6, &[passed("cli:test", "k1")]),
        ];
        assert!(write(&store, first).await);
        let second = vec![
            claimed(8, "c/1"),
            but(signed(9, "c/1", 8, HOST), json!({ "payload": "eyJ9" })),
            finished(10, "c/1", 8, &[passed("ui:test", "k2")]),
        ];
        assert!(write(&store, second).await);
        let rows = Counted::of(&store);
        let find = |ask: ResultAsk| read::results(&rows, REPOSITORY, &ask).unwrap();
        let by_key = find(ResultAsk::default().key("cli:test", "k1"));
        assert_eq!(by_key.len(), 1);
        assert_eq!(by_key[0].run, "c/0");
        assert_eq!(by_key[0].event, id(7));
        assert_eq!(by_key[0].branch, main);
        assert_eq!(by_key[0].client, store.client_id());
        assert!(read::signed(&rows, &by_key).unwrap().is_empty());
        let by_check = find(ResultAsk::default().task("ui:test"));
        assert_eq!(by_check.len(), 1);
        assert_eq!(by_check[0].run, "c/1");
        let signed = read::signed(&rows, &by_check).unwrap();
        assert_eq!(signed.len(), 1);
        assert_eq!((&*signed[0].signer, &*signed[0].payload), (HOST, "eyJ9"));
        let revision = Rev::new(revision(2));
        assert_eq!(find(ResultAsk::default().combination(&revision)).len(), 2);
        assert_eq!(find(ResultAsk::every()).len(), 2);
        assert!(find(ResultAsk::default().key("cli:test", "k3")).is_empty());
        // A key is of its own check alone.
        assert!(find(ResultAsk::default().key("ui:test", "k1")).is_empty());
    });
}

/// The results that came before the end of a run count once its end does, all
/// under that end.
#[test]
fn the_results_of_a_run_in_two_events_are_read_back_whole() {
    with_store(|store| async move {
        let checks: Vec<String> = (0..230).map(|n| format!("t:{n:03}")).collect();
        let named: Vec<&str> = checks.iter().map(String::as_str).collect();
        let begun = vec![
            lead(1, 1),
            submitted(2, "s1", "a"),
            formed(3, "c", &["s1"]),
            planned(4, "c/0", "c", 1, &named),
            claimed(5, "c/0"),
        ];
        assert!(write(&store, begun).await);
        let results = |some: &[&str]| -> Vec<Value> {
            let one = |check: &&str| passed(check, &format!("key of {check}"));
            some.iter().map(one).collect()
        };
        let find = || {
            let ask = ResultAsk::default().combination(&Rev::new(revision(2)));
            read::results(&Counted::of(&store), REPOSITORY, &ask).unwrap()
        };
        let part = json!({
            "run_id": "c/0", "claim_event_id": id(5), "check_results": results(&named[..200]),
        });
        assert!(write(&store, vec![event(6, "CheckResultsRecorded", part)]).await);
        assert!(find().is_empty(), "its run has no end");
        let end = finished(7, "c/0", 5, &results(&named[200..]));
        let end = but(end, json!({ "check_result_count": 230 }));
        assert!(write(&store, vec![end]).await);

        let found = find();
        let said = |result: &read::CheckResult| -> String {
            let line: Value = serde_json::from_str(&result.line).unwrap();
            line["task"].as_str().unwrap().into()
        };
        assert_eq!(found.iter().map(said).collect::<Vec<_>>(), checks);
        assert!(found.iter().all(|r| r.run == "c/0" && r.event == id(7)));
        let line = line(&store, &main_branch());
        assert!(line.candidate("c").unwrap().state == CandidateState::Passed);
    });
}

/// A host that could not start a run is known to fail until it starts one.
#[test]
fn a_failure_to_start_stands_until_the_host_starts_a_run() {
    with_store(|store| async move {
        let main = main_branch();
        assert!(write(&store, two_runs()).await);
        let lost = json!({
            "run_id": "c/0", "claim_event_id": id(6), "reason": "not_started",
            "error_message": "no space left", "failed_step": "fetch", "lead_term": null,
        });
        let failed = vec![claimed(6, "c/0"), event(7, "RunLost", lost)];
        assert!(write(&store, failed).await);
        let failures = || line(&store, &main).doc.start_failures;
        let stands = failures();
        assert_eq!(stands.len(), 1);
        let said = (&*stands[0].host, &*stands[0].step, &*stands[0].words);
        assert_eq!(said, (HOST, "fetch", "no space left"));
        // Another host that starts one says nothing of this one.
        let started = |n: u32, run: &str, claim: u32| {
            let with = json!({ "run_id": run, "claim_event_id": id(claim) });
            event(n, "RunStarted", with)
        };
        let deneb = json!({ "host": "deneb" });
        let there = vec![
            but(claimed(8, "c/1"), deneb.clone()),
            but(started(9, "c/1", 8), deneb),
        ];
        assert!(write(&store, there).await);
        assert_eq!(failures(), stands);
        let here = vec![
            planned(10, "c/2", "c", 3, &["cli:test"]),
            claimed(11, "c/2"),
            started(12, "c/2", 11),
        ];
        assert!(write(&store, here).await);
        assert!(failures().is_empty());
    });
}

/// landing-proof's "Two signers at once": two hosts record the signed
/// results of a run each from one state. Neither commit waits for the
/// other's or for the lead, and both results stand.
#[test]
fn two_signers_record_at_once() {
    with_cloud(|cloud, store| async move {
        cloud.let_pushes_go(TOKEN);
        assert!(write(&store, two_runs()).await);
        another_writes(&cloud, &but(claimed(6, "c/0"), json!({ "host": "box" })));
        within(|| holds(&store, &id(6)), "the other host's claim").await;
        assert!(write(&store, vec![claimed(7, "c/1")]).await);
        cloud.hold_pushes_of(TOKEN);
        let ended = |n: u32, run: &str, claim: u32, check: &str, signer: &str| {
            let end = finished(n + 1, run, claim, &[passed(check, "k")]);
            let end = but(end, json!({ "signature_event_ids": [id(n)] }));
            [signed(n, run, claim, signer), end]
        };
        let theirs = ended(8, "c/0", 6, "cli:test", "box");
        let ours = ended(10, "c/1", 7, "ui:test", HOST);
        // This host's commit returns while the cloud holds its push.
        commit(&store, ours.to_vec()).await.unwrap();
        for event in &theirs {
            another_writes(&cloud, event);
        }
        within(|| holds(&store, &id(9)), "the other signer's results").await;
        cloud.let_pushes_go(TOKEN);
        store.settled().await.unwrap();
        let ids: Vec<String> = (8..=11).map(id).collect();
        assert!(counts(&store, ids.iter().map(String::as_str)));
        let rows = Counted::of(&store);
        for (check, signer) in [("cli:test", "box"), ("ui:test", HOST)] {
            let ask = ResultAsk::default().key(check, "k");
            let found = read::results(&rows, REPOSITORY, &ask).unwrap();
            assert_eq!(found.len(), 1, "{check}");
            let signed = read::signed(&rows, &found).unwrap();
            let signers: Vec<&str> = signed.iter().map(|run| &*run.signer).collect();
            assert_eq!(signers, [signer], "{check}");
        }
    });
}
