//! A combination's one commit to the repository's list of quarantined
//! tests, built after its verdict on a branch whose policy has a
//! `[quarantine]` table
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`):
//!
//! 1. a test found flaky for each flaky test of each counted ran result
//!    that the list holds neither found flaky nor quarantined;
//! 2. a quarantined test's result for each quarantined test of each ran
//!    task, `absent` where its report does not hold it, toward its release
//!    on the default branch alone;
//! 3. a quarantine of each test the list holds found flaky, on no approval
//!    under the list's auto gate, and under its manual gate only on the
//!    approvals of its entry that the gate counts, each kept whole;
//! 4. a release of each quarantined test whose passes, with this commit's
//!    results counted, reach the gate's `passes_to_release`.
//!
//! The list's gate is the `[quarantine]` table of the default branch; where
//! that has none, a test found flaky waits, and nothing is quarantined or
//! released. The branch's records decide the round, never the list: a
//! commit that fails is said, and the round goes on.

use std::collections::BTreeMap;

use anyhow::Result;
use sha2::{Digest, Sha256};
use sluice_seams::{
    Approval, QuarantineEvent, QuarantineRow, QuarantineState, TaskResult, TaskTests, TestResult,
};

use crate::policy::{Promotion, QuarantineGate};

/// What a combination's commit to the list is built from.
pub struct Commit<'a> {
    /// The repository, as sluice names it, whose list it is.
    pub repository: &'a str,
    /// The branch whose combination ran, and the combination.
    pub branch: &'a str,
    pub combination: &'a str,
    /// Whether the branch is the repository's default branch, whose runs
    /// count toward a quarantined test's release.
    pub default: bool,
    /// Whether the branch's own policy has a `[quarantine]` table; one with
    /// none puts nothing on the list.
    pub reads_list: bool,
    /// The list's gate, the default branch's `[quarantine]` table; `None`
    /// where it has none.
    pub gate: Option<&'a QuarantineGate>,
    /// The list's rows as read before the verdict.
    pub rows: &'a [QuarantineRow],
    /// The run's ran results that the gate counts, each with its report.
    pub ran: &'a [TaskResult],
    /// When the commit is made.
    pub now: &'a str,
}

/// The entry of `test` of `task` on `repository`'s list, the artifact a
/// quarantine's approval names: the lowercase hexadecimal SHA-256 of
/// `<repository>\n<task>\n<test>`.
pub fn entry(repository: &str, task: &str, test: &str) -> String {
    let digest = Sha256::digest(format!("{repository}\n{task}\n{test}").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// A test's result in a task's report: failed, flaky or passed as it gives
/// it, else absent, as for a report not read.
fn result_of(tests: Option<&TaskTests>, test: &str) -> TestResult {
    match tests {
        Some(TaskTests::Read {
            failed,
            flaky,
            passed,
        }) => {
            let holds = |list: &[String]| list.iter().any(|t| t == test);
            if holds(failed) {
                TestResult::Failed
            } else if holds(flaky) {
                TestResult::Flaky
            } else if holds(passed) {
                TestResult::Passed
            } else {
                TestResult::Absent
            }
        }
        Some(TaskTests::Unread { .. }) | None => TestResult::Absent,
    }
}

/// The events of the combination's one commit to the list, in order, with
/// `approvals` reading the approvals of an entry in the list's drive; none
/// on a branch whose policy has no `[quarantine]` table.
pub fn events(
    commit: &Commit<'_>,
    approvals: &dyn Fn(&str) -> Result<Vec<Approval>>,
) -> Vec<QuarantineEvent> {
    if !commit.reads_list {
        return Vec::new();
    }
    let state = |task: &str, test: &str| {
        commit
            .rows
            .iter()
            .find(|r| r.task == task && r.test == test)
            .map(|r| r.state)
    };
    let mut events = Vec::new();
    // The tests the list holds found flaky once this commit's are put on it.
    let mut flaky: Vec<(String, String)> = commit
        .rows
        .iter()
        .filter(|r| r.state == QuarantineState::Flaky)
        .map(|r| (r.task.clone(), r.test.clone()))
        .collect();
    for t in commit.ran {
        let Some(TaskTests::Read { flaky: found, .. }) = &t.tests else {
            continue;
        };
        for test in found {
            let held = matches!(
                state(&t.task, test),
                Some(QuarantineState::Flaky | QuarantineState::Quarantined)
            );
            let pair = (t.task.clone(), test.clone());
            if held || flaky.contains(&pair) {
                continue;
            }
            events.push(QuarantineEvent::Flaky {
                task: t.task.clone(),
                test: test.clone(),
                branch: commit.branch.into(),
                combination: commit.combination.into(),
                found_at: commit.now.into(),
            });
            flaky.push(pair);
        }
    }
    // Each quarantined test's result in this run, and its passes toward
    // release once this commit's are counted.
    let mut passes: BTreeMap<(String, String), u64> = BTreeMap::new();
    for row in commit
        .rows
        .iter()
        .filter(|r| r.state == QuarantineState::Quarantined)
    {
        let mut count = row.passes;
        for t in commit.ran.iter().filter(|t| t.task == row.task) {
            let result = result_of(t.tests.as_ref(), &row.test);
            events.push(QuarantineEvent::Ran {
                task: row.task.clone(),
                test: row.test.clone(),
                branch: commit.branch.into(),
                combination: commit.combination.into(),
                result,
                toward_release: commit.default,
                ran_at: commit.now.into(),
            });
            if commit.default {
                count = match result {
                    TestResult::Passed => count + 1,
                    TestResult::Failed | TestResult::Flaky => 0,
                    TestResult::Absent => count,
                };
            }
        }
        passes.insert((row.task.clone(), row.test.clone()), count);
    }
    // Where the default branch has no table, the list has no gate: each
    // test found flaky waits, and none is released.
    let Some(gate) = commit.gate else {
        return events;
    };
    for (task, test) in &flaky {
        let by = match gate.policy {
            Promotion::Auto => Some(Vec::new()),
            Promotion::Manual => {
                // A read that fails leaves the entry waiting.
                let read = approvals(&entry(commit.repository, task, test)).unwrap_or_default();
                let counted: Vec<Approval> = read
                    .into_iter()
                    .filter(|a| gate.approvers.is_empty() || gate.approvers.contains(&a.approver))
                    .collect();
                (!counted.is_empty()).then_some(counted)
            }
        };
        if let Some(approvals) = by {
            events.push(QuarantineEvent::Quarantined {
                task: task.clone(),
                test: test.clone(),
                approvals,
                quarantined_at: commit.now.into(),
            });
        }
    }
    for ((task, test), count) in passes {
        if count >= gate.passes_to_release {
            events.push(QuarantineEvent::Released {
                task,
                test,
                passes: count,
                released_at: commit.now.into(),
            });
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use sluice_seams::{Outcome, Source};

    use super::*;

    const REFUND: &str = "app::cli::a_refund_is_refused";
    const NOW: &str = "2026-12-14T10:00:00Z";

    fn auto() -> QuarantineGate {
        QuarantineGate {
            policy: Promotion::Auto,
            approvers: Vec::new(),
            passes_to_release: 3,
        }
    }

    fn manual(approvers: &[&str]) -> QuarantineGate {
        QuarantineGate {
            policy: Promotion::Manual,
            approvers: approvers.iter().map(|a| a.to_string()).collect(),
            passes_to_release: 3,
        }
    }

    /// A ran result of `app:test` whose report gives these tests.
    fn ran(failed: &[&str], flaky: &[&str], passed: &[&str]) -> TaskResult {
        let names = |n: &[&str]| n.iter().map(|t| t.to_string()).collect();
        TaskResult {
            task: "app:test".into(),
            hash: "h".into(),
            outcome: if failed.is_empty() {
                Outcome::Pass
            } else {
                Outcome::Fail
            },
            source: Source::Ran { host: "h".into() },
            took_ms: None,
            attempts: None,
            tests: Some(TaskTests::Read {
                failed: names(failed),
                flaky: names(flaky),
                passed: names(passed),
            }),
            figures: Default::default(),
        }
    }

    fn row(state: QuarantineState, passes: u64) -> QuarantineRow {
        QuarantineRow {
            task: "app:test".into(),
            test: REFUND.into(),
            state,
            branch: "bolt/x".into(),
            combination: "c0".into(),
            found_at: NOW.into(),
            quarantined_at: None,
            approvers: Vec::new(),
            passes,
            released_at: None,
        }
    }

    /// The commit of a run of `branch` on `acme/shop`, the default branch
    /// `main`, whose list's gate is `gate` and rows `rows`.
    fn commit<'a>(
        branch: &'a str,
        gate: Option<&'a QuarantineGate>,
        rows: &'a [QuarantineRow],
        ran: &'a [TaskResult],
    ) -> Commit<'a> {
        Commit {
            repository: "acme/shop",
            branch,
            combination: "c1",
            default: branch == "main",
            reads_list: true,
            gate,
            rows,
            ran,
            now: NOW,
        }
    }

    fn none(_: &str) -> Result<Vec<Approval>> {
        Ok(Vec::new())
    }

    /// An approval by `approver` of the entry of `app:test` `REFUND`.
    fn approval(approver: &str) -> Approval {
        Approval {
            artifact: entry("acme/shop", "app:test", REFUND),
            approver: approver.into(),
            at: NOW.into(),
            signature: format!("signed by {approver}"),
        }
    }

    fn flaky_found(branch: &str) -> QuarantineEvent {
        QuarantineEvent::Flaky {
            task: "app:test".into(),
            test: REFUND.into(),
            branch: branch.into(),
            combination: "c1".into(),
            found_at: NOW.into(),
        }
    }

    fn quarantined_by(approvers: &[&str]) -> QuarantineEvent {
        QuarantineEvent::Quarantined {
            task: "app:test".into(),
            test: REFUND.into(),
            approvals: approvers.iter().map(|a| approval(a)).collect(),
            quarantined_at: NOW.into(),
        }
    }

    /// A flaky test of a run of a bolt whose policy has a table is put on
    /// the list, naming the bolt and the combination; one the list holds is
    /// not put again.
    #[test]
    fn a_flaky_test_found_on_a_bolt_is_put_on_the_list() {
        let run = [ran(&[], &[REFUND], &["it_starts"])];
        let gate = manual(&[]);
        let events = events(&commit("bolt/x", Some(&gate), &[], &run), &none);
        assert_eq!(events, [flaky_found("bolt/x")]);
        for state in [QuarantineState::Flaky, QuarantineState::Quarantined] {
            let rows = [row(state, 0)];
            let again = super::events(&commit("bolt/x", Some(&gate), &rows, &run), &none);
            assert!(
                !again
                    .iter()
                    .any(|e| matches!(e, QuarantineEvent::Flaky { .. })),
                "{again:?}"
            );
        }
    }

    /// A branch whose policy has no table puts nothing on the list,
    /// whatever its run's report gives.
    #[test]
    fn a_branch_with_no_quarantine_table_puts_nothing_on_the_list() {
        let run = [ran(&[REFUND], &[REFUND], &[])];
        let gate = auto();
        let rows = [row(QuarantineState::Quarantined, 0)];
        let off = Commit {
            reads_list: false,
            ..commit("main", Some(&gate), &rows, &run)
        };
        assert!(events(&off, &none).is_empty());
    }

    /// Under auto, a test found flaky is quarantined in the round that
    /// found it, by no approver; where the default branch has no table, it
    /// waits.
    #[test]
    fn under_auto_a_flaky_test_is_quarantined_in_the_round_that_found_it() {
        let run = [ran(&[], &[REFUND], &[])];
        let gate = auto();
        let events = events(&commit("bolt/x", Some(&gate), &[], &run), &none);
        assert_eq!(events, [flaky_found("bolt/x"), quarantined_by(&[])]);
        let no_gate = super::events(&commit("bolt/x", None, &[], &run), &none);
        assert_eq!(no_gate, [flaky_found("bolt/x")]);
    }

    /// Under manual, an approval of the test's entry by one of the table's
    /// approvers quarantines it, keeping that approval whole; with no
    /// approvers named, any member's approval counts.
    #[test]
    fn under_manual_an_approval_by_an_approver_quarantines_it() {
        let rows = [row(QuarantineState::Flaky, 0)];
        let gate = manual(&["member-7f3a"]);
        let asked = std::cell::RefCell::new(Vec::new());
        let approvals = |e: &str| {
            asked.borrow_mut().push(e.to_string());
            Ok(vec![approval("member-91c2"), approval("member-7f3a")])
        };
        let events = events(&commit("bolt/x", Some(&gate), &rows, &[]), &approvals);
        assert_eq!(events, [quarantined_by(&["member-7f3a"])]);
        assert_eq!(*asked.borrow(), [entry("acme/shop", "app:test", REFUND)]);
        let any = manual(&[]);
        let events = super::events(&commit("bolt/x", Some(&any), &rows, &[]), &approvals);
        assert_eq!(events, [quarantined_by(&["member-91c2", "member-7f3a"])]);
    }

    /// Under manual, an approval by a member the table does not name leaves
    /// the test found flaky, waiting.
    #[test]
    fn under_manual_an_approval_by_another_member_leaves_it_waiting() {
        let rows = [row(QuarantineState::Flaky, 0)];
        let gate = manual(&["member-7f3a"]);
        let approvals = |_: &str| Ok(vec![approval("member-91c2")]);
        assert!(events(&commit("bolt/x", Some(&gate), &rows, &[]), &approvals).is_empty());
        assert!(events(&commit("bolt/x", Some(&gate), &rows, &[]), &none).is_empty());
    }

    /// Approvals that cannot be read leave each manual entry waiting, and
    /// the rest of the commit is made.
    #[test]
    fn approvals_not_read_leave_each_manual_entry_waiting() {
        let run = [ran(&[], &["app::cli::totals_add_up"], &[])];
        let rows = [row(QuarantineState::Flaky, 0)];
        let gate = manual(&[]);
        let unread =
            |_: &str| -> Result<Vec<Approval>> { anyhow::bail!("this host reads no approvals") };
        let events = events(&commit("bolt/x", Some(&gate), &rows, &run), &unread);
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(
            matches!(&events[0], QuarantineEvent::Flaky { test, .. } if test == "app::cli::totals_add_up")
        );
    }

    /// Each run of a quarantined test's task records its result: passed,
    /// failed or flaky as its report gives it, absent where it does not hold
    /// it, toward its release on the default branch alone.
    #[test]
    fn a_quarantined_tests_result_is_recorded_in_each_run() {
        let rows = [row(QuarantineState::Quarantined, 0)];
        let gate = auto();
        let result = |branch: &str, run: TaskResult| -> Vec<(TestResult, bool)> {
            let run = [run];
            events(&commit(branch, Some(&gate), &rows, &run), &none)
                .into_iter()
                .filter_map(|e| match e {
                    QuarantineEvent::Ran {
                        result,
                        toward_release,
                        ..
                    } => Some((result, toward_release)),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            result("main", ran(&[], &[], &[REFUND])),
            [(TestResult::Passed, true)]
        );
        assert_eq!(
            result("main", ran(&[REFUND], &[], &[])),
            [(TestResult::Failed, true)]
        );
        assert_eq!(
            result("bolt/x", ran(&[], &[REFUND], &[])),
            [(TestResult::Flaky, false)]
        );
        assert_eq!(
            result("main", ran(&[], &[], &["other"])),
            [(TestResult::Absent, true)]
        );
        let mut unread = ran(&[], &[], &[]);
        unread.tests = None;
        assert_eq!(result("main", unread), [(TestResult::Absent, true)]);
        // A run of another task records nothing of it.
        let mut other = ran(&[], &[], &[REFUND]);
        other.task = "api:test".into();
        assert!(result("main", other).is_empty());
    }

    /// A quarantined test that passes its third run of the default branch in
    /// a row with `passes_to_release = 3` is released at it; a pass on a bolt
    /// releases nothing.
    #[test]
    fn released_after_its_passes_on_the_default_branch() {
        let gate = auto();
        let run = [ran(&[], &[], &[REFUND])];
        let two = [row(QuarantineState::Quarantined, 2)];
        let events = events(&commit("main", Some(&gate), &two, &run), &none);
        assert_eq!(
            events.last(),
            Some(&QuarantineEvent::Released {
                task: "app:test".into(),
                test: REFUND.into(),
                passes: 3,
                released_at: NOW.into(),
            })
        );
        let on_bolt = super::events(&commit("bolt/x", Some(&gate), &two, &run), &none);
        assert!(!on_bolt
            .iter()
            .any(|e| matches!(e, QuarantineEvent::Released { .. })));
        let one = [row(QuarantineState::Quarantined, 1)];
        let short = super::events(&commit("main", Some(&gate), &one, &run), &none);
        assert!(!short
            .iter()
            .any(|e| matches!(e, QuarantineEvent::Released { .. })));
    }

    /// A failure on the default branch starts the count again: two passes,
    /// a failure, then two passes leave the test quarantined.
    #[test]
    fn a_failure_starts_the_count_again() {
        let gate = auto();
        let mut rows = vec![row(QuarantineState::Quarantined, 0)];
        let runs = [
            ran(&[], &[], &[REFUND]),
            ran(&[], &[], &[REFUND]),
            ran(&[REFUND], &[], &[]),
            ran(&[], &[], &[REFUND]),
            ran(&[], &[], &[REFUND]),
        ];
        for run in runs {
            let run = [run];
            let commit_events = events(&commit("main", Some(&gate), &rows, &run), &none);
            assert!(
                !commit_events
                    .iter()
                    .any(|e| matches!(e, QuarantineEvent::Released { .. })),
                "{commit_events:?}"
            );
            for e in &commit_events {
                if let QuarantineEvent::Ran { result, .. } = e {
                    rows[0].passes = match result {
                        TestResult::Passed => rows[0].passes + 1,
                        TestResult::Absent => rows[0].passes,
                        _ => 0,
                    };
                }
            }
        }
        assert_eq!(rows[0].passes, 2);
    }

    /// A released test found flaky again is put back on the list.
    #[test]
    fn a_released_test_found_flaky_again_is_put_back() {
        let rows = [row(QuarantineState::Released, 3)];
        let run = [ran(&[], &[REFUND], &[])];
        let gate = manual(&[]);
        let events = events(&commit("main", Some(&gate), &rows, &run), &none);
        assert_eq!(events, [flaky_found("main")]);
    }

    /// An entry is the lowercase hex SHA-256 of the repository, the task and
    /// the test, each on its line.
    #[test]
    fn an_entry_is_the_hash_of_its_repository_task_and_test() {
        let e = entry("acme/shop", "app:test", REFUND);
        // `printf 'acme/shop\napp:test\napp::cli::a_refund_is_refused' | shasum -a 256`
        assert_eq!(
            e,
            "0d42e3a1c66bf4c3fddd4dda2e5efbc470cc700b0346da0f7235fa80489bab1a"
        );
        assert_ne!(e, entry("acme/shop", "api:test", REFUND));
        assert_ne!(e, entry("acme/other", "app:test", REFUND));
    }
}
