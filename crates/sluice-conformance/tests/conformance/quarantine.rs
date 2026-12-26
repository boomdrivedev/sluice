//! The quarantine of a flaky test, over the fakes: a branch whose policy has
//! a `[quarantine]` table reads the repository's list in its verdicts, so a
//! failure of quarantined tests alone fails no required check, every other
//! failure counts, and a list that cannot be read lets each failure count
//! and says why
//! (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`,
//! `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).

use sluice_conformance::{policy, Harness, Rig};
use sluice_core::records::{Event, RecordedTests, State};
use sluice_core::{SubmitHead, SubmitRequest};
use sluice_fakes::{FakeApprovals, FakeQuarantine, Fakes};
use sluice_seams::{
    Approval, Outcome, Quarantine as _, QuarantineEvent, QuarantineRow, QuarantineState, TaskTests,
};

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
        branch: Some("bolt/x".into()),
        combination: Some("c0".into()),
        found_at: "2026-12-14T10:00:00Z".into(),
        quarantined_at: (state == QuarantineState::Quarantined)
            .then(|| "2026-12-14T10:00:00Z".to_string()),
        approvers: Vec::new(),
        passes: 0,
        released_at: None,
        moved: false,
        cause: None,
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
/// a quarantined test with a path of a computer in its name, which the list
/// has as the events keep it, fails and does not fail its check.
#[test]
fn a_quarantined_test_with_a_path_in_its_name_does_not_fail_its_check() {
    let raw = "reads[/Users/ann/x.csv]";
    let (h, a) = failed_with("", &[raw]);
    let kept = sluice_core::told::name(raw);
    h.f.quarantine
        .set(vec![row(&kept, QuarantineState::Quarantined)]);
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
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

/// A report of `a:test` whose flaky tests are `flaky`, passing.
fn flaking(flaky: &[&str]) -> TaskTests {
    TaskTests::Read {
        failed: Vec::new(),
        flaky: flaky.iter().map(|t| t.to_string()).collect(),
        passed: vec!["app::cli::it_starts".into()],
    }
}

/// A report of `a:test` in which `REFUND` passed.
fn refund_passed() -> TaskTests {
    TaskTests::Read {
        failed: Vec::new(),
        flaky: Vec::new(),
        passed: vec![REFUND.into()],
    }
}

/// satisfies:
/// `a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`:
/// a run of the bolt, the repository's default branch here, whose policy has
/// an auto `[quarantine]` table, passes `a:test` with a test flaky; the
/// round puts the test on the list found on the bolt, and quarantines it at
/// once, by no approver.
#[test]
fn a_round_puts_a_flaky_test_on_the_list_and_quarantines_it_under_auto() {
    let h = Harness::new(&quarantined_policy(""));
    h.w().tests_next("a:test", &[flaking(&[REFUND])]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    let rows = h.f.quarantine.list().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        (rows[0].task.as_str(), rows[0].test.as_str(), rows[0].state),
        ("a:test", REFUND, QuarantineState::Quarantined)
    );
    assert_eq!(rows[0].branch.as_deref(), Some("bolt/x"));
    assert!(rows[0].approvers.is_empty());
    let added = h.f.quarantine.added();
    assert!(
        matches!(&added[0], QuarantineEvent::Flaky { branch, .. } if branch == "bolt/x"),
        "{added:?}"
    );
    assert!(
        matches!(&added[1], QuarantineEvent::Quarantined { approvals, .. } if approvals.is_empty())
    );
}

/// satisfies:
/// `a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`:
/// a round of a host that does not lead the default branch asks for the
/// quarantine of a test that it finds flaky, once, and the next round of the
/// host that does quarantines it.
#[test]
fn a_flaky_test_found_by_another_host_waits_for_the_default_branchs_lead() {
    let h = Harness::new(&quarantined_policy(""));
    h.f.quarantine.led_elsewhere(true);
    let land = |work: &str, body: &str| {
        h.w().tests_next("a:test", &[flaking(&[REFUND])]);
        h.work(work, "agent-a", &[("a/lib", Some(body))]);
        let id = h.submit(work);
        h.settle();
        assert_eq!(h.sub(id).state, State::Landed);
    };
    land("unit/a", "a2");
    land("unit/b", "a3");
    let added = h.f.quarantine.added();
    assert!(
        matches!(&added[..], [QuarantineEvent::Requested { test, .. }] if test == REFUND),
        "{added:?}"
    );
    assert_eq!(h.f.quarantine.rows()[0].state, QuarantineState::Flaky);
    h.f.quarantine.led_elsewhere(false);
    land("unit/c", "a4");
    assert_eq!(h.f.quarantine.rows()[0].state, QuarantineState::Quarantined);
}

/// satisfies:
/// `every-approval-is-signed-with-its-approvers-passkey@8ba47b4df9b2`:
/// under a manual `[quarantine]` table, an approval of a flaky test's entry
/// by one of the table's approvers quarantines the test in the next round,
/// and the quarantine keeps that approval whole, what it approves, its
/// approver, when and its signature, and no approval the gate does not
/// count.
#[test]
fn a_manual_quarantine_keeps_each_approval_it_counted_whole() {
    let h = Harness::new(&quarantined_policy(
        "policy = \"manual\"\napprovers = [\"member-7f3a\"]\n",
    ));
    h.f.quarantine
        .set(vec![row(REFUND, QuarantineState::Flaky)]);
    let entry = sluice_core::quarantine::entry(FakeQuarantine::REPOSITORY, "a:test", REFUND);
    h.f.approvals.approve("local", &entry, "member-91c2");
    h.f.approvals.approve("local", &entry, "member-7f3a");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    let quarantined: Vec<(String, Vec<Approval>)> =
        h.f.quarantine
            .added()
            .into_iter()
            .filter_map(|e| match e {
                QuarantineEvent::Quarantined {
                    test, approvals, ..
                } => Some((test, approvals)),
                _ => None,
            })
            .collect();
    assert_eq!(
        quarantined,
        [(
            REFUND.to_string(),
            vec![Approval {
                artifact: entry,
                approver: "member-7f3a".into(),
                at: FakeApprovals::AT.into(),
                signature: FakeApprovals::SIGNATURE.into(),
            }]
        )]
    );
    let rows = h.f.quarantine.rows();
    assert_eq!(
        (rows[0].state, rows[0].approvers.as_slice()),
        (
            QuarantineState::Quarantined,
            &["member-7f3a".to_string()][..]
        )
    );
}

/// satisfies:
/// `a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`:
/// a commit to the list that fails is said on the host's log, naming the
/// store, and holds no round: the submission lands as its checks say.
#[test]
fn a_failed_commit_to_the_list_holds_no_round() {
    let h = Harness::new(&quarantined_policy(""));
    h.f.quarantine.add_fails(Some("the disk is full"));
    h.w().tests_next("a:test", &[flaking(&[REFUND])]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert!(h.f.quarantine.rows().is_empty());
    let said = h.said();
    assert!(
        said.iter()
            .any(|l| l.contains("sluice_local could not be written: the disk is full")),
        "{said:?}"
    );
}

/// The fakes of a repository whose default branch is `main`, under
/// `table` as its `[quarantine]`, with one check `a:test` that `a/` affects.
fn on_main(table: &str) -> Fakes {
    let policy = format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n[branches.main]\n\
         require = [\"#gate\"]\ntimeout = \"20m\"\n\n[quarantine]\n{table}"
    );
    let f = Fakes::new();
    f.world.init(
        "main",
        &[(".config/sluice.toml", policy.as_str()), ("a/lib", "0")],
    );
    f.world.task("a:test", "a/");
    f.quarantine
        .set(vec![row(REFUND, QuarantineState::Quarantined)]);
    f
}

/// Work of `n` to `a/` submitted to `main` and settled: its state.
fn land_on_main(f: &Fakes, n: u32) -> State {
    let tip = f.world.tip("main");
    let head = f.world.work(&tip, &[("a/lib", Some(&n.to_string()))]);
    let worktree = format!("unit/{n}");
    f.world.session(&worktree, "agent", &head);
    let id = f
        .sluice()
        .submit(&SubmitRequest {
            head: SubmitHead::Worktree(worktree),
            branch: "main".into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .expect("accepted")
        .id;
    for _ in 0..32 {
        let v = f.world.version("main");
        f.sluice().step("main").unwrap();
        if v == f.world.version("main") {
            break;
        }
    }
    f.sluice().state(id).unwrap().expect("the submission").state
}

/// satisfies:
/// `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`:
/// with `passes_to_release = 3`, a quarantined test that passes three runs
/// of main in a row is released at the third; its next failure fails its
/// check, and the submission is blamed.
#[test]
fn a_quarantined_test_released_after_three_passing_runs_of_main_fails_its_check_again() {
    let f = on_main("passes_to_release = 3\n");
    for n in 1..=3 {
        f.world.tests_next("a:test", &[refund_passed()]);
        assert_eq!(land_on_main(&f, n), State::Landed, "run {n}");
    }
    let rows = f.quarantine.rows();
    assert_eq!(
        (rows[0].state, rows[0].passes),
        (QuarantineState::Released, 3)
    );
    f.world.flaky("a:test", &[Outcome::Fail]);
    f.world.tests_next("a:test", &[failing(&[REFUND])]);
    assert_eq!(land_on_main(&f, 4), State::Failed);
}

/// satisfies:
/// `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`:
/// a run of main with a quarantined test asks the tests seam for the same
/// targets, with no filter, as a run with an empty list does, and the list
/// then counts the test's pass in that run toward its release.
#[test]
fn a_quarantined_test_keeps_running_and_its_result_is_kept() {
    let asked = |f: &Fakes| -> Vec<(Vec<String>, sluice_seams::Settings)> {
        f.world
            .requests()
            .into_iter()
            .map(|r| (r.required, r.tests))
            .collect()
    };
    let empty = on_main("");
    empty.quarantine.set(Vec::new());
    empty.world.tests_next("a:test", &[refund_passed()]);
    assert_eq!(land_on_main(&empty, 1), State::Landed);

    let f = on_main("");
    f.world.tests_next("a:test", &[refund_passed()]);
    assert_eq!(land_on_main(&f, 1), State::Landed);
    assert_eq!(asked(&f), asked(&empty));
    assert!(!asked(&f).is_empty());
    let row = &f.quarantine.rows()[0];
    assert_eq!((row.state, row.passes), (QuarantineState::Quarantined, 1));
}
