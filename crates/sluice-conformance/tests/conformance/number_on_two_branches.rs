//! A number more than one branch holds names none of them alone: a
//! lookup by it reads every branch, and is refused naming each branch that
//! holds it, in the records' order, and each that could not be read, with
//! nothing done; a number one branch holds is found as before, over the
//! fakes (`a-number-two-branches-hold-names-neither-alone`).

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{State, Submission};
use sluice_core::{
    AmendRefusal, Lookup, Requester, Several, SubmitHead, SubmitRequest, Unread, WithdrawRefusal,
    Withdrew,
};
use sluice_fakes::Fakes;

/// The other branch that holds the number, listed before `bolt/x`.
const OTHER: &str = "bolt/a";

/// A branch whose records cannot be read, listed between the two.
const REFUSED: &str = "bolt/b";

/// The words its reads are refused with.
const WORDS: &str = "invalid .config/sluice.toml at 4f6fe55f: unknown table [[checkout.cache]]";

/// The number both branches hold.
const N: u64 = 26;

/// `branch` made, under the harness's policy.
fn branch(h: &Harness, name: &str) {
    h.w().init(
        name,
        &[
            (".config/sluice.toml", &policy(false, "fail", 4)),
            ("a/lib", "a1"),
        ],
    );
}

/// The ask that submits `worktree` to `branch`.
fn to(branch: &str, worktree: &str) -> SubmitRequest {
    SubmitRequest {
        head: SubmitHead::Worktree(worktree.into()),
        branch: branch.into(),
        after: vec![],
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    }
}

/// A submission from `worktree` to `branch`, on its tip.
fn submit_to(h: &Harness, branch: &str, worktree: &str, path: &str) -> u64 {
    let head = h.w().work(&h.w().tip(branch), &[(path, Some("new"))]);
    h.w().session(worktree, &format!("agent-{worktree}"), &head);
    h.sluice()
        .submit(&to(branch, worktree))
        .expect("submit runs")
        .expect("accepted")
        .id
}

/// `branch`'s submission `id`, live or finished, from its history.
fn on(h: &Harness, branch: &str, id: u64) -> Submission {
    h.sluice()
        .history(branch)
        .expect("the history reads")
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no submission {id} on {branch}"))
}

/// Submission 26 landed on `bolt/x`, then submission 26 queued on
/// `bolt/a`, as a remote's count and the host's give.
fn landed_and_queued() -> Harness {
    let h = Harness::bolt();
    branch(&h, OTHER);
    h.w().numbers_from(N);
    assert_eq!(submit_to(&h, BRANCH, "unit/x", "a/x"), N);
    h.settle();
    assert_eq!(on(&h, BRANCH, N).state, State::Landed);
    h.w().numbers_from(N);
    assert_eq!(submit_to(&h, OTHER, "unit/a", "a/a"), N);
    h
}

/// Each branch that holds the number, in the records' order.
fn both(unread: Vec<Unread>) -> Several {
    Several {
        branches: vec![OTHER.into(), BRANCH.into()],
        unread,
    }
}

/// satisfies: `a-number-two-branches-hold-names-neither-alone`
#[test]
fn a_number_two_branches_hold_is_refused_naming_both() {
    let h = landed_and_queued();
    let s = h.sluice();
    let version = (h.w().version(OTHER), h.w().version(BRANCH));

    assert_eq!(s.lookup(N).unwrap(), Lookup::Several(both(vec![])));
    assert_eq!(
        s.withdraw(N, &Requester::Operator).unwrap(),
        Err(WithdrawRefusal::Several(both(vec![])))
    );
    assert_eq!(
        s.amend(N, &Requester::Operator, None, Some(5)).unwrap(),
        Err(AmendRefusal::Several(both(vec![])))
    );
    assert_eq!(s.state(N).unwrap(), None);
    assert_eq!(s.landed_as(N).unwrap(), None);

    // Nothing was done to either.
    assert_eq!((h.w().version(OTHER), h.w().version(BRANCH)), version);
    let queued = on(&h, OTHER, N);
    assert_eq!((queued.state, queued.priority), (State::Queued, 0));
    assert_eq!(on(&h, BRANCH, N).state, State::Landed);
}

