//! A pass the signed run records do not bear out, as a landing reads them
//! again (`a-landing-reads-its-verdict-again-from-the-signed-runs`): a tag
//! is read over the tasks its own runs named, a pass whose runs named no
//! task stands with nothing run where the gate reads nothing of what its
//! combination changes, and a pass that still has no signed result the
//! gate counts ends its submission once, with why and what to do, and runs
//! nothing again.
//!
//! The branch's records are on its remote and its policy trusts the signer
//! `box`, as `run_life.rs` and `peers.rs` have it.

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{Beside, CandidateState, CheckOutcome, Ended, Event, RunState, State};
use sluice_core::Peer;
use sluice_seams::{Outcome, Rev};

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
        version: None,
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

/// A first entry landed, so that a verdict covers the branch.
fn covered(h: &Harness) {
    h.work("unit/first", "agent-first", &[("c/lib", Some("c2"))]);
    let first = h.submit("unit/first");
    h.settle();
    assert_eq!(h.sub(first).state, State::Landed, "{:?}", h.sub(first));
    assert!(h.doc().verified, "a verdict covers the branch");
}

/// A host that can write the state writes every run of the branch ended
/// passed for each check it was given, naming no task, with no signed
/// result behind it.
fn forge_passed(h: &Harness) {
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
                never_cached: Vec::new(),
                settings: Vec::new(),
            });
            r.place = None;
            r.run = None;
        }
    }
    let _g = state.lock(BRANCH).unwrap().unwrap();
    assert!(matches!(
        state.write(BRANCH, line.version, line.changes()).unwrap(),
        sluice_seams::Written::Written(_)
    ));
}

/// On a branch a verdict covers, two entries: `unit/a`, whose work
/// changes `a/lib`, and `unit/b`, whose head `b` makes from `unit/a`'s head
/// and the branch's revision. `unit/b` is formed on `unit/a`'s candidate
/// while `unit/a`'s run holds the host's one room, so that `unit/b`'s run
/// starts only once `unit/a` has landed and reads its combination against
/// the revision `unit/a` landed as. Every run runs to its end from then
/// on. Returns both entries' numbers and how many runs had started before
/// them.
fn second_run_after_the_first_lands(
    h: &Harness,
    b: impl Fn(&Rev, &Rev) -> Rev,
) -> (u64, u64, usize) {
    covered(h);
    let before = h.started().len();
    h.w().host_limit(1);
    h.w().hold_runs(true);
    let a = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let b = b(&a, &h.tip());
    assert_ne!(a, b, "two heads");
    h.w().session("unit/b", "agent-b", &b);
    let one = h.submit("unit/a");
    h.step();
    let two = h.submit("unit/b");
    h.step();
    assert_eq!(
        h.started().len(),
        before + 1,
        "a's run alone holds the room"
    );
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    (one, two, before)
}

