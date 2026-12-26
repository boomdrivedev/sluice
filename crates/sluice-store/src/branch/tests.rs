//! What one event of a branch costs, and what the tables then give, on the
//! tables that livestore builds from a log.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use livestore_sqlite::db::query_rows_with;
use livestore_sqlite::eventlog::events_after;
use livestore_sqlite::{state, LeaderDb};
use serde_json::{json, Value};
use sluice_core::records::{State, BRANCH_FILE};

use super::*;
use crate::files::HostFiles;
use crate::read;

/// An event as the log holds it: its name and its fields.
type Said = (String, Value);

/// The published example of each event that these logs hold.
static EXAMPLES: LazyLock<BTreeMap<&str, Value>> = LazyLock::new(|| {
    let names = [
        "BranchArchived",
        "BranchMoved",
        "CombinationFormed",
        "LandingCompleted",
        "LandingStarted",
        "LeadAcquired",
        "RunClaimed",
        "RunFinished",
        "RunPlanned",
        "WorkSubmitted",
    ];
    let example = |name| {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../sluice-events/schemas/v8");
        let schema = std::fs::read(format!("{folder}/{name}.schema.json")).unwrap();
        let schema: Value = serde_json::from_slice(&schema).unwrap();
        (name, schema["examples"][0].clone())
    };
    names.into_iter().map(example).collect()
});

/// The event `name` of `o/r`'s main, the `n`th of a log: its published
/// example, with the fields of `with` in place of its own.
fn event(n: usize, name: &str, with: Value) -> Said {
    let mut event = EXAMPLES[name].clone();
    let every = json!({
        "event_id": id(n), "repository": "o/r", "branch": "main", "branch_has_remote": true,
        "host": "studio", "at": "2026-12-26T09:26:00Z", "cause": null,
    });
    let fields = event.as_object_mut().unwrap();
    for more in [every, with] {
        fields.extend(more.as_object().unwrap().clone());
    }
    (format!("v8.{name}"), event)
}

fn id(n: usize) -> String {
    format!("0190b1c2-{:04x}-7c3e-9e21-{n:012x}", n % 0x10000)
}

fn revision(n: usize) -> String {
    format!("{n:040x}")
}

/// The events of the first host's lead, which finds main at revision 0.
fn led() -> Vec<Said> {
    vec![
        event(1, "LeadAcquired", json!({ "lead_term": 1 })),
        event(
            2,
            "BranchMoved",
            json!({ "from_revision": null, "to_revision": revision(0), "lead_term": 1 }),
        ),
    ]
}

/// The work `i`, of a launch of its own, that lands after `after`.
fn submitted(i: usize, after: &[&str]) -> Said {
    event(
        10 * i,
        "WorkSubmitted",
        json!({
            "submission_id": format!("s{i}"), "source_branch": format!("unit/{i}"),
            "head_revision": revision(i), "launch_id": format!("lch-{i:032x}"),
            "lease_number": 1, "launch_event_number": i, "land_after_submission_ids": after,
        }),
    )
}

/// The work `i` came, passed and landed on what `i - 1` landed, and its
/// submitter was told.
fn landing(i: usize) -> Vec<Said> {
    let (from, to) = (revision(i - 1), revision(i));
    let (work, combination, run) = (format!("s{i}"), format!("c{i}"), format!("c{i}/0"));
    let result = json!([{
        "check": "a:test", "cache_key": format!("k{i}"), "outcome": "passed",
        "outcome_for_gate": "passed", "not_counted_reason": null, "from_cache": false,
        "never_cached": false, "failed_dependencies": [], "missing_input_file": null,
        "error_message": null, "duration_ms": 9, "attempt_count": 1, "cpu_ms": null,
        "peak_memory_bytes": null, "failed_tests": [], "failed_test_count": 0,
        "quarantined_tests_passed": [], "quarantined_tests_failed": [],
        "test_report_sha256": null,
    }]);
    let handed = json!({
        "format": "weir-handover/1", "key": format!("o/r:main:{i}:landed"),
        "reader": format!("o/r:unit/{i}"), "by": "notice", "at": "2026-12-26T09:26:00Z",
    });
    vec![
        submitted(i, &[]),
        event(
            10 * i + 1,
            "CombinationFormed",
            json!({
                "combination_id": combination, "branch_revision": from, "combined_revision": to,
                "submission_ids": [work], "lead_term": 1,
            }),
        ),
        event(
            10 * i + 2,
            "RunPlanned",
            json!({
                "run_id": run, "combination_id": combination, "checks": ["a:test"],
                "lead_term": 1,
            }),
        ),
        event(10 * i + 3, "RunClaimed", json!({ "run_id": run })),
        event(
            10 * i + 4,
            "RunFinished",
            json!({
                "run_id": run, "claim_event_id": id(10 * i + 3), "check_results": result,
                "check_result_count": 1, "signature_event_ids": [],
            }),
        ),
        event(
            10 * i + 5,
            "LandingStarted",
            json!({
                "landing_id": format!("l{i}"), "from_revision": from, "to_revision": to,
                "lead_term": 1,
                "commits": [{
                    "submission_id": work, "landed_revision": to, "combination_id": combination,
                }],
            }),
        ),
        event(
            10 * i + 6,
            "LandingCompleted",
            json!({ "landing_id": format!("l{i}"), "lead_term": 1 }),
        ),
        ("v4.Handover".into(), handed),
    ]
}