/// satisfies: `a-number-two-branches-hold-names-neither-alone`,
/// `a-branch-that-cannot-be-read-is-refused-alone`
#[test]
fn a_branch_that_cannot_be_read_is_named_beside_them() {
    let h = landed_and_queued();
    branch(&h, REFUSED);
    submit_to(&h, REFUSED, "unit/b", "a/b");
    h.w().fail_state_reads(REFUSED, Some(WORDS));
    let s = h.sluice();
    let unread = || {
        vec![Unread {
            branch: REFUSED.into(),
            error: WORDS.into(),
        }]
    };

    assert_eq!(s.lookup(N).unwrap(), Lookup::Several(both(unread())));
    assert_eq!(
        s.withdraw(N, &Requester::Operator).unwrap(),
        Err(WithdrawRefusal::Several(both(unread())))
    );
    assert_eq!(
        s.amend(N, &Requester::Operator, None, Some(5)).unwrap(),
        Err(AmendRefusal::Several(both(unread())))
    );
    assert_eq!(on(&h, OTHER, N).state, State::Queued);
}

/// satisfies: `a-number-two-branches-hold-names-neither-alone`
#[test]
fn a_number_one_branch_holds_is_found_as_before() {
    let h = landed_and_queued();
    let one = submit_to(&h, OTHER, "unit/c", "a/c");
    assert_eq!(one, N + 1);
    let s = h.sluice();

    match s.lookup(one).unwrap() {
        Lookup::Found(sub) => assert_eq!((sub.id, sub.branch.as_str()), (one, OTHER)),
        other => panic!("{one} not found on {OTHER}: {other:?}"),
    }
    assert_eq!(s.state(one).unwrap().map(|s| s.branch), Some(OTHER.into()));
    s.amend(one, &Requester::Operator, None, Some(1))
        .unwrap()
        .expect("amended");
    s.step(OTHER).expect("its lead answers");
    assert_eq!(
        s.withdraw(one, &Requester::Operator).unwrap(),
        Ok(Withdrew::Now)
    );
    s.step(OTHER).expect("its lead answers");
    let gone = on(&h, OTHER, one);
    assert_eq!((gone.state, gone.priority), (State::Withdrawn, 1));
    assert!(!on(&h, OTHER, N).state.is_out());
}

/// satisfies: `a-number-two-branches-hold-names-neither-alone`
#[test]
fn the_branch_named_is_read_alone() {
    let h = landed_and_queued();
    branch(&h, REFUSED);
    submit_to(&h, REFUSED, "unit/b", "a/b");
    h.w().fail_state_reads(REFUSED, Some(WORDS));
    let s = h.sluice();

    match s.lookup_on(BRANCH, N).unwrap() {
        Lookup::Found(sub) => {
            assert_eq!((sub.branch.as_str(), sub.state), (BRANCH, State::Landed))
        }
        other => panic!("{BRANCH}'s {N} not found: {other:?}"),
    }
    assert_eq!(
        s.state_on(OTHER, N).unwrap().map(|s| (s.branch, s.state)),
        Some((OTHER.into(), State::Queued))
    );
    assert_eq!(
        s.landed_as_on(BRANCH, N).unwrap(),
        on(&h, BRANCH, N).landed_as
    );
    assert_eq!(s.landed_as_on(OTHER, N).unwrap(), None);

    // Amended and withdrawn on the branch named, the other left as it was.
    s.amend_on(OTHER, N, &Requester::Operator, None, Some(5))
        .unwrap()
        .expect("amended");
    s.step(OTHER).expect("its lead answers");
    assert_eq!(on(&h, OTHER, N).priority, 5);
    assert_eq!(
        s.withdraw_on(BRANCH, N, &Requester::Operator).unwrap(),
        Err(WithdrawRefusal::Final(State::Landed))
    );
    assert_eq!(
        s.withdraw_on(OTHER, N, &Requester::Operator).unwrap(),
        Ok(Withdrew::Now)
    );
    s.step(OTHER).expect("its lead answers");
    assert_eq!(on(&h, OTHER, N).state, State::Withdrawn);
    assert_eq!(on(&h, BRANCH, N).state, State::Landed);
}

