//! A run's life, written in its branch's home before anything acts on it:
//! its five states, each act's proof, the limit from its own start,
//! follow-up runs, a change of lead, and a pool's run through the
//! same states.
//!
//! Two harnesses: [`signed`], a branch whose records are on its remote and
//! whose policy names `[signers.box]`, as `peers.rs` has it, and [`local`],
//! a branch in the host's own files.

use std::time::Duration;

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::records::{Candidate, CheckOutcome, Event, RunState, State, SystemRun};
use sluice_core::{Peer, Requester, Sluice};
use sluice_seams::Changes;

/// What a combination affects, read before a pool's job starts for it and
/// again as it lands.
#[path = "run_life/pool_reading.rs"]
mod pool_reading;

/// A branch whose records are on its remote, trusting the signer `box`.
#[allow(dead_code)]
fn signed() -> Harness {
    signed_with("")
}

/// [`signed`], its policy ending in `more`.
#[allow(dead_code)]
fn signed_with(more: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
        + more;
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// A branch in the host's own files.
fn local() -> Harness {
    Harness::bolt()
}

/// Instance `name` of the rig, on its own host, with a lease of five
/// minutes and a sign of life bound of two.
#[allow(dead_code)]
fn on<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// The branch's candidates, as its records hold them.
fn candidates(h: &Harness) -> Vec<Candidate> {
    h.doc().candidates
}

/// The runs of the candidate holding exactly `ids`.
fn runs_of(h: &Harness, ids: &[u64]) -> Vec<SystemRun> {
    candidates(h)
        .into_iter()
        .find(|c| c.submissions == ids)
        .map(|c| c.runs)
        .unwrap_or_default()
}

/// satisfies: `a-stopped-lead-loses-no-entry`: nothing acts on a run before
/// the state naming the act is written: a run whose host stopped after
/// starting its checks is found by the next round, and not started again.
#[test]
fn a_run_started_before_its_running_was_written_is_not_started_again() {
    let h = local();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.w().crash(Crash::AfterStart);
    assert!(h.sluice().step(BRANCH).is_err(), "the step stopped");
    let run = &runs_of(&h, &[one])[0];
    assert_eq!(run.state, RunState::Claimed);
    let place = run.place.clone().expect("its checkout named at the claim");
    assert_eq!(h.w().started().len(), 1, "its checks were started");
    let began = h.w().run_starts().pop();

    // The next round, minutes on, finds the supervisor's run.
    h.w().advance(chrono::Duration::minutes(3));
    h.step();
    let run = &runs_of(&h, &[one])[0];
    assert_eq!(run.state, RunState::Running);
    assert_eq!(
        run.running, began,
        "running from the run's own start, not the round's"
    );
    assert_eq!(h.w().started().len(), 1, "nothing started again");
    assert_eq!(h.w().made_places(), std::slice::from_ref(&place));
    assert_eq!(h.releases_of(&place), 0, "nothing released");

    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().started().len(), 1);
}

/// satisfies: `a-stopped-lead-loses-no-entry`: nothing acts on a run before
/// the state naming the act is written: a checkout made by a host that
/// stopped before the run's start is used once.
#[test]
fn a_checkout_made_before_the_start_is_used_once() {
    let h = local();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.w().crash(Crash::AfterCheckout);
    assert!(h.sluice().step(BRANCH).is_err(), "the step stopped");
    let run = &runs_of(&h, &[one])[0];
    assert_eq!(run.state, RunState::Claimed);
    let place = run.place.clone().expect("its checkout named at the claim");
    assert_eq!(h.w().made_places(), std::slice::from_ref(&place));
    assert!(h.w().started().is_empty(), "no checks started");

    h.step();
    assert_eq!(h.w().started().len(), 1, "started once, in the checkout");
    assert_eq!(
        h.w().made_places(),
        std::slice::from_ref(&place),
        "no second checkout"
    );
    assert_eq!(h.releases_of(&place), 0);
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.releases_of(&place), 1);
    assert_eq!(h.w().made_places(), [place]);
    assert_eq!(h.w().started().len(), 1);
}

/// The run-life lines of the branch's log, in order, as `(word, run)`.
fn life(h: &Harness) -> Vec<(&'static str, Option<usize>)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Opened { run, .. } => Some(("opened", Some(run))),
            Event::Claimed { .. } => Some(("claimed", None)),
            Event::Running { run, .. } => Some(("running", Some(run))),
            Event::Ended { run, .. } => Some(("ended", Some(run))),
            Event::Closed { run, .. } => Some(("closed", Some(run))),
            _ => None,
        })
        .collect()
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim`,
/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a run is in one of
/// five states, each written in its branch's home in order.
#[test]
fn a_runs_states_are_written_in_order() {
    let h = local();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    // The round that reads the run's end stops before the branch moves, so
    // the run's record is read as it ends, before its landing takes it.
    h.w().crash(Crash::BeforeMove);
    assert!(
        (0..8).any(|_| h.sluice().step(BRANCH).is_err()),
        "the round that lands stopped"
    );
    assert_eq!(
        life(&h),
        [
            ("opened", Some(0)),
            ("claimed", None),
            ("running", Some(0)),
            ("ended", Some(0)),
            ("closed", Some(0)),
        ]
    );
    let run = &runs_of(&h, &[one])[0];
    assert_eq!(run.state, RunState::Closed);
    assert!(run.opened.is_some() && run.running.is_some() && run.closed.is_some());
    let ended = run.ended.as_ref().expect("its report under ended");
    assert_eq!(ended.outcomes.get("#gate"), Some(&CheckOutcome::Passed));
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-stopped-lead-loses-no-entry`,
/// `every-check-run-is-recorded-before-the-verdict-is-read`: a run's results
/// and its end are one write, so a step that stops before it records neither,
/// and the next reads the same report and records each result once.
#[test]
fn a_runs_results_are_recorded_with_its_end_or_not_at_all() {
    let h = local();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);
    h.w().complete_all();
    h.w().crash_next_write();
    assert!(h.sluice().step(BRANCH).is_err(), "the step stopped");
    assert!(h.results().is_empty(), "nothing stands of the run");
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);

    h.step();
    let run = &runs_of(&h, &[one]);
    assert!(
        run.is_empty() || run[0].ended.is_some(),
        "its end written from the same report"
    );
    let recorded = h.results();
    assert!(!recorded.is_empty(), "its results with it");
    assert_eq!(life(&h).iter().filter(|(w, _)| *w == "ended").count(), 1);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.results(), recorded, "no result recorded twice");
}

/// satisfies: `a-stopped-lead-loses-no-entry`: each act leaves a proof the
/// next reader checks: a release that a host made before it stopped is found
/// done, the run is closed, and the release is not run again.
#[test]
fn a_release_found_done_is_closed_and_not_run_again() {
    let h = local();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let place = runs_of(&h, &[one])[0].place.clone().expect("its checkout");
    h.w().complete_all();
    h.w().crash(Crash::AfterRelease);
    assert!(h.sluice().step(BRANCH).is_err(), "the step stopped");
    let run = &runs_of(&h, &[one])[0];
    assert!(run.ended.is_some(), "written ended before its release");
    assert_eq!(h.releases_of(&place), 1);
    assert!(h.w().live_places().is_empty(), "its checkout is gone");

    h.step();
    assert_eq!(h.releases_of(&place), 1, "no release command run again");
    assert_eq!(
        life(&h).iter().filter(|(w, _)| *w == "closed").count(),
        1,
        "{:?}",
        life(&h)
    );
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.releases_of(&place), 1);
}

/// How a claimed run whose checkout was made comes to end with no outcome
/// before any check of it runs.
#[derive(Clone, Copy, Debug)]
enum Unstarted {
    /// Its start is refused at the host's bound.
    AtBound,
    /// Its start fails, as a toolchain that does not enter.
    StartFails,
    /// A step that made its checkout stopped, and the next cannot make it.
    Unmade,
}