/// A store's log and its tables, in memory.
struct Log {
    db: LeaderDb,
    /// How many events the log has.
    count: usize,
}

impl Rows for LeaderDb {
    fn rows(&self, sql: &str, binds: &[SqlValue]) -> Result<Vec<Row>, String> {
        query_rows_with(self.state_conn(), sql, binds).map_err(|e| e.to_string())
    }
}

impl Log {
    /// The log of `events`, whose tables hold none of them yet.
    fn of(events: Vec<Said>) -> Log {
        let files = HostFiles::new("/nonexistent");
        let schema = branches(crate::tables::schema(), files).build();
        let db = LeaderDb::open_in_memory(schema).unwrap();
        let mut log = Log { db, count: 0 };
        for event in events {
            log.append(event);
        }
        log
    }

    /// The log of `events` with its tables.
    fn built(events: Vec<Said>) -> Log {
        let log = Log::of(events);
        log.db.rebuild_state().unwrap();
        log
    }

    fn append(&mut self, event: Said) {
        let (name, args) = event;
        let before = self.count.to_string();
        self.count += 1;
        let sql = r#"insert into eventlog
            (seqNumGlobal, seqNumClient, seqNumRebaseGeneration, parentSeqNumGlobal,
             parentSeqNumClient, parentSeqNumRebaseGeneration, name, argsJson, clientId,
             sessionId, schemaHash, syncMetadataJson)
            values (?, 0, 0, ?, 0, 0, ?, ?, 'studio-1', 'one', 0, '{"_tag":"None"}')"#;
        let binds = [self.count.to_string(), before, name, args.to_string()];
        self.db.eventlog_conn().execute(sql, binds).unwrap();
    }

    /// Takes `event` into the tables; the bytes that its materializer read
    /// and wrote, and how long it took to write them.
    fn take(&mut self, event: Said) -> (usize, Duration) {
        self.append(event);
        let (tables, schema) = (self.db.state_conn(), self.db.schema());
        let head = self.db.state_head().unwrap();
        let event = events_after(self.db.eventlog_conn(), head)
            .unwrap()
            .remove(0);
        let bytes = Cell::new(0);
        let query = |sql: &str, binds: &[SqlValue]| {
            let rows = query_rows_with(tables, sql, binds)
                .map_err(|e| MaterializeError::Other(e.to_string()))?;
            let rows: Vec<Value> = rows.into_iter().map(Value::Object).collect();
            let read: usize = rows.iter().map(|row| row.to_string().len()).sum();
            bytes.set(bytes.get() + read);
            Ok(rows)
        };
        let context = MaterializeContext {
            event: &event,
            query: Some(&query),
        };
        let materializer = schema.resolve(&event, "a test").unwrap().unwrap();
        for statement in materializer(&event.args, &context).unwrap() {
            let sizes = statement.binds.iter().map(|bind| match bind {
                SqlValue::Text(text) => text.len(),
                _ => 8,
            });
            bytes.set(bytes.get() + sizes.sum::<usize>());
        }
        let began = Instant::now();
        state::materialize(tables, schema, &event).unwrap();
        (bytes.get(), began.elapsed())
    }

    fn line(&self) -> Line {
        Line::load("main", read::snapshot(&self.db, &main()).unwrap()).unwrap()
    }
}

fn main() -> BranchKey {
    BranchKey::with_remote("o/r", "main")
}