/// satisfies: `a-number-two-branches-hold-names-neither-alone`,
/// `a-branch-that-cannot-be-read-is-refused-alone`
#[test]
fn a_branch_named_that_cannot_be_read_is_named_alone() {
    let h = landed_and_queued();
    branch(&h, REFUSED);
    submit_to(&h, REFUSED, "unit/b", "a/b");
    h.w().fail_state_reads(REFUSED, Some(WORDS));
    h.w()
        .fail_state_reads(OTHER, Some("another branch's words"));
    let s = h.sluice();
    let alone = || {
        vec![Unread {
            branch: REFUSED.into(),
            error: WORDS.into(),
        }]
    };

    assert_eq!(s.lookup_on(REFUSED, N).unwrap(), Lookup::Unfound(alone()));
    assert_eq!(s.state_on(REFUSED, N).unwrap(), None);
    assert_eq!(s.landed_as_on(REFUSED, N).unwrap(), None);
    assert_eq!(
        s.amend_on(REFUSED, N, &Requester::Operator, None, Some(5))
            .unwrap(),
        Err(AmendRefusal::NoSuchSubmission(alone()))
    );
    assert_eq!(
        s.withdraw_on(REFUSED, N, &Requester::Operator).unwrap(),
        Err(WithdrawRefusal::NoSuchSubmission(alone()))
    );
}

/// satisfies: `a-number-two-branches-hold-names-neither-alone`
#[test]
fn a_branch_named_that_holds_no_such_number_holds_none() {
    let h = landed_and_queued();
    branch(&h, REFUSED);
    submit_to(&h, REFUSED, "unit/b", "a/b");
    let s = h.sluice();

    assert_eq!(s.lookup_on(REFUSED, N).unwrap(), Lookup::Unfound(vec![]));
    assert_eq!(s.state_on(REFUSED, N).unwrap(), None);
    assert_eq!(s.landed_as_on(REFUSED, N).unwrap(), None);
    assert_eq!(
        s.amend_on(REFUSED, N, &Requester::Operator, None, Some(5))
            .unwrap(),
        Err(AmendRefusal::NoSuchSubmission(vec![]))
    );
    assert_eq!(
        s.withdraw_on(REFUSED, N, &Requester::Operator).unwrap(),
        Err(WithdrawRefusal::NoSuchSubmission(vec![]))
    );
}

/// The store's order gives the numbers. Where another branch's submit comes
/// first and takes the number that this one read, this one is told its own,
/// also where it ends an earlier submission that was sent back.
#[test]
fn a_submit_is_told_the_number_that_the_order_gave_it() {
    let h = Harness::new(&policy(false, "fail", 4));
    branch(&h, OTHER);
    h.fails_with("b:test", "b/lib", "new");
    let blamed = submit_to(&h, BRANCH, "unit/mine", "b/lib");
    h.settle();
    assert_eq!(on(&h, BRANCH, blamed).state, State::Failed);
    let head = h.w().work(&h.w().tip(OTHER), &[("a/lib", Some("new"))]);
    h.w().session("unit/other", "agent-other", &head);
    h.w().before_commit(|world| {
        let beside = Fakes::of(world.clone());
        let request = to(OTHER, "unit/other");
        let first = beside.sluice().submit(&request).unwrap().unwrap();
        assert_eq!(first.id, 2);
    });
    let mine = submit_to(&h, BRANCH, "unit/mine", "c/lib");
    assert_eq!(mine, 3);
    assert_eq!(on(&h, BRANCH, mine).from.worktree, "unit/mine");
}
