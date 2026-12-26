//! What passes at a run's end has what its landing asks for: on a branch
//! whose records are on its remote, the end of a run reads what stands for
//! each check that passed on its very combination, as the landing does. A
//! check that nothing stands for runs again, a replay once with no replay
//! and a pass that ran within the bound on runs in a row, and nobody is
//! blamed for it (`a-check-the-run-did-not-judge-has-no-outcome`,
//! `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
//! `a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`,
//! `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
//!
//! The gate's run replays a check where the agent's own run in its worktree
//! passed the same key before.

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Event, ResultKind, State, UnprovenKey};
use sluice_core::{Peer, Requester};
use sluice_events::{v8, Event as NamedEvent};

/// What the store holds of a ran pass whose record is not where the
/// fakes looked for it.
const UNKEPT: &str = "it passed, but nothing the run kept proves it ran: \
                      its record is not in <path>";

/// What a run's end says of a pass with no result to read back.
const NOT_BORNE_OUT: &str = "it passed, but no signed result on this combination bears it out";

/// What the fakes say of a replay that lacks the record of `whose`.
fn gone(whose: &str) -> String {
    format!(
        "it was replayed, but nothing the run kept proves its key: \
         the record of {whose} is gone"
    )
}

/// `bolt/x` on its remote, trusting `trust`, its policy ending in `more`;
/// this host signs as `signer`.
fn signed_by(trust: &str, signer: &str, more: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        &format!("trust = {trust}\nremote = \"origin\"\n"),
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.other]\nssh = \"other ssh-ed25519 BBBB\"\n"
        + more;
    let h = Harness::new(&p).as_peer(Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some(signer.into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    });
    h.w().be_host("a");
    h.w().signs_as(signer);
    h
}

fn signed() -> Harness {
    signed_by("[\"box\"]", "box", "")
}

/// Work on each project that passed in its own worktree, so the gate's run
/// replays every check.
fn passed_before(h: &Harness) {
    h.work(
        "unit/a",
        "agent-a",
        &[
            ("a/lib", Some("a2")),
            ("b/lib", Some("b2")),
            ("c/lib", Some("c2")),
        ],
    );
    h.session_run("unit/a");
}

/// The runs of the gate, by whether each may replay.
fn gate_runs(h: &Harness, before: usize) -> Vec<bool> {
    h.w().requests()[before..]
        .iter()
        .map(|r| r.replay)
        .collect()
}

/// Each `unproven` line's keys, by task and why.
fn unproven(h: &Harness) -> Vec<Vec<(String, String)>> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Unproven { keys, .. } => Some(
                keys.into_iter()
                    .map(|UnprovenKey { task, why, .. }| (task, why))
                    .collect(),
            ),
            _ => None,
        })
        .collect()
}

