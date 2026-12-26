//! The repository's list of quarantined tests, on a branch whose policy has a
//! `[quarantine]` table
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`):
//!
//! 1. [`found`] puts on the list each flaky test of each counted ran result
//!    that the list holds neither found flaky nor quarantined. Only the host
//!    that leads the default branch decides on the list, so another one asks it
//!    for the test's quarantine.
//! 2. [`decided`] is what that lead decides from the list as it stands: a
//!    quarantine of each test found flaky, on no approval under the list's auto
//!    gate, and under its manual gate only on the approvals of its entry that
//!    the gate counts, each kept whole; and a release of each quarantined test
//!    whose passes in a row, as the ends of the default branch's runs give
//!    them, reach the gate's `passes_to_release`.
//!
//! The list's gate is the `[quarantine]` table of the default branch; where
//! that has none, a test found flaky waits, and nothing is quarantined or
//! released. The branch's records decide the round, never the list: a
//! commit that fails is said, and the round goes on.

use std::collections::BTreeSet;

use anyhow::Result;
use sha2::{Digest, Sha256};
use sluice_seams::{
    Approval, QuarantineEvent, QuarantineRow, QuarantineState, TaskResult, TaskTests,
};

use crate::policy::{Promotion, QuarantineGate};
use crate::told;

/// The end of a combination's run, for the list.
pub struct Commit<'a> {
    /// The branch whose combination ran, the combination's revision, and its
    /// id.
    pub branch: &'a str,
    pub revision: &'a str,
    pub combination: &'a str,
    /// Whether this host leads the default branch, whose lead alone decides
    /// on the list.
    pub leads: bool,
    /// Whether the branch's own policy has a `[quarantine]` table; one with
    /// none puts nothing on the list.
    pub reads_list: bool,
    /// The list's rows as read before the verdict.
    pub rows: &'a [QuarantineRow],
    /// The run's ran results that the gate counts, each with its report.
    pub ran: &'a [TaskResult],
    /// When the commit is made.
    pub now: &'a str,
    /// The event that the run's end follows, its claim.
    pub cause: Option<String>,
}

/// The entry of `test` of `task` on `repository`'s list, the artifact a
/// quarantine's approval names: the lowercase hexadecimal SHA-256 of
/// `<repository>\n<task>\n<test>`.
pub fn entry(repository: &str, task: &str, test: &str) -> String {
    let digest = Sha256::digest(format!("{repository}\n{task}\n{test}").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// The tests that the run found flaky and that are not on the list yet; none
/// on a branch whose policy has no `[quarantine]` table.
pub fn found(commit: &Commit<'_>) -> Vec<QuarantineEvent> {
    if !commit.reads_list {
        return Vec::new();
    }
    let on_list = commit.rows.iter();
    let on_list = on_list.filter(|r| r.state != QuarantineState::Released);
    let mut held: BTreeSet<(String, String)> = on_list
        .map(|r| (told::name(&r.task), told::name(&r.test)))
        .collect();
    let mut events = Vec::new();
    for t in commit.ran {
        let Some(TaskTests::Read { flaky, .. }) = &t.tests else {
            continue;
        };
        for test in flaky {
            let (task, test) = (told::name(&t.task), told::name(test));
            if !held.insert((task.clone(), test.clone())) {
                continue;
            }
            let branch = commit.branch.into();
            let revision = commit.revision.into();
            let combination = commit.combination.into();
            events.push(match commit.leads {
                true => QuarantineEvent::Flaky {
                    task,
                    test,
                    branch,
                    revision,
                    combination,
                    found_at: commit.now.into(),
                    cause: commit.cause.clone(),
                },
                false => QuarantineEvent::Requested {
                    task,
                    test,
                    branch,
                    revision,
                    combination,
                    requested_at: commit.now.into(),
                    cause: commit.cause.clone(),
                },
            });
        }
    }
    events
}

/// What the lead of the default branch decides at `now` on the list of
/// `repository`, whose rows stand as `rows` say, under its `gate`; `approvals`
/// reads the approvals of an entry in the list's drive.
pub fn decided(
    repository: &str,
    gate: &QuarantineGate,
    rows: &[QuarantineRow],
    approvals: &dyn Fn(&str) -> Result<Vec<Approval>>,
    now: &str,
) -> Vec<QuarantineEvent> {
    let decide = |row: &QuarantineRow| match row.state {
        QuarantineState::Flaky | QuarantineState::Quarantined
            if row.moved || row.state == QuarantineState::Flaky =>
        {
            let approvals = match gate.policy {
                Promotion::Auto => Vec::new(),
                Promotion::Manual => {
                    // A read that fails leaves the entry waiting.
                    let read = approvals(&entry(repository, &row.task, &row.test));
                    let mut counted = read.unwrap_or_default();
                    counted.retain(|a| {
                        gate.approvers.is_empty() || gate.approvers.contains(&a.approver)
                    });
                    if counted.is_empty() {
                        return None;
                    }
                    counted
                }
            };
            Some(QuarantineEvent::Quarantined {
                task: row.task.clone(),
                test: row.test.clone(),
                approvals,
                quarantined_at: now.into(),
                cause: row.cause.clone(),
            })
        }
        QuarantineState::Quarantined => {
            (row.passes >= gate.passes_to_release).then(|| QuarantineEvent::Released {
                task: row.task.clone(),
                test: row.test.clone(),
                passes: row.passes,
                released_at: now.into(),
                cause: row.cause.clone(),
            })
        }
        QuarantineState::Flaky | QuarantineState::Released => None,
    };
    rows.iter().filter_map(decide).collect()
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
            branch: Some("bolt/x".into()),
            combination: Some("c0".into()),
            found_at: NOW.into(),
            quarantined_at: None,
            approvers: Vec::new(),
            passes,
            released_at: None,
            moved: false,
            cause: None,
        }
    }

    /// The end of a run of `branch`, on a host that leads the default branch.
    fn commit<'a>(branch: &'a str, rows: &'a [QuarantineRow], ran: &'a [TaskResult]) -> Commit<'a> {
        Commit {
            branch,
            revision: "r1",
            combination: "c1",
            leads: true,
            reads_list: true,
            rows,
            ran,
            now: NOW,
            cause: Some("e1".into()),
        }
    }

    /// What the lead decides on `acme/shop`'s list.
    fn decide(
        gate: &QuarantineGate,
        rows: &[QuarantineRow],
        approvals: &dyn Fn(&str) -> Result<Vec<Approval>>,
    ) -> Vec<QuarantineEvent> {
        decided("acme/shop", gate, rows, approvals, NOW)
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
            revision: "r1".into(),
            combination: "c1".into(),
            found_at: NOW.into(),
            cause: Some("e1".into()),
        }
    }

    fn quarantined_by(approvers: &[&str]) -> QuarantineEvent {
        QuarantineEvent::Quarantined {
            task: "app:test".into(),
            test: REFUND.into(),
            approvals: approvers.iter().map(|a| approval(a)).collect(),
            quarantined_at: NOW.into(),
            cause: None,
        }
    }

    /// A flaky test of a run of a bolt whose policy has a table is put on
    /// the list, naming the bolt and the combination; one the list holds is
    /// not put again.
    #[test]
    fn a_flaky_test_found_on_a_bolt_is_put_on_the_list() {
        let run = [ran(&[], &[REFUND], &["it_starts"])];
        let events = found(&commit("bolt/x", &[], &run));
        assert_eq!(events, [flaky_found("bolt/x")]);
        for state in [QuarantineState::Flaky, QuarantineState::Quarantined] {
            let rows = [row(state, 0)];
            assert_eq!(found(&commit("bolt/x", &rows, &run)), []);
        }
    }

    /// A branch whose policy has no table puts nothing on the list,
    /// whatever its run's report gives.
    #[test]
    fn a_branch_with_no_quarantine_table_puts_nothing_on_the_list() {
        let run = [ran(&[REFUND], &[REFUND], &[])];
        let off = Commit {
            reads_list: false,
            ..commit("main", &[], &run)
        };
        assert_eq!(found(&off), []);
    }

    /// A test goes on the list by the name that the events keep, and one that
    /// the list holds by that name is not put again.
    #[test]
    fn a_test_with_a_path_in_its_name_goes_on_the_list_once() {
        let raw = "reads[/Users/ann/x.csv]";
        let run = [ran(&[], &[raw], &[]), ran(&[], &[raw], &[])];
        let events = found(&commit("bolt/x", &[], &run));
        let [QuarantineEvent::Flaky { test, .. }] = &events[..] else {
            panic!("{events:?}");
        };
        assert_eq!(*test, told::name(raw));
        assert!(!test.contains("ann"), "{test}");
        let rows = [QuarantineRow {
            test: test.clone(),
            ..row(QuarantineState::Quarantined, 0)
        }];
        assert_eq!(found(&commit("bolt/x", &rows, &run)), []);
    }

    /// Under auto, a test found flaky is quarantined, by no approver.
    #[test]
    fn under_auto_a_flaky_test_is_quarantined() {
        let rows = [row(QuarantineState::Flaky, 0)];
        assert_eq!(decide(&auto(), &rows, &none), [quarantined_by(&[])]);
    }

    /// Under manual, an approval of the test's entry by one of the table's
    /// approvers quarantines it, keeping that approval whole; with no
    /// approvers named, any member's approval counts.
    #[test]
    fn under_manual_an_approval_by_an_approver_quarantines_it() {
        let rows = [row(QuarantineState::Flaky, 0)];
        let asked = std::cell::RefCell::new(Vec::new());
        let approvals = |e: &str| {
            asked.borrow_mut().push(e.to_string());
            Ok(vec![approval("member-91c2"), approval("member-7f3a")])
        };
        let events = decide(&manual(&["member-7f3a"]), &rows, &approvals);
        assert_eq!(events, [quarantined_by(&["member-7f3a"])]);
        assert_eq!(*asked.borrow(), [entry("acme/shop", "app:test", REFUND)]);
        let events = decide(&manual(&[]), &rows, &approvals);
        assert_eq!(events, [quarantined_by(&["member-91c2", "member-7f3a"])]);
    }

    /// Under manual, an approval by a member the table does not name leaves
    /// the test found flaky, waiting.
    #[test]
    fn under_manual_an_approval_by_another_member_leaves_it_waiting() {
        let rows = [row(QuarantineState::Flaky, 0)];
        let gate = manual(&["member-7f3a"]);
        let approvals = |_: &str| Ok(vec![approval("member-91c2")]);
        assert_eq!(decide(&gate, &rows, &approvals), []);
        assert_eq!(decide(&gate, &rows, &none), []);
    }

    /// Approvals that cannot be read leave each manual entry waiting, and
    /// the rest is decided.
    #[test]
    fn approvals_not_read_leave_each_manual_entry_waiting() {
        let rows = [
            row(QuarantineState::Flaky, 0),
            row(QuarantineState::Quarantined, 3),
        ];
        let unread =
            |_: &str| -> Result<Vec<Approval>> { anyhow::bail!("this host reads no approvals") };
        let events = decide(&manual(&[]), &rows, &unread);
        assert!(
            matches!(&events[..], [QuarantineEvent::Released { .. }]),
            "{events:?}"
        );
    }

    /// A host that does not lead the default branch asks for the quarantine of
    /// a test that it finds flaky, and not again for one that the list holds.
    #[test]
    fn a_host_that_does_not_lead_the_default_branch_only_asks() {
        let run = [ran(&[], &["it_starts"], &[REFUND])];
        let rows = [row(QuarantineState::Quarantined, 2)];
        let asks = Commit {
            leads: false,
            ..commit("bolt/x", &rows, &run)
        };
        let asked = QuarantineEvent::Requested {
            task: "app:test".into(),
            test: "it_starts".into(),
            branch: "bolt/x".into(),
            revision: "r1".into(),
            combination: "c1".into(),
            requested_at: NOW.into(),
            cause: Some("e1".into()),
        };
        assert_eq!(found(&asks), [asked]);
        let run = [ran(&[], &[REFUND], &[])];
        let waits = Commit {
            leads: false,
            ..commit("bolt/x", &rows, &run)
        };
        assert_eq!(found(&waits), []);
    }

    /// A quarantined test is released once the ends of the default branch's
    /// runs gave it `passes_to_release` passes in a row, and not before.
    #[test]
    fn released_after_its_passes_on_the_default_branch() {
        let released = QuarantineEvent::Released {
            task: "app:test".into(),
            test: REFUND.into(),
            passes: 3,
            released_at: NOW.into(),
            cause: Some("e9".into()),
        };
        let rows = [QuarantineRow {
            cause: Some("e9".into()),
            ..row(QuarantineState::Quarantined, 3)
        }];
        assert_eq!(decide(&auto(), &rows, &none), [released]);
        let rows = [row(QuarantineState::Quarantined, 2)];
        assert_eq!(decide(&auto(), &rows, &none), []);
    }

    /// A test that was quarantined under another default branch is quarantined
    /// anew, on the approvals that its gate asks for, and is not released from
    /// the passes of that branch.
    #[test]
    fn a_test_quarantined_under_another_default_branch_is_quarantined_anew() {
        let rows = [QuarantineRow {
            moved: true,
            ..row(QuarantineState::Quarantined, 3)
        }];
        assert_eq!(decide(&auto(), &rows, &none), [quarantined_by(&[])]);
        assert_eq!(decide(&manual(&[]), &rows, &none), []);
    }

    /// A released test found flaky again is put back on the list.
    #[test]
    fn a_released_test_found_flaky_again_is_put_back() {
        let rows = [row(QuarantineState::Released, 3)];
        let run = [ran(&[], &[REFUND], &[])];
        assert_eq!(found(&commit("main", &rows, &run)), [flaky_found("main")]);
        assert_eq!(decide(&auto(), &rows, &none), []);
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
