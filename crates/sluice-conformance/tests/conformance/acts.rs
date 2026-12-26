//! The push of a landing: its start stands before it is made, its end is what
//! the branch then holds, whatever stops between the two, and nothing cancels
//! the landing while a push of it is out
//! (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`).

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::records::State;
use sluice_core::{Requester, SubmitHead, SubmitRefusal, SubmitRequest, Withdrew};
use sluice_events::Event;
use sluice_fakes::Fakes;

/// A bolt whose one submission passed, with its landing not pushed yet.
fn ready() -> (Harness, u64) {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    (h, one)
}

/// Each start and end of a landing that the store holds, in order: the
/// landing's id, and what is said of it.
fn landings(h: &Harness) -> Vec<(String, &'static str)> {
    let said = |event| match event {
        Event::LandingStarted(e) => Some((e.landing_id, "started")),
        Event::LandingPushRejected(e) => Some((e.landing_id, "refused")),
        Event::LandingCancelled(e) => Some((e.landing_id, "cancelled")),
        Event::LandingCompleted(e) => Some((e.landing_id, "landed")),
        _ => None,
    };
    h.w().events().into_iter().filter_map(said).collect()
}

/// What is said of the landings, which are of one id.
fn said_of_one(h: &Harness) -> Vec<&'static str> {
    let said = landings(h);
    assert!(said.windows(2).all(|two| two[0].0 == two[1].0), "{said:?}");
    said.into_iter().map(|(_, said)| said).collect()
}

/// satisfies:
/// `an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`: the
/// landing's start stands before anything is sent, with what it moves from
/// and to.
#[test]
fn a_landings_start_is_recorded_before_its_push() {
    let (h, _) = ready();
    let from = h.tip();
    h.w().crash(Crash::BeforeMove);
    assert!(h.sluice().step(BRANCH).is_err());
    assert_eq!(h.tip(), from, "nothing was pushed");
    let landing = h.doc().landing.expect("a landing decided");
    assert_eq!(landing.from, from);
    assert_eq!(said_of_one(&h), ["started"]);
}

/// satisfies: `a-branch-moves-only-from-the-revision-it-expects`,
/// `an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`: stopped
/// before the push or after it, the landing is pushed once, and its end is
/// that of the landing that began.
#[test]
fn a_landing_is_never_done_twice() {
    for crash in [Crash::BeforeMove, Crash::AfterMove] {
        let (h, one) = ready();
        h.w().crash(crash);
        assert!(h.sluice().step(BRANCH).is_err());
        h.settle();
        assert_eq!(h.sub(one).state, State::Landed, "{crash:?}");
        assert_eq!(h.w().moves().len(), 1, "{crash:?}");
        assert_eq!(said_of_one(&h), ["started", "landed"], "{crash:?}");
    }
}

/// A landing that the forge refuses is pushed again as the same landing.
#[test]
fn a_push_made_again_is_of_the_same_landing() {
    let (h, one) = ready();
    h.w().forge_refuses(BRANCH, Some("a rule refuses it"));
    h.step();
    h.w().advance(chrono::Duration::minutes(2));
    h.w().forge_refuses(BRANCH, None);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(said_of_one(&h), ["started", "refused", "landed"]);
}

/// Work whose push is on its way cannot leave: who withdraws it on the lead's
/// computer waits for the push's end, and the work is told as landed alone.
/// Where the forge refuses the push, it leaves then.
#[test]
fn a_withdrawal_during_a_push_waits_for_its_end() {
    for refused in [None, Some("a rule refuses it")] {
        let (h, one) = ready();
        h.w().forge_refuses(BRANCH, refused);
        h.w().before_move(move |world| {
            let beside = Fakes::of(world.clone());
            let asked = Withdrew::Asked {
                branch: BRANCH.into(),
                state: State::Landing,
                lead: None,
            };
            let before = world.events().len();
            for said in [1, 1] {
                let answer = beside.sluice().withdraw(one, &Requester::Operator);
                assert_eq!(answer.unwrap(), Ok(asked.clone()));
                assert_eq!(world.events().len(), before + said, "asked for once");
            }
        });
        h.settle();
        let (state, end, moves) = match refused {
            None => (State::Landed, "landed", 1),
            Some(_) => (State::Withdrawn, "cancelled", 0),
        };
        assert_eq!(h.sub(one).state, state);
        assert_eq!(said_of_one(&h).last(), Some(&end));
        assert_eq!(h.w().moves().len(), moves);
    }
}