/// The checks each run left not run, with why.
fn not_run(h: &Harness) -> Vec<Vec<(String, String)>> {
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

/// How many times a landing read a combination unsigned.
fn unsigned(h: &Harness) -> usize {
    h.events()
        .iter()
        .filter(|e| matches!(e, Event::Unsigned { .. }))
        .count()
}

fn pair(task: &str, why: &str) -> (String, String) {
    (task.to_string(), why.to_string())
}

/// Submission `id` is not passed, naming `task` as not run for `why`.
fn ends_not_run(h: &Harness, id: u64, task: &str, why: &str) {
    let sub = h.sub(id);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let named: Vec<(String, Option<String>)> = sub
        .failed
        .iter()
        .map(|f| (f.task.clone(), f.not_run.clone()))
        .collect();
    assert_eq!(named, [(task.to_string(), Some(why.to_string()))]);
    assert_eq!(unsigned(h), 0, "never read at a landing");
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: whatever
/// stands for a check at a run's end, a counted result, none of a replay or
/// none of a pass that ran, the landing that follows finds nothing missing.
#[test]
fn what_passes_at_a_runs_end_has_what_its_landing_asks_for() {
    type Arrange = fn(&Harness);
    let cases: [(&str, Arrange, usize); 3] = [
        ("counted", |_| {}, 1),
        (
            "a replay with none",
            |h| h.w().record_gone(&["a:test"], "a:test"),
            2,
        ),
        (
            "a pass that ran with none",
            |h| {
                // Run again, not replayed, its first result not read back.
                h.w().record_gone(&["a:test"], "a:test");
                h.w().results_unread("a:test", true);
            },
            3,
        ),
    ];
    for (case, arrange, runs) in cases {
        let h = signed();
        passed_before(&h);
        let before = h.w().requests().len();
        arrange(&h);
        let one = h.submit("unit/a");
        for _ in 0..24 {
            if !not_run(&h).is_empty() {
                h.w().results_unread("a:test", false);
            }
            h.step();
        }
        assert_eq!(h.sub(one).state, State::Landed, "{case}: {:?}", h.events());
        assert_eq!(unsigned(&h), 0, "{case}: {:?}", h.events());
        assert_eq!(gate_runs(&h, before).len(), runs, "{case}");
    }
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a
/// replay whose manifest is gone is unproven, said in the branch's log with
/// its task and why, and only it runs again, with no replay; the change
/// lands and nobody is blamed.
#[test]
fn a_replay_whose_manifest_is_gone_runs_again_with_no_replay_and_lands() {
    let h = signed();
    passed_before(&h);
    let before = h.w().requests().len();
    h.w().record_gone(&["a:test"], "a:test");
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    assert_eq!(gate_runs(&h, before), [true, false]);
    assert_eq!(h.w().requests()[before + 1].required, ["a:test"]);
    assert_eq!(unproven(&h), [vec![pair("a:test", &gone("a:test"))]]);
    assert!(h.events().iter().any(|e| matches!(
        e,
        Event::ProofMissing { why, .. } if *why == gone("a:test")
    )));
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Blamed { .. } | Event::Unsigned { .. })));
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`: one
/// manifest gone, of a task that two replays depend on, leaves both
/// unproven, and one follow-up runs both.
#[test]
fn one_missing_manifest_of_a_shared_dependency_runs_each_replay_of_it_again() {
    let h = signed();
    passed_before(&h);
    let before = h.w().requests().len();
    h.w().record_gone(&["a:test", "b:test"], "root:install");
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    assert_eq!(gate_runs(&h, before), [true, false]);
    let why = gone("root:install");
    assert_eq!(
        unproven(&h),
        [vec![pair("a:test", &why), pair("b:test", &why)]]
    );
    assert_eq!(unsigned(&h), 0);
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a replay
/// whose key is refused with no file named runs again with no replay, and
/// where its key stays refused its runs end at the bound with why, though an
/// older pass of the key is counted.
#[test]
fn a_replay_whose_key_stays_refused_ends_at_the_bound_with_why() {
    let h = signed();
    passed_before(&h);
    let before = h.w().requests().len();
    h.w().forges("a:test");
    let one = h.submit("unit/a");
    h.settle();
    let why = "a:test: the manifest under its key does not hash to it";
    assert_eq!(unproven(&h), [vec![pair("a:test", why)]]);
    assert_eq!(gate_runs(&h, before), [true, false, false, false]);
    ends_not_run(&h, one, "a:test", why);
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`:
/// a replay whose manifest stays missing ends after four runs, one unproven
/// and three counted, as not passed, naming the check and why.
#[test]
fn a_replay_whose_manifest_stays_missing_ends_after_four_runs() {
    let h = signed();
    passed_before(&h);
    let before = h.w().requests().len();
    h.w().record_gone(&["a:test"], "a:test");
    h.w().keeps_no_proof(Some("/the/store"));
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(gate_runs(&h, before), [true, false, false, false]);
    assert_eq!(unproven(&h).len(), 1);
    assert_eq!(not_run(&h), vec![vec![pair("a:test", UNKEPT)]; 3]);
    ends_not_run(&h, one, "a:test", UNKEPT);
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`:
/// a replay that the runner answers though its run asks for none counts
/// toward the runs in a row, so it too ends at the bound.
#[test]
fn a_replay_answered_where_none_was_asked_for_ends_at_the_bound() {
    let h = signed();
    passed_before(&h);
    let before = h.w().requests().len();
    h.w().replays("a:test");
    h.w().record_gone(&["a:test"], "a:test");
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(gate_runs(&h, before), [true, false, false, false]);
    ends_not_run(&h, one, "a:test", &gone("a:test"));
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: the
/// record of a pass that ran is not read back, while an older pass of its
/// key is counted. It is noticed at the run's end and not at the landing,
/// and where it is never read back the candidate ends at three runs in a
/// row.
#[test]
fn a_pass_never_read_back_is_noticed_at_the_runs_end_and_ends_at_the_bound() {
    let h = signed();
    passed_before(&h);
    // The runner holds no pass to replay, so the gate's run runs it.
    h.w().flaky("a:test", &[sluice_seams::Outcome::Pass; 3]);
    h.w().results_unread("a:test", true);
    let before = h.w().requests().len();
    let one = h.submit("unit/a");
    h.settle();
    assert!(unproven(&h).is_empty(), "no replay of it");
    assert_eq!(gate_runs(&h, before).len(), 3);
    assert_eq!(not_run(&h), vec![vec![pair("a:test", NOT_BORNE_OUT)]; 3]);
    ends_not_run(&h, one, "a:test", NOT_BORNE_OUT);
}

/// satisfies: `a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a replay signed by
/// a signer that the policy does not trust, or by one that `[runs_on]` does
/// not admit for its task, of a key with a counted pass, is not run again:
/// the run's end passes it on, and the landing blames the entry with why.
#[test]
fn a_result_by_a_signer_the_gate_does_not_count_is_blamed_at_the_landing_with_why() {
    let runs_on = "\n[pools.kept]\nhosts = {}\nsigner = \"box\"\n\
                   \n[runs_on]\n\"#gate\" = [\"kept\"]\n";
    for (trust, more, said) in [
        ("[\"box\"]", "", "does not trust: it trusts box"),
        (
            "[\"box\", \"other\"]",
            runs_on,
            "which its [runs_on] does not admit",
        ),
    ] {
        let h = signed_by(trust, "box", more);
        passed_before(&h);
        let before = h.w().requests().len();
        h.w().signs_as("other");
        let one = h.submit("unit/a");
        h.settle();
        assert_eq!(gate_runs(&h, before), [true], "{said}: run once");
        let sub = h.sub(one);
        assert_eq!(sub.state, State::Failed, "{said}: {sub:?}");
        for task in ["a:test", "b:test"] {
            let why = sub
                .failed
                .iter()
                .find(|f| f.task == task)
                .and_then(|f| f.unsigned_pass.clone())
                .unwrap_or_else(|| panic!("{task} says why: {sub:?}"));
            assert!(
                why.contains("signed by other") && why.contains(said),
                "{why}"
            );
        }
        assert_eq!(unsigned(&h), 1);
    }
}

/// satisfies: `a-run-counts-only-through-a-signer-the-gate-trusts`: a result
/// signed by an unlisted signer, with no counted pass of its key, leaves the
/// run open for a host whose results count, and nobody is blamed.
#[test]
fn an_unlisted_signers_result_with_no_counted_pass_leaves_the_run_open() {
    let h = signed();
    h.w().signs_as("other");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..8 {
        if h.events()
            .iter()
            .any(|e| matches!(e, Event::Uncounted { .. }))
        {
            break;
        }
        h.step();
    }
    let events = h.events();
    assert!(
        events.iter().any(
            |e| matches!(e, Event::Uncounted { tasks, .. } if tasks.contains(&"a:test".to_string()))
        ),
        "{events:?}"
    );
    assert!(not_run(&h).is_empty() && unproven(&h).is_empty());
    assert_eq!(h.sub(one).state, State::Testing);
    assert!(!events.iter().any(|e| matches!(e, Event::Blamed { .. })));
    // Its follow-up is there for a host whose results count.
    let doc = h.doc();
    let follow = doc.candidates[0].runs.last().expect("a follow-up");
    assert_eq!(follow.follows, Some(0));
    assert!(follow.ended.is_none(), "{follow:?}");
}

/// A worktree's replay with a counted pass of its key is not run again,
/// though the run kept no manifest of it: a worktree's run is of no
/// combination.
#[test]
fn a_worktrees_replay_with_a_counted_pass_of_its_key_is_not_run_again() {
    let h = signed();
    passed_before(&h);
    h.w().record_gone(&["a:test", "b:test"], "root:install");
    let s = h.sluice();
    let plan = s.session_plan(BRANCH).unwrap().unwrap();
    let session = s.seams().driver.session("unit/a").unwrap();
    let work = s.session_work(&plan, &session, None).unwrap();
    let part = sluice_conformance::shared::session_part(&s);
    let started = s
        .start_session(&plan, "unit/a", &session.head, &work, part)
        .unwrap();
    let sluice_seams::Progress::Finished(report) = s.seams().tests.progress(&started.run).unwrap()
    else {
        panic!("finished")
    };
    let finished = s
        .finish_session(&plan, &session, &started, false, &report)
        .unwrap();
    assert!(report
        .tasks
        .iter()
        .all(|t| matches!(t.source, sluice_seams::Source::Replayed { .. })));
    assert_eq!(report.tasks.len(), 3);
    assert!(finished.unproven.is_empty(), "{:?}", finished.unproven);
}

/// A run whose every manifest is there has no follow-up, whether its checks
/// ran or were replayed.
#[test]
fn a_run_whose_every_manifest_is_there_has_no_follow_up() {
    for replayed in [false, true] {
        let h = signed();
        h.work(
            "unit/a",
            "agent-a",
            &[("a/lib", Some("a2")), ("b/lib", Some("b2"))],
        );
        if replayed {
            h.session_run("unit/a");
        }
        let before = h.w().requests().len();
        let one = h.submit("unit/a");
        h.settle();
        assert_eq!(h.sub(one).state, State::Landed);
        assert_eq!(gate_runs(&h, before), [true]);
        let replays = h
            .results()
            .iter()
            .filter(|r| r.kind == ResultKind::Replayed)
            .count();
        assert_eq!(replays, if replayed { 2 } else { 0 });
    }
}

/// On a branch whose results are not signed, a missing manifest changes
/// nothing: the replays pass by the counted pass of their key.
#[test]
fn a_missing_manifest_changes_nothing_on_a_branch_whose_results_are_not_signed() {
    let h = Harness::bolt();
    passed_before(&h);
    let before = h.w().requests().len();
    h.w().record_gone(&["a:test", "b:test"], "root:install");
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(gate_runs(&h, before), [true]);
    assert!(unproven(&h).is_empty() && not_run(&h).is_empty());
    assert!(h.doc().proof_missing.is_empty());
}

/// What a run's end says of a result that could not be recorded.
const NOT_TAKEN: &str = "the store did not take its result";

/// A result too large to be signed ends its run with no result, and the
/// branch goes on: the check runs again, and the work lands once its result
/// can be signed.
#[test]
fn a_round_goes_on_after_a_result_that_is_too_large() {
    let h = signed();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().too_large(Some("a:test"));
    let one = h.submit("unit/a");
    for _ in 0..24 {
        if !not_run(&h).is_empty() {
            h.w().too_large(None);
        }
        h.step();
    }
    // The run holds the gate's tag, and nothing it reported counts.
    assert_eq!(not_run(&h), [vec![pair("#gate", NOT_TAKEN)]]);
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.events());
}

/// Where the result stays too large, three runs in a row end so and the work
/// goes back to its submitter, and work after it lands.
#[test]
fn a_result_that_stays_too_large_stops_its_own_work_alone() {
    let h = signed();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().too_large(Some("a:test"));
    let before = h.w().requests().len();
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(gate_runs(&h, before).len(), 3);
    assert_eq!(h.sub(one).state, State::Failed, "{:?}", h.events());

    h.w().too_large(None);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    h.settle();
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.events());
}

