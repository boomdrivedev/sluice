//! Verdicts, attribution and the window: how a candidate is judged, which
//! entry a failure blames, and how many candidates are tested at once.

use std::path::PathBuf;

use sluice_conformance::{policy, shared, Harness, Rig, BRANCH};
use sluice_core::records::{Beside, Event, ResultKind, ResultLine, State};
use sluice_core::{KeptOut, Step, SubmitRefusal};
use sluice_seams::{Decided, Outcome};

fn results(h: &Harness) -> Vec<ResultLine> {
    sluice_core::records::parse_lines(h.w().results_log().as_bytes()).unwrap()
}

/// satisfies: `every-check-run-is-recorded-before-the-verdict-is-read`,
/// `an-outcome-is-observed-and-a-replay-says-it-is-one`
#[test]
fn every_run_is_recorded_before_its_verdict_a_fail_exactly_as_a_pass() {
    shared::every_run_is_recorded_before_its_verdict_a_fail_exactly_as_a_pass(&Harness::bolt());
}

/// satisfies: `a-result-belongs-to-its-key-and-its-system`,
/// `an-outcome-is-observed-and-a-replay-says-it-is-one`: the same work on
/// another branch runs nothing again: each key's pass is read from it and
/// recorded as a replay.
#[test]
fn a_key_that_holds_a_pass_is_read_from_it_on_any_line_and_recorded_as_a_replay() {
    let h = Harness::bolt();
    let other = "bolt/y";
    h.w().init(
        other,
        &[
            (".config/sluice.toml", &policy(false, "fail", 4)),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
            ("c/lib", "c1"),
        ],
    );
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let ran = h.w().observed().len();

    // The same work on another branch: every key already holds a pass.
    let head = h.w().work(&h.w().tip(other), &[("a/lib", Some("a2"))]);
    h.w().session("unit/y", "agent-y", &head);
    let s = h.sluice();
    let two = s
        .submit(&sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/y".into()),
            branch: other.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id;
    for _ in 0..6 {
        s.step(other).unwrap();
    }
    assert_eq!(h.sub(two).state, State::Landed);
    // Nothing was run again, and each is a replay, not a run.
    assert_eq!(h.w().observed().len(), ran);
    let r = results(&h);
    let replays: Vec<&ResultLine> = r.iter().filter(|l| l.branch == other).collect();
    assert_eq!(replays.len(), 3);
    assert!(replays
        .iter()
        .all(|l| l.kind == ResultKind::Replayed && l.host.is_none()));
}

/// satisfies: `an-uncovered-revision-runs-every-required-check`,
/// `a-run-runs-the-checks-its-candidate-affects`: a new branch and a branch
/// moved by hand run every required check; a branch sluice landed runs only
/// the check the work affects.
#[test]
fn a_revision_with_no_verdict_affects_every_required_check() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    h.settle();
    h.w().hand_commit(BRANCH, &[("c/lib", Some("by hand"))]);
    h.work("unit/c", "agent-c", &[("c/lib", Some("c3"))]);
    h.submit("unit/c");
    h.settle();

    let since: Vec<bool> = h.w().requests().iter().map(|r| r.since.is_some()).collect();
    // A new branch, then a branch sluice landed, then a branch moved by hand.
    assert_eq!(since, vec![false, true, false]);
    // Only the affected check ran on the landed branch.
    let b_run: Vec<_> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Ran { task, .. } | Event::Replayed { task, .. } => Some(task),
            _ => None,
        })
        .collect();
    assert_eq!(b_run[3], "b:test");
    assert_eq!(b_run.len(), 3 + 1 + 3);
}

/// satisfies: `no-entry-is-blamed-or-landed-before-the-candidates-ahead-have-verdicts`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`:
/// a failed candidate behind one with no verdict blames nobody and lands
/// nothing until that one has its verdict.
#[test]
fn no_blame_until_every_candidate_ahead_has_a_verdict() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.w().fails_with("a:test", "a/two", "bad");
    h.w().fails_with("a:test", "a/one", "bad");
    h.work("unit/1", "agent-1", &[("a/one", Some("fine"))]);
    h.work("unit/2", "agent-2", &[("a/two", Some("bad"))]);
    let (one, two) = (h.submit("unit/1"), h.submit("unit/2"));
    h.step();
    let c2 = h.sub(two).tested.unwrap().combination;
    h.w().complete(&c2);
    h.step();
    h.step();
    // #2's combination failed, but #1's has no verdict: no one is blamed,
    // nothing lands.
    assert!(!h.events().iter().any(|e| matches!(e, Event::Blamed { .. })));
    assert!(h.w().delivered().is_empty());
    assert!(h.w().moves().is_empty());
    assert_eq!(h.sub(two).state, State::Testing);

    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(two).state, State::Failed);
}

/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`,
/// `nothing-started-in-a-candidates-place-outlives-it`,
/// `only-the-culprits-session-is-told-of-a-failure`: a run past its limit
/// is ended with all it started, recorded as timed out and read as failed,
/// and its culprit is told so.
#[test]
fn a_run_past_its_time_limit_is_recorded_as_timed_out_and_read_as_failed() {
    let h = Harness::bolt();
    h.w().hangs("a:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("slow"))]);
    let one = h.submit("unit/a");
    h.settle();

    assert_eq!(
        h.w().requests()[0].limit,
        Some(std::time::Duration::from_secs(1200))
    );
    assert!(h.events().iter().any(|e| matches!(e,
        Event::Result { result, .. } if result == "timed out")));
    let s = h.sub(one);
    assert_eq!(s.state, State::Failed);
    assert_eq!(s.result.as_deref(), Some("timed out"));
    match &h.w().delivered_to("agent-a")[0].decided {
        Decided::Failed { timed_out, .. } => assert!(timed_out),
        other => panic!("delivered {other:?}"),
    }
    assert_eq!(h.w().live_runs(), 0);
    assert!(h.w().live_places().is_empty());
}

/// A check the time limit cut off, on a host too slow that day, has no
/// outcome: nothing is recorded under its key, so once the host keeps up
/// the same head lands, and is never read as flaky. What ended before the
/// limit keeps its result.
/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`
#[test]
fn a_check_the_time_limit_cut_off_is_recorded_under_no_key_and_the_same_head_lands() {
    let h = Harness::bolt();
    h.w().hangs("b:test");
    h.work(
        "unit/ab",
        "agent-a",
        &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/ab");
    h.settle();

    let s = h.sub(one);
    assert_eq!(s.state, State::Failed);
    assert_eq!(s.result.as_deref(), Some("timed out"));
    let named: Vec<(&str, &str)> = s
        .failed
        .iter()
        .map(|f| (f.task.as_str(), f.hash.as_str()))
        .collect();
    assert_eq!(named, [("b:test", "")], "cut off, with no key");
    // What `b:test` printed until the limit is kept, beside the run's.
    let log = s.failed[0].log.clone().expect("b:test's log is kept");
    assert!(h.kept_log(&log).unwrap().starts_with("b:test failed in"));
    assert_eq!(s.run_logs.len(), 1, "{:?}", s.run_logs);
    assert!(s.run_logs[0].log.is_some());
    let lines = results(&h);
    assert!(lines
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Pass));
    assert!(
        !lines.iter().any(|r| r.task == "b:test"),
        "nothing under b:test's key: {lines:?}"
    );
    match &h.w().delivered_to("agent-a")[0].decided {
        Decided::Failed {
            failed, timed_out, ..
        } => {
            assert!(timed_out);
            assert_eq!(failed, &["b:test"]);
        }
        other => panic!("delivered {other:?}"),
    }

    h.w().ends_in_time("b:test");
    let two = h.submit("unit/ab");
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed, "{:?}", s.failed);
    assert!(results(&h)
        .iter()
        .any(|r| r.task == "b:test" && r.outcome == Outcome::Pass));
}