/// satisfies: `a-stopped-lead-loses-no-entry`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a run's checkout is
/// released only once the run is written ended: a start refused at the bound,
/// a start that fails, and a checkout a stopped step made that cannot be made
/// again, each stopped right after the release.
#[test]
fn a_checkout_is_released_only_once_its_run_is_written_ended() {
    for how in [Unstarted::AtBound, Unstarted::StartFails, Unstarted::Unmade] {
        let h = local();
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let one = h.submit("unit/a");
        match how {
            Unstarted::AtBound => h.w().refuse_next_start(),
            Unstarted::StartFails => h.w().start_fails(Some("devenv: no such file")),
            Unstarted::Unmade => {
                h.w().crash(Crash::AfterCheckout);
                assert!(
                    h.sluice().step(BRANCH).is_err(),
                    "{how:?}: the step stopped"
                );
                assert_eq!(runs_of(&h, &[one])[0].state, RunState::Claimed);
                h.w().checkout_fails(Some("no room left on the device"));
            }
        }
        h.w().crash(Crash::AfterRelease);
        assert!(
            h.sluice().step(BRANCH).is_err(),
            "{how:?}: the step stopped"
        );
        let run = &runs_of(&h, &[one])[0];
        let place = h.w().made_places().pop().expect("its checkout");
        assert_eq!(h.releases_of(&place), 1, "{how:?}: its checkout released");
        assert!(
            run.ended.is_some(),
            "{how:?}: written ended before its checkout was released"
        );
        assert!(
            run.ended.as_ref().is_some_and(|e| e
                .outcomes
                .values()
                .all(|o| matches!(o, CheckOutcome::None { .. }))),
            "{how:?}: {run:?}"
        );

        h.w().start_fails(None);
        h.w().checkout_fails(None);
        h.pass_waits();
        h.step();
        let run = &runs_of(&h, &[one])[0];
        assert_eq!(run.state, RunState::Closed, "{how:?}");
        assert_eq!(h.releases_of(&place), 1, "{how:?}: not released again");
        h.settle();
        assert_eq!(h.sub(one).state, State::Landed, "{how:?}");
    }
}

/// Instance `a`, leading with no room of its own, so other hosts take its
/// runs.
fn lead(h: &Harness) -> Sluice<'_> {
    let s = on(h, "a");
    h.w().no_room();
    s
}

/// The run-life lines a step of `s` adds to the branch's log.
fn written_by(h: &Harness, s: Sluice<'_>) -> Vec<&'static str> {
    let before = life(h).len();
    s.step(BRANCH).expect("a step runs");
    life(h)[before..].iter().map(|(w, _)| *w).collect()
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim`: a run's state is
/// written by its claim holder, or by the lead that opened it.
#[test]
fn a_claim_holder_writes_its_own_runs_states() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    // A leads with no room of its own; B takes the run.
    assert_eq!(written_by(&h, lead(&h)), ["opened"]);
    assert_eq!(written_by(&h, on(&h, "b")), ["claimed", "running"]);
    let run = &runs_of(&h, &[one])[0];
    assert_eq!((run.state, run.holder()), (RunState::Running, Some("b")));
    h.w().complete_all();
    assert_eq!(written_by(&h, lead(&h)), Vec::<&str>::new());
    assert_eq!(written_by(&h, on(&h, "b")), ["ended", "closed"]);
    let run = &runs_of(&h, &[one])[0];
    assert_eq!(run.state, RunState::Closed);
    assert!(run.ended.is_some());
    for _ in 0..4 {
        assert!(written_by(&h, lead(&h)).is_empty());
    }
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-runners-own-figures-are-shown-and-never-read`: a run's
/// report is read only once the run has ended: its runner's word that a check
/// passed, there to read while the run goes, is neither recorded nor read.
#[test]
fn a_report_is_not_read_while_its_run_goes() {
    use sluice_seams::{TaskProgress, TaskState};
    let h = local();
    h.w().hold_runs(true);
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/a");
    h.step();
    let combination = candidates(&h)[0].revision.clone();
    h.w().says_tasks(
        &combination,
        &[TaskProgress {
            target: "a:test".into(),
            state: TaskState::Passed,
            started: None,
            ended: None,
            exit: Some(0),
        }],
    );
    for _ in 0..3 {
        h.w().advance(chrono::Duration::minutes(1));
        h.step();
    }
    assert!(h.results().is_empty(), "nothing of the run recorded");
    assert!(!h.events().iter().any(|e| matches!(
        e,
        Event::Ran { .. } | Event::Result { .. } | Event::Ended { .. }
    )));
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);
    assert_eq!(h.sub(one).state, State::Testing);

    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(!h.results().is_empty());
}

/// `bolt/y`, its runs held to a container engine, so the passes `bolt/x`'s
/// runs record, held to none, prove none of its keys; `bolt/x` has landed
/// work in `a/`, so a run on `bolt/y` replays `b:test` and `c:test` from
/// the runner's cache, with no counted pass behind them.
fn replaying(h: &Harness) -> &'static str {
    let other = "bolt/y";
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
    other
}

/// A submission of `changes` from `unit/y` to `branch`.
fn submit_to(h: &Harness, branch: &str, changes: &[(&str, Option<&str>)]) -> u64 {
    submit_from(h, "unit/y", branch, changes)
}

