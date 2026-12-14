//! The quarantine of a flaky test, over the fakes: a branch whose policy has
//! a `[quarantine]` table reads the repository's list in its verdicts, so a
//! failure of quarantined tests alone fails no required check, every other
//! failure counts, and a list that cannot be read lets each failure count
//! and says why
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`,
//! `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).

use sluice_conformance::{policy, Harness, Rig};
use sluice_core::records::{Event, RecordedTests, State};
use sluice_seams::{Outcome, QuarantineRow, QuarantineState, TaskTests};

const REFUND: &str = "app::cli::a_refund_is_refused";
const TOTALS: &str = "app::cli::totals_add_up";

/// The bolt's gate, with a `[quarantine]` table holding `table`.
fn quarantined_policy(table: &str) -> String {
    policy(false, "fail", 4) + "\n[quarantine]\n" + table
}

/// A row of the list: `test` of `a:test` in `state`.
fn row(test: &str, state: QuarantineState) -> QuarantineRow {
    QuarantineRow {
        task: "a:test".into(),
        test: test.into(),
        state,
        branch: "bolt/x".into(),
        combination: "c0".into(),
        found_at: "2026-12-14T10:00:00Z".into(),
        quarantined_at: (state == QuarantineState::Quarantined)
            .then(|| "2026-12-14T10:00:00Z".to_string()),
        approvers: Vec::new(),
        passes: 0,
        released_at: None,
    }
}

/// A report of `a:test` whose failed tests are `failed`.
fn failing(failed: &[&str]) -> TaskTests {
    TaskTests::Read {
        failed: failed.iter().map(|t| t.to_string()).collect(),
        flaky: Vec::new(),
        passed: vec!["app::cli::it_starts".into()],
    }
}

/// A harness whose list holds `REFUND` quarantined, and whose next run of
/// `a:test` fails with `failed` its failed tests; a submission of work to
/// `a/`, settled.
fn failed_with(table: &str, failed: &[&str]) -> (Harness, u64) {
    let h = Harness::new(&quarantined_policy(table));
    h.f.quarantine
        .set(vec![row(REFUND, QuarantineState::Quarantined)]);
    h.w().flaky("a:test", &[Outcome::Fail]);
    h.w().tests_next("a:test", &[failing(failed)]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    (h, a)
}

/// The tests each `Quarantined` line of the log names, by task.
fn passed_over(h: &Harness) -> Vec<(String, Vec<String>)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Quarantined { task, tests, .. } => Some((task, tests)),
            _ => None,
        })
        .collect()
}

/// satisfies:
/// `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`:
/// a combination whose `a:test` fails with a quarantined test its only
/// failed test passes `a:test`, and the submission lands; its result keeps
/// the fail and the failed test, and the log names the test passed over.
#[test]
fn a_submission_whose_only_failure_is_quarantined_lands() {
    let (h, a) = failed_with("", &[REFUND]);
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a2"));
    let result = h
        .results()
        .into_iter()
        .find(|r| r.task == "a:test")
        .expect("a:test's result");
    assert_eq!(result.outcome, Outcome::Fail);
    assert_eq!(
        result.tests,
        Some(RecordedTests::Read {
            failed: vec![REFUND.into()],
            flaky: Vec::new(),
        })
    );
    assert_eq!(
        passed_over(&h),
        [("a:test".to_string(), vec![REFUND.to_string()])]
    );
}

/// satisfies:
/// `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`:
/// a quarantined test and another failing together fail `a:test`, as with no
/// quarantine: the submission is blamed, and nothing is passed over.
#[test]
fn a_quarantined_and_another_failure_blame_the_submission() {
    let (h, a) = failed_with("", &[REFUND, TOTALS]);
    h.settle();
    assert_eq!(h.sub(a).state, State::Failed);
    assert!(passed_over(&h).is_empty());
}

/// satisfies:
/// `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`:
/// where the store that keeps the list cannot be read, a failure of a
/// quarantined test alone counts, the submission is blamed, and the log
/// says the list could not be read and why.
#[test]
fn a_list_not_read_blames_as_any_failure_and_logs_why() {
    let (h, a) = failed_with("", &[REFUND]);
    h.f.quarantine
        .unread(Some("sluice_local could not be read: it is not open"));
    h.settle();
    assert_eq!(h.sub(a).state, State::Failed);
    assert!(passed_over(&h).is_empty());
    let why: Vec<String> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::QuarantineUnread { why, .. } => Some(why),
            _ => None,
        })
        .collect();
    assert_eq!(why, ["sluice_local could not be read: it is not open"]);
}