/// satisfies: `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`:
/// a failed run keeps its own output beside what each failed test printed
/// of its own; a test that printed nothing of its own is named by the
/// run's output, and a combination that lands keeps nothing.
#[test]
fn a_failed_runs_output_is_kept_beside_each_failed_tests() {
    let h = Harness::bolt();
    h.w().fails_with("a:test", "a/lib", "bad");
    h.w().fails_with("b:test", "b/lib", "bad");
    h.w().prints_nothing_of_its_own("b:test");
    h.work(
        "unit/ab",
        "agent-a",
        &[("a/lib", Some("bad")), ("b/lib", Some("bad"))],
    );
    let one = h.submit("unit/ab");
    h.settle();

    let s = h.sub(one);
    assert_eq!(s.state, State::Failed);
    let log = |task: &str| {
        s.failed
            .iter()
            .find(|f| f.task == task)
            .and_then(|f| f.log.clone())
            .unwrap_or_else(|| panic!("{task}'s log: {:?}", s.failed))
    };
    assert_eq!(s.run_logs.len(), 1, "{:?}", s.run_logs);
    let run = s.run_logs[0].log.clone().expect("the run's output is kept");
    assert!(run.ends_with("/run.out"), "{run}");
    assert!(h.kept_log(&run).unwrap().ends_with(" printed\n"));
    // `a:test` printed of its own, and names its own file.
    let a = log("a:test");
    assert!(a.ends_with("/a:test.log"), "{a}");
    assert!(h.kept_log(&a).unwrap().starts_with("a:test failed in"));
    // `b:test` printed nothing of its own: the run's output names it.
    assert_eq!(log("b:test"), run);

    // A combination that lands keeps nothing.
    let kept = h.w().kept_logs();
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let two = h.submit("unit/c");
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    assert!(s.run_logs.is_empty(), "{:?}", s.run_logs);
    assert_eq!(h.w().kept_logs(), kept);
}