/// A submission of `changes` from the session in `unit` to `branch`.
fn submit_from(h: &Harness, unit: &str, branch: &str, changes: &[(&str, Option<&str>)]) -> u64 {
    let head = h.w().work(&h.w().tip(branch), changes);
    h.w().session(unit, unit, &head);
    h.sluice()
        .submit(&sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree(unit.into()),
            branch: branch.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id
}

/// The candidates of `branch`, as its records hold them.
fn candidates_on(h: &Harness, branch: &str) -> Vec<Candidate> {
    let s = h.sluice();
    sluice_core::line::Line::load(branch, s.seams().state.read(branch).unwrap())
        .unwrap()
        .doc
        .candidates
}

/// The events of `branch`'s log.
fn events_on(h: &Harness, branch: &str) -> Vec<Event> {
    let s = h.sluice();
    sluice_core::line::Line::read_log(&s.seams().state.read(branch).unwrap())
        .unwrap()
        .into_iter()
        .map(|l| l.event)
        .collect()
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a
/// follow-up run holds only what a run left undecided: an unproven replay
/// runs again alone.
#[test]
fn an_unproven_replay_runs_again_alone() {
    let h = local();
    let other = replaying(&h);
    let two = submit_to(&h, other, &[("a/lib", Some("a3"))]);
    let s = h.sluice();
    s.step(other).unwrap();
    s.step(other).unwrap();
    let runs = candidates_on(&h, other)[0].runs.clone();
    let ended = runs[0].ended.as_ref().expect("the first run ended");
    assert_eq!(ended.outcomes.get("a:test"), Some(&CheckOutcome::Passed));
    assert_eq!(ended.outcomes.get("b:test"), Some(&CheckOutcome::Unproven));
    assert_eq!(ended.outcomes.get("c:test"), Some(&CheckOutcome::Unproven));
    let follow = &runs[1];
    assert_eq!(follow.follows, Some(0));
    assert_eq!(
        follow.checks,
        ["b:test", "c:test"],
        "the unproven ones alone"
    );
    assert!(follow.no_replay);
    for _ in 0..8 {
        s.step(other).unwrap();
    }
    assert_eq!(h.sub(two).state, State::Landed);
    let asked: Vec<(Vec<String>, bool)> = h
        .w()
        .requests()
        .into_iter()
        .filter(|r| r.revision == candidates_or_landed(&h, other, two))
        .map(|r| (r.required, r.replay))
        .collect();
    assert_eq!(
        asked,
        [
            (vec!["#gate".to_string()], true),
            (vec!["b:test".to_string(), "c:test".to_string()], false),
        ]
    );
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a
/// follow-up run runs every check it holds, after the work ahead lands, even
/// one that work did not change.
#[test]
fn a_follow_up_run_runs_its_checks_after_the_work_ahead_lands() {
    let h = local();
    let other = replaying(&h);
    // A landing gives `bolt/y` a verdict, so its runs read what changed
    // since its revision.
    let first = submit_from(&h, "unit/y", other, &[("c/lib", Some("c2"))]);
    let s = h.sluice();
    for _ in 0..10 {
        s.step(other).unwrap();
    }
    assert_eq!(h.sub(first).state, State::Landed);

    // `a/lib` as `bolt/x` landed it: each run replays `a:test` with no
    // counted pass behind it. The work behind changes `c/` alone.
    h.w().hold_runs(true);
    let ahead = submit_from(&h, "unit/p", other, &[("a/lib", Some("a2"))]);
    let behind = submit_from(&h, "unit/q", other, &[("c/lib", Some("c3"))]);
    s.step(other).unwrap();
    h.w().hold_runs(false);
    let one = h.sub(ahead).tested.expect("tested").combination;
    let two = h.sub(behind).tested.expect("tested").combination;
    assert_ne!(one, two, "the work behind is tested with the work ahead");

    // Both first runs leave `a:test` unproven. The host has room for one
    // run, which the work ahead's follow-up takes: it lands while the
    // second's follow-up waits for room.
    h.w().host_limit(1);
    h.w().complete(&one);
    h.w().complete(&two);
    for _ in 0..10 {
        s.step(other).unwrap();
        if h.sub(ahead).state == State::Landed {
            break;
        }
    }
    assert_eq!(h.sub(ahead).state, State::Landed);
    assert_eq!(h.sub(behind).state, State::Testing);

    // The second's follow-up starts on the revision the work ahead landed
    // as, which `a/` did not change since, and runs `a:test` all the same.
    for _ in 0..10 {
        s.step(other).unwrap();
    }
    assert_eq!(h.sub(behind).state, State::Landed);
    let asked: Vec<(Vec<String>, bool)> = h
        .w()
        .requests()
        .into_iter()
        .filter(|r| r.revision == two)
        .map(|r| (r.required, r.replay))
        .collect();
    assert_eq!(
        asked,
        [
            (vec!["#gate".to_string()], true),
            (vec!["a:test".to_string()], false),
        ],
        "one follow-up, which ran"
    );
    let follow = h.w().requests().into_iter().rfind(|r| r.revision == two);
    assert_eq!(follow.expect("a follow-up").since, None);
}

/// The combination submission `id` of `branch` was tested in.
fn candidates_or_landed(h: &Harness, _branch: &str, id: u64) -> sluice_seams::Rev {
    h.sub(id).tested.expect("tested").combination
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`:
/// a combination's verdict is read over a run and its follow-ups: a fail
/// beside an unproven replay is read at once.
#[test]
fn a_fail_beside_an_unproven_replay_is_read_at_once() {
    let h = local();
    let other = replaying(&h);
    h.w().fails_with("a:test", "a/lib", "a3");
    let two = submit_to(&h, other, &[("a/lib", Some("a3"))]);
    let s = h.sluice();
    for _ in 0..4 {
        s.step(other).unwrap();
    }
    assert_eq!(h.sub(two).state, State::Failed);
    let failed: Vec<String> = h.sub(two).failed.iter().map(|f| f.task.clone()).collect();
    assert_eq!(failed, ["a:test"]);
    assert!(
        !events_on(&h, other)
            .iter()
            .any(|e| matches!(e, Event::Opened { run, .. } if *run > 0)),
        "no follow-up opened"
    );
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a check that
/// the run's report holds no outcome for has none, and is never failed.
#[test]
fn a_check_the_report_holds_no_outcome_for_is_never_failed() {
    let h = local();
    h.w().skips("b:test");
    h.w().skips("c:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    h.step();
    let runs = runs_of(&h, &[one]);
    let ended = runs[0].ended.as_ref().expect("the first run ended");
    assert_eq!(ended.outcomes.get("a:test"), Some(&CheckOutcome::Passed));
    for check in ["b:test", "c:test"] {
        assert_eq!(
            ended.outcomes.get(check),
            Some(&CheckOutcome::None {
                why: "the run's report holds no outcome for it".into()
            })
        );
    }
    assert!(h.results().iter().any(|r| r.task == "a:test"));
    assert_eq!(runs[1].follows, Some(0));
    assert_eq!(runs[1].checks, ["b:test", "c:test"]);
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.sub(one).failed.is_empty());
    assert!(!h.events().iter().any(|e| matches!(e, Event::Blamed { .. })));
    h.w().stops_skipping("b:test");
    h.w().stops_skipping("c:test");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`: a
/// task that a host's run reports beyond the checks its tag holds in the
/// combination's tree has no outcome in the run's end, and no follow-up
/// holds it; a task that failed a check of the tag, which no tag holds,
/// keeps its fail, and the submission is told of it.
#[test]
fn a_task_reported_beyond_the_runs_checks_has_no_outcome() {
    for cannot_run in [false, true] {
        let h = local();
        h.w().tagged_task("z:dist", "z/", "dist");
        h.w().reports_too("z:dist");
        // A check of the tag with no outcome keeps the combination under
        // test, so its follow-up is read.
        h.w().skips("b:test");
        if cannot_run {
            h.w().cannot_run("z:dist", Some("no such machine"));
        } else {
            h.w().fails_when("z:dist", |_| true);
        }
        h.work(
            "unit/a",
            "agent-a",
            &[("a/lib", Some("a2")), ("z/lib", Some("z2"))],
        );
        let one = h.submit("unit/a");
        h.step();
        h.step();
        let runs = runs_of(&h, &[one]);
        let ended = runs[0].ended.as_ref().expect("the run ended");
        assert_eq!(ended.outcomes.get("a:test"), Some(&CheckOutcome::Passed));
        assert!(!ended.outcomes.contains_key("z:dist"), "{ended:?}");
        assert_eq!(runs[1].checks, ["b:test"], "the follow-up: {runs:?}");
        h.w().stops_skipping("b:test");
        h.settle();
        assert_eq!(h.sub(one).state, State::Landed);
    }

    let h = local();
    h.w().untagged_task("a:install", "a/");
    h.f.tests.depends_on("a:test", "a:install");
    h.w().fails_when("a:install", |_| true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed);
    let failed: Vec<&str> = sub.failed.iter().map(|f| f.task.as_str()).collect();
    assert!(failed.contains(&"a:install"), "{failed:?}");
    assert!(failed.contains(&"a:test"), "{failed:?}");
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a check
/// that no report holds an outcome for, three runs in a row, is blamed
/// with why.
#[test]
fn a_check_no_report_holds_three_runs_in_a_row_is_blamed_with_why() {
    let h = local();
    h.w().skips("b:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.w().started().len(), 3, "a run and two follow-ups");
    // The first run passed `a:test`; the two after it decided nothing.
    assert_eq!(h.sub(one).runs_with_no_outcome, 2);
    let failed = &h.sub(one).failed;
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].task, "b:test");
    assert!(failed[0].hash.is_empty(), "no key: it has no result");
    assert_eq!(
        failed[0].not_run.as_deref(),
        Some("the run's report holds no outcome for it")
    );
    assert!(h.results().iter().all(|r| r.task != "b:test"));
    assert!(h.results().iter().any(|r| r.task == "a:test"));
}

/// satisfies: `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`,
/// `a-run-whose-executor-stopped-has-no-outcome`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a run
/// whose executor stopped keeps nothing of what it printed while it has no
/// outcome; the last of the runs in a row, read failed, keeps what it
/// printed until it stopped.
#[test]
fn a_lost_run_read_failed_keeps_its_output() {
    let h = local();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let c = h.sub(one).tested.unwrap().combination;
    for n in 1..=sluice_core::step::NOT_RUN_BOUND {
        h.w().lose(&c);
        h.step();
        if n == 1 {
            assert!(h.w().kept_logs().is_empty(), "{:?}", h.w().kept_logs());
            assert_eq!(h.sub(one).state, State::Testing);
        }
    }
    let s = h.sub(one);
    assert_eq!(s.state, State::Failed);
    assert_eq!(s.run_logs.len(), 1, "{:?}", s.run_logs);
    let at = s.run_logs[0]
        .log
        .clone()
        .expect("the lost run's output is kept");
    // The fake's runs are numbered in order: the last is the third.
    let last = h.w().started().len() - 1;
    assert_eq!(last + 1, sluice_core::step::NOT_RUN_BOUND as usize);
    assert_eq!(
        h.kept_log(&at),
        Some(format!("run-{last} printed\n")),
        "what the last run printed"
    );
}

/// satisfies: `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`,
/// `a-run-whose-executor-stopped-has-no-outcome`: the last of the runs in a
/// row with no outcome, its folder removed before it was read, is read
/// failed as before, keeps nothing, and its record says what it printed
/// was gone.
#[test]
fn a_lost_run_whose_output_is_gone_names_no_log() {
    let h = local();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let c = h.sub(one).tested.unwrap().combination;
    let bound = sluice_core::step::NOT_RUN_BOUND;
    for n in 1..=bound {
        match n == bound {
            true => h.w().lose_with_its_folder(&c),
            false => h.w().lose(&c),
        }
        h.step();
    }
    let s = h.sub(one);
    assert_eq!(s.state, State::Failed);
    assert!(!s.failed.is_empty());
    for f in &s.failed {
        assert_eq!(
            f.not_run.as_deref(),
            Some("its executor stopped before it reported"),
            "{f:?}"
        );
        assert!(f.log.is_none(), "{f:?}");
    }
    assert_eq!(s.run_logs.len(), 1, "{:?}", s.run_logs);
    assert!(s.run_logs[0].log.is_none(), "{:?}", s.run_logs);
    assert!(h.w().kept_logs().is_empty(), "{:?}", h.w().kept_logs());
}

/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`: a run's
/// time limit counts from its own running: a follow-up run has a limit of
/// its own.
#[test]
fn a_follow_up_run_has_a_limit_of_its_own() {
    let h = local();
    h.w().hold_runs(true);
    h.w().skips("b:test");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    // The first run takes 15 minutes of the branch's 20.
    h.w().advance(chrono::Duration::minutes(15));
    h.w().complete_all();
    h.step();
    h.w().stops_skipping("b:test");
    let runs = runs_of(&h, &[one]);
    let follow = &runs[1];
    assert_eq!(follow.follows, Some(0));
    assert_eq!(follow.state, RunState::Running);
    let began =
        |at: &Option<String>| chrono::DateTime::parse_from_rfc3339(at.as_deref().unwrap()).unwrap();
    assert!(
        began(&follow.running) - began(&runs[0].running) >= chrono::Duration::minutes(15),
        "its own start"
    );
    let asked = h.w().requests();
    assert_eq!(asked.len(), 2);
    assert_eq!(
        asked[1].limit,
        Some(Duration::from_secs(20 * 60)),
        "the whole limit from its own start"
    );
    // It runs 10 minutes: 25 since the combination opened, 10 of its own.
    h.w().advance(chrono::Duration::minutes(10));
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(!h.events().iter().any(|e| matches!(
        e,
        Event::Result { result, .. } if result == "timed out"
    )));
}

/// The marker of `host`'s last sign of life, as the remote holds it.
fn beat_of(h: &Harness, host: &str) -> Option<String> {
    use sluice_seams::State as _;
    h.f.state.beats().unwrap().remove(host).map(|(m, _)| m)
}

/// `host` shows its sign of life with no round of the branch, as a host
/// busy elsewhere does.
fn beats(h: &Harness, host: &str) {
    h.w().shows(sluice_seams::Alive {
        host: host.into(),
        ..sluice_seams::Alive::default()
    });
}

/// satisfies: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`:
/// every claim holder shows its sign of life, the lead among them.
#[test]
fn a_lead_shows_its_sign_of_life_as_any_claim_holder() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.doc().lead.as_deref(), Some("a"));
    assert_eq!(runs_of(&h, &[one])[0].holder(), Some("a"));
    let first = beat_of(&h, "a").expect("the lead's sign of life");
    h.w().advance(chrono::Duration::minutes(1));
    on(&h, "a").step(BRANCH).unwrap();
    let second = beat_of(&h, "a").expect("the lead's sign of life");
    assert_ne!(first, second, "written each round");
}

/// satisfies: `a-lead-keeps-a-branch-only-by-writing-its-records`,
/// `a-taker-measures-the-lease-by-its-own-observation`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a change of
/// lead changes no run: the lead moves under a running claim, which stands.
#[test]
fn a_change_of_lead_keeps_a_live_claim() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(runs_of(&h, &[one])[0].holder(), Some("a"));
    // a may lead no more, but stays connected; b takes the lead after the
    // lease.
    h.w().says_signer("a", "other");
    for _ in 0..7 {
        h.w().advance(chrono::Duration::minutes(1));
        beats(&h, "a");
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    for _ in 0..3 {
        h.w().advance(chrono::Duration::minutes(1));
        beats(&h, "a");
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert!(!h.events().iter().any(|e| matches!(e, Event::Lapsed { .. })));
    assert_eq!(runs_of(&h, &[one])[0].holder(), Some("a"));
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);
    // a's run ends, and a writes its end under its own claim.
    h.w().complete_all();
    on(&h, "a").step(BRANCH).unwrap();
    let run = &runs_of(&h, &[one])[0];
    assert_eq!(run.state, RunState::Closed);
    assert_eq!(
        run.ended.as_ref().unwrap().outcomes.get("#gate"),
        Some(&CheckOutcome::Passed)
    );
    for _ in 0..3 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().requests().len(), 1, "run once");
}

/// `host`'s last sign of life, as its document says it.
fn beat_doc(h: &Harness, host: &str) -> serde_json::Value {
    use sluice_seams::State as _;
    let (_, beat) = h.f.state.beats().unwrap().remove(host).expect("a beat");
    serde_json::to_value(beat).unwrap()
}

/// satisfies: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a
/// claim holder whose rounds stop for longer than the bound, as a host's do
/// while its pass waits on a long release or round, keeps its claim while it
/// shows its sign of life again between them, as its last round showed it;
/// once it shows none, its claim lapses at the bound.
#[test]
fn a_claim_holds_while_its_holder_shows_its_sign_of_life_between_rounds() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let alive = sluice_core::SignOfLife::default();
    let again = || on(&h, "a").showing(&alive).show_alive_again().unwrap();
    assert!(!again(), "no round has shown it yet");
    on(&h, "a").showing(&alive).step(BRANCH).unwrap();
    assert_eq!(runs_of(&h, &[one])[0].holder(), Some("a"));
    assert_eq!(alive.rounds(), 1);
    let shown = beat_doc(&h, "a");
    // a's rounds stop for five bounds; it shows its sign of life again
    // each minute, half the bound. It may lead no more, and b takes the lead
    // past the lease.
    h.w().says_signer("a", "other");
    for _ in 0..10 {
        h.w().advance(chrono::Duration::minutes(1));
        assert!(again());
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert!(!h.events().iter().any(|e| matches!(e, Event::Lapsed { .. })));
    assert_eq!(runs_of(&h, &[one])[0].holder(), Some("a"));
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);
    let last = beat_doc(&h, "a");
    for field in ["host", "signer", "system", "systems", "bound"] {
        assert_eq!(last[field], shown[field], "{field}");
    }
    assert_ne!(last["at"], shown["at"], "its time read afresh");
    assert_eq!(alive.rounds(), 1, "shown again is no round's");
    // a shows nothing more: b lapses its claim once it has seen a's sign
    // of life stand for the bound.
    for _ in 0..3 {
        h.w().advance(chrono::Duration::minutes(1));
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Lapsed { host, .. } if host == "a")));
}