/// What a branch costs once `landings` landed: the bytes of its live
/// document, and those that one more landing's dearest event reads and
/// writes.
fn cost(landings: usize) -> (usize, usize) {
    let mut events = led();
    events.extend((1..=landings).flat_map(landing));
    let mut log = Log::of(events);
    let (count, began) = (log.count, Instant::now());
    log.db.rebuild_state().unwrap();
    let built = began.elapsed();
    let document = live_files(&log.db, &main()).unwrap()[BRANCH_FILE].len();
    let (mut dearest, mut slowest) = (0, Duration::ZERO);
    for event in landing(landings + 1) {
        let (bytes, took) = log.take(event);
        (dearest, slowest) = (dearest.max(bytes), slowest.max(took));
    }
    assert_eq!(log.line().doc.base.unwrap().0, revision(landings + 1));
    println!(
        "{landings} landings: a document of {document} bytes; the dearest event of one more \
         reads and writes {dearest} bytes, the slowest takes {slowest:?}; the tables of {count} events in {built:?}"
    );
    (document, dearest)
}

/// What one event costs does not grow with what landed before it. The ratio is
/// of bytes, which no other work of the computer moves; the times are printed.
/// `SLUICE_LANDINGS=500,5000` measures other sizes.
#[test]
fn an_event_costs_the_same_after_ten_times_the_landings() {
    let sizes = std::env::var("SLUICE_LANDINGS").unwrap_or("30,300".into());
    let sizes = sizes.split(',').map(|n| n.parse().unwrap());
    let costs: Vec<(usize, usize)> = sizes.map(cost).collect();
    let (first, last) = (costs[0], costs[costs.len() - 1]);
    assert!(last.0 * 10 <= first.0 * 11, "the document grows: {costs:?}");
    assert!(
        last.1 * 10 <= first.1 * 11,
        "an event's cost grows: {costs:?}"
    );
}

/// Work that is to land after work that landed is queued as it comes, and
/// waits for nothing.
#[test]
fn work_after_a_landed_one_is_queued_at_once() {
    let mut events = led();
    events.extend(landing(1));
    events.push(submitted(2, &["s1"]));
    let log = Log::built(events);
    let line = log.line();
    assert_eq!(line.subs[&2].after, [1]);
    assert_eq!(line.subs[&2].state, State::Queued);
}

/// An outcome is owed until it was handed over, whatever case its key spells
/// the repository in, and is never owed again.
#[test]
fn an_outcome_that_was_handed_over_is_owed_no_more() {
    let owed = |log: &Log| -> Vec<String> {
        let all = log.line().doc.outbox.into_iter();
        all.map(|item| item.id).collect()
    };
    let mut events = led();
    let (mut one, mut two) = (landing(1), landing(2));
    let handed = [one.pop().unwrap(), two.pop().unwrap()];
    events.extend(one.into_iter().chain(two));
    let mut log = Log::built(events);
    assert_eq!(owed(&log), ["1:landed", "2:landed"]);

    let [(name, mut of_one), of_two] = handed;
    of_one["key"] = json!("O/R:main:1:landed");
    log.take((name, of_one));
    assert_eq!(owed(&log), ["2:landed"]);
    log.take(of_two);
    assert_eq!(owed(&log), [""; 0]);
}

/// The highest lease of a launch and the newest launch of a source branch
/// hold once their work landed, and also for a new branch of the same name.
#[test]
fn a_lease_and_a_launch_hold_after_their_work_left() {
    let late = |log: &Log, id: u64| log.line().doc.named.waiting[&id].late;
    let mut events = led();
    let mut newest = landing(1);
    newest[0].1["lease_number"] = json!(2);
    newest[0].1["launch_event_number"] = json!(7);
    events.extend(newest);
    let mut log = Log::built(events);
    let named = log.line().doc.named;
    assert_eq!(named.leases.values().next().unwrap().lease, 2);
    assert_eq!(named.launches["unit/1"][0].number, 7);

    // The same launch under a lower lease, from another branch.
    let (name, mut lower) = submitted(2, &[]);
    lower["launch_id"] = json!(format!("lch-{:032x}", 1));
    log.take((name, lower));
    assert!(late(&log, 2));

    let gone = event(
        91,
        "BranchArchived",
        json!({ "archive_ref": "refs/archive/main", "lead_term": 1 }),
    );
    log.take(gone);
    // An older launch of the same branch.
    let (name, mut older) = submitted(3, &[]);
    older["source_branch"] = json!("unit/1");
    log.take((name, older));
    assert!(late(&log, 3));
}