/// A lead that starts again reads the branch for a landing that it finds
/// refused, so work that is withdrawn leaves it, whatever the forge says.
#[test]
fn a_withdrawal_leaves_a_refused_landing_after_a_restart() {
    let (h, one) = ready();
    h.w().forge_refuses(BRANCH, Some("a rule refuses it"));
    h.step();
    h.w().restarts("this-host");
    h.withdraw(one, Requester::Operator);
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(h.sub(one).state, State::Withdrawn);
    assert_eq!(said_of_one(&h), ["started", "refused", "cancelled"]);
}

/// Work that no check reads, asked out while nobody led the branch, leaves
/// before a landing beside the queue is chosen, so no round chooses it again.
#[test]
fn work_that_is_to_leave_begins_no_landing_beside_the_queue() {
    let h = Harness::new(&policy(false, "fail", 4));
    h.work("unit/w", "agent-w", &[("c/lib", Some("c2"))]);
    h.submit("unit/w");
    h.settle();
    let before = landings(&h).len();
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.w().restarts("this-host");
    h.withdraw(d, Requester::Operator);
    h.step();
    assert_eq!(h.sub(d).state, State::Withdrawn);
    assert_eq!(landings(&h).len(), before, "nothing began");
}

/// Work that shares no commit with its branch is sent back, work whose merge
/// fails for another reason waits by itself, and the work beside them lands.
#[test]
fn work_that_git_can_not_merge_holds_nobody_else() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let anew = h.w().orphan(&h.tip(), &[("b/lib", "b2")]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.w().submits_unread(&anew);
    let two = h.submit("unit/b");
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let three = h.submit("unit/c");
    let head = h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    h.w().form_fails(&head, Some("the disk is full"));
    let four = h.submit("unit/d");
    for _ in 0..20 {
        h.step();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(three).state, State::Landed);
    assert!(!h.sub(four).state.is_out(), "{:?}", h.sub(four).state);
    let sent = h.sub(two);
    assert_eq!(sent.state, State::Conflict);
    let conflict = sent.conflict.unwrap();
    assert!(conflict.paths.is_empty() && conflict.with.is_empty());

    // A submit of such work is refused.
    h.w().session(&h.place("unit/b"), "agent-b", &anew);
    let request = SubmitRequest {
        head: SubmitHead::Worktree(h.place("unit/b")),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    let refused = h.sluice().submit(&request).unwrap().unwrap_err();
    let SubmitRefusal::Unfit(why) = refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains("shares no commit with bolt/"), "{why}");
}

/// A policy that the branch has left behind and that this sluice refuses
/// stops nothing: no verdict under it covers a gate of now, so each check is
/// run, and a landing from it that was pushed is told as landed.
#[test]
fn a_refused_policy_that_the_branch_left_behind_stops_nothing() {
    use sluice_core::policy::POLICY_PATH;
    let (h, one) = ready();
    let first = h.tip();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let second = h.tip();
    h.w().reads_as(&first, POLICY_PATH, "no = \"policy\"");
    let updated = |h: &Harness| {
        for _ in 0..20 {
            let _ = Fakes::of(h.w().clone()).sluice().step(BRANCH);
        }
    };
    let runs = h.w().requests().len();
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    updated(&h);
    assert_eq!(h.sub(two).state, State::Landed);
    assert!(h.w().requests().len() > runs, "its checks ran");

    // The next one stops between its push and what it writes of it.
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let three = h.submit("unit/c");
    let from = h.tip();
    assert_ne!(from, second);
    h.w().crash(Crash::AfterMove);
    while h.sluice().step(BRANCH).is_ok() {}
    assert_ne!(h.tip(), from);
    assert_eq!(h.sub(three).state, State::Landing);
    h.w().reads_as(&from, POLICY_PATH, "no = \"policy\"");
    updated(&h);
    assert_eq!(h.sub(three).state, State::Landed);

    // So does one whose own policy is refused, once a person mended it.
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let four = h.submit("unit/d");
    h.w().crash(Crash::AfterMove);
    while h.sluice().step(BRANCH).is_ok() {}
    assert_eq!(h.sub(four).state, State::Landing);
    let pushed = h.tip();
    let mended = policy(false, "fail", 2);
    h.w().hand_commit(BRANCH, &[(POLICY_PATH, Some(&mended))]);
    h.w().reads_as(&pushed, POLICY_PATH, "no = \"policy\"");
    updated(&h);
    assert_eq!(h.sub(four).state, State::Landed);
}
