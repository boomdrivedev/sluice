//! A pass the signed run records do not bear out, as a landing reads them
//! again (`a-landing-reads-its-verdict-again-from-the-signed-runs`): a tag
//! is read over the tasks its own runs named, and a pass that still has no
//! signed result the gate counts ends its submission once, with why and
//! what to do, and runs nothing again.
//!
//! The branch's records are on its remote and its policy trusts the signer
//! `box`, as `run_life.rs` and `peers.rs` have it.

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{CandidateState, CheckOutcome, Ended, Event, RunState, State};
use sluice_core::Peer;
use sluice_seams::Outcome;

/// A task `a:test` runs first, which no tag carries: an install.
const INSTALL: &str = "a:install";

/// A branch whose records are on its remote, trusting the signer `box`,
/// every sluice of it this host signing as `box`.
fn signed() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let h = Harness::new(&p).as_peer(Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
    });
    h.w().be_host("a");
    h.w().signs_as("box");
    h
}

/// How many times the log says a combination was read unsigned.
fn unsigned_reads(h: &Harness) -> usize {
    h.events()
        .iter()
        .filter(|e| matches!(e, Event::Unsigned { .. }))
        .count()
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a tag's pass
/// is read again over the tasks its own runs named. A task it depends on
/// that failed an earlier test of the same combination, and that no run of
/// this one named, leaves its pass signed: the same head submitted again
/// lands, read unsigned never. On atlas-kit on 2026-12-10, submission 50 of
/// a bolt was read unsigned after 601 passes of one combination, each run
/// again, for three installs that failed in submission 7's test of it.
#[test]
fn a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed() {
    let h = signed();
    h.w().untagged_task(INSTALL, "a/");
    h.f.tests.depends_on("a:test", INSTALL);
    h.w().flaky(INSTALL, &[Outcome::Fail, Outcome::Pass]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = h.submit("unit/a");
    h.settle();
    let blamed = h.sub(first);
    assert_eq!(blamed.state, State::Failed, "{blamed:?}");
    let combination = blamed.tested.expect("tested").combination;
    assert!(
        h.results().iter().any(|r| r.task == INSTALL
            && r.outcome == Outcome::Fail
            && r.combination == combination
            && r.signer.as_deref() == Some("box")),
        "the install's fail is signed for the combination: {:?}",
        h.results()
    );

    let again = h.submit("unit/a");
    // Rounds enough to land it, and to read it unsigned many times where
    // its pass is read unsigned.
    for _ in 0..16 {
        h.step();
    }
    let landed = h.sub(again);
    assert_eq!(
        landed.tested.as_ref().map(|t| &t.combination),
        Some(&combination),
        "the same combination, tested again"
    );
    assert_eq!(unsigned_reads(&h), 0, "read unsigned: {:?}", h.events());
    assert_eq!(landed.state, State::Landed, "{landed:?}");
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a run written
/// ended passed with no signed result behind it lands nothing. Its
/// submission is blamed once, saying for each check why its pass is not
/// signed, and nothing runs again: no follow-up, no other run of the same
/// combination, however many rounds follow.
#[test]
fn an_unsigned_pass_ends_its_submission_once_with_why_and_runs_nothing_again() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    // A host that can write the state writes the run ended passed, with no
    // signed result behind it.
    let state = h.sluice().seams().state;
    let mut line = sluice_core::line::Line::load(BRANCH, state.read(BRANCH).unwrap()).unwrap();
    for c in &mut line.doc.candidates {
        c.state = CandidateState::Passed;
        for r in &mut c.runs {
            r.state = RunState::Ended;
            r.ended = Some(Ended {
                at: "2026-11-16T09:00:00Z".into(),
                outcomes: r
                    .checks
                    .iter()
                    .map(|c| (c.clone(), CheckOutcome::Passed))
                    .collect(),
                timed_out: false,
                why: None,
                untaken: false,
            });
            r.place = None;
            r.run = None;
        }
    }
    {
        let _g = state.lock(BRANCH).unwrap().unwrap();
        assert!(matches!(
            state.write(BRANCH, line.version, line.changes()).unwrap(),
            sluice_seams::Written::Written(_)
        ));
    }
    h.w().complete_all();
    let asked = h.w().requests().len();
    let opened = |h: &Harness| {
        h.events()
            .iter()
            .filter(|e| matches!(e, Event::Opened { .. }))
            .count()
    };
    let before = opened(&h);
    h.step();
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let why = sub
        .failed
        .iter()
        .find(|f| f.task == "#gate")
        .and_then(|f| f.unsigned_pass.clone())
        .unwrap_or_else(|| panic!("#gate says why its pass is not signed: {sub:?}"));
    assert!(
        why.contains("no result of it on this combination is signed by a signer")
            && why.contains("box"),
        "{why}"
    );
    assert!(h.events().iter().any(|e| matches!(
        e,
        Event::Unsigned { checks, .. } if checks == &["#gate".to_string()]
    )));

    for _ in 0..4 {
        h.w().complete_all();
        h.step();
    }
    assert_eq!(
        unsigned_reads(&h),
        1,
        "read unsigned once: {:?}",
        h.events()
    );
    let blames = h
        .events()
        .iter()
        .filter(|e| matches!(e, Event::Blamed { id, .. } if *id == one))
        .count();
    assert_eq!(blames, 1, "{:?}", h.events());
    assert_eq!(opened(&h), before, "no run opened: {:?}", h.events());
    assert_eq!(h.w().requests().len(), asked, "nothing run again");
    assert_eq!(h.sub(one).state, State::Failed);
    assert!(h.w().moves().is_empty(), "nothing lands");
}
