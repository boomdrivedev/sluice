//! The events of a branch, each named for the one thing that happened,
//! through the tables of an open store: what they give a reader, and which
//! change nothing.

use serde_json::{json, Value};
use sluice_core::line::Line;
use sluice_core::records::State;
use sluice_events::Event;
use sluice_seams::ResultAsk;
use sluice_store::decided::read::{self, Row, Rows};
use sluice_store::decided::{BranchKey, HostFiles};
use sluice_store::drive::SPOKEN;
use sluice_store::named;
use weir_resident::store::OpenStore;

use crate::decided::{id, revision};

struct Of<'a>(&'a OpenStore);

impl Rows for Of<'_> {
    fn rows(&self, sql: &str, binds: &[livestore_schema::SqlValue]) -> Result<Vec<Row>, String> {
        self.0.tables().expect("the store is open").rows(sql, binds)
    }
}

/// The published example of the event `name`, the `n`th of a test, with the
/// fields of `with` in place of its own.
fn event(n: u32, name: &str, with: Value) -> Event {
    let path = format!(
        "{}/../sluice-events/schemas/v8/{name}.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let schema: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut event = schema["examples"][0].clone();
    let fields = event.as_object_mut().unwrap();
    let every = json!({
        "event_id": id(n), "repository": "o/r", "branch": "main", "branch_has_remote": true,
        "host": "studio", "at": "2026-12-25T09:26:00Z", "cause": null,
    });
    for more in [every, with] {
        fields.extend(more.as_object().unwrap().clone());
    }
    Event::read(&format!("v8.{name}"), event).unwrap()
}

async fn commit(store: &OpenStore, events: Vec<Event>) {
    let events = events.into_iter().map(|e| e.input().unwrap()).collect();
    store.commit(events).await.unwrap();
}

fn line(store: &OpenStore) -> Line {
    let main = BranchKey::with_remote("o/r", "main");
    let snapshot = read::snapshot(&Of(store), &main).unwrap();
    Line::load("main", snapshot).unwrap()
}

/// Work that came, passed and landed, event by event, with a signature.
fn life() -> Vec<Event> {
    let (at, tested) = (revision(0xb0), revision(0xc1));
    let result = json!([{
        "check": "a:test", "cache_key": "k1", "outcome": "passed", "outcome_for_gate": "passed",
        "not_counted_reason": null, "from_cache": false, "never_cached": false,
        "failed_dependencies": [], "missing_input_file": null, "error_message": null,
        "duration_ms": 9, "attempt_count": 1, "cpu_ms": null, "peak_memory_bytes": null,
        "failed_tests": [], "failed_test_count": 0, "quarantined_tests_passed": [],
        "quarantined_tests_failed": [], "test_report_sha256": null,
    }]);
    vec![
        event(
            1,
            "SubmissionNumberingStarted",
            json!({ "first_submission_number": 7 }),
        ),
        event(2, "LeadAcquired", json!({ "lead_term": 1 })),
        event(
            3,
            "BranchMoved",
            json!({ "from_revision": null, "to_revision": at, "lead_term": 1 }),
        ),
        event(
            4,
            "WorkSubmitted",
            json!({ "submission_id": "s1", "source_branch": "x", "head_revision": tested }),
        ),
        event(
            5,
            "CombinationFormed",
            json!({
                "combination_id": "c1", "branch_revision": at, "combined_revision": tested,
                "submission_ids": ["s1"], "lead_term": 1,
            }),
        ),
        event(
            6,
            "RunPlanned",
            json!({ "run_id": "r1", "combination_id": "c1", "checks": ["a:test"], "lead_term": 1 }),
        ),
        event(
            7,
            "RunClaimed",
            json!({ "run_id": "r1", "pool": null, "pool_job_number": null }),
        ),
        event(
            8,
            "RunResultSigned",
            json!({ "run_id": "r1", "claim_event_id": id(7) }),
        ),
        event(
            9,
            "RunFinished",
            json!({
                "run_id": "r1", "claim_event_id": id(7), "check_results": result,
                "check_result_count": 1, "signature_event_ids": [id(8)],
            }),
        ),
        event(
            10,
            "LandingStarted",
            json!({
                "landing_id": "l1", "from_revision": at, "to_revision": tested, "lead_term": 1,
                "commits": [{
                    "submission_id": "s1", "landed_revision": tested, "combination_id": "c1",
                }],
            }),
        ),
        event(
            11,
            "LandingCompleted",
            json!({ "landing_id": "l1", "lead_term": 1 }),
        ),
    ]
}

/// The tables hold what the events say, each event counts once, and what does
/// not count is kept with no change of the branch.
#[test]
fn work_lands_event_by_event() {
    crate::run(|kit| async move {
        let files = || HostFiles::new(kit.state().join("files"));
        let tables = sluice_store::decided::decided(sluice_store::tables::schema(), files());
        let store = kit.store(named::named(tables, files()), SPOKEN).await;
        let main = BranchKey::with_remote("o/r", "main");
        commit(&store, life()).await;

        let landed = read::finished(&Of(&store), &main).unwrap();
        let landed: Vec<Value> = landed
            .values()
            .map(|body| serde_json::from_slice(body).unwrap())
            .collect();
        assert_eq!(landed.len(), 1);
        assert_eq!(landed[0]["id"], 7, "the numbers go on from the first");
        assert_eq!(landed[0]["state"], json!(State::Landed));
        assert_eq!(line(&store).doc.base.unwrap().0, revision(0xc1));
        assert_eq!(named::id_of(&Of(&store), &main, 7), Ok(Some("s1".into())));

        let ask = ResultAsk::default().key("a:test", "k1");
        let found = read::results(&Of(&store), "o/r", &ask).unwrap();
        assert_eq!(found.len(), 1);
        let proven = read::signed(&Of(&store), &found).unwrap();
        assert_eq!(proven.len(), 1);
        assert_eq!(proven[0].signer, "studio");
        let printed = read::outputs(&Of(&store), &main, "studio").unwrap();
        assert_eq!(printed[0].run, "c1/0");

        // The same event again, a first number that comes late, and a
        // decision of a host that does not lead any more.
        let version = read::version(&Of(&store), &main).unwrap();
        let before = read::snapshot(&Of(&store), &main).unwrap().files;
        let again = life().swap_remove(3);
        let late = event(
            12,
            "SubmissionNumberingStarted",
            json!({ "first_submission_number": 1 }),
        );
        let stale = event(
            13,
            "BranchMoved",
            json!({ "to_revision": revision(0xd1), "lead_term": 9 }),
        );
        commit(&store, vec![again, late, stale]).await;
        assert_eq!(read::version(&Of(&store), &main), Ok(version));
        assert_eq!(read::snapshot(&Of(&store), &main).unwrap().files, before);
        assert_eq!(read::last_number(&Of(&store), &main), Ok(Some(7)));
        assert_eq!(read::passed_over(&Of(&store), &main).unwrap().len(), 2);
    });
}