/// `unit/a`'s head `a` merged into the branch's revision `tip`, as an
/// agent merges a bolt that another entry's work is on its way to: a
/// commit of its own with `a`'s tree.
fn merged(h: &Harness, a: &Rev, tip: &Rev) -> Rev {
    h.w().merge_ours(a, tip, "Merge unit/a into unit/b")
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-run-runs-the-checks-its-candidate-affects`,
/// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects`:
/// an entry whose work the branch already holds, formed behind the entry
/// that brought it and run once that one landed, runs nothing, since its
/// combination changes nothing from the revision it is tested on, and
/// lands with nothing run: no signed result can bear out a pass no task
/// was run for, and the landing's own reading of what the combination
/// changes says the gate reads none of it. On switchboard-kit on
/// 2026-12-16, submission 468 of a bolt, a merge whose tree the bolt
/// already held, formed behind submission 466, which brought that work,
/// was read unsigned for every tag of its gate.
#[test]
fn work_the_branch_already_holds_lands_with_nothing_run() {
    let h = signed();
    let (one, two, before) = second_run_after_the_first_lands(&h, |a, tip| merged(&h, a, tip));
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    let landed = h.sub(two);
    let tested = landed.tested.clone().expect("tested in the chain");
    assert_eq!(
        h.w().tree(&tested.combination),
        h.w().tree(&tested.on),
        "its combination changes nothing from the revision it is tested on"
    );
    assert_eq!(h.started().len(), before + 2, "run once each");
    assert!(
        !h.results()
            .iter()
            .any(|r| r.combination == tested.combination),
        "nothing run, so nothing signed: {:?}",
        h.results()
    );
    assert_eq!(unsigned_reads(&h), 0, "read unsigned: {:?}", h.events());
    assert_eq!(landed.state, State::Landed, "{landed:?}");
}

/// A run that named no task passes with no follow-up: no result is asked of
/// it at its end, since the gate reads nothing of what its combination
/// changes.
#[test]
fn a_run_that_named_no_task_passes_with_no_follow_up() {
    let h = signed();
    let (_, two, before) = second_run_after_the_first_lands(&h, |a, tip| merged(&h, a, tip));
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert_eq!(h.started().len(), before + 2, "run once each");
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Opened { run, .. } if *run > 0)));
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-run-runs-the-checks-its-candidate-affects`: an entry that adds to
/// work the branch already holds only a file no required check reads,
/// tested once the entry that brought that work landed, runs nothing and
/// lands with nothing run, as such work lands beside the chain.
#[test]
fn work_no_check_reads_beyond_what_the_branch_holds_lands_with_nothing_run() {
    let h = signed();
    let (one, two, before) = second_run_after_the_first_lands(&h, |a, tip| {
        h.w()
            .work(&merged(&h, a, tip), &[("notes.md", Some("why"))])
    });
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    let landed = h.sub(two);
    assert!(landed.tested.is_some(), "tested in the chain: {landed:?}");
    assert_eq!(h.started().len(), before + 2, "run once each");
    assert_eq!(unsigned_reads(&h), 0, "read unsigned: {:?}", h.events());
    assert_eq!(landed.state, State::Landed, "{landed:?}");
    assert_eq!(h.file(&h.tip(), "notes.md").as_deref(), Some("why"));
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: on a branch a
/// verdict covers, a run written ended passed naming no task, with no
/// signed result behind it, of work whose change the gate reads, lands
/// nothing: the landing's reading of what the combination changes says a
/// check reads it, so the pass stays unsigned and its entry is blamed.
#[test]
fn a_pass_naming_no_task_of_work_the_gate_reads_stays_unsigned() {
    let h = signed();
    covered(&h);
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let tip = h.tip();
    forge_passed(&h);
    h.w().complete_all();
    h.step();
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let combination = sub.tested.clone().expect("tested").combination;
    assert!(
        h.w().read_pairs().contains(&(tip.clone(), combination)),
        "the landing read what the combination changes: {:?}",
        h.w().read_pairs()
    );
    assert_eq!(unsigned_reads(&h), 1, "{:?}", h.events());
    assert_eq!(h.tip(), tip, "nothing lands");
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`: a
/// pass its runs named no task of, where the landing's reading of what
/// the combination changes fails, stays unsigned and blames its entry
/// once; the same work submitted again, once the reading answers, lands
/// with nothing run, beside the chain, as nothing is ahead of it.
#[test]
fn a_reading_that_fails_holds_the_pass_unsigned_until_the_entry_is_submitted_again() {
    let h = signed();
    h.w().reads_fail(Some("moon could not be equipped"));
    let (one, two, _) = second_run_after_the_first_lands(&h, |a, tip| merged(&h, a, tip));
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    let blamed = h.sub(two);
    assert_eq!(blamed.state, State::Failed, "{blamed:?}");
    assert!(
        blamed.failed.iter().any(|f| f.task == "#gate"
            && f.unsigned_pass
                .as_deref()
                .is_some_and(|w| w.contains("box"))),
        "{blamed:?}"
    );
    assert_eq!(unsigned_reads(&h), 1, "{:?}", h.events());

    h.w().reads_fail(None);
    let again = h.submit("unit/b");
    h.settle();
    let landed = h.sub(again);
    assert_eq!(landed.state, State::Landed, "{landed:?}");
    assert_eq!(landed.beside, Some(Beside::Landed), "{landed:?}");
    assert_eq!(
        unsigned_reads(&h),
        1,
        "read unsigned once: {:?}",
        h.events()
    );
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
    forge_passed(&h);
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
