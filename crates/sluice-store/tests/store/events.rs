//! The events of a branch, as the tests write them: each is the published
//! example of its name, with the fields that a test gives in place of the
//! example's own.

use serde_json::{json, Value};
use sluice_events::Event;
use sluice_store::branch::BranchKey;

pub const REPOSITORY: &str = "o/r";
pub const AT: &str = "2026-12-25T09:26:00Z";

/// The computer that writes them.
pub const HOST: &str = "studio";

/// The id of a test's `n`th event.
pub fn id(n: u32) -> String {
    format!("0190b1c2-{n:04x}-7c3e-9e21-4f0d6b7c8a91")
}

pub fn revision(n: u32) -> String {
    format!("{n:040x}")
}

pub fn main_branch() -> BranchKey {
    BranchKey::with_remote(REPOSITORY, "main")
}

/// The published example of the event `name`, the `n`th of a test and of
/// `main`, with the fields of `with` in place of its own.
pub fn event(n: u32, name: &str, with: Value) -> Event {
    let path = format!(
        "{}/../sluice-events/schemas/v8/{name}.schema.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let schema: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut event = schema["examples"][0].clone();
    let fields = event.as_object_mut().unwrap();
    let every = json!({
        "event_id": id(n), "repository": REPOSITORY, "branch": "main",
        "branch_has_remote": true, "host": HOST, "at": AT, "cause": null,
    });
    for more in [every, with] {
        fields.extend(more.as_object().unwrap().clone());
    }
    Event::read(&format!("v8.{name}"), event).unwrap()
}

/// `event` with the fields of `with` in place of its own.
pub fn but(event: Event, with: Value) -> Event {
    let input = event.input().unwrap();
    let mut args = input.args().clone();
    let fields = args.as_object_mut().unwrap();
    fields.extend(with.as_object().unwrap().clone());
    Event::read(input.name(), args).unwrap()
}

/// `event`, of `branch` in the place of `main`.
pub fn on(branch: &BranchKey, event: Event) -> Event {
    let of = json!({
        "repository": branch.repository, "branch": branch.branch,
        "branch_has_remote": branch.owner.is_none(),
    });
    but(event, of)
}

/// Whoever writes it leads the branch in the term `term`.
pub fn lead(n: u32, term: i64) -> Event {
    event(n, "LeadAcquired", json!({ "lead_term": term }))
}

/// The submission `submission` of the work on the branch `work`, with no
/// launch, no group and no drive.
pub fn submitted(n: u32, submission: &str, work: &str) -> Event {
    let with = json!({
        "submission_id": submission, "source_branch": work, "head_revision": revision(7),
        "launch_id": null, "lease_number": null, "launch_event_number": null, "drive_id": null,
    });
    event(n, "WorkSubmitted", with)
}

/// The lead of the term 1 takes `submission` out of the queue.
pub fn withdrawn(n: u32, submission: &str) -> Event {
    let with = json!({
        "submission_id": submission, "reason": "no_longer_needed", "lead_term": 1,
    });
    event(n, "SubmissionWithdrawn", with)
}

/// The combination `combination` of `submissions`, the branch at
/// `revision(1)` and their merge at `revision(2)`.
pub fn formed(n: u32, combination: &str, submissions: &[&str]) -> Event {
    let with = json!({
        "combination_id": combination, "branch_revision": revision(1),
        "combined_revision": revision(2), "submission_ids": submissions, "lead_term": 1,
    });
    event(n, "CombinationFormed", with)
}

/// The run `run`, one of the `count` of `combination`.
pub fn planned(n: u32, run: &str, combination: &str, count: usize, checks: &[&str]) -> Event {
    let with = json!({
        "run_id": run, "combination_id": combination, "planned_run_count": count,
        "checks": checks, "platform": null, "lead_term": 1,
    });
    event(n, "RunPlanned", with)
}

pub fn claimed(n: u32, run: &str) -> Event {
    event(n, "RunClaimed", json!({ "run_id": run }))
}

/// The pass of `check` under `key`, as the end of its run says it.
pub fn passed(check: &str, key: &str) -> Value {
    json!({
        "check": check, "cache_key": key, "outcome": "passed", "outcome_for_gate": "passed",
        "not_counted_reason": null, "from_cache": false, "never_cached": false,
        "failed_dependencies": [], "missing_input_file": null, "error_message": null,
        "duration_ms": 100, "attempt_count": 1, "cpu_ms": null, "peak_memory_bytes": null,
        "failed_tests": [], "failed_test_count": 0, "quarantined_tests_passed": [],
        "quarantined_tests_failed": [], "test_report_sha256": null,
    })
}

/// The end of `run` under its claim, the event `claim`, with `results`, all
/// that it has. No file holds what it printed.
pub fn finished(n: u32, run: &str, claim: u32, results: &[Value]) -> Event {
    let with = json!({
        "run_id": run, "claim_event_id": id(claim), "platform": null, "output_sha256": null,
        "file_host": null, "signature_event_ids": [], "check_results": results,
        "check_result_count": results.len(),
    });
    event(n, "RunFinished", with)
}

/// The results of `run` under the claim `claim`, signed by `signer`.
pub fn signed(n: u32, run: &str, claim: u32, signer: &str) -> Event {
    let with = json!({ "run_id": run, "claim_event_id": id(claim), "signer": signer });
    event(n, "RunResultSigned", with)
}

/// The events 1 to 5: the lead, the submission `s1` of the work `a`, and its
/// combination `c` with a run of `cli:test`, `c/0`, and one of `ui:test`,
/// `c/1`.
pub fn two_runs() -> Vec<Event> {
    vec![
        lead(1, 1),
        submitted(2, "s1", "a"),
        formed(3, "c", &["s1"]),
        planned(4, "c/0", "c", 2, &["cli:test"]),
        planned(5, "c/1", "c", 2, &["ui:test"]),
    ]
}