/// The store refuses the event of a run's end, as one that is too large: the
/// run ends with no result, in the words of sluice alone, and counts toward
/// the retry limit.
#[test]
fn a_run_whose_end_the_store_refuses_ends_with_no_result() {
    let h = Harness::bolt();
    h.w()
        .refuses_events(Some(|e| matches!(e, NamedEvent::RunFinished(_))));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    for _ in 0..20 {
        let _ = h.sluice().step(BRANCH);
    }
    let said = h.w().events();
    let lost = said.iter().filter_map(|e| match e {
        NamedEvent::RunLost(e) => Some(e.reason.clone()),
        _ => None,
    });
    let lost: Vec<_> = lost.collect();
    assert!(!lost.is_empty(), "{said:?}");
    let refused = |r: &v8::RunLostReason| matches!(r, v8::RunLostReason::ResultRefused);
    assert!(lost.iter().all(refused), "{lost:?}");
    assert!(h.w().started().len() <= 3, "it is not tried without end");
    assert_ne!(h.sub(id).state, State::Landed);
}

/// The store refuses an event of the lead: nothing that rests on it is done,
/// while the rest goes on. The branch's status names the event with the
/// store's words and since when, and the lead tries again after a wait that
/// grows.
#[test]
fn a_decision_that_the_store_refuses_waits_and_is_told() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    h.w()
        .refuses_events(Some(|e| matches!(e, NamedEvent::LandingStarted(_))));
    for _ in 0..30 {
        h.step();
    }
    assert_eq!(h.sub(id).state, State::Passed);
    // What does not rest on it goes on.
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let behind = h.submit("unit/b");
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(h.sub(behind).state, State::Passed);
    let view = h.sluice().status(BRANCH).unwrap();
    let [refused] = &view.store_refused[..] else {
        panic!("{:?}", view.store_refused);
    };
    assert_eq!(refused.event, "LandingStarted");
    assert_eq!(refused.words, "it is too large");
    assert!((2..8).contains(&refused.tries.times), "{refused:?}");
    h.w().refuses_events(None);
    h.w().advance(chrono::Duration::minutes(11));
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
    let view = h.sluice().status(BRANCH).unwrap();
    assert!(view.store_refused.is_empty());
}