/// satisfies: `a-taker-measures-the-lease-by-its-own-observation`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a change of
/// lead changes no run: the claim of a lead that stops lapses by its own
/// absence, which only a lead counts.
#[test]
fn a_stopped_leads_claim_lapses_by_its_own_sign_of_life() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    // a stops. b reads the branch, and takes it once the lease has passed.
    // Until then b leads nothing, and lapses nothing, past the bound too.
    on(&h, "b").step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(4));
    on(&h, "b").step(BRANCH).unwrap();
    assert_eq!(h.doc().lead.as_deref(), Some("a"));
    assert!(!h.events().iter().any(|e| matches!(e, Event::Lapsed { .. })));
    h.w().advance(chrono::Duration::minutes(2));
    on(&h, "b").step(BRANCH).unwrap();
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Lapsed { host, .. } if host == "a")));
    let runs = runs_of(&h, &[one]);
    assert_eq!(runs[0].state, RunState::Closed);
    let ended = runs[0].ended.as_ref().unwrap();
    assert_eq!(ended.why.as_deref(), Some("a's claim lapsed"));
    assert_eq!(
        ended.outcomes.get("#gate"),
        Some(&CheckOutcome::None {
            why: "a's claim lapsed".into()
        })
    );
    assert_eq!(runs[1].follows, Some(0));
    assert_eq!(runs[1].checks, runs[0].checks);
    for _ in 0..4 {
        h.w().complete_all();
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
}

/// A branch whose records are on its remote, its required checks needing
/// `macos-arm64`, which the fakes' host is not.
fn on_macos() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n[systems]\n\
         linux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// Instance `name`, taking the runs of `systems` (`[runs] systems`).
