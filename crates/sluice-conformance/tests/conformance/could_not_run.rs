//! A run that did not judge its check: no outcome, nothing under its
//! key, and the check runs again
//! (`a-check-the-run-did-not-judge-has-no-outcome`).

use crate::stored;
use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{Event, ResultLine, State};
use sluice_seams::{Decided, Outcome, Progress, RunOutcome, RunReport};

fn results(h: &Harness) -> Vec<ResultLine> {
    sluice_core::records::parse_lines(h.w().results_log().as_bytes()).unwrap()
}

/// The checks each lost run left not run, in order.
fn not_run_events(h: &Harness) -> Vec<Vec<(String, String)>> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Lost { not_run, .. } if !not_run.is_empty() => {
                Some(not_run.into_iter().map(|n| (n.task, n.reason)).collect())
            }
            _ => None,
        })
        .collect()
}

/// The bolt policy with `[tests]` holding `line`.
fn with_tests(line: &str) -> String {
    policy(false, "fail", 4).replace(
        "runner = \"fake\"\n",
        &format!("runner = \"fake\"\n{line}\n"),
    )
}

/// What a `[tests] not_run` exit says of a check that could not run.
const NOT_RUN: &str = "exited 77, which [tests] not_run names: it could not run here";

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`
#[test]
fn a_check_that_could_not_run_records_nothing_and_runs_again() {
    let h = Harness::bolt();
    h.w().cannot_run("a:test", Some("the engine is down"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..8 {
        if !not_run_events(&h).is_empty() {
            break;
        }
        h.step();
    }
    assert_eq!(
        not_run_events(&h),
        [vec![(
            "a:test".to_string(),
            "the engine is down".to_string()
        )]]
    );
    assert!(results(&h).iter().all(|r| r.task != "a:test"));
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    // The run keeps every other check's outcome, and a follow-up holds the
    // check that could not run, alone.
    let runs = h.doc().candidates[0].runs.clone();
    let ended = runs[0].ended.as_ref().expect("the run ended");
    assert_eq!(
        ended.outcomes.get("b:test"),
        Some(&sluice_core::records::CheckOutcome::Passed)
    );
    assert_eq!(runs[1].follows, Some(0));
    assert_eq!(runs[1].checks, ["a:test"]);

    h.w().cannot_run("a:test", None);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(results(&h)
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Pass));
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`,
/// `only-the-culprits-session-is-told-of-a-failure`
#[test]
fn checks_that_could_not_run_three_runs_in_a_row_are_blamed_with_why() {
    let h = Harness::bolt();
    h.w().cannot_run("a:test", Some("the engine is down"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.w().started().len(), 3);
    assert_eq!(not_run_events(&h).len(), 2);
    let failed = &h.sub(one).failed;
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].task, "a:test");
    assert!(failed[0].hash.is_empty(), "no key: it has no result");
    assert_eq!(failed[0].not_run.as_deref(), Some("the engine is down"));
    match &h.delivered_to("agent-a")[0].decided {
        Decided::Failed { failed, .. } => assert_eq!(failed, &vec!["a:test".to_string()]),
        other => panic!("delivered {other:?}"),
    }
    assert!(results(&h).iter().all(|r| r.task != "a:test"));
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`
#[test]
fn a_check_that_failed_beside_one_that_could_not_run_fails_as_before() {
    let h = Harness::bolt();
    h.fails_with("a:test", "a/lib", "broken");
    h.w().cannot_run("b:test", Some("the engine is down"));
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.w().started().len(), 1, "a fail of its own is a verdict");
    let failed = &h.sub(one).failed;
    let a = failed.iter().find(|f| f.task == "a:test").unwrap();
    assert!(!a.hash.is_empty() && a.not_run.is_none());
    let b = failed.iter().find(|f| f.task == "b:test").unwrap();
    assert_eq!(b.not_run.as_deref(), Some("the engine is down"));
    assert!(results(&h).iter().all(|r| r.task != "b:test"));
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`
#[test]
fn s43_a_session_run_whose_check_could_not_run_records_only_what_ran() {
    let h = Harness::bolt();
    let head = h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
    );
    h.w().cannot_run("b:test", Some(NOT_RUN));
    let (report, _) = h.session_run("unit/a");
    assert_eq!(report.not_run.len(), 1);
    assert_eq!(report.not_run[0].task, "b:test");
    let mine = |h: &Harness| -> Vec<ResultLine> {
        results(h)
            .into_iter()
            .filter(|r| r.combination == head)
            .collect()
    };
    assert!(mine(&h).iter().any(|r| r.task == "a:test"));
    assert!(mine(&h).iter().all(|r| r.task != "b:test"));
    let places = h.sluice().session_places().unwrap();
    let last = places
        .iter()
        .find_map(|p| p.last_result.clone())
        .expect("the run's last result is kept");
    assert_eq!(last.outcome, RunOutcome::NotRun);

    // The next run of the same head passes, and the key reads passed.
    h.w().cannot_run("b:test", None);
    let (report, _) = h.session_run("unit/a");
    assert!(report.not_run.is_empty());
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a command's run
/// is held to no exit by which a check says it could not run.
#[test]
fn a_command_run_is_held_to_no_not_run_exit() {
    let h = Harness::new(&with_tests("not_run = [77]"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let (report, _) = h.session_exec("unit/a", Some("true"));
    assert!(report.not_run.is_empty());
    let asked = h.requests().pop().expect("the command ran");
    assert!(!asked.tests.contains_key("not_run"));
}

/// satisfies: `sluice-runs-no-readiness-command`: a policy that names a
/// readiness command is tested once and lands, with no start refused.
#[test]
fn a_policy_naming_ready_is_tested_once_and_lands() {
    let h = Harness::new(&with_tests("ready = \"false\""));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().started().len(), 1, "no start was refused");
}

/// satisfies: `a-flaky-key-reads-as-the-policy-says-whatever-came-first`,
/// `a-result-belongs-to-its-key-and-its-system`: a key that holds a fail an
/// earlier release set aside and a pass reads flaky, as one no set-aside ever
/// named does: the same head fails as flaky, naming the fail its pass
/// contradicts, and the fail's line stays. The seams read no set-aside
/// at all.
#[test]
fn an_earlier_releases_set_aside_is_read_by_nothing() {
    let h = Harness::bolt();
    h.w().flaky("a:test", &[Outcome::Fail, Outcome::Pass]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Failed);
    let fail = results(&h)
        .into_iter()
        .find(|r| r.task == "a:test" && r.outcome == Outcome::Fail)
        .unwrap();
    let two = h.submit("unit/a");
    h.settle();
    let sub = h.sub(two);
    assert_eq!(sub.state, State::Failed, "the key reads flaky");
    let flaky = sub
        .failed
        .iter()
        .find_map(|f| f.flaky.as_ref())
        .expect("read flaky");
    assert_eq!(flaky.here, Outcome::Pass, "{flaky:?}");
    assert_eq!(
        (flaky.other.outcome, flaky.other.at.as_str()),
        (Outcome::Fail, fail.at.as_str()),
        "the fail it contradicts: {flaky:?}"
    );
    assert!(results(&h).contains(&fail), "the fail's line stays");
}

/// The bolt policy, its runs asking for the container engine.
fn docker() -> String {
    policy(false, "fail", 4) + "\n[executor]\ndocker = true\n"
}

/// What the fake's look at a host whose engine has gone says.
const GONE: &str = "no container engine answers: /var/run/docker.sock refused the connection";

/// What a check that did not pass after the engine went is left with.
fn engine_gone() -> String {
    stored(&format!("after the run, {GONE}"))
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a check that failed after
/// the engine went has no outcome and a pass stands; once the engine answers
/// again, a fail after which it still answers is recorded and blamed.
#[test]
fn a_check_failed_after_the_engine_went_has_no_outcome_and_a_pass_stands() {
    let h = Harness::new(&docker());
    h.w().hold_runs(true);
    h.fails_with("a:test", "a/lib", "broken");
    let head = h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/a");
    h.step();
    assert_eq!(h.w().started().len(), 1);
    h.w().engine_unmet(Some(GONE));
    h.w().complete_all();
    h.step();
    assert_eq!(
        not_run_events(&h),
        [vec![("a:test".to_string(), engine_gone())]]
    );
    let c = h.w().started()[0].clone();
    let mine: Vec<ResultLine> = results(&h)
        .into_iter()
        .filter(|r| r.combination == c)
        .collect();
    assert!(mine
        .iter()
        .any(|r| r.task == "b:test" && r.outcome == Outcome::Pass));
    assert!(mine.iter().all(|r| r.task != "a:test"), "{mine:?}");
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");

    // The engine answers again: the combination is tested again, and its
    // fail, after which the engine still answers, is recorded and blamed.
    h.w().engine_unmet(None);
    h.w().hold_runs(false);
    h.settle();
    assert_eq!(h.w().started().len(), 2);
    assert_eq!(h.sub(one).state, State::Failed);
    let a = h
        .sub(one)
        .failed
        .into_iter()
        .find(|f| f.task == "a:test")
        .unwrap();
    assert!(!a.hash.is_empty() && a.not_run.is_none(), "{a:?}");
    assert!(results(&h)
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Fail));
    assert_ne!(head, c);
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// run whose checks all passed never looks at the engine.
#[test]
fn a_run_whose_checks_all_passed_never_looks_at_the_engine() {
    let h = Harness::new(&docker());
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let looked = h.w().engine_looks().len();
    h.w().engine_unmet(Some(GONE));
    h.w().complete_all();
    h.step();
    assert_eq!(h.w().engine_looks().len(), looked, "no look after a pass");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`,
/// `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a run its time
/// limit ended never looks at the engine.
#[test]
fn a_run_its_time_limit_ended_never_looks_at_the_engine() {
    let h = Harness::new(&docker());
    h.w().hold_runs(true);
    h.w().hangs("a:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("slow"))]);
    let one = h.submit("unit/a");
    h.step();
    let looked = h.w().engine_looks().len();
    h.w().engine_unmet(Some(GONE));
    h.w().complete_all();
    h.step();
    assert_eq!(h.w().engine_looks().len(), looked, "no look after a cut");
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.sub(one).result.as_deref(), Some("timed out"));
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`,
/// `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`:
/// a session's run of the checks that failed after the engine went records no
/// fail, and a command's fail is its own.
#[test]
fn a_session_run_failed_after_the_engine_went_records_no_fail() {
    let h = Harness::new(&docker());
    h.fails_with("a:test", "a/lib", "broken");
    let head = h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    h.w().engine_unmet(Some(GONE));
    let (report, _) = h.session_run("unit/a");
    assert_eq!(report.not_run.len(), 1, "{report:?}");
    assert_eq!(report.not_run[0].task, "a:test");
    assert_eq!(report.not_run[0].reason, format!("after the run, {GONE}"));
    let mine: Vec<ResultLine> = results(&h)
        .into_iter()
        .filter(|r| r.combination == head)
        .collect();
    assert!(mine.iter().any(|r| r.task == "b:test"));
    assert!(mine.iter().all(|r| r.task != "a:test"), "{mine:?}");

    // A command's fail is its own, whatever the host lacks.
    let looked = h.w().engine_looks().len();
    h.fails_with("false", "a/lib", "broken");
    let (report, _) = h.session_exec("unit/a", Some("false"));
    assert!(report.not_run.is_empty(), "{report:?}");
    assert_eq!(
        report
            .tasks
            .iter()
            .map(|t| (t.task.as_str(), t.outcome))
            .collect::<Vec<_>>(),
        [("false", Outcome::Fail)]
    );
    assert_eq!(h.w().engine_looks().len(), looked, "never looked at");
}

/// The systems a Nix-managed host runs, as the link Nix keeps for the
/// active system names them.
const AAA: &str = "/nix/store/aaa-darwin-system";
const BBB: &str = "/nix/store/bbb-darwin-system";

/// What a check that did not pass in a run during which the host's system
/// moved from `from` to `to` is left with.
fn switched(from: &str, to: &str) -> String {
    format!("the host's system was switched during the run, from {from} to {to}")
}

/// Steps until `n` runs have started.
fn until_started(h: &Harness, n: usize) {
    for _ in 0..8 {
        if h.w().started().len() >= n {
            break;
        }
        h.step();
    }
    assert_eq!(h.w().started().len(), n, "runs started");
}

/// `a:test`, which fails, and `b:test`, which passes, submitted from
/// `unit/a` as one held run starts, on a host that runs the system
/// [`AAA`]; the switch to [`BBB`] and the run's end are the caller's.
fn one_run_on_aaa(h: &Harness) -> u64 {
    h.w().nix_system(Some(AAA));
    h.w().hold_runs(true);
    h.fails_with("a:test", "a/lib", "broken");
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/a");
    until_started(h, 1);
    one
}

/// The first run's switch to [`BBB`] and its end, read.
fn switch_and_end(h: &Harness) {
    h.w().nix_system(Some(BBB));
    h.w().complete_all();
    h.step();
}

/// The first combination's results.
fn first_results(h: &Harness) -> Vec<ResultLine> {
    let c = h.w().started()[0].clone();
    results(h)
        .into_iter()
        .filter(|r| r.combination == c)
        .collect()
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a check that failed in a
/// run during which the host's system was switched has no outcome and a pass
/// stands; once the system stands, its fail is recorded and blamed.
#[test]
fn a_check_failed_after_the_hosts_system_was_switched_has_no_outcome_and_a_pass_stands() {
    let h = Harness::new(&docker());
    let one = one_run_on_aaa(&h);
    switch_and_end(&h);
    assert_eq!(
        not_run_events(&h),
        [vec![("a:test".to_string(), stored(&switched(AAA, BBB)))]]
    );
    let mine = first_results(&h);
    assert!(mine
        .iter()
        .any(|r| r.task == "b:test" && r.outcome == Outcome::Pass));
    assert!(mine.iter().all(|r| r.task != "a:test"), "{mine:?}");
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");

    // The system stands: the combination is tested again, and its fail is
    // recorded and blamed.
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.w().started().len(), 2);
    assert_eq!(h.sub(one).state, State::Failed);
    let a = h
        .sub(one)
        .failed
        .into_iter()
        .find(|f| f.task == "a:test")
        .unwrap();
    assert!(!a.hash.is_empty() && a.not_run.is_none(), "{a:?}");
    assert!(results(&h)
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Fail));
    assert_eq!(h.delivered_to("agent-a").len(), 1, "blamed");
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`: a run
/// whose checks all passed never reads the system.
#[test]
fn a_run_whose_checks_all_passed_never_reads_the_system() {
    let h = Harness::bolt();
    h.w().nix_system(Some(AAA));
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    until_started(&h, 1);
    let looked = h.w().system_looks().len();
    switch_and_end(&h);
    assert_eq!(h.w().system_looks().len(), looked, "no read after a pass");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`,
/// `a-run-the-hosts-system-switched-under-has-no-outcome`: a run its time
/// limit ended never reads the system.
#[test]
fn a_run_its_time_limit_ended_never_reads_the_system() {
    let h = Harness::bolt();
    h.w().nix_system(Some(AAA));
    h.w().hold_runs(true);
    h.w().hangs("a:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("slow"))]);
    let one = h.submit("unit/a");
    until_started(&h, 1);
    let looked = h.w().system_looks().len();
    switch_and_end(&h);
    assert_eq!(h.w().system_looks().len(), looked, "no read after a cut");
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.sub(one).result.as_deref(), Some("timed out"));
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`: a
/// switch is read whether or not the policy asks for an engine.
#[test]
fn a_switch_is_read_whatever_the_policy_asks_of_the_host() {
    let h = Harness::bolt();
    let one = one_run_on_aaa(&h);
    switch_and_end(&h);
    assert_eq!(
        not_run_events(&h),
        [vec![("a:test".to_string(), stored(&switched(AAA, BBB)))]]
    );
    assert!(first_results(&h).iter().all(|r| r.task != "a:test"));
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    assert!(h.w().engine_looks().is_empty(), "no engine asked");
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`,
/// `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a switch and an
/// engine gone name the switch.
#[test]
fn a_switch_and_an_engine_gone_name_the_switch() {
    let h = Harness::new(&docker());
    let one = one_run_on_aaa(&h);
    let looked = h.w().engine_looks().len();
    h.w().engine_unmet(Some(GONE));
    switch_and_end(&h);
    assert_eq!(
        not_run_events(&h),
        [vec![("a:test".to_string(), stored(&switched(AAA, BBB)))]]
    );
    // The one look is the one before the run again is claimed, which
    // finds the engine gone and claims nothing; none follows the run.
    assert_eq!(
        h.w().engine_looks().len(),
        looked + 1,
        "the engine not looked at after the run"
    );
    assert_eq!(h.w().started().len(), 1, "no run again while it is gone");
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`: a host
/// whose system Nix does not manage reads nothing and blames as before.
#[test]
fn a_host_nix_does_not_manage_reads_nothing_and_blames_as_before() {
    let h = Harness::bolt();
    h.w().nix_system(None);
    h.fails_with("a:test", "a/lib", "broken");
    h.work("unit/a", "agent-a", &[("a/lib", Some("broken"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.w().started().len(), 1, "a verdict, not a run again");
    assert!(not_run_events(&h).is_empty());
    assert_eq!(h.sub(one).state, State::Failed);
    let failed = &h.sub(one).failed;
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].task, "a:test");
    assert!(!failed[0].hash.is_empty() && failed[0].not_run.is_none());
    assert!(results(&h)
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Fail));
    assert_eq!(h.delivered_to("agent-a").len(), 1, "blamed");
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`: a
/// switched run is tested again in a new checkout once its own is released.
#[test]
fn a_switched_run_is_tested_again_in_a_new_checkout_once_its_own_is_released() {
    let h = Harness::bolt();
    one_run_on_aaa(&h);
    let broken = h.w().live_at_each_start()[0].0.clone();
    switch_and_end(&h);
    assert_eq!(not_run_events(&h).len(), 1);
    until_started(&h, 2);
    let (again, live) = h.w().live_at_each_start()[1].clone();
    assert_ne!(again, broken, "tested again in another checkout");
    assert!(
        !live.contains(&broken),
        "{broken} released before the run again started: {live:?}"
    );
    assert!(h.w().released_places().contains(&broken));
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`,
/// `a-failed-release-holds-its-place-and-never-its-branch`,
/// `a-host-claims-no-run-while-a-place-it-left-stands`: a switched run whose
/// release fails is tested again in a new checkout.
#[test]
fn a_switched_run_whose_release_fails_is_tested_again_in_a_new_checkout() {
    let h = Harness::bolt();
    one_run_on_aaa(&h);
    let broken = h.w().live_at_each_start()[0].0.clone();
    h.w().fail_next_release();
    switch_and_end(&h);
    until_started(&h, 2);
    let held = h.sluice().status(BRANCH).unwrap().failed_releases;
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].place, broken);
    assert!(held[0].failed.contains("failed"), "{held:?}");
    assert!(h.w().live_places().contains(&broken), "held");
    let again = h.w().live_at_each_start()[1].0.clone();
    assert_ne!(again, broken, "tested again in another checkout");
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`,
/// `only-the-culprits-session-is-told-of-a-failure`: a host that keeps
/// switching blames, with why, after three runs.
#[test]
fn a_host_that_keeps_switching_blames_with_why_after_three_runs() {
    let h = Harness::bolt();
    let one = one_run_on_aaa(&h);
    for (n, to) in [(1, BBB), (2, AAA), (3, BBB)] {
        until_started(&h, n);
        h.w().nix_system(Some(to));
        h.w().complete_all();
        h.step();
    }
    h.w().hold_runs(false);
    h.settle();
    assert_eq!(h.w().started().len(), 3);
    assert_eq!(h.sub(one).state, State::Failed);
    let a = h
        .sub(one)
        .failed
        .into_iter()
        .find(|f| f.task == "a:test")
        .unwrap();
    assert!(a.hash.is_empty(), "no key: it has no result");
    assert_eq!(
        a.not_run.as_deref(),
        Some(stored(&switched(AAA, BBB)).as_str())
    );
    match &h.delivered_to("agent-a")[0].decided {
        Decided::Failed { failed, .. } => assert!(failed.contains(&"a:test".to_string())),
        other => panic!("delivered {other:?}"),
    }
    assert!(results(&h).iter().all(|r| r.task != "a:test"));
}

/// A session run of the checks, or of `command`, as the harness's own,
/// the host's system switched to `to` while it runs.
fn session_exec_switched(
    h: &Harness,
    worktree: &str,
    command: Option<&str>,
    to: &str,
) -> RunReport {
    let s = h.sluice();
    let place = h.place(worktree);
    let plan = s.session_plan(BRANCH).unwrap().expect("managed");
    let session = s.seams().driver.session(&place).unwrap();
    let work = s.session_work(&plan, &session, command).unwrap();
    let started = s
        .start_session(
            &plan,
            &place,
            &session.head,
            &work,
            sluice_conformance::shared::session_part(&s),
        )
        .unwrap();
    h.w().nix_system(Some(to));
    let report = match s.seams().tests.progress(&started.run).unwrap() {
        Progress::Finished(r) => r,
        other => panic!("{other:?}"),
    };
    let finished = s
        .finish_session(&plan, &session, &started, command.is_some(), &report)
        .unwrap();
    assert_eq!(finished.unkept, None, "its result is kept");
    finished.report
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`,
/// `a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`:
/// a session's run of the checks that failed after a switch records no fail,
/// and a command's fail is its own.
#[test]
fn a_session_run_failed_after_a_switch_records_no_fail() {
    let h = Harness::bolt();
    h.w().nix_system(Some(AAA));
    h.fails_with("a:test", "a/lib", "broken");
    let head = h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    let report = session_exec_switched(&h, "unit/a", None, BBB);
    assert_eq!(report.not_run.len(), 1, "{report:?}");
    assert_eq!(report.not_run[0].task, "a:test");
    assert_eq!(report.not_run[0].reason, switched(AAA, BBB));
    let mine: Vec<ResultLine> = results(&h)
        .into_iter()
        .filter(|r| r.combination == head)
        .collect();
    assert!(mine.iter().any(|r| r.task == "b:test"));
    assert!(mine.iter().all(|r| r.task != "a:test"), "{mine:?}");

    // A command's fail is its own, whatever became of the host.
    let looked = h.w().system_looks().len();
    h.fails_with("false", "a/lib", "broken");
    let report = session_exec_switched(&h, "unit/a", Some("false"), AAA);
    assert!(report.not_run.is_empty(), "{report:?}");
    assert_eq!(
        report
            .tasks
            .iter()
            .map(|t| (t.task.as_str(), t.outcome))
            .collect::<Vec<_>>(),
        [("false", Outcome::Fail)]
    );
    assert_eq!(h.w().system_looks().len(), looked, "never read");
}

/// What the fake's sandbox reports refusing a run.
const REFUSED: &str = "sluice's sandbox refused the run network-outbound \
                       /private/var/run/mDNSResponder (a name lookup, by bun)";

/// `a:test`, which fails, and `b:test`, which passes, submitted from
/// `unit/a` as one held run starts; what the run is refused and its end
/// are the caller's.
fn one_held_run(h: &Harness) -> u64 {
    h.w().hold_runs(true);
    h.fails_with("a:test", "a/lib", "broken");
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/a");
    until_started(h, 1);
    one
}

/// What the run's `detail` lines say the sandbox refused it.
fn refused_said(h: &Harness) -> Vec<Option<String>> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Detail { refused, .. } => Some(refused),
            _ => None,
        })
        .collect()
}

/// satisfies: `a-fail-stands-whatever-the-sandbox-refused`,
/// `a-refusal-is-read-from-the-executors-own-report`: a check that failed in
/// a refused run is a fail that names the refusal, and is blamed.
#[test]
fn a_check_failed_in_a_refused_run_is_a_fail_that_names_the_refusal() {
    let h = Harness::bolt();
    let one = one_held_run(&h);
    h.w().refuses(Some(REFUSED));
    h.w().complete_all();
    h.settle();
    assert!(not_run_events(&h).is_empty(), "{:?}", not_run_events(&h));
    assert_eq!(h.w().started().len(), 1, "a verdict, not a run again");
    let mine = first_results(&h);
    assert!(mine
        .iter()
        .any(|r| r.task == "b:test" && r.outcome == Outcome::Pass));
    assert!(mine
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Fail));
    assert_eq!(h.sub(one).state, State::Failed);
    let a = h
        .sub(one)
        .failed
        .into_iter()
        .find(|f| f.task == "a:test")
        .unwrap();
    assert!(!a.hash.is_empty() && a.not_run.is_none(), "{a:?}");
    assert_eq!(h.delivered_to("agent-a").len(), 1, "blamed");
    assert_eq!(refused_said(&h), [Some(stored(REFUSED))]);
}

/// satisfies: `a-refusal-is-read-from-the-executors-own-report`,
/// `a-run-past-its-time-limit-ends-and-reads-as-failed`: a run that passed,
/// or that its time limit ended, never reads its refusals.
#[test]
fn a_run_that_passed_or_timed_out_never_reads_its_refusals() {
    let h = Harness::bolt();
    h.w().refuses(Some(REFUSED));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h.w().refusal_looks().is_empty(), "no read after a pass");

    let h = Harness::bolt();
    h.w().refuses(Some(REFUSED));
    h.w().hold_runs(true);
    h.w().hangs("a:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("slow"))]);
    let one = h.submit("unit/a");
    until_started(&h, 1);
    h.w().complete_all();
    h.step();
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.sub(one).result.as_deref(), Some("timed out"));
    assert!(h.w().refusal_looks().is_empty(), "no read after a cut");
}

/// satisfies: `a-run-the-hosts-system-switched-under-has-no-outcome`,
/// `a-refusal-is-read-from-the-executors-own-report`: a switch and a refusal
/// name the switch.
#[test]
fn a_switch_and_a_refusal_name_the_switch() {
    let h = Harness::bolt();
    let one = one_run_on_aaa(&h);
    h.w().refuses(Some(REFUSED));
    switch_and_end(&h);
    assert_eq!(
        not_run_events(&h),
        [vec![("a:test".to_string(), stored(&switched(AAA, BBB)))]]
    );
    assert!(h.w().refusal_looks().is_empty(), "the refusals not read");
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`,
/// `a-refusal-is-read-from-the-executors-own-report`: a refusal and an engine
/// gone name the engine.
#[test]
fn a_refusal_and_an_engine_gone_name_the_engine() {
    let h = Harness::new(&docker());
    let one = one_held_run(&h);
    let looked = h.w().engine_looks().len();
    h.w().engine_unmet(Some(GONE));
    h.w().refuses(Some(REFUSED));
    h.w().complete_all();
    h.step();
    assert_eq!(
        not_run_events(&h),
        [vec![("a:test".to_string(), engine_gone())]]
    );
    assert_eq!(h.w().refusal_looks().len(), 1);
    assert!(
        h.w().engine_looks().len() > looked,
        "the engine looked at after the run"
    );
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
}

/// satisfies: `a-fail-stands-whatever-the-sandbox-refused`,
/// `a-refusal-is-read-from-the-executors-own-report`: a session's run that
/// its executor refused something records its fail, and a command's run is
/// never read for what its executor refused it.
#[test]
fn a_session_run_refused_something_records_its_fail() {
    let h = Harness::bolt();
    h.fails_with("a:test", "a/lib", "broken");
    let head = h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    h.w().refuses(Some(REFUSED));
    let (report, _) = h.session_run("unit/a");
    assert!(report.not_run.is_empty(), "{report:?}");
    assert_eq!(report.refused.as_deref(), Some(REFUSED));
    let mine: Vec<ResultLine> = results(&h)
        .into_iter()
        .filter(|r| r.combination == head)
        .collect();
    assert!(mine.iter().any(|r| r.task == "b:test"));
    assert!(mine
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Fail));

    // A command's run is never read for what its executor refused it.
    let looked = h.w().refusal_looks().len();
    h.fails_with("false", "a/lib", "broken");
    let (report, _) = h.session_exec("unit/a", Some("false"));
    assert!(report.not_run.is_empty(), "{report:?}");
    assert_eq!(
        report
            .tasks
            .iter()
            .map(|t| (t.task.as_str(), t.outcome))
            .collect::<Vec<_>>(),
        [("false", Outcome::Fail)]
    );
    assert_eq!(report.refused, None);
    assert_eq!(h.w().refusal_looks().len(), looked, "never read");
}

/// satisfies: `a-refusal-is-read-from-the-executors-own-report`: a run whose
/// refusals could not be read is read as before, and says so.
#[test]
fn a_run_whose_refusals_could_not_be_read_is_read_as_before_and_says_so() {
    let h = Harness::bolt();
    h.w().refusals_unread(Some("log: exited 1"));
    h.fails_with("a:test", "a/lib", "broken");
    h.work("unit/a", "agent-a", &[("a/lib", Some("broken"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.w().started().len(), 1, "a verdict, not a run again");
    assert!(not_run_events(&h).is_empty());
    assert_eq!(h.sub(one).state, State::Failed);
    assert!(results(&h)
        .iter()
        .any(|r| r.task == "a:test" && r.outcome == Outcome::Fail));
    assert_eq!(h.delivered_to("agent-a").len(), 1, "blamed");
    let said: Vec<Option<String>> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Detail {
                refusals_unread, ..
            } => Some(refusals_unread),
            _ => None,
        })
        .collect();
    assert_eq!(said, [Some("log: exited 1".to_string())]);
}