/// One step of `h`, in which this world is asked a bounded number of times: a
/// round that repeats itself while it holds the branch fails here.
fn bounded_step(h: &Harness) {
    h.w().answers_at_most(Some(20_000));
    let _ = h.sluice().step(BRANCH);
    h.w().answers_at_most(None);
}

/// Whichever event of the work of one the store refuses, each round ends, the
/// work of the other goes on where it does not rest on that, and all of it
/// goes on once the store takes the event.
#[test]
fn a_refused_event_holds_its_own_work_and_ends_every_round() {
    type Is = fn(&NamedEvent) -> bool;
    let of_one: [(&str, Is, State); 6] = [
        (
            "CombinationFormed",
            |e| matches!(e, NamedEvent::CombinationFormed(e) if e.submission_ids.len() == 1),
            State::Landed,
        ),
        (
            "RunPlanned",
            |e| matches!(e, NamedEvent::RunPlanned(_)),
            State::Landed,
        ),
        (
            "RunClaimed",
            |e| matches!(e, NamedEvent::RunClaimed(_)),
            State::Landed,
        ),
        (
            "RunStarted",
            |e| matches!(e, NamedEvent::RunStarted(_)),
            State::Landed,
        ),
        (
            "LandingStarted",
            |e| matches!(e, NamedEvent::LandingStarted(_)),
            State::Landed,
        ),
        (
            "LandingCompleted",
            |e| matches!(e, NamedEvent::LandingCompleted(_)),
            State::Landed,
        ),
    ];
    for (name, is, end) in of_one {
        let h = Harness::bolt();
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let id = h.submit("unit/a");
        h.w().refuses_events(Some(is));
        for _ in 0..12 {
            bounded_step(&h);
        }
        let view = h.sluice().status(BRANCH).unwrap();
        let refused: Vec<&str> = view
            .store_refused
            .iter()
            .map(|r| r.event.as_str())
            .collect();
        assert_eq!(refused, [name]);
        h.w().refuses_events(None);
        for _ in 0..30 {
            h.w().advance(chrono::Duration::minutes(11));
            bounded_step(&h);
        }
        assert_eq!(h.sub(id).state, end, "{name}: {:?}", h.w().events());
        let view = h.sluice().status(BRANCH).unwrap();
        assert!(view.store_refused.is_empty(), "{name}");
    }
}