fn taking<'a>(h: &'a Harness, name: &str, systems: &[&str]) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: Some(systems.iter().map(|s| s.to_string()).collect()),
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// satisfies: `a-run-past-its-time-limit-ends-and-reads-as-failed`,
/// `a-run-is-taken-only-by-its-system-and-a-listed-key`: a run's time limit
/// counts from its own running: a run that waited for room has its
/// whole limit.
#[test]
fn a_run_that_waited_for_room_has_its_whole_limit() {
    let h = on_macos();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    // The lead is no host of macos-arm64; m, the one that is, has no room
    // for 30 minutes of a 20-minute limit.
    lead(&h).step(BRANCH).unwrap();
    for _ in 0..6 {
        let m = taking(&h, "m", &["macos-arm64"]);
        h.w().no_room();
        m.step(BRANCH).unwrap();
        lead(&h).step(BRANCH).unwrap();
        h.w().advance(chrono::Duration::minutes(5));
    }
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Open, "it waits");
    // m has room: it runs 10 minutes and passes.
    let m = taking(&h, "m", &["macos-arm64"]);
    h.w().has_room();
    m.step(BRANCH).unwrap();
    assert_eq!(runs_of(&h, &[one])[0].state, RunState::Running);
    h.w().advance(chrono::Duration::minutes(10));
    h.w().complete_all();
    taking(&h, "m", &["macos-arm64"]).step(BRANCH).unwrap();
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h.sub(one).failed.is_empty());
    assert!(!h.events().iter().any(|e| matches!(
        e,
        Event::Result { result, .. } if result != "passed"
    )));
}

/// satisfies: `an-entrys-state-is-readable-from-every-host-that-submits-to-its-branch`,
/// `a-run-is-taken-only-by-its-system-and-a-listed-key`: a run naming a
/// system reads waiting for room while a live host of that system may take
/// it, and waiting for a host of it once none may, by the lead's reading,
/// from the records alone.
#[test]
fn a_waiting_run_reads_whether_a_live_executor_may_take_it() {
    let h = on_macos();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    // m, the one host of macos-arm64, is live and has no room.
    let m = taking(&h, "m", &["macos-arm64"]);
    h.w().no_room();
    m.step(BRANCH).unwrap();
    lead(&h).step(BRANCH).unwrap();
    let opened = candidates(&h)[0].runs[0]
        .opened
        .clone()
        .expect("when it opened");
    let read = |h: &Harness| {
        let view = h.sluice().branch_view_of(BRANCH).unwrap();
        let now = chrono::Utc::now();
        sluice_core::overview::run_time(&view.candidates[0], now).expect("a line of its runs")
    };
    assert_eq!(read(&h), format!("waiting for room since {opened}"));
    assert!(!candidates(&h)[0].runs[0].no_executor);

    // m shows no sign of life for longer than the bound: none may take it.
    h.w().advance(chrono::Duration::minutes(3));
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(candidates(&h)[0].runs[0].state, RunState::Open);
    assert!(candidates(&h)[0].runs[0].no_executor);
    assert_eq!(
        read(&h),
        format!("waiting for a host of macos-arm64 since {opened}")
    );

    // m is back: it may take the run again.
    let m = taking(&h, "m", &["macos-arm64"]);
    h.w().no_room();
    m.step(BRANCH).unwrap();
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(read(&h), format!("waiting for room since {opened}"));
}