/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`,
/// `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`:
/// a run the time limit ended naming no test, as a `[tests] command` run
/// is, keeps what it printed until the limit.
#[test]
fn a_run_the_limit_ended_naming_no_test_keeps_its_output() {
    let h = Harness::bolt();
    h.w().runs_past_the_limit(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("slow"))]);
    let one = h.submit("unit/a");
    h.settle();

    let s = h.sub(one);
    assert_eq!(s.state, State::Failed);
    assert_eq!(s.result.as_deref(), Some("timed out"));
    assert!(s.failed.is_empty(), "{:?}", s.failed);
    assert_eq!(s.run_logs.len(), 1, "{:?}", s.run_logs);
    let run = s.run_logs[0].log.clone().expect("the run's output is kept");
    assert!(run.ends_with("/run.out"), "{run}");
    assert!(h.kept_log(&run).unwrap().ends_with(" printed\n"));
}

/// satisfies: `a-branchs-window-grows-on-a-pass-and-shrinks-on-a-failure`,
/// `the-hosts-bound-is-one-count-that-sluice-host-keeps`: the window shrinks
/// on a failure and grows on passes, within the policy's bound, and a host's
/// bound of one holds every branch to one run at a time.
#[test]
fn the_window_shrinks_on_a_failure_grows_on_passes_and_the_host_bounds_it() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.w().fails_with("a:test", "a/1", "bad");
    for n in 1..=5 {
        h.work(
            &format!("unit/{n}"),
            "agent",
            &[(&format!("a/{n}"), Some(if n == 1 { "bad" } else { "ok" }))],
        );
        h.submit(&format!("unit/{n}"));
    }
    h.step();
    // Four at once, the policy's bound, across the branch.
    assert_eq!(h.w().live_runs(), 4);
    h.w().complete_all();
    h.step();
    // #1 failed and was blamed: the window halves to two.
    let window = || h.sluice().status(BRANCH).unwrap().window;
    assert_eq!(window(), 2);
    assert_eq!(h.w().live_runs(), 2);
    h.w().complete_all();
    h.step();
    assert_eq!(window(), 4);

    // A host bound of one holds every branch to one run at a time.
    let h = Harness::bolt();
    h.w().host_limit(1);
    h.w().hold_runs(true);
    for n in 1..=3 {
        h.work(
            &format!("unit/{n}"),
            "agent",
            &[(&format!("a/{n}"), Some("ok"))],
        );
        h.submit(&format!("unit/{n}"));
    }
    h.step();
    assert_eq!(h.w().live_runs(), 1);
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome`: the run ends
/// with no outcome, and its follow-up runs its checks again.
#[test]
fn a_run_whose_executor_stopped_has_no_outcome_and_runs_again() {
    use sluice_core::records::CheckOutcome;
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let c = h.sub(one).tested.unwrap().combination;
    h.w().lose(&c);
    h.step();
    assert!(h.events().iter().any(|e| matches!(e, Event::Lost { .. })));
    let runs = h.doc().candidates[0].runs.clone();
    let ended = runs[0].ended.as_ref().expect("the run ended");
    assert_eq!(
        ended.outcomes.get("#gate"),
        Some(&CheckOutcome::None {
            why: "its executor stopped before it reported".into()
        })
    );
    assert_eq!(runs[1].follows, Some(0));
    assert_eq!(runs[1].checks, runs[0].checks);
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().started().len(), 2);
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`,
/// `a-run-whose-executor-stopped-has-no-outcome`: a run whose executor stops
/// before reporting, three runs in a row, reads the combination not passed,
/// each check named with why and nothing recorded under a key.
#[test]
fn a_run_whose_executor_stops_three_runs_in_a_row_is_blamed_with_why() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let c = h.sub(one).tested.unwrap().combination;
    for _ in 0..3 {
        h.w().lose(&c);
        h.step();
    }
    assert_eq!(h.w().started().len(), 3, "no run started past the bound");
    assert_eq!(h.sub(one).state, State::Failed);
    let failed = &h.sub(one).failed;
    assert!(!failed.is_empty());
    for f in failed {
        assert!(f.hash.is_empty(), "no key: it has no result");
        assert_eq!(
            f.not_run.as_deref(),
            Some("its executor stopped before it reported"),
            "{f:?}"
        );
    }
}

/// satisfies: `a-branchs-gate-is-read-from-its-current-revision`,
/// `an-uncovered-revision-runs-every-required-check`
#[test]
fn a_landed_change_to_the_gate_runs_every_check_it_now_requires() {
    shared::a_landed_change_to_the_gate_runs_every_check_it_now_requires(&Harness::new(
        &policy(false, "fail", 4).replace("[\"#gate\"]", "[\"a:test\"]"),
    ));
}

/// `bolt/*` requiring `a:test` alone, every candidate tested, a window of
/// `parallel`.
fn requiring_a(parallel: usize) -> String {
    policy(false, "fail", parallel).replace("[\"#gate\"]", "[\"a:test\"]")
}

/// What each run on `combination` was asked to run, in the order they
/// started.
fn asked_on(h: &Harness, combination: &sluice_seams::Rev) -> Vec<Vec<String>> {
    h.w()
        .requests()
        .into_iter()
        .filter(|r| r.revision == *combination)
        .map(|r| r.required)
        .collect()
}

/// Whether a result of `task` on `combination` was recorded, ran or
/// replayed.
fn result_on(h: &Harness, combination: &sluice_seams::Rev, task: &str) -> bool {
    h.events().iter().any(|e| match e {
        Event::Ran {
            combination: c,
            task: t,
            ..
        }
        | Event::Replayed {
            combination: c,
            task: t,
            ..
        } => c == combination && t == task,
        _ => false,
    })
}

/// satisfies: `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`,
/// `a-branchs-gate-is-read-from-its-current-revision@a4c8620bb4da`: a
/// combination formed and tested before a landing ahead of it adds a
/// required check gets a run of that check before it lands, and the branch
/// reads covered only by a result whose runs hold it. The landing that adds
/// the check names the revision before it as the one whose gate judged it,
/// and the combination behind it names that landing.
#[test]
fn a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands() {
    let h = Harness::new(&requiring_a(2));
    let wide = requiring_a(2).replace("[\"a:test\"]", "[\"a:test\", \"b:test\"]");
    let before = h.tip();
    h.w().hold_runs(true);
    h.work(
        "unit/gate",
        "agent-g",
        &[(".config/sluice.toml", Some(&h.policy_text(&wide)))],
    );
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let (one, two) = (h.submit("unit/gate"), h.submit("unit/c"));
    h.step();
    let c1 = h.sub(one).tested.unwrap().combination;
    let c2 = h.sub(two).tested.unwrap().combination;
    // Both are under test at once, under the gate as it was.
    assert_eq!(asked_on(&h, &c1), [["a:test"]]);
    assert_eq!(asked_on(&h, &c2), [["a:test"]]);

    // #1 passes and lands alone: the branch now requires b:test.
    h.w().complete(&c1);
    h.step();
    assert_eq!(h.sub(one).state, State::Landed);

    // #2's run of a:test passes, and #2 does not land with no result for
    // b:test: it gets a run of it, and its verdict waits for that run.
    h.w().complete(&c2);
    h.step();
    let doc = h.doc();
    assert_ne!(
        h.sub(two).state,
        State::Landed,
        "#2 landed with no result for b:test, which the gate in force requires; \
         the branch reads verified: {}, covered by {:?}",
        doc.verified,
        doc.covered_by
    );
    assert_eq!(h.sub(two).state, State::Testing);
    assert_eq!(asked_on(&h, &c2), [["a:test"], ["b:test"]]);

    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    let gate = h.sub(one).landed_as.unwrap();
    assert_eq!(h.judged_at(&gate), before);
    assert_eq!(h.judged_at(s.landed_as.as_ref().unwrap()), gate);
    // The result that covers the revision it landed as holds b:test.
    assert!(result_on(&h, &c2, "b:test"));
    let doc = h.doc();
    assert!(doc.verified);
    assert_eq!(doc.covered_by.map(|c| c.at), s.landed_as);
    // So work no required check reads lands beside, covered by #2's result.
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.settle();
    let sd = h.sub(d);
    assert_eq!(sd.beside, Some(Beside::Landed));
    assert_eq!(sd.covered_by.map(|c| c.at), s.landed_as);
}

/// satisfies: `an-uncovered-revision-runs-every-required-check@77cc01a1885f`,
/// `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`:
/// on a branch that a verdict covers, a landing adds a tag to the gate while
/// other work is under test behind it. That work runs every check of the tag,
/// those that its own change does not reach too, and does not land where one
/// fails.
#[test]
fn a_tag_that_a_landing_adds_runs_whole_for_the_work_behind_it() {
    let h = Harness::new(&requiring_a(2));
    h.w().tagged_task("z:lint", "z/", "lint");
    h.w().fails_with("z:lint", "c/lib", "c2");
    h.work("unit/first", "agent-f", &[("a/lib", Some("a1"))]);
    let first = h.submit("unit/first");
    h.settle();
    assert_eq!(h.sub(first).state, State::Landed);

    h.w().hold_runs(true);
    let wide = requiring_a(2).replace("[\"a:test\"]", "[\"a:test\", \"#lint\"]");
    h.work(
        "unit/gate",
        "agent-g",
        &[
            (".config/sluice.toml", Some(&h.policy_text(&wide))),
            ("a/gate", Some("1")),
        ],
    );
    h.work(
        "unit/c",
        "agent-c",
        &[("a/lib", Some("a2")), ("c/lib", Some("c2"))],
    );
    let (one, two) = (h.submit("unit/gate"), h.submit("unit/c"));
    h.step();
    let c1 = h.sub(one).tested.unwrap().combination;
    let c2 = h.sub(two).tested.unwrap().combination;
    h.w().complete(&c1);
    h.step();
    assert_eq!(h.sub(one).state, State::Landed);
    h.w().complete(&c2);
    h.step();
    let of_c2 = |r: &sluice_seams::RunRequest| r.revision == c2 && r.required == ["#lint"];
    let requests = h.w().requests();
    let lint = requests.iter().find(|r| of_c2(r)).expect("a run of #lint");
    assert_eq!(lint.since, None, "narrowed by no change");

    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Failed, "{s:?}");
    assert!(
        s.failed.iter().any(|f| f.task == "z:lint"),
        "{:?}",
        s.failed
    );
    assert_eq!(h.tip(), h.sub(one).landed_as.unwrap());
}

/// satisfies: `an-uncovered-revision-runs-every-required-check@77cc01a1885f`:
/// a landing that changes the gate covers nothing, so work that no required
/// check reads does not land beside on its verdict: it runs every check.
#[test]
fn work_after_a_landing_that_adds_a_check_lands_beside_nothing() {
    for adds in [false, true] {
        let h = Harness::new(&requiring_a(2));
        let mut gate = h.policy_text(&requiring_a(2)) + "\n";
        if adds {
            gate = gate.replace("[\"a:test\"]", "[\"a:test\", \"b:test\"]");
        }
        h.work(
            "unit/gate",
            "agent-g",
            &[(".config/sluice.toml", Some(&gate))],
        );
        h.submit("unit/gate");
        h.settle();
        h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
        let d = h.submit("unit/d");
        h.settle();
        let s = h.sub(d);
        assert_eq!(s.state, State::Landed);
        assert_eq!(s.beside, (!adds).then_some(Beside::Landed));
        let ran = s
            .tested
            .is_some_and(|t| result_on(&h, &t.combination, "b:test"));
        assert_eq!(ran, adds);
    }
}

/// satisfies: `a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict@c52b8da997cc`,
/// `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`:
/// on a branch that tests deepest first, a submission that adds a required
/// check and one after it land in one push, and both name the revision
/// before the push, whose gate judged both.
#[test]
fn submissions_landed_with_a_gate_change_name_the_revision_before_the_push() {
    let gate = policy(true, "fail", 4).replace("[\"#gate\"]", "[\"a:test\"]");
    let wide = gate.replace("[\"a:test\"]", "[\"a:test\", \"b:test\"]");
    let h = Harness::new(&gate);
    let before = h.tip();
    h.work(
        "unit/gate",
        "agent-g",
        &[(".config/sluice.toml", Some(&h.policy_text(&wide)))],
    );
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let (one, two) = (h.submit("unit/gate"), h.submit("unit/c"));
    h.settle();
    assert_eq!(h.tested(), [[one, two]]);
    assert_eq!(h.moves(), 1, "landed in one push");
    let (l1, l2) = (h.sub(one).landed_as.unwrap(), h.sub(two).landed_as.unwrap());
    assert_eq!(h.parents(&l2)[0], l1);
    assert_eq!(h.judged_at(&l1), before);
    assert_eq!(h.judged_at(&l2), before);
}

/// satisfies: `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`:
/// a combination that passed behind one under test, when the one ahead of
/// both lands and adds a required check, is under test again with a run
/// of that check, and lands only once it passed.
#[test]
fn a_passed_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands() {
    let h = Harness::new(&requiring_a(3));
    let wide = requiring_a(3).replace("[\"a:test\"]", "[\"a:test\", \"b:test\"]");
    h.w().hold_runs(true);
    h.work(
        "unit/gate",
        "agent-g",
        &[(".config/sluice.toml", Some(&h.policy_text(&wide)))],
    );
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let (one, two, three) = (
        h.submit("unit/gate"),
        h.submit("unit/a"),
        h.submit("unit/c"),
    );
    h.step();
    let c1 = h.sub(one).tested.unwrap().combination;
    let c3 = h.sub(three).tested.unwrap().combination;
    // #1 and #3 pass while #2 is under test: #1 lands alone, #3 passed
    // behind it.
    h.w().complete(&c1);
    h.w().complete(&c3);
    h.step();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(two).state, State::Testing);
    h.step();
    // #3 holds no result for b:test: it is under test again, with a run
    // of it.
    assert_eq!(h.sub(three).state, State::Testing);
    assert_eq!(asked_on(&h, &c3), [["a:test"], ["b:test"]]);

    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let s = h.sub(three);
    assert_eq!(h.sub(two).state, State::Landed);
    assert_eq!(s.state, State::Landed);
    assert!(result_on(&h, &c3, "b:test"));
    let doc = h.doc();
    assert!(doc.verified);
    assert_eq!(doc.covered_by.map(|c| c.at), s.landed_as);
}

/// The store refuses the run of the check that a landing added: the passed
/// combination does not land without it, and each round goes on to its end.
/// It lands once the store takes the run.
#[test]
fn a_refused_run_of_an_added_check_lands_nothing_and_ends_no_round() {
    let h = Harness::new(&requiring_a(3));
    let wide = requiring_a(3).replace("[\"a:test\"]", "[\"a:test\", \"b:test\"]");
    h.w().hold_runs(true);
    h.work(
        "unit/gate",
        "agent-g",
        &[(".config/sluice.toml", Some(&h.policy_text(&wide)))],
    );
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let (one, two) = (h.submit("unit/gate"), h.submit("unit/a"));
    h.step();
    // The one that adds the check lands alone.
    h.w().complete(&h.sub(one).tested.unwrap().combination);
    h.w().refuses_events(Some(
        |e| matches!(e, sluice_events::Event::RunPlanned(e) if e.checks == ["b:test"]),
    ));
    h.step();
    assert_eq!(h.sub(one).state, State::Landed);
    h.w().complete_all();
    // The round that is refused is read again; the next one goes to its end.
    let steps: Vec<Step> = (0..3).map(|_| h.sluice().step(BRANCH).unwrap()).collect();
    assert!(steps.contains(&Step::Stepped), "{steps:?}");
    assert_eq!(h.sub(two).state, State::Passed);
    // Work that comes meanwhile is formed and tested.
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let three = h.submit("unit/c");
    h.step();
    assert_eq!(h.sub(three).state, State::Testing);
    h.w().refuses_events(None);
    h.w().hold_runs(false);
    h.w().complete_all();
    h.w().advance(chrono::Duration::minutes(11));
    h.settle();
    assert_eq!(h.sub(two).state, State::Landed);
}

/// satisfies: `every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`,
/// `a-run-runs-the-checks-its-candidate-affects`: a combination behind a
/// landing that keeps the gate lands on its own runs, none opened again.
#[test]
fn a_combination_behind_a_landing_that_keeps_the_gate_lands_on_its_own_runs() {
    let h = Harness::new(&requiring_a(2));
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let (one, two) = (h.submit("unit/a"), h.submit("unit/c"));
    h.step();
    let c1 = h.sub(one).tested.unwrap().combination;
    let c2 = h.sub(two).tested.unwrap().combination;
    h.w().complete(&c1);
    h.step();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h.doc().verified);

    h.w().complete(&c2);
    h.step();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    assert_eq!(asked_on(&h, &c2), [["a:test"]]);
    assert_eq!(h.w().requests().len(), 2);
    let doc = h.doc();
    assert!(doc.verified);
    assert_eq!(doc.covered_by.map(|c| c.at), s.landed_as);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `every-required-check-has-a-verdict-before-the-branch-moves`: a report
/// holding none of the required checks is no pass: the run ends with no
/// outcome for them, nobody is blamed, and a follow-up holds them.
#[test]
fn a_report_holding_none_of_the_required_checks_is_no_pass() {
    use sluice_core::records::CheckOutcome;
    let h = Harness::new(&policy(false, "fail", 4).replace("#gate", "#nothing"));
    // A task gives the check, so the tree passes the settings check, and
    // the run leaves it out of its report.
    h.w().tagged_task("a:nothing", "a/", "nothing");
    h.w().skips("a:nothing");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..3 {
        h.step();
    }
    let s = h.sub(one);
    assert!(
        s.state != State::Landed && s.state != State::Failed,
        "{s:?}"
    );
    assert!(s.failed.is_empty());
    assert!(!h.events().iter().any(|e| matches!(e, Event::Blamed { .. })));
    let runs = h.doc().candidates[0].runs.clone();
    let ended = runs[0].ended.as_ref().expect("the run ended");
    assert_eq!(
        ended.outcomes.get("#nothing"),
        Some(&CheckOutcome::None {
            why: "the run's report holds no outcome for it".into()
        })
    );
    assert_eq!(runs[1].follows, Some(0));
    assert_eq!(runs[1].checks, ["#nothing", "a:nothing"]);
}

/// Two bolt branches, each with two submissions, under a bound of two;
/// how many runs are live after rounds of both branches.
fn live_runs_of_two_branches() -> usize {
    let h = Harness::bolt();
    let other = "bolt/y";
    h.w().init(
        other,
        &[
            (".config/sluice.toml", &policy(false, "fail", 4)),
            ("a/lib", "a1"),
        ],
    );
    h.w().host_limit(2);
    h.w().hold_runs(true);
    for n in 1..=2 {
        h.work(
            &format!("unit/x{n}"),
            "agent",
            &[(&format!("a/x{n}"), Some("ok"))],
        );
        h.submit(&format!("unit/x{n}"));
        let head = h
            .w()
            .work(&h.w().tip(other), &[(&format!("a/y{n}"), Some("ok"))]);
        h.w().session(&format!("unit/y{n}"), "agent", &head);
        h.sluice()
            .submit(&sluice_core::SubmitRequest {
                head: sluice_core::SubmitHead::Worktree(format!("unit/y{n}")),
                branch: other.into(),
                after: vec![],
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            })
            .unwrap()
            .unwrap();
    }
    let s = h.sluice();
    for _ in 0..3 {
        s.step(BRANCH).unwrap();
        s.step(other).unwrap();
    }
    h.w().live_runs()
}

/// satisfies: `the-hosts-bound-is-one-count-that-sluice-host-keeps`
#[test]
fn every_instance_on_the_host_shares_its_bound() {
    // Rounds of either branch hold each run's part of the host's bound: two
    // runs across both.
    assert_eq!(live_runs_of_two_branches(), 2);
}

/// satisfies: `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`,
/// `the-hosts-bound-is-one-count-that-sluice-host-keeps`: session runs hold
/// the host's bound, and one whose process is gone holds nothing.
#[test]
fn session_runs_hold_the_bound() {
    let h = Harness::bolt();
    h.w().host_limit(2);
    h.w().session_run("/work/a", true);
    h.w().session_run("/work/b", true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let s = h.sluice();
    s.step(BRANCH).unwrap();
    s.step(BRANCH).unwrap();
    assert!(h.w().started().is_empty(), "started into a full bound");
    // A session run whose process is gone holds nothing.
    h.w().kill_session("/work/a");
    s.step(BRANCH).unwrap();
    assert_eq!(h.w().started().len(), 1);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`:
/// session runs never take the reserve, which a submission's run still
/// starts into, and a candidate under test counts against sessions; once
/// submissions' runs hold the reserve, it keeps no more from sessions.
#[test]
fn session_runs_never_take_the_reserve() {
    let h = Harness::bolt();
    h.w().host_limit(4);
    let s = h.sluice();
    assert_eq!(s.session_capacity(1).unwrap(), 3);
    assert_eq!(s.session_capacity(0).unwrap(), 4);
    for n in 0..3 {
        h.w().session_run(&format!("/work/{n}"), true);
    }
    assert_eq!(s.session_capacity(1).unwrap(), 0);
    // A submission's run still starts into the reserve.
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.step();
    assert_eq!(h.w().live_runs(), 1);
    // And a candidate under test on any branch counts against sessions,
    // and holds the reserve: the run left is a session's.
    h.w().kill_session("/work/0");
    assert_eq!(s.session_capacity(1).unwrap(), 1);
    assert_eq!(s.session_capacity(0).unwrap(), 1);
}

/// satisfies: `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`,
/// `an-outcome-is-observed-and-a-replay-says-it-is-one`: a session run
/// records what it ran, once, and never a replay.
#[test]
fn a_session_run_records_what_it_ran_and_never_a_replay() {
    use sluice_seams::{Enforced, Outcome, RunReport, Source, TaskResult};
    let h = Harness::bolt();
    let s = h.sluice();
    let plan = s.session_plan(BRANCH).unwrap().unwrap();
    let head = h.w().tip(BRANCH);
    let task = |name: &str, source: Source| TaskResult {
        took_ms: None,
        attempts: None,
        tests: None,
        task: name.into(),
        hash: format!("{name}-hash"),
        outcome: Outcome::Pass,
        source,
        figures: Default::default(),
    };
    let report = RunReport {
        detail: None,
        kept_out: Vec::new(),
        never_cached: Vec::new(),
        tasks: vec![
            task(
                "a:test",
                Source::Ran {
                    host: "this-host".into(),
                },
            ),
            task("b:test", Source::Replayed { from_run_at: None }),
        ],
        executor: Enforced {
            kind: "sandbox".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        },
        missing: vec![],
        not_run: vec![],
        dependencies: Vec::new(),
        failed_by: Vec::new(),
        timed_out: false,
        refusals_unread: None,
        refused: None,
    };
    let record = || s.record_session(&plan, &head, &report).unwrap();
    assert_eq!(record(), sluice_core::session::Recorded::Written(1));
    // The same run again is never recorded twice.
    assert_eq!(record(), sluice_core::session::Recorded::Written(0));
    let r = results(&h);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].task, "a:test");
    assert_eq!(r[0].kind, ResultKind::Ran);
    let e = r[0].executor.as_ref().unwrap();
    assert_eq!((e.kind.as_str(), e.confined), ("sandbox", false));
    // An agent's own, with no word of where: its event has no field for it.
    assert_eq!(r[0].worktree.as_deref(), Some(""));
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`,
/// `every-check-run-is-recorded-before-the-verdict-is-read`
#[test]
fn every_observed_result_records_what_its_executor_enforced() {
    shared::every_observed_result_records_what_its_executor_enforced(&Harness::bolt());
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a run under a limit its
/// executor cannot hold is refused before anything of it runs, and
/// recorded with no result, naming the limit.
#[test]
fn a_limit_the_executor_cannot_hold_refuses_the_run() {
    let h = Harness::new(&format!(
        "{}\n[executor]\nmemory = \"1G\"\n",
        policy(false, "fail", 4)
    ));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let said: Vec<String> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Lost { not_run, .. } => Some(not_run.into_iter().map(|n| n.reason)),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        !said.is_empty() && said.iter().all(|w| w.contains("memory")),
        "{said:?}"
    );
    assert!(h.w().started().is_empty());
    assert!(results(&h).is_empty());
    assert_ne!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `every-required-check-has-a-verdict-before-the-branch-moves`: a required
/// check the run left without a result is no pass: it has no outcome,
/// nobody is blamed, and a follow-up holding it settles it.
#[test]
fn a_required_check_the_run_left_without_a_result_is_no_pass() {
    use sluice_core::records::CheckOutcome;
    let h = Harness::bolt();
    h.w().skips("b:test");
    h.work("unit/a", "agent-a", &[("b/lib", Some("b2"))]);
    let one = h.submit("unit/a");
    h.step();
    h.step();
    assert_ne!(h.sub(one).state, State::Landed, "no pass");
    assert!(h.sub(one).failed.is_empty());
    assert!(results(&h).iter().all(|r| r.task != "b:test"));
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    let runs = h.doc().candidates[0].runs.clone();
    let ended = runs[0].ended.as_ref().expect("the run ended");
    assert_eq!(
        ended.outcomes.get("b:test"),
        Some(&CheckOutcome::None {
            why: "the run's report holds no outcome for it".into()
        })
    );
    assert_eq!(
        (runs[1].follows, runs[1].checks.as_slice()),
        (Some(0), &["b:test".to_string()][..])
    );
    h.w().stops_skipping("b:test");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(results(&h).iter().any(|r| r.task == "b:test"));
}

/// satisfies: `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects`:
/// a required check the runner keeps out of CI once the submission is taken has
/// no result, so the candidate fails, and the branch's status names the check.
#[test]
fn a_required_check_kept_out_of_ci_is_missing_and_named() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("b/lib", Some("b2"))]);
    h.w().at_path("unit/a", "/work/unit-a");
    let one = h.submit("unit/a");
    // Kept out only once the submission is taken, as an entry ahead of it
    // changing the runner's settings would.
    h.w().keeps_out("b:test");
    h.settle();
    assert_eq!(h.sub(one).state, State::Failed);
    assert!(results(&h).iter().all(|r| r.task != "b:test"));
    let status = h.sluice().status(BRANCH).unwrap();
    assert!(
        status
            .warnings
            .iter()
            .any(|w| w.contains("b:test") && w.contains("keeps out of CI")),
        "{:?}",
        status.warnings
    );
}

/// satisfies: `a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`:
/// the runner is asked in the submitting worktree, and the submission is
/// refused whatever it affects, naming the check, its entry and its line;
/// nothing is queued.
#[test]
fn a_submission_whose_gate_requires_a_check_kept_out_of_ci_is_refused() {
    let h = Harness::bolt();
    h.w().keeps_out("b:test");
    // Refused whatever the submission affects: the policy is what is wrong.
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().at_path("unit/a", "/work/unit-a");
    match h.try_submit("unit/a", &[], 0) {
        Err(SubmitRefusal::KeptOut(kept)) => assert_eq!(
            kept,
            [KeptOut {
                task: "b:test".into(),
                entry: "#gate".into(),
                line: 7,
            }]
        ),
        other => panic!("submitted: {other:?}"),
    }
    // Asked in the submitting worktree; nothing queued, nothing published.
    assert_eq!(h.w().asked_kept_out(), [PathBuf::from("/work/unit-a")]);
    assert_eq!(h.version(), 0);
    assert!(h.w().published().is_empty());
    assert!(h.sluice().status(BRANCH).unwrap().submissions.is_empty());
}

/// satisfies: `a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`:
/// once the worktree's head lets the check run in CI, the submission is
/// taken and lands.
#[test]
fn a_submission_that_lets_the_check_run_is_taken() {
    let h = Harness::bolt();
    h.w().keeps_out("b:test");
    h.work("unit/a", "agent-a", &[("b/lib", Some("b2"))]);
    h.w().at_path("unit/a", "/work/unit-a");
    assert!(matches!(
        h.try_submit("unit/a", &[], 0),
        Err(SubmitRefusal::KeptOut(_))
    ));
    // The worktree's head now lets it run in CI.
    h.w().lets_run("b:test");
    let accepted = h.try_submit("unit/a", &[], 0).expect("accepted");
    assert!(accepted.warnings.is_empty(), "{:?}", accepted.warnings);
    h.settle();
    assert_eq!(h.sub(accepted.id).state, State::Landed);
    assert!(results(&h).iter().any(|r| r.task == "b:test"));
}

/// satisfies: `a-submit-is-refused-while-its-gate-requires-a-check-the-runner-never-runs`:
/// a runner that cannot be asked takes the submission, with a warning that
/// says why.
#[test]
fn a_runner_that_cannot_be_asked_takes_the_submission_with_a_warning() {
    let h = Harness::bolt();
    h.w()
        .kept_out_fails(Some("[tests] toolchain exited 1: no devenv"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().at_path("unit/a", "/work/unit-a");
    let accepted = h.try_submit("unit/a", &[], 0).expect("accepted");
    match accepted.warnings.as_slice() {
        [w] => assert!(
            w.contains("could not check") && w.contains("no devenv"),
            "{w}"
        ),
        other => panic!("warned {other:?}"),
    }
    assert_eq!(h.sub(accepted.id).state, State::Queued);
}

/// satisfies: `a-branchs-gate-is-its-policys`: a gate that no run of its
/// executor can satisfy starts nothing: nothing runs, nobody is blamed and
/// nothing lands.
#[test]
fn a_gate_no_run_of_its_executor_can_satisfy_starts_nothing() {
    let strict = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]",
        "trust = [\"confined\"]",
    );
    let h = Harness::new(&strict);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    let tip = h.w().tip(BRANCH);
    for _ in 0..3 {
        let err = h.sluice().step(BRANCH).unwrap_err().to_string();
        assert!(err.contains("trusts"), "{err}");
    }
    // Nothing ran, nobody was blamed, nothing landed.
    assert!(h.w().requests().is_empty());
    assert!(h.w().observed().is_empty());
    assert!(!matches!(h.sub(id).state, State::Failed | State::Landed));
    assert_eq!(h.w().tip(BRANCH), tip);
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `an-outcome-is-observed-and-a-replay-says-it-is-one`: a replay no trusted
/// pass proves counts for nothing, and its checks run again with no replay;
/// the replays are recorded as replays, each named with its key and why.
#[test]
fn a_replay_no_trusted_pass_proves_runs_again_with_no_replay() {
    let h = Harness::bolt();
    let other = "bolt/y";
    // Runs on bolt/y are held to a container engine, so the passes the
    // first branch's runs recorded, held to none, prove none of its keys.
    let docker = format!("{}\n[executor]\ndocker = true\n", policy(false, "fail", 4));
    h.w().init(
        other,
        &[
            (".config/sluice.toml", &docker),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
            ("c/lib", "c1"),
        ],
    );
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let ran = h.w().observed().len();

    // The same work on bolt/y: the runner replays every key from its
    // cache, no trusted pass proves them, and the checks run again.
    let head = h.w().work(&h.w().tip(other), &[("a/lib", Some("a2"))]);
    h.w().session("unit/y", "agent-y", &head);
    let s = h.sluice();
    let two = s
        .submit(&sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/y".into()),
            branch: other.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id;
    for _ in 0..8 {
        s.step(other).unwrap();
    }
    assert_eq!(h.sub(two).state, State::Landed);
    let requests = h.w().requests();
    assert!(requests.iter().any(|r| r.replay));
    assert!(requests.iter().any(|r| !r.replay));
    assert_eq!(h.w().observed().len(), ran + 3);
    let snap = s.seams().state.read(other).unwrap();
    let events: Vec<Event> = sluice_core::line::Line::read_log(&snap)
        .unwrap()
        .into_iter()
        .map(|l| l.event)
        .collect();
    let (tasks, keys) = events
        .iter()
        .find_map(|e| match e {
            Event::Unproven { tasks, keys, .. } => Some((tasks.clone(), keys.clone())),
            _ => None,
        })
        .expect("an unproven line");
    assert_eq!(tasks.len(), 3);
    // Its follow-up held the unproven checks.
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Opened { run: 1, .. })));
    // The first attempt's replays are recorded as replays, and the runs
    // as runs.
    let r = results(&h);
    let mine: Vec<&ResultLine> = r.iter().filter(|l| l.branch == other).collect();
    let replayed: Vec<&&ResultLine> = mine
        .iter()
        .filter(|l| l.kind == ResultKind::Replayed)
        .collect();
    assert_eq!(replayed.len(), 3);
    assert_eq!(mine.iter().filter(|l| l.kind == ResultKind::Ran).count(), 3);
    // The unproven line names each replay under `keys` with the key the run
    // gave it, and why.
    let mut named: Vec<(String, String, String)> = keys
        .iter()
        .map(|k| (k.task.clone(), k.key.clone(), k.why.clone()))
        .collect();
    named.sort();
    let mut given: Vec<(String, String, String)> = replayed
        .iter()
        .map(|l| {
            (
                l.task.clone(),
                l.hash.clone(),
                "no result of its key was held to this run's limits".to_string(),
            )
        })
        .collect();
    given.sort();
    assert_eq!(named, given);
    let mut named_tasks = tasks.clone();
    named_tasks.sort();
    assert_eq!(
        named_tasks,
        given.iter().map(|(t, _, _)| t.clone()).collect::<Vec<_>>()
    );
}

/// A policy naming two systems, its bolts' rules ending in `extra`.
fn systems_policy(extra: &str) -> String {
    format!(
        "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
         [systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n\
         macos-arm64 = {{ os = \"macos\", arch = \"aarch64\" }}\n\n\
         [branches.\"bolt/*\"]\nrequire = [\"a:test\", \"b:test\"]\nparallel = 4\n\
         timeout = \"20m\"\n{extra}"
    )
}

fn runs_of(h: &Harness) -> Vec<sluice_core::records::SystemRun> {
    h.doc().candidates[0].runs.clone()
}

/// satisfies: `a-pass-on-one-system-never-stands-for-another`,
/// `a-run-is-taken-only-by-its-system-and-a-listed-key`: a combination opens
/// one run for each system, each with the checks that system must pass, and
/// a host takes only the run of its own system.
#[test]
fn a_combination_opens_one_run_per_system() {
    let h = Harness::new(&systems_policy(
        "systems = [\"linux-x64\"]\n\n[branches.\"bolt/*\".systems_for]\n\
         \"b:test\" = [\"linux-x64\", \"macos-arm64\"]\n",
    ));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    let runs = runs_of(&h);
    let shape: Vec<(Option<&str>, Vec<&str>)> = runs
        .iter()
        .map(|r| {
            (
                r.system.as_deref(),
                r.checks.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        [
            (Some("linux-x64"), vec!["a:test", "b:test"]),
            (Some("macos-arm64"), vec!["b:test"])
        ]
    );
    // This host is linux-x64: it runs that run alone, and the other stays
    // open for an executor of its system.
    assert_eq!(runs[0].state, sluice_core::records::RunState::Closed);
    assert_eq!(
        runs[0].ended.as_ref().map(|e| e.verdict()),
        Some(sluice_core::records::RunVerdict::Passed)
    );
    assert_eq!(runs[1].state, sluice_core::records::RunState::Open);
    let req = &h.w().requests()[0];
    assert_eq!(req.system.as_deref(), Some("linux-x64"));
    assert_eq!(req.required, ["a:test", "b:test"]);
}

/// satisfies: `a-pass-on-one-system-never-stands-for-another`,
/// `a-run-is-taken-only-by-its-system-and-a-listed-key`,
/// `a-run-past-its-time-limit-ends-and-reads-as-failed`: a run no live
/// executor of its system takes reads its combination as not passed at the
/// time limit, with nobody blamed, and each result names the system it ran on.
#[test]
fn a_run_no_executor_takes_reads_as_not_passed_at_the_time_limit() {
    let h = Harness::new(&systems_policy(
        "systems = [\"linux-x64\", \"macos-arm64\"]\n",
    ));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    // A pass on linux-x64 stands for nothing on macos-arm64.
    assert_eq!(h.sub(one).state, State::Testing);
    let s = h.sluice();
    h.w().advance(chrono::Duration::minutes(21));
    for _ in 0..4 {
        s.step(BRANCH).unwrap();
    }
    // Not passed, nobody blamed and no check failed; the macos-arm64 run's
    // checks say no host that may take it was live, and the submission
    // stays queued, formed again.
    let sub = h.sub(one);
    assert_ne!(sub.state, State::Failed);
    assert!(sub.failed.is_empty(), "{:?}", sub.failed);
    let events = h.events();
    assert!(!events.iter().any(|e| matches!(e, Event::Blamed { .. })));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Ended { system: Some(s), why: Some(w), .. }
            if s == "macos-arm64" && w == "no host that may take it was live"
    )));
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Result { result, .. } if result == "not passed")));
    assert!(h.w().delivered().is_empty());
    // Each result names the system it ran on.
    assert!(results(&h)
        .iter()
        .all(|l| l.system.as_deref() == Some("linux-x64")));
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// `a-policy-lists-where-a-check-may-run@840893b4924b`, run-claims' "No
/// pool where the checks may run has a runner": a run needs `macos-arm64`,
/// `[runs_on]` keeps its checks to `github`, which has no runner for
/// `macos-arm64`, and this host, on macOS and signing as a signer the gate
/// trusts, may not run them. The run stays open, and at the branch's
/// `timeout` ends with no outcome, the combination not passed and nobody
/// blamed. With no `[runs_on]`, the host runs it.
#[test]
fn a_run_no_pool_of_its_places_runs_reads_as_not_passed_at_the_time_limit() {
    let signed = |place: &str| {
        let p = systems_policy(
            "systems = [\"macos-arm64\"]\ntrust = [\"box\", \"forge\"]\nremote = \"origin\"\n",
        ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
             \n[signers.forge]\n\
             github = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
             \n[pools.github]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
             signer = \"forge\"\nrunners = { linux-x64 = \"ubuntu-24.04\" }\n"
            + place;
        let h = Harness::new(&p).as_peer(sluice_core::Peer {
            name: "box".into(),
            signer: Some("box".into()),
            ..sluice_core::Peer::default()
        });
        h.w().signs_as("box");
        h.w().platform("macos", "aarch64");
        h
    };
    let h = signed("\n[runs_on]\n\"a:test\" = [\"github\"]\n\"b:test\" = [\"github\"]\n");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    let runs = runs_of(&h);
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0].state, sluice_core::records::RunState::Open);
    assert!(runs[0].no_executor, "no host or pool may take it");
    assert_eq!(h.sub(one).state, State::Testing);
    let s = h.sluice();
    h.w().advance(chrono::Duration::minutes(21));
    for _ in 0..4 {
        s.step(BRANCH).unwrap();
    }
    let sub = h.sub(one);
    assert_ne!(sub.state, State::Failed);
    assert!(sub.failed.is_empty(), "{:?}", sub.failed);
    let events = h.events();
    assert!(!events.iter().any(|e| matches!(e, Event::Blamed { .. })));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Ended { system: Some(s), why: Some(w), .. }
            if s == "macos-arm64" && w == "no host that may take it was live"
    )));
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Result { result, .. } if result == "not passed")));
    assert!(h.w().requests().is_empty(), "{:?}", h.w().requests());
    assert!(h.w().launches().is_empty(), "{:?}", h.w().launches());

    // With no [runs_on], this host runs it.
    let h = signed("");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    assert_eq!(h.w().requests()[0].system.as_deref(), Some("macos-arm64"));
}

/// satisfies: `a-pass-on-one-system-never-stands-for-another`: a check with
/// no system named takes a pass from the host it ran on.
#[test]
fn a_check_with_no_system_named_takes_a_pass_from_the_host_it_ran_on() {
    let h = Harness::new(&systems_policy(""));
    h.w().platform("macos", "aarch64");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().requests()[0].system, None);
    assert!(results(&h)
        .iter()
        .all(|l| l.system.as_deref() == Some("macos-arm64")));
}

/// satisfies: `a-keys-results-are-weighed-only-under-one-grant`,
/// `a-flaky-key-reads-as-the-policy-says-whatever-came-first`: a submission
/// blamed for `a:test`'s fail under one grant, submitted again where its
/// host's runs are under another, where `a:test` passes, lands with no
/// flake named on a branch with `flaky = "fail"`.
#[test]
fn a_fail_under_another_grant_is_never_weighed_against_a_pass() {
    let h = Harness::new(&policy(false, "fail", 4));
    h.w().flaky("a:test", &[Outcome::Fail, Outcome::Pass]);
    h.w().grant(Some("g1"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(first).state, State::Failed);

    h.w().grant(Some("g2"));
    let again = h.submit("unit/a");
    h.settle();
    let sub = h.sub(again);
    assert_eq!(sub.state, State::Landed, "{sub:?}");
    assert!(sub.failed.iter().all(|f| f.flaky.is_none()), "{sub:?}");
    // One key, its fail and its pass each under its own grant.
    let a: Vec<(Outcome, Option<String>, String)> = results(&h)
        .into_iter()
        .filter(|l| l.task == "a:test")
        .map(|l| (l.outcome, l.executor.and_then(|e| e.grant), l.hash))
        .collect();
    assert_eq!(a.len(), 2, "{a:?}");
    assert_eq!(a[0].2, a[1].2, "one key");
    assert_eq!(
        (a[0].0, a[0].1.as_deref(), a[1].0, a[1].1.as_deref()),
        (Outcome::Fail, Some("g1"), Outcome::Pass, Some("g2"))
    );
}

/// A bolt that reads a key with a pass and a fail as `flaky` says, whose
/// gate holds `a:live` too, which reads `a/`, is never cached, and ends its
/// next runs in `outcomes`.
fn with_a_live_check(flaky: &str, outcomes: &[Outcome]) -> Harness {
    let h = Harness::new(&policy(false, flaky, 4));
    h.w().task("a:live", "a/");
    h.w().never_caches("a:live");
    h.w().flaky("a:live", outcomes);
    h
}

/// Each result of `a:live`: its outcome, its commit and its key.
fn live_results(h: &Harness) -> Vec<(Outcome, sluice_seams::Rev, String)> {
    results(h)
        .into_iter()
        .filter(|l| l.task == "a:live")
        .map(|l| (l.outcome, l.combination, l.hash))
        .collect()
}

/// satisfies: `a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`,
/// `a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`: a
/// never cached check that failed on one combination and passes on another
/// under the same key lands, with no flake named; the same commit submitted
/// again, where it passes, reads flaky.
#[test]
fn a_never_cached_check_that_failed_on_another_commit_is_not_flaky() {
    let h = with_a_live_check("fail", &[Outcome::Fail, Outcome::Pass]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(first).state, State::Failed);
    h.work(
        "unit/b",
        "agent-b",
        &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
    );
    let second = h.submit("unit/b");
    h.settle();
    let sub = h.sub(second);
    assert_eq!(sub.state, State::Landed, "{sub:?}");
    for id in [first, second] {
        assert!(h.sub(id).failed.iter().all(|f| f.flaky.is_none()));
    }
    let live = live_results(&h);
    assert_eq!(live.len(), 2, "{live:?}");
    assert_eq!((live[0].0, live[1].0), (Outcome::Fail, Outcome::Pass));
    assert_ne!(live[0].1, live[1].1, "two commits");
    assert_eq!(live[0].2, live[1].2, "one key");

    let h = with_a_live_check("fail", &[Outcome::Fail, Outcome::Pass]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    let again = h.submit("unit/a");
    h.settle();
    let live = live_results(&h);
    assert_eq!((live[0].0, live[1].0), (Outcome::Fail, Outcome::Pass));
    assert_eq!(live[0].1, live[1].1, "one commit");
    let sub = h.sub(again);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let f = sub.failed.iter().find(|f| f.task == "a:live");
    let k = f.and_then(|f| f.flaky.as_ref()).expect("read as flaky");
    assert_eq!((k.here, k.other.outcome), (Outcome::Pass, Outcome::Fail));
}

/// satisfies: `a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`:
/// under `flaky = "pass"`, a never cached check's fail is blamed though it
/// passed on another combination under the same key.
#[test]
fn a_never_cached_checks_pass_on_another_commit_saves_no_fail() {
    let h = with_a_live_check("pass", &[Outcome::Pass, Outcome::Fail]);
    h.fails_with("b:test", "b/lib", "bad");
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("a2")), ("b/lib", Some("bad"))],
    );
    let first = h.submit("unit/a");
    h.settle();
    let failed: Vec<String> = h.sub(first).failed.into_iter().map(|f| f.task).collect();
    assert_eq!(failed, ["b:test"], "its a:live passed");

    h.work("unit/b", "agent-b", &[("a/lib", Some("a2"))]);
    let second = h.submit("unit/b");
    h.settle();
    let sub = h.sub(second);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let failed: Vec<&str> = sub.failed.iter().map(|f| f.task.as_str()).collect();
    assert_eq!(failed, ["a:live"]);
    let live = live_results(&h);
    assert_eq!((live[0].0, live[1].0), (Outcome::Pass, Outcome::Fail));
    assert_eq!(live[0].2, live[1].2, "one key");
}

/// satisfies: `a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`,
/// `a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`:
/// under `flaky = "pass"`, `main`'s candidate that fails a never cached
/// check fails, though the bolt's run passed it under the same key; the same
/// commit that then passes it holds both, and reads as `main`'s policy says.
#[test]
fn a_never_cached_checks_pass_on_another_branch_saves_no_fail() {
    for (flaky, lands) in [("pass", true), ("fail", false)] {
        let main_policy = format!(
            "{}\n[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\nbatch = false\n\
             flaky = \"{flaky}\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
            policy(false, "fail", 4)
        );
        let h = with_a_live_check("fail", &[Outcome::Pass, Outcome::Fail, Outcome::Pass]);
        h.w().init(
            "main",
            &[
                (".config/sluice.toml", &main_policy),
                ("a/lib", "a1"),
                ("b/lib", "b1"),
                ("c/lib", "c1"),
            ],
        );
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let one = h.submit("unit/a");
        h.settle();
        assert_eq!(h.sub(one).state, State::Landed, "it passed on the bolt");

        let before = h.w().tip("main");
        let head = h.w().work(&before, &[("a/lib", Some("a2"))]);
        h.w().session("unit/m", "agent-m", &head);
        let s = h.sluice();
        let submit = || {
            s.submit(&sluice_core::SubmitRequest {
                head: sluice_core::SubmitHead::Worktree("unit/m".into()),
                branch: "main".into(),
                after: vec![],
                priority: 0,
                subject: None,
                trace: None,
                drive: None,
            })
            .unwrap()
            .unwrap();
            for _ in 0..6 {
                s.step("main").unwrap();
            }
        };
        submit();
        assert_eq!(h.w().tip("main"), before, "its fail stands");
        let live = live_results(&h);
        assert_eq!((live[0].0, live[1].0), (Outcome::Pass, Outcome::Fail));
        assert_ne!(live[0].1, live[1].1, "two commits");
        assert_eq!(live[0].2, live[1].2, "one key");

        submit();
        let live = live_results(&h);
        assert_eq!(live.len(), 3, "{live:?}");
        assert_eq!((live[2].0, &live[2].1), (Outcome::Pass, &live[1].1));
        assert_eq!(h.w().tip("main") != before, lands, "flaky = {flaky}");
    }
}

/// satisfies: `a-result-belongs-to-its-key-and-its-system`,
/// `a-signers-run-records-are-only-added-to`: a bolt's passes, recorded
/// under their keys, still count for `main`'s gate once the bolt landed and
/// was removed: `main`'s combination, whose tree gives each check the same
/// key, replays them with nothing run, and the results log still holds the
/// bolt's runs.
#[test]
fn a_removed_branchs_results_still_count() {
    let h = Harness::bolt();
    let main_policy = format!(
        "{}\n[branches.main]\nrequire = [\"#gate\"]\nparallel = 4\nbatch = false\n\
         flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
        policy(false, "fail", 4)
    );
    h.w().init(
        "main",
        &[
            (".config/sluice.toml", &main_policy),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
            ("c/lib", "c1"),
        ],
    );
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let ran = h.w().observed().len();
    let bolts: Vec<ResultLine> = results(&h)
        .into_iter()
        .filter(|l| l.branch == BRANCH && l.kind == ResultKind::Ran)
        .collect();
    assert!(!bolts.is_empty());

    // The bolt lands onto main, and is removed.
    let before = h.w().tip("main");
    let head = h.w().work(&before, &[("a/lib", Some("a2"))]);
    h.w().delete_branch(BRANCH);
    h.w().session("unit/m", "agent-m", &head);
    let s = h.sluice();
    let two = s
        .submit(&sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/m".into()),
            branch: "main".into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id;
    for _ in 0..6 {
        s.step("main").unwrap();
    }
    assert_ne!(h.w().tip("main"), before, "#{two} landed on main");
    // Nothing ran again: main's gate counted the bolt's passes.
    assert_eq!(h.w().observed().len(), ran);
    let r = results(&h);
    let replays: Vec<&ResultLine> = r.iter().filter(|l| l.branch == "main").collect();
    assert!(!replays.is_empty());
    assert!(replays.iter().all(|l| l.kind == ResultKind::Replayed));
    // The bolt's runs stay in the log.
    for b in &bolts {
        assert!(r.contains(b), "{b:?} is gone from the results log");
    }
}