/// The end of a landing that the branch holds is refused: who then takes the
/// work out changes nothing, since it landed.
#[test]
fn work_that_landed_is_not_cancelled_while_its_end_is_refused() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    h.w()
        .refuses_events(Some(|e| matches!(e, NamedEvent::LandingCompleted(_))));
    let before = h.tip();
    for _ in 0..30 {
        bounded_step(&h);
        if h.tip() != before {
            break;
        }
    }
    assert_ne!(h.tip(), before, "it landed");
    let asked = h.sluice().withdraw(id, &Requester::Operator);
    assert!(matches!(asked, Ok(Ok(_))), "{asked:?}");
    for _ in 0..4 {
        bounded_step(&h);
    }
    h.w().refuses_events(None);
    for _ in 0..4 {
        h.w().advance(chrono::Duration::minutes(11));
        bounded_step(&h);
    }
    let said = h.w().events();
    let cancelled = |e: &NamedEvent| matches!(e, NamedEvent::LandingCancelled(_));
    assert!(!said.iter().any(cancelled), "{said:?}");
    assert_eq!(h.sub(id).state, State::Landed);
}

/// The verdict that the settings of a tree give, or the conflict of a head,
/// is refused: each round ends, and what else waits lands.
#[test]
fn a_refused_verdict_or_conflict_holds_no_other_work() {
    type Is = fn(&NamedEvent) -> bool;
    let kinds: [(&str, Is); 4] = [
        ("MergeConflictFound", |e| {
            matches!(e, NamedEvent::MergeConflictFound(_))
        }),
        ("CombinationFailed", |e| {
            matches!(e, NamedEvent::CombinationFailed(_))
        }),
        ("SubmissionRejected", |e| {
            matches!(e, NamedEvent::SubmissionRejected(_))
        }),
        ("SubmissionWithdrawn", |e| {
            matches!(e, NamedEvent::SubmissionWithdrawn(_))
        }),
    ];
    for (name, is) in kinds {
        let h = Harness::bolt();
        match name {
            "MergeConflictFound" => {
                h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
                h.elsewhere(&[("a/lib", Some("other"))]);
            }
            _ => {
                let unparsed = policy(false, "fail", 4).replace("require = ", "requires = ");
                // Queued with no check of its settings at the submit.
                let head = h.work("unit/a", "agent-a", &[(POLICY_PATH, Some(&unparsed))]);
                h.work("unit/a", "agent-a", &[("note", Some("a"))]);
                h.w().submits_unread(&head);
            }
        }
        let one = h.submit("unit/a");
        h.w().refuses_events(Some(is));
        if name == "SubmissionWithdrawn" {
            h.sluice()
                .withdraw(one, &Requester::Operator)
                .unwrap()
                .unwrap();
        }
        h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
        let two = h.submit("unit/b");
        for _ in 0..30 {
            bounded_step(&h);
        }
        let refused = h.sluice().status(BRANCH).unwrap().store_refused;
        let said: Vec<_> = h.w().events().iter().map(|e| e.name()).collect();
        assert!(
            refused.iter().any(|r| r.event == name),
            "{name}: {refused:?} {said:?}"
        );
        // A combination with no verdict holds what is formed on it.
        if name != "CombinationFailed" {
            assert_eq!(
                h.sub(two).state,
                State::Landed,
                "{name}: {:?}",
                h.w().events()
            );
        }
        h.w().refuses_events(None);
        for _ in 0..30 {
            h.w().advance(chrono::Duration::minutes(11));
            bounded_step(&h);
        }
        let out = [State::Failed, State::Conflict, State::Withdrawn];
        assert!(out.contains(&h.sub(one).state), "{name}");
        assert_eq!(h.sub(two).state, State::Landed, "{name}");
        let refused = h.sluice().status(BRANCH).unwrap().store_refused;
        assert!(refused.is_empty(), "{name}: {refused:?}");
    }
}

