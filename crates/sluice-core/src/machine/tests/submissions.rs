//! Submit, amend and withdraw.

use std::collections::BTreeSet;

use super::*;
use crate::ops::{AmendRefusal, Requester, WithdrawRefusal};
use crate::records::{CandidateState, State};

fn withdraw(kept: &Kept, submission: u64) -> Request {
    Request::Withdraw(queue::Withdraw {
        submission,
        by: Requester::Operator,
        finished: kept.line.subs.get(&submission).cloned(),
    })
}

fn amend(kept: &Kept, submission: u64, priority: i64) -> Request {
    Request::Amend(queue::Amend {
        submission,
        by: Requester::Operator,
        after: None,
        priority: Some(priority),
        finished: kept.line.subs.get(&submission).cloned(),
    })
}

/// The numbers in the order that a round takes them.
fn order(kept: &Kept) -> Vec<u64> {
    kept.line
        .order(kept.line.doc.base.as_ref(), true, &BTreeSet::new())
        .chain
}

/// Put `submissions` under test as one combination.
fn test(kept: &mut Kept, submissions: &[u64]) {
    let by = record::Writer {
        at: "2026-12-25T12:30:00Z",
        host: "one",
    };
    let id = "c1".to_string();
    record::apply(
        &mut kept.line,
        by,
        &Change::Combined {
            combination: id.clone(),
            on: Rev::new("b0"),
            revision: Rev::new("r1"),
            submissions: submissions.to_vec(),
            every_check: false,
        },
    );
    kept.line.candidate_mut(&id).unwrap().state = CandidateState::Testing;
}

#[test]
fn the_same_state_and_message_give_the_same_decision() {
    let mut kept = Kept::new();
    kept.make(Request::Submit(submit("a", 1))).unwrap();
    let requests = [
        Request::Submit(submit("a", 2)),
        Request::Submit(submit("b", 2)),
        amend(&kept, 1, 5),
        withdraw(&kept, 1),
        withdraw(&kept, 9),
    ];
    for request in requests {
        let message = Message::Request(request);
        let first = kept.ask(&message);
        assert_eq!(kept.ask(&message), first, "{message:?}");
    }
}

#[test]
fn a_refusal_gives_its_reason_and_no_change() {
    let mut kept = Kept::new();
    kept.make(Request::Submit(submit("a", 1))).unwrap();
    kept.line.sub_mut(1).state = State::Landed;
    let before = kept.line.changes();
    let refusal = kept.make(withdraw(&kept, 1)).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::Withdraw(1, WithdrawRefusal::Final(State::Landed))
    );
    assert_eq!(
        refusal.to_string(),
        "the withdrawal of #1 was refused: Final(Landed)"
    );
    assert_eq!(kept.line.changes(), before);

    // One head of an act that is refused refuses the act.
    let mut both = submit("b", 2);
    let mut dirty = submit("c", 3).heads.remove(0);
    dirty.session.dirty = vec!["file".into()];
    both.heads.push(dirty);
    let refusal = kept.make(Request::Submit(both)).unwrap_err();
    assert_eq!(
        refusal,
        Refusal::Submit(vec![(
            "c".into(),
            crate::ops::SubmitRefusal::Dirty(vec!["file".into()])
        )])
    );
    assert_eq!(kept.line.changes(), before);
}

#[test]
fn a_submission_under_test_is_not_overtaken() {
    let mut kept = Kept::new();
    kept.make(Request::Submit(submit("a", 1))).unwrap();
    kept.make(Request::Submit(submit("b", 2))).unwrap();
    test(&mut kept, &[1]);
    let mut urgent = submit("c", 3);
    urgent.priority = 10;
    kept.make(Request::Submit(urgent)).unwrap();
    assert_eq!(order(&kept), [1, 3, 2]);
    // Nor is its own order changed while it is under test.
    assert_eq!(
        kept.make(amend(&kept, 1, -5)).unwrap_err(),
        Refusal::Amend(1, AmendRefusal::UnderTest)
    );
}

#[test]
fn a_submission_keeps_its_place_when_its_host_stops() {
    let mut kept = Kept::new();
    kept.make(Request::Submit(submit("a", 1))).unwrap();
    let mut other = submit("b", 2);
    other.heads[0].session.from.host = Some("two".into());
    kept.make(Request::Submit(other)).unwrap();
    // The host `one`, which submitted #1, is heard of no more: nothing it
    // said or did is in the branch's state but what it wrote.
    let decided = kept.ask(&Message::News).unwrap();
    assert_eq!(decided, (Vec::new(), Vec::new()));
    assert_eq!(order(&kept), [1, 2]);
}

#[test]
fn a_finished_submission_takes_no_amend_or_withdrawal() {
    for state in [State::Landed, State::Withdrawn] {
        let mut kept = Kept::new();
        kept.make(Request::Submit(submit("a", 1))).unwrap();
        kept.line.sub_mut(1).state = state;
        // Among the live rows, and once it has left them, read by its own
        // record.
        for live in [true, false] {
            let (amended, withdrawn) = (amend(&kept, 1, 3), withdraw(&kept, 1));
            let row = kept.line.subs[&1].clone();
            if !live {
                kept.line.subs.remove(&1);
            }
            assert_eq!(
                kept.make(amended).unwrap_err(),
                Refusal::Amend(1, AmendRefusal::NotQueued(state)),
                "live: {live}"
            );
            // One withdrawn already is withdrawn: asking again changes
            // nothing.
            match state {
                State::Withdrawn => assert_eq!(kept.make(withdrawn), Ok(Vec::new())),
                _ => assert_eq!(
                    kept.make(withdrawn).unwrap_err(),
                    Refusal::Withdraw(1, WithdrawRefusal::Final(state)),
                    "live: {live}"
                ),
            }
            kept.line.subs.insert(1, row);
        }
    }
}

#[test]
fn a_blamed_submission_can_be_withdrawn_or_replaced() {
    let blamed = || {
        let mut kept = Kept::new();
        kept.make(Request::Submit(submit("a", 1))).unwrap();
        kept.line.sub_mut(1).state = State::Failed;
        kept
    };
    let mut kept = blamed();
    kept.make(withdraw(&kept, 1)).unwrap();
    assert_eq!(kept.line.subs[&1].state, State::Withdrawn);

    let mut kept = blamed();
    let changes = kept.make(Request::Submit(submit("a", 2))).unwrap();
    // The new submission of the work answers the blame for its reader.
    assert_eq!(
        changes[0],
        Change::Withdrawn {
            submission: 1,
            by: "resubmission".into(),
            handed_over_to: None,
            answers: kept_answer(),
        }
    );
    assert_eq!(kept.line.subs[&1].state, State::Withdrawn);
    assert_eq!(kept.line.subs[&2].attempt, 2);
    assert_eq!(order(&kept), [2]);
}

fn kept_answer() -> Option<String> {
    Some("1:failed".into())
}