/// run-outcome's "A wait longer than the time limit": a run that waits
/// longer than the branch's time limit, since the one host or the one pool
/// that may take it waits after starts that failed, is not ended as
/// untaken, and starts once the wait is over.
#[test]
fn a_run_that_waits_to_be_tried_again_is_not_untaken() {
    let last = |h: &Harness| candidates(h)[0].runs.last().unwrap().clone();
    // Its six failures leave a wait of 30 minutes, past the limit of 20.
    let waits_out = |h: &Harness, round: &dyn Fn(), tries: &dyn Fn() -> usize| {
        assert_eq!(tries(), 6);
        assert_eq!(h.doc().start_failures[0].wait, Some(1800));
        round();
        for _ in 0..4 {
            h.w().advance(chrono::Duration::minutes(6));
            round();
            let run = last(h);
            assert_eq!(run.state, RunState::Open, "{run:?}");
            assert!(!run.no_executor, "{run:?}");
        }
        assert_eq!(tries(), 6, "none while it waits");
        h.pass_waits();
        round();
        assert_eq!(tries(), 7, "one once the wait is over");
    };

    // One host.
    let h = signed();
    h.w()
        .start_fails(Some("the toolchain could not be entered"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let round = || {
        on(&h, "a").step(BRANCH).unwrap();
    };
    for _ in 0..6 {
        h.pass_waits();
        round();
    }
    waits_out(&h, &round, &|| h.w().made_places().len());

    // One pool.
    let h = with_pool();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let round = || {
        lead(&h).step(BRANCH).unwrap();
    };
    for n in 0..6 {
        h.pass_waits();
        round();
        let failed = sluice_seams::StartFailed {
            step: sluice_seams::StartFailed::EQUIP.into(),
            words: "proto install: could not be run".into(),
        };
        let read = sluice_core::JobRead {
            start: sluice_core::JobStart::Failed(&failed),
            ..Default::default()
        };
        let claim = h.w().launches()[n].claim.clone();
        let uncounted = sluice_core::Unsigned::Uncounted;
        assert!(on(&h, "a")
            .end_read(BRANCH, &claim, &[], &[], "no outcome", uncounted, read)
            .unwrap());
    }
    waits_out(&h, &round, &|| h.w().launches().len());
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a run that no live
/// executor may take ends with no outcome, and a combination whose run no
/// executor took is not passed and blames no one.
#[test]
fn a_run_no_live_executor_may_take_blames_no_one() {
    use sluice_core::records::CandidateState;
    let h = on_macos();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let first = candidates(&h)[0].clone();
    assert_eq!(first.runs[0].system.as_deref(), Some("macos-arm64"));
    h.w().advance(chrono::Duration::minutes(19));
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(
        candidates(&h)[0].runs[0].state,
        RunState::Open,
        "within its limit"
    );
    h.w().advance(chrono::Duration::minutes(2));
    lead(&h).step(BRANCH).unwrap();
    // Read not passed, it is over at once, and its submission is queued.
    assert!(candidates(&h).is_empty());
    let ended: Vec<Event> = h
        .events()
        .into_iter()
        .filter(|e| matches!(e, Event::Ended { .. }))
        .collect();
    assert!(
        matches!(
            &ended[..],
            [Event::Ended { system: Some(s), why: Some(w), .. }]
                if s == "macos-arm64" && w == "no host that may take it was live"
        ),
        "{ended:?}"
    );
    assert!(h.results().is_empty(), "results.jsonl gains nothing");
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Queued, "not blamed, and queued");
    assert!(sub.failed.is_empty(), "no check failed");
    assert!(!h.events().iter().any(|e| matches!(e, Event::Blamed { .. })));

    // It is formed again once its wait is over.
    h.w().advance(chrono::Duration::minutes(2));
    lead(&h).step(BRANCH).unwrap();
    let again = candidates(&h);
    assert_eq!(again.len(), 1);
    assert_ne!(again[0].id, first.id);
    assert_eq!(again[0].revision, first.revision);
    assert_eq!(again[0].state, CandidateState::Testing);
    assert_eq!(again[0].runs[0].state, RunState::Open);
    assert_eq!(h.sub(one).state, State::Testing);
}

/// A branch whose records are on its remote, its required checks needing
/// `macos-arm64`, which no host is, with a pool `forge` that runs them; the
/// lead signs as `box`.
fn with_pool() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { macos-arm64 = \"macos-15\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// The one run of the branch's first combination.
fn pool_run(h: &Harness) -> SystemRun {
    candidates(h)[0].runs.last().cloned().expect("a run")
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-pool-gets-a-run-only-when-no-live-host-has-room`: a pool's run is
/// claimed before its job is dispatched.
#[test]
fn a_pools_run_is_claimed_before_its_job_is_dispatched() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.w().crash(Crash::BeforeDispatch);
    assert!(lead(&h).step(BRANCH).is_err(), "the step stopped");
    let run = pool_run(&h);
    assert_eq!(run.state, RunState::Claimed);
    let claim = run.claim.clone().expect("the pool's claim, written");
    assert!(claim.by.starts_with("pool/forge/"), "{claim:?}");
    assert_eq!(claim.dispatched, None);
    assert!(h.w().launches().is_empty(), "nothing dispatched");

    lead(&h).step(BRANCH).unwrap();
    let launches = h.w().launches();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].claim, claim.by);
    let run = pool_run(&h);
    assert!(run.claim.as_ref().unwrap().dispatched.is_some());
}

/// satisfies:
/// `an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`: a
/// dispatch with no recorded end holds nobody, so its submission is
/// withdrawn, and the act ends without another job.
#[test]
fn a_submission_with_an_owed_act_can_be_withdrawn() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.w().crash(Crash::BeforeDispatch);
    assert!(lead(&h).step(BRANCH).is_err(), "the step stopped");
    assert_eq!(h.doc().open_acts.len(), 1);
    // Asked of a process that leads nothing yet, and answered by the lead.
    h.withdraw(one, Requester::Operator);
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.sub(one).state, State::Withdrawn);
    assert!(h.doc().open_acts.is_empty());
    assert!(h.w().launches().is_empty(), "no job for it");
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim@678ec5ad62ac`: a
/// pool still holds the ended job of an earlier branch whose claim had this
/// claim's number, one that left no signed result, or one whose sign job
/// signed a result of that branch's combination. The claim names its own
/// combination, so the round starts a new job on either pool, and the run
/// waits for that job.
#[test]
fn an_earlier_branchs_job_of_the_same_number_is_not_this_claims() {
    for (pool, rig) in [
        ("forge", with_pool as fn() -> Harness),
        ("fleet", on_a_fleet),
    ] {
        for recorded in [false, true] {
            let h = rig();
            for older in [
                format!("pool/{pool}/1"),
                format!("pool/{pool}/1-0123456789ab"),
            ] {
                h.w().move_job(
                    &older,
                    sluice_seams::Job::Ended {
                        recorded,
                        why: None,
                    },
                );
            }
            h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
            h.submit("unit/a");
            let lead = || match pool {
                "forge" => lead(&h),
                _ => leading(&h, "a"),
            };
            lead().step(BRANCH).unwrap();
            let launches = h.w().launches();
            assert_eq!(launches.len(), 1, "{pool}: a job of its own: {launches:?}");
            let combination = candidates(&h)[0].revision.clone();
            let short: String = combination.as_str().chars().take(12).collect();
            assert_eq!(launches[0].claim, format!("pool/{pool}/1-{short}"));
            assert_eq!(launches[0].combination, combination);
            lead().step(BRANCH).unwrap();
            let runs = candidates(&h)[0].runs.clone();
            assert_eq!(runs.len(), 1, "no follow-up: {runs:?}");
            assert_eq!(runs[0].holder(), Some(launches[0].claim.as_str()));
            assert_eq!(runs[0].state, RunState::Claimed, "its job is queued");
        }
    }
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a
/// claim an older sluice wrote, its name with no revision, is asked of its
/// pool as it is written, so its job is found and none is started again.
#[test]
fn a_claim_an_older_sluice_wrote_finds_its_job() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let old = "pool/forge/1";
    {
        let s = h.sluice();
        let _lock = s.seams().state.wait_lock(BRANCH).unwrap();
        let snap = s.seams().state.read(BRANCH).unwrap();
        let text = String::from_utf8(snap.files["branch"].clone()).unwrap();
        let written = text.replace(&pool_run(&h).claim.unwrap().by, old);
        assert_ne!(written, text);
        let mut changes = Changes::default();
        changes.put.insert("branch".into(), written.into_bytes());
        h.w().rewrite(BRANCH, snap.version, changes);
    }
    let since = "2026-10-11T09:03:00Z";
    h.w().move_job(
        old,
        sluice_seams::Job::Running {
            since: since.into(),
        },
    );
    lead(&h).step(BRANCH).unwrap();
    let run = pool_run(&h);
    assert_eq!(run.holder(), Some(old));
    assert_eq!(run.state, RunState::Running);
    assert_eq!(run.running.as_deref(), Some(since));
    assert_eq!(h.w().launches().len(), 1, "none started again");
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `every-call-to-a-remote-runs-under-one-retry-policy`: a pool's dispatch
/// found done is not made again.
#[test]
fn a_pools_dispatch_found_done_is_not_made_again() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.w().crash(Crash::AfterDispatch);
    assert!(lead(&h).step(BRANCH).is_err(), "the step stopped");
    assert_eq!(h.w().launches().len(), 1, "dispatched");
    assert_eq!(pool_run(&h).claim.unwrap().dispatched, None);
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
    }
    assert_eq!(h.w().launches().len(), 1, "found done, sent no more");
    assert!(pool_run(&h).claim.unwrap().dispatched.is_some());
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a
/// pool's run is running from its run job's start.
#[test]
fn a_pools_run_is_running_from_its_run_jobs_start() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let claim = pool_run(&h).claim.unwrap().by;
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(pool_run(&h).state, RunState::Claimed, "queued, not running");
    let since = "2026-10-11T09:03:00Z";
    h.w().move_job(
        &claim,
        sluice_seams::Job::Running {
            since: since.into(),
        },
    );
    lead(&h).step(BRANCH).unwrap();
    let run = pool_run(&h);
    assert_eq!(run.state, RunState::Running);
    assert_eq!(run.running.as_deref(), Some(since));
    assert!(life(&h).contains(&("running", Some(0))));
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a cancelled
/// workflow run, its sign job skipped, ended with no record of the run, which
/// ends with no outcome saying so, nothing of it recorded and nobody blamed,
/// its follow-up claimed for the pool again.
#[test]
fn a_pools_job_ended_with_no_record_is_a_lapsed_claim() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let claim = pool_run(&h).claim.unwrap().by;
    h.w().move_job(
        &claim,
        sluice_seams::Job::Ended {
            recorded: false,
            why: None,
        },
    );
    lead(&h).step(BRANCH).unwrap();
    let runs = candidates(&h)[0].runs.clone();
    assert_eq!(runs[0].state, RunState::Closed);
    let why = format!("{claim}'s job ended with no record of its run");
    let ended = runs[0].ended.as_ref().expect("ended");
    assert_eq!(ended.why.as_deref(), Some(why.as_str()));
    assert!(ended
        .outcomes
        .values()
        .all(|o| *o == CheckOutcome::None { why: why.clone() }));
    assert!(h.results().is_empty(), "nothing of it recorded");
    assert!(
        !h.events().iter().any(|e| matches!(e, Event::Blamed { .. })),
        "nobody blamed"
    );
    assert!(h.sub(one).failed.is_empty());
    assert_ne!(h.sub(one).state, State::Failed);
    assert_eq!(runs[1].follows, Some(0));
    let again = runs[1].claim.clone().expect("claimed for the pool again");
    assert_ne!(again.by, claim, "under a new claim");
    let launches = h.w().launches();
    assert_eq!(launches.len(), 2);
    assert_eq!(launches[1].claim, again.by);
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`,
/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: each job lost
/// counts toward the runs in a row, and at the bound the combination reads
/// not passed, each check named with the job's words, nothing recorded under
/// a key and no job dispatched again (boomdrivedev/sluice-actions-trial on
/// 0.97.1, 2026-11-18: pool/forge/1 lost, and dispatched again as 3, 4 and 5
/// until withdrawn).
#[test]
fn a_pools_jobs_lost_in_a_row_read_the_combination_not_passed() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let mut whys = Vec::new();
    for _ in 0..3 {
        let claim = pool_run(&h).claim.expect("claimed for the pool").by;
        let why = format!("{claim}'s job ended with no record of its run; its log is at https://github.com/o/r/actions/runs/1");
        h.w().move_job(
            &claim,
            sluice_seams::Job::Ended {
                recorded: false,
                why: Some(why.clone()),
            },
        );
        lead(&h).step(BRANCH).unwrap();
        whys.push(why);
    }
    assert_eq!(
        h.w().launches().len(),
        3,
        "no job dispatched past the bound"
    );
    assert!(
        h.events()
            .iter()
            .any(|e| matches!(e, Event::Result { result, .. } if result == "failed")),
        "the combination read failed"
    );
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 3, "nor on the next round");
    assert_eq!(h.sub(one).state, State::Failed);
    let failed = &h.sub(one).failed;
    assert!(!failed.is_empty());
    for f in failed {
        assert!(f.hash.is_empty(), "no key: it has no result");
        assert_eq!(f.not_run.as_deref(), Some(whys[2].as_str()), "{f:?}");
    }
    assert!(h.results().is_empty(), "nothing of it recorded");
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a pool's job
/// that ended with no record and says why ends its run with no outcome under
/// the pool's words, nobody blamed, and a follow-up run holds its checks.
#[test]
fn a_pools_job_ended_with_its_why_lapses_with_it() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let claim = pool_run(&h).claim.unwrap().by;
    let why = format!("{claim}'s run build sluice-run:1 was stopped, which starts no sign build");
    h.w().move_job(
        &claim,
        sluice_seams::Job::Ended {
            recorded: false,
            why: Some(why.clone()),
        },
    );
    lead(&h).step(BRANCH).unwrap();
    let runs = candidates(&h)[0].runs.clone();
    assert_eq!(runs[0].state, RunState::Closed);
    let ended = runs[0].ended.as_ref().expect("ended");
    assert_eq!(ended.why.as_deref(), Some(why.as_str()));
    assert!(ended
        .outcomes
        .values()
        .all(|o| *o == CheckOutcome::None { why: why.clone() }));
    assert!(h.results().is_empty(), "nothing of it recorded");
    assert!(
        !h.events().iter().any(|e| matches!(e, Event::Blamed { .. })),
        "nobody blamed"
    );
    assert!(h.sub(one).failed.is_empty());
    assert_eq!(runs[1].follows, Some(0), "a follow-up holds its checks");
    assert!(runs[1].claim.is_some());
}

/// A lead that cannot ask the pool gives it no run, writes none as sent, and
/// says in the branch's status why. A run that it gave the pool before stays as
/// it stood. Once it can ask the pool again, the run goes to it.
#[test]
fn a_lead_that_cannot_ask_a_pool_sends_it_no_run() {
    let h = with_pool();
    let why = "this host cannot ask a pool of kind github";
    let shown = |h: &Harness| {
        let r = lead(h).pool_refusal(BRANCH).unwrap();
        let r = r.filter(|r| r.ended.is_none());
        r.and_then(|r| Some(r.latest()?.said.clone()))
    };
    h.w().cannot_ask_pools(Some(why));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
        assert!(h.w().launches().is_empty(), "no job is started");
        let run = pool_run(&h);
        assert_eq!((run.state, run.claim), (RunState::Open, None));
        assert_eq!(shown(&h).as_deref(), Some(why));
    }
    h.w().cannot_ask_pools(None);
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1, "the run goes to the pool");
    let claim = pool_run(&h).claim.unwrap().by;

    h.w().cannot_ask_pools(Some(why));
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
    }
    assert_eq!(pool_run(&h).claim.unwrap().by, claim);
    assert_eq!(shown(&h).as_deref(), Some(why));
}

/// satisfies: `a-refused-remote-read-is-logged-once-per-cause-and-host`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a lead's
/// reads of a running pool run's job fail for three rounds with one cause,
/// then answer; the branch's log holds one line of the cause and one of its
/// end, and the run is still running under its claim.
#[test]
fn a_pools_read_refused_is_logged_once_and_lapses_nothing() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let claim = pool_run(&h).claim.unwrap().by;
    let since = "2026-10-11T09:03:00Z";
    h.w().move_job(
        &claim,
        sluice_seams::Job::Running {
            since: since.into(),
        },
    );
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(pool_run(&h).state, RunState::Running);

    let said = "GET /repos/acme/app/actions/runs: 403 Resource not accessible by integration";
    h.w().refuse_jobs(Some(said));
    for _ in 0..3 {
        lead(&h).step(BRANCH).unwrap();
        let run = pool_run(&h);
        assert_eq!(run.state, RunState::Running, "read as it stood");
        assert_eq!(run.claim.as_ref().unwrap().by, claim);
    }
    h.w().refuse_jobs(None);
    lead(&h).step(BRANCH).unwrap();

    let refused: Vec<Event> = h
        .events()
        .into_iter()
        .filter(|e| matches!(e, Event::ReadRefused { pool: true, .. }))
        .collect();
    assert_eq!(
        refused,
        [Event::ReadRefused {
            host: "a".into(),
            remote: "forge".into(),
            asked: "pool forge's jobs".into(),
            said: "GET <path>: 403 Resource not accessible by integration".into(),
            intake: false,
            pool: true,
        }]
    );
    let again: Vec<Event> = h
        .events()
        .into_iter()
        .filter(|e| matches!(e, Event::ReadAgain { pool: true, .. }))
        .collect();
    assert_eq!(again.len(), 1, "{again:?}");
    let Event::ReadAgain { rounds, remote, .. } = &again[0] else {
        unreachable!()
    };
    assert_eq!(remote, "forge");
    assert!(*rounds >= 3, "{rounds}");
    assert!(
        !h.events().iter().any(|e| matches!(
            e,
            Event::Lapsed { .. } | Event::ReadRefused { pool: false, .. }
        )),
        "nothing lapsed, and no read of the remote refused"
    );
    let run = pool_run(&h);
    assert_eq!(run.state, RunState::Running);
    assert_eq!(run.claim.unwrap().by, claim);
}

/// A read of one pool's job ends no problem of another pool, which stands
/// until that pool is read.
#[test]
fn a_read_of_one_pool_leaves_what_stands_of_another() {
    let h = with_pool();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    let hour = std::time::Duration::from_secs(3600);
    let other = "503 from the other pool";
    lead(&h)
        .note_result_unread(BRANCH, "other", other, false, hour)
        .unwrap();
    lead(&h).step(BRANCH).unwrap();
    let stands = lead(&h).pool_refusal(BRANCH).unwrap().unwrap();
    assert_eq!(stands.ended, None);
    assert_eq!(stands.latest().unwrap().said, other);
}

/// A branch whose records are on its remote, its gate trusting `lead`, the
/// signer its leading host signs as, which may claim no system, and
/// `fleet`, the signer of the pool `fleet` that
/// runs `linux-x64`, testing two combinations side by side.
fn on_a_fleet() -> Harness {
    let p = policy(false, "fail", 2).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"lead\", \"fleet\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n",
    ) + "\n[signers.lead]\nssh = \"lead ssh-ed25519 AAAA\"\nsystems = []\n\
         \n[signers.fleet]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         systems = [\"linux-x64\"]\n\
         \n[pools.fleet]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"fleet\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("lead");
    h.w().platform("linux", "x86_64");
    h
}

/// Host `name`, signing as `lead`.
fn leading<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("lead".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// satisfies: `a-claim-counts-only-when-its-signer-may-make-it`,
/// `a-run-is-taken-only-by-its-system-and-a-listed-key`,
/// `a-pool-gets-a-run-only-when-no-live-host-has-room`: a gate trusting a
/// pool's signer and the lead's, which may claim no system, has every run of
/// its combinations claimed by the pool; the lead, of the run's system and
/// with room, leads the branch and claims none, holding no part of its bound
/// for them (boomdrive-design's ruling of 2026-11-16).
#[test]
fn a_gate_trusting_only_a_pools_signer_runs_every_run_on_its_pool() {
    let h = on_a_fleet();
    // The lead, and a second host of the same signer, live with room.
    leading(&h, "a").step(BRANCH).unwrap();
    leading(&h, "b").step(BRANCH).unwrap();
    let beats = h.sluice().seams().state.beats().unwrap();
    assert!(beats.contains_key("b"), "b is live: {:?}", beats.keys());
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    for host in ["a", "b", "a", "b"] {
        leading(&h, host).step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("a"), "the host leads");
    let c = candidates(&h);
    assert_eq!(c.len(), 2, "two combinations open: {c:?}");
    let mut claims = Vec::new();
    for combination in &c {
        assert_eq!(combination.runs.len(), 1, "{combination:?}");
        let run = &combination.runs[0];
        assert_eq!(run.system.as_deref(), Some("linux-x64"));
        let claim = run.claim.as_ref().expect("claimed").by.clone();
        assert!(claim.starts_with("pool/fleet/"), "{claim}");
        claims.push(claim);
    }
    let launches = h.w().launches();
    assert_eq!(launches.len(), 2);
    for (l, claim) in launches.iter().zip(&claims) {
        assert_eq!(l.pool, "fleet");
        assert_eq!(l.runner, "ubuntu-24.04");
        assert_eq!(&l.claim, claim);
    }
    assert!(h.w().started().is_empty(), "neither host started one");
    // A host that leads nothing holds a part only to look for a run it may
    // claim, and gives it back at once: none stays held.
    assert_eq!(h.w().parts_held(), 0, "no part of a bound held for them");
}

/// The pool's job under `claim`, signing as the pool's signer `forge`, steps
/// twice: it runs its checks and records their results under its claim.
fn forge_job(h: &Harness, claim: &str) {
    h.w().be_host(claim);
    h.w().signs_as("forge");
    let job = h.sluice().as_peer(Peer {
        name: claim.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("forge".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    });
    for _ in 0..2 {
        job.step(BRANCH).unwrap();
    }
    h.w().signs_as("box");
}

/// satisfies: check-costs' "A pool's build" and "A pool that hides its
/// processes' environments" (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`):
/// a pool's job records each check's CPU time and peak memory with its
/// signed result, or, on a host that hid its processes' environments, the
/// reason it has none, and the lead records them as signed. The verdict
/// reads the outcome alone: the work lands either way.
#[test]
fn a_pools_figures_are_recorded_and_never_read() {
    let measured = sluice_seams::CheckFigures {
        cpu_ms: Some(450_000),
        peak_memory: Some(10 << 30),
        ..Default::default()
    };
    let hidden = sluice_seams::CheckFigures {
        unmeasured: Some("this host hides other processes' environments".into()),
        run_cpu_ms: Some(470_000),
        run_peak_memory: Some(11 << 30),
        ..Default::default()
    };
    for figures in [measured, hidden] {
        let h = with_pool();
        h.w().measures("a:test", figures.clone());
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let one = h.submit("unit/a");
        for _ in 0..4 {
            lead(&h).step(BRANCH).unwrap();
            if h.sub(one).state == State::Landed {
                break;
            }
            for launch in h.w().launches() {
                forge_job(&h, &launch.claim);
            }
        }
        assert_eq!(h.sub(one).state, State::Landed, "{figures:?}");
        let lines = sluice_core::records::parse_lines::<sluice_core::records::ResultLine>(
            h.w().results_log().as_bytes(),
        )
        .unwrap();
        let built: Vec<_> = lines.iter().filter(|l| l.task == "a:test").collect();
        assert_eq!(built.len(), 1, "{lines:?}");
        assert_eq!(built[0].signer.as_deref(), Some("forge"));
        assert_eq!(built[0].figures, figures);
    }
}

/// `h`'s policy requiring no check by name, its suite one command, `true`,
/// where `command`, and else a runner with tasks, which plans none.
fn requiring_none(policy: String, command: bool) -> Harness {
    let bare = policy.replace("require = [\"#gate\"]\n", "");
    assert_ne!(bare, policy, "the policy names its checks as this expects");
    let h = Harness::new(&bare);
    h.w().signs_as("box");
    if command {
        h.w().runs_one_command("true");
    }
    h
}

/// The policy of [`signed`], requiring no check by name.
fn signed_requiring_none(command: bool) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    requiring_none(p, command)
}

/// Whether the branch's log holds a landing.
fn landed(h: &Harness) -> bool {
    h.events().iter().any(|e| matches!(e, Event::Landed { .. }))
}

/// Host `a` claims the run of one submission and stops; `b` takes the lead
/// and steps until `a`'s claim has lapsed. The submission.
fn lapses_on_another_host(h: &Harness) -> u64 {
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(h, "a").step(BRANCH).unwrap();
    on(h, "b").step(BRANCH).unwrap();
    for minutes in [6, 3] {
        h.w().advance(chrono::Duration::minutes(minutes));
        on(h, "b").step(BRANCH).unwrap();
    }
    assert!(
        h.events()
            .iter()
            .any(|e| matches!(e, Event::Lapsed { host, .. } if host == "a")),
        "a's claim lapsed"
    );
    one
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
/// `the-command-runner-runs-one-command-and-never-replays@ef0f0297f709`:
/// where a branch requires no check by name, under the command runner and
/// under one with tasks, a run whose claim another host let lapse has no
/// outcome: nothing lands, and a follow-up run is given every check. Its
/// pass lands the work.
#[test]
fn a_lapsed_run_of_a_gate_that_names_no_check_is_run_again() {
    for command in [true, false] {
        let h = signed_requiring_none(command);
        let one = lapses_on_another_host(&h);
        assert!(!landed(&h), "command {command}: nothing tested it");
        let runs = runs_of(&h, &[one]);
        assert_eq!(runs.len(), 2, "command {command}: {runs:?}");
        let ended = runs[0].ended.as_ref().unwrap();
        assert_eq!(ended.why.as_deref(), Some("a's claim lapsed"));
        assert!(!ended.outcomes.is_empty());
        assert_eq!(runs[1].follows, Some(0));
        assert!(runs[1].checks.is_empty(), "given every check: {runs:?}");
        for _ in 0..4 {
            h.w().complete_all();
            on(&h, "b").step(BRANCH).unwrap();
        }
        assert_eq!(h.sub(one).state, State::Landed, "command {command}");
        assert_eq!(h.w().started().len(), 2, "command {command}");
    }
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`:
/// a command suite whose claim lapses on one host after another reads not
/// passed at the third, with why, and runs no more.
#[test]
fn a_command_suites_runs_lapsed_in_a_row_read_the_combination_not_passed() {
    let h = signed_requiring_none(true);
    let one = lapses_on_another_host(&h);
    // Each host takes the follow-up of the one before it, and stops.
    for name in ["c", "d"] {
        on(&h, name).step(BRANCH).unwrap();
        for minutes in [6, 3] {
            h.w().advance(chrono::Duration::minutes(minutes));
            on(&h, name).step(BRANCH).unwrap();
        }
    }
    assert!(!landed(&h));
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed);
    assert_eq!(sub.failed.len(), 1, "{:?}", sub.failed);
    assert_eq!(sub.failed[0].not_run.as_deref(), Some("c's claim lapsed"));
    assert_eq!(h.w().started().len(), 3, "no fourth run");
    assert!(h.results().is_empty(), "nothing recorded under a key");
}

/// satisfies: `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`,
/// `the-command-runner-runs-one-command-and-never-replays@ef0f0297f709`: on
/// a branch that requires no check by name, one host's run that passes
/// lands the work after that one run. A command suite's end names its
/// command; a run for which the runner plans no task ends with no outcome.
#[test]
fn a_pass_on_a_gate_that_names_no_check_lands_after_one_run() {
    for command in [true, false] {
        let h = signed_requiring_none(command);
        h.w().hold_runs(true);
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let one = h.submit("unit/a");
        on(&h, "a").step(BRANCH).unwrap();
        h.w().complete_all();
        h.w().crash(Crash::BeforeMove);
        let _ = on(&h, "a").step(BRANCH);
        let runs = runs_of(&h, &[one]);
        assert_eq!(runs.len(), 1, "command {command}");
        let named = match command {
            true => [("true".to_string(), CheckOutcome::Passed)].into(),
            false => std::collections::BTreeMap::new(),
        };
        assert_eq!(runs[0].ended.as_ref().unwrap().outcomes, named);
        for _ in 0..3 {
            on(&h, "a").step(BRANCH).unwrap();
        }
        assert_eq!(h.sub(one).state, State::Landed, "command {command}");
        assert_eq!(h.w().started().len(), 1, "command {command}: one run");
    }
}

/// satisfies: `a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`:
/// a command suite whose pool loses its job is dispatched again, lands
/// nothing, and reads not passed at the third lost in a row.
#[test]
fn a_command_suites_lost_pool_jobs_are_sent_again_up_to_the_bound() {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = []\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
    let h = requiring_none(p, true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    lead(&h).step(BRANCH).unwrap();
    for sent in 1..=3 {
        assert_eq!(h.w().launches().len(), sent, "one job for each run");
        let claim = pool_run(&h).claim.expect("claimed for the pool").by;
        h.w().move_job(
            &claim,
            sluice_seams::Job::Ended {
                recorded: false,
                why: Some("the job was cancelled".into()),
            },
        );
        lead(&h).step(BRANCH).unwrap();
        assert!(!landed(&h), "job {sent} tested nothing");
    }
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 3, "no job past the bound");
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed);
    assert_eq!(
        sub.failed[0].not_run.as_deref(),
        Some("the job was cancelled")
    );
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`:
/// a command suite whose start failed is run again whole, and its pass
/// lands the work.
#[test]
fn a_command_suite_that_could_not_start_is_run_again_whole() {
    let h = signed_requiring_none(true);
    h.w()
        .start_fails(Some("the toolchain could not be entered"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert!(!landed(&h));
    h.w().start_fails(None);
    h.pass_waits();
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
}

/// A claim starts nothing before it has its place in the store's order, also
/// for the process that finds it after a restart: until then another host's
/// can come first, and both would run.
#[test]
fn a_claim_with_no_place_in_the_order_starts_no_run() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.w().crash(Crash::AfterCheckout);
    assert!(h.sluice().step(BRANCH).is_err(), "it stopped at the start");
    assert_eq!(candidates(&h)[0].runs[0].state, RunState::Claimed);
    h.w().claims_wait(true);
    h.step();
    assert!(h.w().started().is_empty(), "the claim has no place yet");
    // Nor in the round that reads the branch as the claim gets its place: the
    // branch can be read as it was before another host's came first.
    let s = h.sluice();
    h.w().before_read(|world| world.claims_wait(false));
    let mut started = Vec::new();
    s.start_claimed(BRANCH, "this-host", &mut started).unwrap();
    assert!(h.w().started().is_empty(), "read before the claim's place");
    h.step();
    assert_eq!(h.w().started().len(), 1);
}