/// What must pass before work lands is told by the first landing on the
/// default branch and by each that changes it, and by no landing elsewhere.
/// Where the store refuses that event, the landing stands all the same.
#[test]
fn a_landing_on_the_default_branch_tells_the_gates_that_it_changed() {
    let told = |h: &Harness| -> Vec<v8::BranchGatesChanged> {
        let gates = h.w().events().into_iter().filter_map(|e| match e {
            NamedEvent::BranchGatesChanged(e) => Some(e),
            _ => None,
        });
        gates.collect()
    };
    let lands = |h: &Harness, unit: &str, file: &str, words: &str| {
        h.work(unit, "agent-a", &[(file, Some(words))]);
        let id = h.submit(unit);
        h.settle();
        assert_eq!(h.sub(id).state, State::Landed, "{:?}", h.sub(id));
    };
    let h = Harness::bolt();
    h.w().set_head("main");
    lands(&h, "unit/a", "a/lib", "a2");
    assert!(told(&h).is_empty(), "it is not the default branch");

    let h = Harness::bolt();
    h.w().set_head(BRANCH);
    lands(&h, "unit/a", "a/lib", "a2");
    let [first] = &told(&h)[..] else {
        panic!("the first landing tells them: {:?}", told(&h));
    };
    assert_eq!(first.revision, h.tip().0);
    assert!(first.cause.is_some());
    let gate = &first.gates[0];
    assert_eq!(gate.branch_pattern, "bolt/*");
    assert_eq!(gate.required_checks, ["#gate"]);
    assert_eq!(first.gates.len(), 1);
    lands(&h, "unit/b", "b/lib", "b2");
    assert_eq!(told(&h).len(), 1, "it changed none");

    let two = policy(true, "fail", 4).replace("[\"#gate\"]", "[\"#gate\", \"b:test\"]");
    lands(&h, "unit/c", POLICY_PATH, &two);
    let all = told(&h);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].gates[0].required_checks, ["#gate", "b:test"]);
    assert_eq!(all[1].revision, h.tip().0);

    h.w()
        .refuses_events(Some(|e| matches!(e, NamedEvent::BranchGatesChanged(_))));
    h.work(
        "unit/d",
        "agent-a",
        &[(POLICY_PATH, Some(&policy(true, "fail", 4)))],
    );
    let id = h.submit("unit/d");
    for _ in 0..30 {
        let _ = h.sluice().step(BRANCH);
    }
    assert_eq!(h.sub(id).state, State::Landed);
    assert_eq!(told(&h).len(), 2);
}
