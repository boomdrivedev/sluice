//! What the events of the other features bring about on a branch, beside its
//! straight way from a submit to a landing.

use std::collections::BTreeSet;

use sluice_seams::{
    ActCame, ActKind, ActResult, FailedBy, Printed, Refused, RunDetail, SettingsRefusal,
    StartFailed, TaskTests,
};

use super::super::super::act::{act_of, Begin, Outcome};
use super::super::super::asks::{Ask, OpenAsked};
use super::super::super::facts::{Accept, Made};
use super::super::super::holds::{Found, GateRead, Lacks, Tree, Weigh};
use super::super::super::landing::{BesideFound, BesideRead, FoundLanded};
use super::super::super::log::results;
use super::super::super::queue::Amend;
use super::super::super::report::{JobEnd, Kept, Unsigned};
use super::super::super::runs::{Look, Spare};
use super::super::super::takes::Take;
use super::super::super::{holds, pool_claim, things, Job};
use super::*;
use crate::asked::AskedFor;
use crate::records::{HeldEntry, RecordedTests, ResultKind};

/// How many events of the order `is` picks.
fn count(w: &World, is: impl Fn(&Event) -> bool) -> usize {
    w.log.iter().filter(|(e, _)| is(e)).count()
}

fn amend(submission: u64, after: Option<Vec<u64>>, priority: Option<i64>) -> Request {
    Request::Amend(Amend {
        submission,
        by: Requester::Operator,
        after,
        priority,
        finished: None,
    })
}

/// `a` leads, and `works` wait, none of them formed.
fn waiting(hosts: &[&'static str], works: &[&str]) -> World {
    let mut w = World::new(hosts);
    w.take_lead(A);
    for (n, work) in works.iter().enumerate() {
        w.submit(A, work, n as u64 + 1);
    }
    w.order(A);
    w
}

/// `host` lands what passed.
fn lands(w: &mut World, host: usize) {
    w.land(host).unwrap();
    w.order(host);
    let landing = w.begun(host).unwrap();
    let came = w.push(host, &landing);
    w.pushed(host, &landing, came);
}

/// Another host asks for another order, and the lead answers: what waits
/// moves, and what is under test keeps its place.
#[test]
fn a_new_order_is_the_leads_to_give() {
    let mut w = waiting(&["a", "b"], &["x", "y"]);
    w.make(B, amend(2, None, Some(5)));
    assert_eq!(w.line().subs[&2].priority, 0, "nobody answered yet");
    w.make(A, Request::Answer);
    assert_eq!(w.line().subs[&2].priority, 5);
    // This request crosses the lead's own decision to test it.
    w.ask(B, amend(1, None, Some(9))).unwrap();
    w.form(A);
    let line = w.line();
    assert!(line.doc.candidates.iter().any(|c| c.submissions == [2, 1]));
    w.order(B);
    w.make(A, Request::Answer);
    assert_eq!(w.line().subs[&1].priority, 0);
    assert_eq!(count(&w, |e| matches!(e, Event::ReorderRefused(_))), 1);
    // Each request has one answer.
    let events = w.log.len();
    w.make(A, Request::Answer);
    assert_eq!(w.log.len(), events);
}

/// Work that is to land after a submission which this branch never had can
/// never land, so it is taken out with the reason.
#[test]
fn work_after_a_submission_that_nobody_knows_is_taken_out() {
    let mut w = World::new(&["a", "b"]);
    w.take_lead(A);
    w.submit(B, "x", 1);
    for event in &mut w.hosts[B].waiting {
        if let Event::WorkSubmitted(e) = event {
            let other = "00000000-0000-4000-8000-000000000000";
            e.land_after_submission_ids.push(other.into());
        }
    }
    w.order(B);
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Withdrawn);
    let why = w.log.iter().find_map(|(e, _)| match e {
        Event::SubmissionWithdrawn(e) => Some((e.reason.clone(), e.error_message.clone())),
        _ => None,
    });
    let (reason, words) = why.unwrap();
    assert!(matches!(
        reason,
        v8::SubmissionWithdrawnReason::InvalidOrder
    ));
    assert!(words.unwrap().contains("00000000"));
}

/// `x` waits, and `b` submits newer work of it with `y`, as one group.
fn group() -> World {
    let mut w = waiting(&["a", "b"], &["x"]);
    let mut request = submit("x", 2);
    request.heads[0].submitted.head = commit("x-2");
    let mut other = submit("y", 3).heads.remove(0);
    other.submitted.head = commit("y-3");
    request.heads.push(other);
    request.read.recorded.clone_from(&w.line().doc.base);
    request.read.tip.clone_from(&request.read.recorded);
    w.ask(B, Request::Submit(request)).unwrap();
    assert_eq!(w.hosts[B].waiting.len(), 2);
    w
}

/// Submissions that come together count once each of them is there: until
/// then none is formed, and none replaces earlier work.
#[test]
fn a_group_counts_once_it_is_whole() {
    let mut w = group();
    let second = w.hosts[B].waiting.pop().unwrap();
    w.order(B);
    w.make(A, Request::Answer);
    assert!(!w.state(1).is_out(), "nothing replaces it yet");
    w.form(A);
    let formed = |w: &World| -> Vec<Vec<u64>> {
        let line = w.line();
        line.doc
            .candidates
            .iter()
            .map(|c| c.submissions.clone())
            .collect()
    };
    assert_eq!(formed(&w), [vec![1]]);

    w.log.push((second, "b"));
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Withdrawn, "replaced");
    w.form(A);
    assert_eq!(formed(&w), [vec![2], vec![2, 3]]);
}

/// A member that leaves before its group is whole takes the group with it,
/// so no half of it lands.
#[test]
fn a_group_that_one_leaves_goes_out_whole() {
    let mut w = group();
    let mut third = w.hosts[B].waiting.clone();
    for event in w.hosts[B].waiting.iter_mut().chain(&mut third) {
        if let Event::WorkSubmitted(e) = event {
            e.group_size = 3;
        }
    }
    w.order(B);
    w.withdraw(B, 3);
    w.order(B);
    w.make(A, Request::Answer);
    assert_eq!(
        (w.state(2), w.state(3)),
        (State::Withdrawn, State::Withdrawn)
    );
    assert!(!w.state(1).is_out(), "nothing replaced it");
    let broken = |e: &Event| match e {
        Event::SubmissionWithdrawn(e) => {
            matches!(e.reason, v8::SubmissionWithdrawnReason::GroupIncomplete)
        }
        _ => false,
    };
    assert_eq!(count(&w, broken), 2);
}

/// Two hosts that take one landing of the base make one submission, and a
/// take of a newer landing leaves the one that is under test.
#[test]
fn one_landing_of_the_base_is_taken_once() {
    let take = |number, head: &str| {
        Request::Take(Take {
            number,
            base: "trunk".into(),
            head: commit(head),
            span: None,
            starts: false,
        })
    };
    let mut w = waiting(&["a", "b"], &[]);
    w.ask(A, take(1, "t1")).unwrap();
    w.ask(B, take(1, "t1")).unwrap();
    w.order(A);
    w.order(B);
    assert!(!w.last_counted());
    assert_eq!(w.line().subs.len(), 1);
    w.make(A, take(2, "t2"));
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Withdrawn, "it was not under test");
    w.form(A);
    w.make(A, take(3, "t3"));
    w.make(A, Request::Answer);
    assert!(!w.state(2).is_out(), "it is under test");
}

/// Work that the branch holds already is out of the queue as landed.
#[test]
fn work_that_the_branch_holds_already_has_landed() {
    let mut w = waiting(&["a"], &["x", "y"]);
    let found = FoundLanded {
        at: commit("b0"),
        landed: vec![(1, commit("b0"))],
    };
    w.make(A, Request::FoundLanded(found));
    assert_eq!(w.state(1), State::Landed);
    assert!(!w.state(2).is_out());
}

/// A branch that lacks its last landing takes nothing until a person says
/// that it may go on, or it holds the landing again.
#[test]
fn a_branch_that_lost_a_landing_waits_for_a_person() {
    for accepts in [true, false] {
        let mut w = passed(&["a", "b"], &["x"]);
        lands(&mut w, A);
        let landed = w.tip.clone();
        w.tip = commit("forced");
        w.been = vec![w.tip.clone()];
        w.read_branch(A);
        w.read_branch(A);
        assert_eq!(count(&w, |e| matches!(e, Event::LandingMissing(_))), 1);
        assert!(w.line().doc.held.is_some());
        if accepts {
            let accept = Accept {
                revision: commit("forced"),
                lacked: landed,
                by: "operator".into(),
            };
            w.make(B, Request::Accept(accept));
            assert!(w.line().doc.held.is_some(), "the lead answers it");
            w.make(A, Request::Answer);
            w.read_branch(A);
            assert_eq!(w.line().doc.base, Some(commit("forced")));
        } else {
            w.tip = landed.clone();
            w.been.push(landed.clone());
            w.read_branch(A);
            assert_eq!(w.line().doc.base, Some(landed));
        }
        assert!(w.line().doc.held.is_none());
        w.submit(A, "y", 2);
        w.order(A);
        w.form(A);
        w.test(A, &[2], Outcomes::Pass);
        lands(&mut w, A);
        assert_eq!(w.state(2), State::Landed);
    }
}

/// The push that moves the branch aside, which `came` to this.
fn moves_aside(w: &mut World, came: ActCame) {
    let aside = crate::acts::Aside {
        to: "ended/main".into(),
        at: commit("b0"),
    };
    w.make(A, Request::Begin(crate::acts::set_aside("main", &aside)));
    let open = w.line().doc.open_acts.pop().expect("the push began");
    let ended = Message::Ended {
        act: act_of(&open),
        end: Ends::Done(Outcome::Came(came)),
    };
    w.hear(A, &ended).unwrap();
    w.order(A);
}

/// A push that moves the branch aside and has no known end can still arrive,
/// so the lead takes a new term, and the act stays open until the branch is
/// read in it. Its known end and the archive are one decision.
#[test]
fn a_move_aside_with_no_known_end_takes_a_new_term() {
    let mut w = waiting(&["a"], &[]);
    let term = w.hosts[A].term;
    moves_aside(&mut w, ActCame::unknown("the time ran out"));
    assert_eq!(w.hosts[A].term, term.map(|t| t + 1));
    let open = w.line().doc.open_acts;
    assert_eq!(open.len(), 1);
    w.goes_on(A);
    let done = Message::Ended {
        act: act_of(&open[0]),
        end: Ends::Done(Outcome::Came(ActCame::done())),
    };
    w.hear(A, &done).unwrap();
    let said: Vec<&str> = w.hosts[A].waiting.iter().map(Event::name).collect();
    assert_eq!(said, ["v8.ExternalCallFinished", "v8.BranchArchived"]);
}

/// An archived branch begins anew under its name: what waited there does not
/// count, and its numbers and its terms go on.
#[test]
fn an_archived_branch_begins_anew_and_counts_on() {
    for deleted in [true, false] {
        let mut w = waiting(&["a"], &["x"]);
        w.form(A);
        w.test(A, &[1], Outcomes::Fail);
        w.judge(A, &[1]).unwrap();
        w.make(A, Request::Answer);
        assert_eq!(w.state(1), State::Failed);
        match deleted {
            true => w.make(A, Request::Removed(Some(commit("b0")))),
            false => moves_aside(&mut w, ActCame::done()),
        }
        assert_eq!(w.state(1), State::Withdrawn, "nor is it sent back there");
        assert!(w.line().doc.base.is_none());
        let last = w.line().doc.named.deleted_at;
        assert_eq!(last, deleted.then(|| commit("b0")));
        let made = Made {
            from: "trunk".into(),
            at: commit("b0"),
        };
        w.make(A, Request::Made(made));
        w.read_branch(A);
        w.submit(A, "y", 2);
        w.order(A);
        assert_eq!(w.line().subs.keys().max(), Some(&2));
        w.form(A);
        w.test(A, &[2], Outcomes::Pass);
        lands(&mut w, A);
        assert_eq!(w.state(2), State::Landed);
        w.take_lead(A);
        assert_eq!(w.hosts[A].term, Some(2));
    }
}

/// What is known of a launch and of a group holds over the archive of the
/// branch, for a new branch of the same name.
#[test]
fn a_branch_made_again_knows_the_launches_and_the_groups_before_it() {
    let mut w = waiting(&["a"], &["x"]);
    let submit = |w: &mut World, work: &str, n, change: &dyn Fn(&mut v8::WorkSubmitted)| {
        w.submit(A, work, n);
        let last = w.hosts[A].waiting.iter_mut().rev();
        let mut works = last.filter_map(|e| match e {
            Event::WorkSubmitted(e) => Some(e),
            _ => None,
        });
        change(works.next().unwrap());
        w.order(A);
    };
    let of_group = |e: &mut v8::WorkSubmitted| {
        e.group_id = Some("g1".into());
        e.group_size = 2;
    };
    submit(&mut w, "y", 2, &of_group);
    submit(&mut w, "z", 3, &|e| {
        e.launch_id = Some("l1".into());
        e.lease_number = Some(2);
    });
    let launched = |id: &'static str, at| {
        move |e: &mut v8::WorkSubmitted| {
            e.drive_id = Some("d1".into());
            e.launch_id = Some(id.into());
            e.launch_event_number = Some(at);
        }
    };
    submit(&mut w, "u", 4, &launched("l3", 7));
    moves_aside(&mut w, ActCame::done());
    let made = Made {
        from: "trunk".into(),
        at: commit("b0"),
    };
    w.make(A, Request::Made(made));
    w.read_branch(A);
    submit(&mut w, "v", 5, &of_group);
    submit(&mut w, "z", 6, &|e| {
        e.launch_id = Some("l1".into());
        e.lease_number = Some(1);
    });
    submit(&mut w, "u", 7, &launched("l2", 3));
    w.make(A, Request::Answer);
    for late in [5, 6, 7] {
        assert_eq!(w.state(late), State::Withdrawn, "#{late}");
    }
    let reasons = w.reasons();
    assert_eq!(reasons[&5], "GroupIncomplete");
}

/// The settings that the branch itself has wrong hold the submissions that
/// meet them, blame nobody, and let them go once they are right.
#[test]
fn a_problem_of_the_branch_holds_what_meets_it() {
    let entry = |check: &str| HeldEntry {
        check: check.into(),
        why: format!("no task {check}"),
    };
    let mut w = waiting(&["a"], &["x", "y"]);
    w.form(A);
    let read = holds::Read {
        gate: w.gate(A),
        combination: w.combination(A, &[1]),
        found: Found::Fails(Tree::Held {
            entries: vec![entry("u:test"), entry("v:test")],
            ahead: Vec::new(),
        }),
    };
    w.make(A, Request::TreeRead(read));
    let problems = |w: &World| w.line().doc.named.problems.len();
    assert_eq!(problems(&w), 2);
    assert_eq!(w.line().doc.gate_held.unwrap().entries.len(), 2);
    assert!(!w.state(1).is_out());
    w.form(A);
    let held = w.line().doc.gate_held.unwrap().ids;
    let line = w.line();
    let mut formed = line.doc.candidates.iter().flat_map(|c| &c.submissions);
    assert!(formed.all(|id| !held.contains(id)), "{held:?}");

    let weigh = |w: &World, left: Vec<HeldEntry>| {
        Request::Weigh(Weigh {
            at: w.line().doc.base.unwrap(),
            key_changed: false,
            gate: Some(GateRead {
                left,
                clear: BTreeSet::new(),
            }),
        })
    };
    w.push_by_hand("b1");
    w.read_branch(A);
    let one = weigh(&w, vec![entry("v:test")]);
    w.make(A, one);
    assert_eq!(problems(&w), 1);
    w.push_by_hand("b2");
    w.read_branch(A);
    let none = weigh(&w, Vec::new());
    w.make(A, none);
    assert_eq!(problems(&w), 0);
    assert!(w.line().doc.gate_held.is_none());
    w.form(A);
    w.test(A, &[1], Outcomes::Pass);
    assert_eq!(w.state(1), State::Passed);
}

/// Work that no check reads lands beside the queue on a commit that is
/// covered. What passed on the commit before it lands behind it with no new
/// run.
#[test]
fn work_that_no_check_reads_lands_beside_what_is_tested() {
    let mut w = passed(&["a"], &["x"]);
    lands(&mut w, A);
    w.submit(A, "y", 2);
    w.order(A);
    w.form(A);
    w.test(A, &[2], Outcomes::Pass);
    w.submit(A, "z", 3);
    w.order(A);
    let beside = BesideRead {
        gate: w.gate(A),
        passed_over: BTreeSet::new(),
        waiting_takes: BTreeSet::new(),
        missing: Vec::new(),
        read: vec![(
            3,
            BesideFound::Lands {
                formed: commit("beside"),
                commit: commit("beside"),
            },
        )],
    };
    w.make(A, Request::Beside(beside));
    let landing = w.begun(A).unwrap();
    assert!(landing.beside);
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    assert_eq!((w.state(2), w.state(3)), (State::Passed, State::Landed));
    let planned = count(&w, |e| matches!(e, Event::RunPlanned(_)));
    lands(&mut w, A);
    assert_eq!((w.landings(2), w.landings(3)), (1, 1));
    assert_eq!(count(&w, |e| matches!(e, Event::RunPlanned(_))), planned);
}

/// A combination that is given up says why, and nobody is blamed for it.
#[test]
fn a_combination_given_up_says_why() {
    use v8::CombinationDiscardedReason as Why;
    type Gives = fn(&mut World) -> Arrange;
    let cases: [(Gives, Why); 4] = [
        (
            |w| {
                w.withdraw(A, 1);
                w.order(A);
                w.make(A, Request::Answer);
                w.arrange(A)
            },
            Why::SubmissionLeft,
        ),
        (
            |w| {
                let mut read = w.arrange(A);
                read.awaiting = BTreeSet::from([1]);
                read
            },
            Why::ApprovalMissing,
        ),
        (
            |w| {
                let mut read = w.arrange(A);
                read.unfit = BTreeSet::from([w.combination(A, &[1])]);
                read
            },
            Why::NoLongerMerges,
        ),
        (
            |w| {
                w.push_by_hand("by-hand");
                w.read_branch(A);
                w.arrange(A)
            },
            Why::BranchMoved,
        ),
    ];
    for (gives, why) in cases {
        let mut w = waiting(&["a"], &["x", "y"]);
        w.form(A);
        let first = w.combination(A, &[1]);
        let read = gives(&mut w);
        // The queue is formed anew, whole.
        for _ in 0..4 {
            let acts = w.ask(A, Request::Arrange(read.clone())).unwrap();
            for act in acts {
                let Job::Merge(merge) = act.job() else {
                    panic!("{act:?}");
                };
                let merged = commit(&format!("{}+{}", merge.onto(), merge.head));
                let end = Ends::Done(Outcome::Merged(merged));
                w.hear(A, &Message::Ended { act, end }).unwrap();
            }
            w.order(A);
        }
        let given = w.log.iter().find_map(|(e, _)| match e {
            Event::CombinationDiscarded(e) if e.combination_id == first => Some(&e.reason),
            _ => None,
        });
        assert_eq!(format!("{given:?}"), format!("{:?}", Some(why)));
        assert_eq!(count(&w, |e| matches!(e, Event::SubmissionRejected(_))), 0);
    }
}

/// A call to the outside stands from its start to its end, whoever leads
/// then.
#[test]
fn a_call_to_the_outside_stands_until_its_end() {
    let mut w = waiting(&["a", "b"], &[]);
    let begin = Begin {
        kind: ActKind::Comment,
        target: "pull/7".into(),
    };
    w.make(A, Request::Begin(begin.clone()));
    w.take_lead(B);
    let open = w.line().doc.open_acts;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].target, "pull/7");
    // The same call is not begun again beside it.
    w.make(B, Request::Begin(begin.clone()));
    assert_eq!(w.line().doc.open_acts.len(), 1);
    assert_eq!(w.line().doc.open_acts[0].id, open[0].id);
    let act = Act::new(
        &open[0].id,
        std::time::Duration::from_secs(1),
        Job::Outside(open[0].clone()),
    );
    let end = Ends::Done(Outcome::Came(ActCame::failed("it is closed")));
    w.hear(B, &Message::Ended { act, end }).unwrap();
    w.order(B);
    assert!(w.line().doc.open_acts.is_empty());
    // Made again, it is a call of its own.
    w.make(B, Request::Begin(begin));
    let again = w.line().doc.open_acts;
    assert_eq!(again.len(), 1);
    assert_ne!(again[0].id, open[0].id);
}

/// A file that a check's key names and the branch lacks holds the work that
/// meets it, until somebody brings the file.
#[test]
fn a_file_that_the_branch_lacks_holds_the_work_that_needs_it() {
    let mut w = passed(&["a"], &["x"]);
    let lacks = Lacks {
        combination: w.combination(A, &[1]),
        lacking: vec![(
            0,
            vec![Refused {
                task: "a:test".into(),
                key: "k".into(),
                why: "its key names a file".into(),
                file: Some("file".into()),
            }],
        )],
    };
    w.make(A, Request::Lacks(lacks));
    let hold = w.line().doc.key_held.unwrap();
    assert_eq!((hold.check.as_str(), hold.ids), ("a:test", vec![1]));
    assert_eq!(count(&w, |e| matches!(e, Event::BranchProblemFound(_))), 1);
    w.push_by_hand("b1");
    w.read_branch(A);
    let weigh = Weigh {
        at: commit("b1"),
        key_changed: true,
        gate: None,
    };
    w.make(A, Request::Weigh(weigh));
    assert!(w.line().doc.key_held.is_none());
    assert!(w.line().doc.named.problems.is_empty());
}

/// A file whose name reads as a secret of a vendor holds the work as any
/// other: the store takes the name that the event gives.
#[test]
fn a_missing_file_is_named_as_the_store_takes_it() {
    let mut w = passed(&["a"], &["x"]);
    let lacks = Lacks {
        combination: w.combination(A, &[1]),
        lacking: vec![(
            0,
            vec![Refused {
                task: "a:test".into(),
                key: "k".into(),
                why: "its key names a file".into(),
                file: Some("data/sk-4f8a1c9b2d7e6a5f3b0c8d1e.json".into()),
            }],
        )],
    };
    w.make(A, Request::Lacks(lacks));
    let hold = w.line().doc.key_held.unwrap();
    assert!(!hold.file.contains("sk-4f8a"), "{}", hold.file);
    assert_eq!(hold.file, crate::told::name(&hold.file));
}

/// A failure under a key that the tree does not bear out proves nothing, so it
/// keeps no work from the hold that a file missing for another check of the
/// same run brings, whichever computer ran it.
#[test]
fn a_failure_that_nothing_proves_leaves_the_hold_for_a_missing_file() {
    for host in [A, B] {
        let mut w = waiting(&["a", "b"], &["x"]);
        w.form(A);
        w.claim(host, &[1]).unwrap();
        w.order(host);
        let How::Reported(mut read) = w.report(host, &[1], Outcomes::Fail) else {
            panic!("a report");
        };
        let why = "its key is not what the tree gives";
        let refused = |task: &str, why: &str, file: Option<&str>| Refused {
            task: task.into(),
            key: read.report.tasks[0].hash.clone(),
            why: why.into(),
            file: file.map(str::to_string),
        };
        let lacks = refused("b:test", "its key names a file", Some("file"));
        read.refused = vec![refused("a:test", why, None)];
        read.lacking = vec![lacks.clone()];
        read.report.tasks.retain(|t| t.task != "b:test");
        let name = w.hosts[host].name;
        w.end(host, &[1], name, How::Reported(read));
        w.order(host);
        let c = w.combination(A, &[1]);
        let failed = w.line().candidate(&c).unwrap().failed.clone();
        let [failed] = &failed[..] else {
            panic!("{failed:?}");
        };
        assert!(failed.unsigned.as_deref().unwrap().contains(why));
        let lacks = Lacks {
            combination: c,
            lacking: vec![(0, vec![lacks])],
        };
        w.make(A, Request::Lacks(lacks));
        assert_eq!(w.line().doc.key_held.unwrap().check, "b:test");
        assert!(!w.state(1).is_out());
        assert_ne!(w.state(1), State::Failed);
    }
}

/// Newer work of a pull request ends the work of that pull request that was
/// sent back, and not that of a branch that has the name of the pull
/// request's own branch.
#[test]
fn new_work_of_a_pull_request_ends_its_own_failure_alone() {
    let mut w = waiting(&["a"], &["x"]);
    let of_pull = |w: &mut World, n| {
        w.submit(A, "pull/12", n);
        let last = w.hosts[A].waiting.iter_mut().rev();
        let mut works = last.filter_map(|e| match e {
            Event::WorkSubmitted(e) => Some(e),
            _ => None,
        });
        works.next().unwrap().source_branch = "x".into();
        w.order(A);
    };
    let fails = |w: &mut World, n| {
        w.form(A);
        w.test(A, &[n], Outcomes::Fail);
        w.judge(A, &[n]).unwrap();
        w.make(A, Request::Answer);
        assert_eq!(w.state(n), State::Failed);
    };
    fails(&mut w, 1);
    of_pull(&mut w, 2);
    fails(&mut w, 2);
    of_pull(&mut w, 3);
    assert_eq!(w.state(1), State::Failed);
    assert_eq!(w.state(2), State::Withdrawn);
}

/// The same ask again gives the first submission back, also where the store
/// keeps less of its title than the ask holds.
#[test]
fn an_ask_with_a_long_title_is_given_back() {
    let mut w = waiting(&["a"], &["x"]);
    for n in [2, 3] {
        let mut request = submit("y", 2);
        request.read.tip = Some(w.tip.clone());
        request.read.recorded = w.seen(A).doc.base;
        request.heads[0].submitted.head = commit("y");
        request.heads[0].number = n;
        request.heads[0].id = format!("0190b1c2-000{n}-8c3e-9e21-4f0d6b7c8a91");
        request.heads[0].subject = Some("long ".repeat(100));
        w.make(A, Request::Submit(request));
    }
    assert_eq!(count(&w, |e| matches!(e, Event::WorkSubmitted(_))), 2);
}

/// A request names who asked, and a combination's end how many are tested at
/// once from then on.
#[test]
fn the_events_say_who_asked_and_how_many_are_tested_at_once() {
    let mut w = waiting(&["a"], &["x", "y"]);
    w.make(A, amend(2, None, Some(5)));
    let asked = w.log.iter().find_map(|(e, _)| match e {
        Event::ReorderRequested(e) => Some(e.requested_by.clone()),
        _ => None,
    });
    assert_eq!(asked.as_deref(), Some("operator"));

    w.make(A, amend(2, None, Some(0)));
    w.form(A);
    w.test(A, &[1], Outcomes::Fail);
    w.judge(A, &[1]).unwrap();
    w.order(A);
    let most = w.log.iter().find_map(|(e, _)| match e {
        Event::CombinationFailed(e) => usize::try_from(e.max_parallel_combinations).ok(),
        _ => None,
    });
    assert!(most.is_some_and(|most| most > 0));
    assert_eq!(most, Some(w.line().doc.window));
}

/// That its events have their places wakes who waits for them. The lead asks
/// the remote for the branch on news of it alone.
#[test]
fn a_place_in_the_order_has_the_lead_read_nothing_again() {
    let mut w = waiting(&["a"], &["x"]);
    let written = w.log.len();
    let told = w.hear(A, &Message::EventsConfirmed).unwrap();
    assert!(told.is_empty(), "{told:?}");
    let news = w.hear(A, &Message::News).unwrap();
    assert!(news.iter().any(|act| matches!(act.job(), Job::Read(_))));
    w.order(A);
    assert_eq!(w.log.len(), written);
}

/// What a run's end says of each check reaches every computer: the names of
/// the tests that failed, those that are in quarantine apart, and where what
/// it printed is. The computer that keeps the report reads the rest there.
#[test]
fn a_runs_end_names_the_tests_that_failed() {
    let (own, flaky, held) = ("t::own", "t::flaky", "t::held");
    for (failed, passes) in [(vec![held], true), (vec![held, own], false)] {
        let mut w = waiting(&["a"], &["x"]);
        w.form(A);
        w.claim(A, &[1]).unwrap();
        w.order(A);
        let How::Reported(mut read) = w.report(A, &[1], Outcomes::Fail) else {
            panic!("a report");
        };
        let named = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
        let tests = TaskTests::Read {
            failed: named(&failed),
            flaky: named(&[flaky]),
            passed: named(&["t::good", "t::held too"]),
        };
        read.results[0].tests = Some(RecordedTests::of(&tests));
        read.report.tasks[0].tests = Some(tests);
        read.list = verdict::List::Read(BTreeMap::from([(
            "a:test".into(),
            BTreeSet::from([held.into(), flaky.into(), "t::held too".into()]),
        )]));
        read.report.detail = Some(RunDetail {
            took_ms: Some(7),
            ..RunDetail::default()
        });
        read.kept = Some(Kept {
            output: Some(Printed {
                run: Some("the whole of it".into()),
                ..Printed::default()
            }),
            ..Kept::default()
        });
        w.end(A, &[1], "a", How::Reported(read));
        w.order(A);
        let end = w.log.iter().find_map(|(e, _)| match e {
            Event::RunFinished(e) => Some(e.clone()),
            _ => None,
        });
        let end = end.unwrap();
        let check = &end.check_results[0];
        let own_faults = if passes { vec![] } else { vec![own] };
        assert_eq!(check.failed_tests, own_faults);
        assert_eq!(check.quarantined_tests_failed, [held, flaky]);
        assert_eq!(check.quarantined_tests_passed, ["t::held too"]);
        assert_eq!(end.duration_ms, Some(7));
        // Whoever would read the whole of it knows where it is.
        assert_eq!(end.file_host.as_deref(), Some("a"));
        assert_eq!(w.state(1) == State::Passed, passes);
        for keeps in [true, false] {
            if !keeps {
                w.files = Brought::default();
            }
            let c = w.line().doc.candidates[0].clone();
            match passes {
                true => {
                    let (task, tests) = &c.quarantined[0];
                    assert_eq!(task, "a:test");
                    assert!(tests.contains(&held.to_string()), "{tests:?}");
                }
                false => {
                    let log = c.failed[0].log.clone();
                    let digest = end.output_sha256.clone().unwrap();
                    let there = log.is_some_and(|log| log.contains(&digest));
                    assert_eq!(there, keeps);
                }
            }
        }
    }
}

/// A task that a check of the tag depends on fails with quarantined tests
/// alone. The gate reads it as passed, so the check that was skipped for it
/// has no result and runs again, and nobody is blamed.
#[test]
fn a_dependency_that_the_gate_excuses_blames_nobody_under_a_tag() {
    let mut w = World {
        require: "#fast",
        ..World::new(&["a"])
    };
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    w.claim(A, &[1]).unwrap();
    w.order(A);
    let How::Reported(mut read) = w.report(A, &[1], Outcomes::Fail) else {
        panic!("a report");
    };
    let tests = TaskTests::Read {
        failed: vec!["t::held".into()],
        flaky: Vec::new(),
        passed: Vec::new(),
    };
    let mut build = read.report.tasks.remove(0);
    build.task = "a:build".into();
    read.results[0].task = "a:build".into();
    read.results[0].tests = Some(RecordedTests::of(&tests));
    build.tests = Some(tests);
    read.report.dependencies = vec![build];
    read.report.failed_by = vec![FailedBy {
        task: "a:test".into(),
        by: vec!["a:build".into()],
    }];
    let held = BTreeSet::from(["t::held".to_string()]);
    read.list = verdict::List::Read(BTreeMap::from([("a:build".into(), held)]));
    w.end(A, &[1], "a", How::Reported(read));
    w.order(A);
    w.judge(A, &[1]).unwrap();
    w.order(A);
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Testing);
    let runs = &w.line().doc.candidates[0].runs;
    assert_eq!(runs.len(), 2, "it runs again");
}

/// Two hosts ask for one check at one landed revision: one run answers both,
/// whichever of them the lead heard first. Its loss is retried, and once it
/// passed nothing is wanted any more.
#[test]
fn a_check_that_two_hosts_ask_for_runs_once() {
    let mut w = passed(&["a", "b"], &["x"]);
    lands(&mut w, A);
    let revision = w.tip.clone();
    let ask = |w: &World, host| Ask {
        again: false,
        gate: w.gate(host),
        revision: revision.clone(),
        checks: vec![AskedFor {
            check: "a:test".into(),
            tasks: vec!["a:test".into()],
        }],
        results: Vec::new(),
        by: "ann".into(),
    };
    let (of_a, of_b) = (ask(&w, A), ask(&w, B));
    w.ask(A, Request::Ask(of_a)).unwrap();
    w.ask(B, Request::Ask(of_b)).unwrap();
    w.order(B);
    w.order(A);
    let line = w.line();
    assert_eq!(line.doc.asked.len(), 1);
    let id = line.doc.asked[0].id.clone();
    let open = |w: &World| OpenAsked {
        gate: w.gate(A),
        ask: id.clone(),
        results: Vec::new(),
    };
    for _ in 0..2 {
        let open = open(&w);
        w.make(A, Request::OpenAsked(open));
    }
    let runs = |w: &World| w.line().doc.asked[0].runs.len();
    assert_eq!(runs(&w), 1);
    assert!(!w.line().doc.asked[0].checks[0].wanted, "a run holds it");
    let take = |w: &mut World, host: usize, run: usize| {
        let name = w.hosts[host].name;
        let claim = Claim {
            rules: rules("a:test"),
            run: RunRef {
                owner: id.clone(),
                run,
            },
            by: By::Host(Claimer {
                name: name.into(),
                signer: None,
                systems: None,
                home: None,
                listed: false,
            }),
            every_check: false,
        };
        w.make(host, Request::Claim(claim));
    };
    let end = |w: &mut World, host: usize, run: usize, how| {
        let end = End {
            run: RunRef {
                owner: id.clone(),
                run,
            },
            hold: Hold::Held(w.hosts[host].name.into()),
            rules: rules("a:test"),
            left: true,
            how,
        };
        w.make(host, Request::End(Box::new(end)));
    };
    take(&mut w, B, 0);
    let stopped = How::Stopped {
        system: None,
        kept: None,
    };
    end(&mut w, B, 0, stopped);
    w.make(A, Request::FollowAsked);
    assert_eq!(runs(&w), 2);
    take(&mut w, A, 1);
    let how = stops::reported(&["a:test".into()], &revision, Outcomes::Pass);
    end(&mut w, A, 1, how);
    w.make(A, Request::FollowAsked);
    let entry = w.line().doc.asked[0].clone();
    assert_eq!(entry.runs.len(), 2);
    assert!(entry.ended() && !entry.checks[0].wanted);
}

/// A request that comes late, of a check that passed in a run where another
/// failed, has its answer there: nothing of it waits for a run.
#[test]
fn a_late_ask_of_a_check_that_passed_beside_a_failed_one_rests() {
    let mut w = passed(&["a", "b"], &["x"]);
    lands(&mut w, A);
    let revision = w.tip.clone();
    let ask = |w: &World, host, checks: &[&str]| {
        let asked = checks.iter().map(|check| AskedFor {
            check: check.to_string(),
            tasks: vec![check.to_string()],
        });
        Request::Ask(Ask {
            again: false,
            gate: w.gate(host),
            revision: revision.clone(),
            checks: asked.collect(),
            results: Vec::new(),
            by: "ann".into(),
        })
    };
    let (both, late) = (ask(&w, A, &["a:test", "b:test"]), ask(&w, B, &["a:test"]));
    w.ask(B, late).unwrap();
    w.make(A, both);
    let id = w.line().doc.asked[0].id.clone();
    let open = OpenAsked {
        gate: w.gate(A),
        ask: id.clone(),
        results: Vec::new(),
    };
    w.make(A, Request::OpenAsked(open));
    let checks = w.line().doc.asked[0].runs[0].checks.clone();
    assert_eq!(checks, ["a:test", "b:test"], "one run holds both");
    let run = RunRef { owner: id, run: 0 };
    let claim = Claim {
        rules: rules("a:test"),
        run: run.clone(),
        by: By::Host(Claimer {
            name: w.hosts[A].name.into(),
            signer: None,
            systems: None,
            home: None,
            listed: false,
        }),
        every_check: false,
    };
    w.make(A, Request::Claim(claim));
    let How::Reported(mut read) = stops::reported(&checks, &revision, Outcomes::Pass) else {
        panic!("a report");
    };
    read.report.tasks[1].outcome = Outcomes::Fail;
    read.results[1].outcome = Outcomes::Fail;
    let end = End {
        run,
        hold: Hold::Held(w.hosts[A].name.into()),
        rules: rules("a:test"),
        left: true,
        how: How::Reported(read),
    };
    w.make(A, Request::End(Box::new(end)));
    w.order(B);
    let entry = w.line().doc.asked[0].clone();
    assert!(!entry.checks.iter().any(|c| c.wanted), "{:?}", entry.checks);
    assert!(entry.ended(), "the rounds rest");
}

/// The lead alone takes a run for a pool. The job's number is in the claim, and
/// whoever leads next reads the same claim, and that its job was started.
#[test]
fn a_run_that_a_pool_has_stays_the_pools_under_the_next_lead() {
    let mut w = waiting(&["a", "b"], &["x"]);
    w.form(A);
    let run = w.last_run(A, &[1]);
    let line = w.line();
    let revision = &line.candidate(&run.owner).unwrap().revision;
    let holder = pool_claim("forge", 7, revision);
    let claim = Claim {
        rules: rules("a:test"),
        run: run.clone(),
        by: By::Pool(holder.clone()),
        every_check: false,
    };
    let refused = w.ask(B, Request::Claim(claim.clone())).unwrap_err();
    assert_eq!(refused, Refusal::NotLead);
    w.make(A, Request::Claim(claim));
    let begin = Begin {
        kind: ActKind::Dispatch,
        target: format!("forge {}", things::run_name(&run)),
    };
    let acts = w.ask(A, Request::Begin(begin)).unwrap();
    w.order(A);
    w.take_lead(B);
    let held = |w: &World| w.line().candidate(&run.owner).unwrap().runs[0].clone();
    assert_eq!(held(&w).holder(), Some(holder.as_str()));
    let act = acts.into_iter().next().unwrap();
    let end = Ends::Done(Outcome::Came(ActCame {
        result: ActResult::Done,
        why: None,
        forge_id: None,
    }));
    w.hear(B, &Message::Ended { act, end }).unwrap();
    w.order(B);
    let line = w.line();
    assert!(line.doc.open_acts.is_empty());
    let claim = held(&w).claim.unwrap();
    assert!(
        claim.dispatched.is_some(),
        "its job is awaited from here on"
    );
    let calls = |e: &Event| matches!(e, Event::ExternalCallFinished(_));
    assert_eq!(count(&w, calls), 1);
}

/// The runs of the submission `of`, by the lead `a`, who claims the last one
/// and ends it so.
fn runs_so(w: &mut World, of: &[u64], checks: &[&str], how: Option<Outcomes>) {
    w.claim(A, of).unwrap();
    w.order(A);
    let line = w.line();
    let revision = line
        .candidate(&w.combination(A, of))
        .unwrap()
        .revision
        .clone();
    let checks: Vec<String> = checks.iter().map(|c| c.to_string()).collect();
    let how = match how {
        Some(outcome) => stops::reported(&checks, &revision, outcome),
        None => How::Stopped {
            system: None,
            kept: None,
        },
    };
    w.end(A, of, "a", how);
    w.order(A);
    let judge = w.judge(A, of);
    assert!(judge.is_ok(), "{judge:?}");
    w.order(A);
}

/// A part of a run that is skipped is no run of the plan: the run that
/// follows a lost one counts beside it, and the combination passes.
#[test]
fn a_combination_with_a_skipped_check_and_a_lost_run_passes() {
    let mut w = World::new(&["a", "b"]);
    w.require = "a:test\", \"b:test";
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.form(A);
    runs_so(&mut w, &[1], &["a:test", "b:test"], Some(Outcomes::Pass));
    lands(&mut w, A);
    w.submit(A, "y", 2);
    w.order(A);
    w.form(A);
    let mut gate = w.gate(A);
    gate.before = Some(rules(w.require));
    let spare = Spare {
        gate,
        run: w.last_run(A, &[2]),
        checks: Some(vec!["a:test".into()]),
    };
    w.make(A, Request::Spare(spare));
    assert_eq!(count(&w, |e| matches!(e, Event::ChecksSkipped(_))), 1);
    runs_so(&mut w, &[2], &["b:test"], None);
    let planned = w.log.iter().filter_map(|(e, _)| match e {
        Event::RunPlanned(e) => Some(e.planned_run_count),
        _ => None,
    });
    assert_eq!(planned.collect::<Vec<_>>(), [1, 1, 2]);
    runs_so(&mut w, &[2], &["b:test"], Some(Outcomes::Pass));
    assert_eq!(w.state(2), State::Passed);
    lands(&mut w, A);
    assert_eq!(w.state(2), State::Landed);
}

/// Nobody is blamed for a run that no host can take. Its submissions are
/// combined again once a host that can take it connects, or after a wait that
/// grows, and whoever leads then knows of the wait.
#[test]
fn a_run_that_no_host_takes_blames_nobody() {
    let mut w = World::new(&["a", "b"]);
    w.require = "a:test\"]\ntimeout = \"1m\"\nsystems = [\"macos-arm64";
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    let look = |w: &World, host| Look {
        gate: w.gate(host),
        owner: w.combination(host, &[1]),
        takeable: BTreeMap::from([(0, false)]),
    };
    let formed = |w: &World| count(w, |e| matches!(e, Event::CombinationFormed(_)));
    let mut waits = Vec::new();
    for n in 1..=3 {
        let lead = usize::from(n > 1);
        if n == 2 {
            w.take_lead(B);
        }
        w.form(lead);
        assert_eq!(formed(&w), n);
        w.turns += 60;
        let looks = look(&w, lead);
        w.make(lead, Request::Look(looks));
        let Some((Event::CombinationFailed(e), _)) = w.log.last() else {
            panic!("{:?}", w.log.last());
        };
        assert!(matches!(e.reason, v8::CombinationFailedReason::NoHost));
        assert!(!e.blames_submission);
        let from = w.turns;
        w.form(lead);
        assert_eq!(formed(&w), n, "it is not combined again at once");
        assert!(!w.state(1).is_out());
        let again = |w: &World| forming::chain(&w.seen(lead), &w.arrange(lead), &w.now());
        if n == 3 {
            let mut read = w.arrange(lead);
            read.taken = BTreeSet::from([Some("macos-arm64".into())]);
            let chain = forming::chain(&w.seen(lead), &read, &w.now());
            assert!(chain.next.is_some(), "a host that can take it is here");
        }
        while again(&w).next.is_none() {
            w.turns += 1;
        }
        waits.push(w.turns - from);
    }
    assert!(waits[0] < waits[1] && waits[1] < waits[2], "{waits:?}");
    // A run that a host took before the lead's word had its place goes on.
    w.form(B);
    let looks = look(&w, B);
    w.turns += 60;
    w.ask(B, Request::Look(looks)).unwrap();
    w.claim(A, &[1]).unwrap();
    w.order(A);
    w.order(B);
    assert!(!w.last_counted());
}

/// A host's failure to start a run is over once it starts one again.
#[test]
fn a_host_that_starts_again_has_no_failure() {
    let mut w = waiting(&["a", "b"], &["x"]);
    w.form(A);
    w.claim(A, &[1]).unwrap();
    let not_started = How::NotStarted {
        host: "a".into(),
        failed: StartFailed {
            step: "place".into(),
            words: "the disk is full".into(),
        },
        not_run: Vec::new(),
    };
    w.end(A, &[1], "a", not_started);
    w.order(A);
    assert_eq!(w.line().doc.start_failures.len(), 1);
    w.judge(A, &[1]).unwrap();
    w.order(A);
    // It waits before it tries again.
    w.turns += 600;
    w.test(A, &[1], Outcomes::Pass);
    assert!(w.line().doc.start_failures.is_empty());
}

/// Each kind of call reads back from its event as it was begun, and the event
/// holds one thing alone as what it acts on.
#[test]
fn a_calls_event_tells_the_call_whole() {
    let mut w = waiting(&["a"], &["x"]);
    w.form(A);
    let run = things::run_name(&w.last_run(A, &[1]));
    let b = commit("b");
    let aside = crate::acts::Aside {
        to: "ended/main".into(),
        at: b.clone(),
    };
    let calls = [
        (crate::acts::set_aside("main", &aside), "refs/heads/main"),
        (
            Begin {
                kind: ActKind::Dispatch,
                target: format!("linux {run}"),
            },
            "linux",
        ),
        (
            Begin {
                kind: ActKind::Comment,
                target: "pull/7".into(),
            },
            "pull/7",
        ),
    ];
    for (begin, on) in calls {
        w.make(A, Request::Begin(begin.clone()));
        let Some((Event::ExternalCallStarted(e), _)) = w.log.last() else {
            panic!("no call began");
        };
        assert_eq!(e.target, on);
        assert_eq!(e.run_id.is_some(), begin.kind == ActKind::Dispatch);
        assert_eq!(w.line().doc.open_acts.last().unwrap().target, begin.target);
    }
}

/// The store refused an event of the lead: it does not say that again until
/// its wait is over, and tells the store's words. What does not rest on it
/// goes on. A clock that went back ends the wait.
#[test]
fn a_lead_whose_event_was_refused_waits_before_it_tries_again() {
    let mut w = waiting(&["a"], &["x"]);
    w.withdraw(A, 1);
    w.refuses = vec![|e| matches!(e, Event::SubmissionWithdrawn(_)); 2];
    w.order(A);
    w.make(A, Request::Answer);
    let refused = Refusal::Refused("it is too large".into());
    assert_eq!(w.ask(A, Request::Answer).unwrap_err(), refused);
    // Work that comes meanwhile is taken in.
    w.submit(A, "y", 2);
    w.order(A);
    assert_eq!(w.state(2), State::Queued);
    assert_eq!(w.ask(A, Request::Answer).unwrap_err(), refused);
    w.turns += 5;
    w.make(A, Request::Answer);
    // The second time in a row it waits longer.
    w.turns += 5;
    assert_eq!(w.ask(A, Request::Answer).unwrap_err(), refused);
    w.turns = 0;
    w.make(A, Request::Answer);
    assert!(w.state(1).is_out());
}

/// The store refused the runs of one combination: those of the next one are
/// planned all the same, in the decision that leaves the first one out.
#[test]
fn a_refused_plan_holds_its_own_combination_alone() {
    let mut w = waiting(&["a"], &["x", "y"]);
    w.refuses = vec![|e| matches!(e, Event::RunPlanned(_))];
    w.form(A);
    let planned = |w: &World| {
        let runs = w.line().doc.named.runs;
        let of = |n: &[u64]| w.combination(A, n);
        let (one, two) = (of(&[1]), of(&[1, 2]));
        let has = |id: &str| runs.values().any(|run| run.combination == id);
        (has(&one), has(&two))
    };
    assert_eq!(planned(&w), (false, false));
    w.open(A);
    w.order(A);
    assert_eq!(planned(&w), (false, true));
    w.turns += 5;
    w.form(A);
    assert_eq!(planned(&w), (true, true));
}

/// What the landing before it added to the gate is asked of a combination
/// that had passed: it does not land without it.
#[test]
fn nothing_lands_without_a_check_that_a_landing_added() {
    let mut w = waiting(&["a"], &["x", "y"]);
    w.form(A);
    w.test(A, &[1], Outcomes::Pass);
    w.test(A, &[1, 2], Outcomes::Pass);
    let chain = w.chain(A).ids;
    let mut gate = w.gate(A);
    gate.rules = rules("a:test\", \"b:test");
    gate.before = Some(rules("a:test"));
    let line = w.line();
    let commits = line
        .doc
        .candidates
        .iter()
        .map(|c| (c.newest(), commit(&c.id)));
    let commits = commits.collect();
    let land = Land {
        gate,
        chain,
        commits,
    };
    assert_eq!(
        w.ask(A, Request::Land(land)).unwrap_err(),
        Refusal::ReadAgain
    );
}

/// Work keeps the drive that its caller named, and the same ask for another
/// drive is a submission of its own.
#[test]
fn work_is_of_the_drive_that_its_caller_names() {
    let mut w = waiting(&["a", "b"], &[]);
    let mut asks = |drive: Option<&str>, n: u64| {
        let mut request = submit("x", n);
        request.read.tip = Some(commit("b0"));
        request.read.recorded = Some(commit("b0"));
        request.heads[0].submitted.head = commit("x");
        request.drive = drive.map(str::to_string);
        w.make(B, Request::Submit(request));
        let line = w.line();
        let last = line.subs.values().last().unwrap();
        (last.id, last.drive.clone())
    };
    let one = Some("7b1e4c02-5d3a-4f86-9a17-2c8e6f0b4d95");
    assert_eq!(asks(one, 1), (1, one.map(str::to_string)));
    assert_eq!(asks(one, 2).0, 1, "the same ask again");
    assert_eq!(asks(Some("local"), 2), (2, Some("local".into())));
    assert_eq!(asks(None, 3), (3, None));
}

/// The run of the submission `of` on a pool, as its job `n`, that ends as `job` says.
fn pools_run(w: &mut World, (of, n): (u64, u64), every_check: bool, job: impl FnOnce(&mut JobEnd)) {
    let run = w.last_run(A, &[of]);
    let line = w.line();
    let revision = &line.candidate(&run.owner).unwrap().revision;
    let holder = pool_claim("forge", n, revision);
    let claim = Claim {
        rules: rules("a:test"),
        run: run.clone(),
        by: By::Pool(holder.clone()),
        every_check,
    };
    w.make(A, Request::Claim(claim));
    let mut end = JobEnd {
        claim: holder.clone(),
        signed: Vec::new(),
        left: Vec::new(),
        why: "it kept nothing".into(),
        unsigned: Unsigned::Lost,
        unstarted: None,
        started: false,
        report: None,
        failed_by: Vec::new(),
        at: Some("https://forge.example/jobs/7".into()),
        signature: None,
        files_pushed: None,
    };
    job(&mut end);
    let end = End {
        run,
        hold: Hold::Held(holder),
        rules: rules("a:test"),
        left: false,
        how: How::Job(Box::new(end)),
    };
    w.make(A, Request::End(Box::new(end)));
}

fn last_loss(w: &World) -> v8::RunLost {
    let mut all = w.log.iter().rev();
    all.find_map(|(e, _)| match e {
        Event::RunLost(e) => Some(e.clone()),
        _ => None,
    })
    .expect("a run was lost")
}

/// A computer whose store was made anew since it claimed a run is still the
/// one that says how the run ended.
#[test]
fn a_computer_whose_store_was_made_anew_ends_its_own_run() {
    let mut w = waiting(&["a", "b"], &["x"]);
    w.form(A);
    w.claim(B, &[1]).unwrap();
    w.order(B);
    for (event, client) in &mut w.log {
        if matches!(event, Event::RunClaimed(_)) {
            *client = "before";
        }
    }
    let stopped = How::Stopped {
        system: None,
        kept: None,
    };
    w.end(B, &[1], "b", stopped);
    w.order(B);
    assert!(w.last_counted());
    assert_eq!(last_loss(&w).lead_term, None);
}

/// A pool's job that failed at its start did not start, though its forge has a
/// page for it: it ends no retries, and its pool waits. One that kept nothing
/// of a run that did start is lost, and counts.
#[test]
fn a_pools_job_that_did_not_start_ends_no_retries() {
    let mut w = waiting(&["a"], &["x"]);
    w.form(A);
    for n in 1..5 {
        w.turns += 60 * 60;
        pools_run(&mut w, (1, n), false, |job| {
            job.unstarted = Some(StartFailed {
                step: StartFailed::EQUIP.into(),
                words: "no tools".into(),
            });
        });
        w.judge(A, &[1]).unwrap();
        w.order(A);
    }
    let lost = last_loss(&w);
    assert!(matches!(lost.reason, v8::RunLostReason::NotStarted));
    assert_eq!(lost.failed_step.as_deref(), Some("equip"));
    assert_eq!(lost.error_message.as_deref(), Some("no tools"));
    assert_eq!(
        lost.pool_job_url.as_deref(),
        Some("https://forge.example/jobs/7")
    );
    assert_eq!(w.line().doc.start_failures[0].host, "pool/forge");
    assert!(!w.state(1).is_out());
    for n in 5..8 {
        pools_run(&mut w, (1, n), false, |job| job.started = true);
        w.judge(A, &[1]).unwrap();
        w.order(A);
    }
    let lost = last_loss(&w);
    assert!(matches!(lost.reason, v8::RunLostReason::ExecutorStopped));
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Failed);
}

/// The settings that a pool's job refuses are read again by a computer. Where
/// it finds nothing wrong with them, the run is planned again, and its pool
/// waits as after a start that failed.
#[test]
fn settings_that_a_pool_refused_are_read_again() {
    let mut w = waiting(&["a"], &["x"]);
    w.form(A);
    pools_run(&mut w, (1, 1), false, |job| {
        let refused = SettingsRefusal {
            file: ".config/sluice.toml".into(),
            line: Some(3),
            gate: None,
            entry: Some("a:test".into()),
            why: "no such check".into(),
            rule: None,
            sluice: None,
        };
        job.unsigned = Unsigned::Settings(vec![refused]);
    });
    assert!(last_loss(&w).settings_refused);
    let of = |w: &World| w.line().candidate(&w.combination(A, &[1])).unwrap().clone();
    let again = |w: &World| holds::to_confirm(&crate::line::RunOwner::from(&of(w)));
    assert_eq!(again(&w), [0]);
    assert!(w.line().doc.start_failures.is_empty(), "nobody knows yet");
    w.judge(A, &[1]).unwrap();
    w.order(A);
    assert!(again(&w).is_empty());
    assert_eq!(of(&w).runs.len(), 2);
    assert_eq!(w.line().doc.start_failures[0].host, "pool/forge");
    assert!(!w.state(1).is_out());
}

/// On a branch that no verdict covers, and where the lead cannot read what the
/// work changes, each run of it runs every check, and whoever reads the events
/// knows that.
#[test]
fn a_run_says_that_it_runs_every_check() {
    let mut w = passed(&["a"], &["x"]);
    lands(&mut w, A);
    w.submit(A, "y", 2);
    w.order(A);
    w.form(A);
    let every = |w: &World| w.line().doc.candidates[0].every_check;
    assert!(!every(&w));
    pools_run(&mut w, (2, 1), true, |_| {});
    assert!(every(&w));
    w.judge(A, &[2]).unwrap();
    w.order(A);
    let planned = w.log.iter().filter_map(|(e, _)| match e {
        Event::RunPlanned(e) => Some(e.runs_every_check),
        _ => None,
    });
    assert_eq!(planned.collect::<Vec<_>>(), [true, false, true]);
}

/// A pass counts for a later run only under the limits, the reach and the
/// grant that it was made under, as its event gives them back.
#[test]
fn a_saved_pass_counts_under_its_own_grant_alone() {
    let made = |grant: Option<&str>, memory| Enforced {
        kind: "sandbox".into(),
        confined: true,
        processors: Some(4),
        memory: Some(memory),
        network: Some(sluice_seams::Network::Localhost),
        docker: false,
        grant: grant.map(str::to_string),
    };
    let own = made(Some("sandbox:5c5c"), 8 << 30);
    let end = |w: &mut World, executor: &Enforced, source: Source, saved| {
        let How::Reported(mut read) = w.report(A, &[1], Outcomes::Pass) else {
            panic!("a report");
        };
        read.report.executor = executor.clone();
        read.report.tasks[0].source = source;
        read.results = saved;
        w.end(A, &[1], "a", How::Reported(read));
        w.order(A);
    };
    let begun = || {
        let mut w = waiting(&["a"], &["x"]);
        w.form(A);
        w.claim(A, &[1]).unwrap();
        w.order(A);
        w
    };
    let mut w = begun();
    let before = w.line();
    end(&mut w, &own, Source::Ran { host: "a".into() }, Vec::new());
    let ended = w.log.iter().find_map(|(e, _)| match e {
        Event::RunFinished(e) => Some(e.clone()),
        _ => None,
    });
    let saved = results::of_run(&before, &ended.unwrap(), &w.files)
        .unwrap()
        .lines;
    assert_eq!(saved[0].kind, ResultKind::Ran);
    assert_eq!(saved[0].executor.as_ref(), Some(&own));
    for (executor, counts) in [
        (own.clone(), true),
        (made(None, 8 << 30), false),
        (made(Some("sandbox:0000"), 8 << 30), false),
        (made(Some("sandbox:5c5c"), 4 << 30), false),
    ] {
        let mut w = begun();
        let replayed = Source::Replayed { from_run_at: None };
        end(&mut w, &executor, replayed, saved.clone());
        assert_eq!(w.state(1) == State::Passed, counts, "{executor:?}");
    }
}

/// A lead that stopped had planned one run of three, and the branch asks for
/// that one alone by now. The count of three can never be met, so the same
/// work is combined again.
#[test]
fn a_count_of_runs_that_can_not_be_met_ends_its_combination() {
    let mut w = World::new(&["a", "b"]);
    w.take_lead(A);
    w.submit(A, "x", 1);
    w.order(A);
    w.require = stops::THREE_SYSTEMS;
    w.stop = Some(w.log.len() + 2);
    w.form(A);
    let planned = |w: &World| count(w, |e| matches!(e, Event::RunPlanned(_)));
    assert_eq!((planned(&w), w.hosts[A].stopped), (1, true));
    w.stop = None;
    w.require = "a:test";
    w.take_lead(B);
    w.test(B, &[1], Outcomes::Pass);
    assert_ne!(w.state(1), State::Passed);
    w.form(B);
    let given_up = w.log.iter().find_map(|(e, _)| match e {
        Event::CombinationDiscarded(e) => Some(e.reason.clone()),
        _ => None,
    });
    let why = v8::CombinationDiscardedReason::ChecksChanged;
    assert_eq!(format!("{given_up:?}"), format!("{:?}", Some(why)));
    w.test(B, &[1], Outcomes::Pass);
    assert_eq!(w.state(1), State::Passed);
}

/// Where no store counts the submissions of the repository yet, the first
/// submit says where they are counted from, just before its work. A second one
/// that did so beside it counts on from there.
#[test]
fn the_first_submit_starts_the_numbers() {
    let mut w = World::new(&["a", "b"]);
    for (host, work) in [(A, "x"), (B, "y")] {
        let mut request = submit(work, 41);
        request.starts = true;
        request.read.tip = Some(w.tip.clone());
        request.read.recorded = None;
        request.heads[0].submitted.head = commit(work);
        w.ask(host, Request::Submit(request)).unwrap();
    }
    w.order(A);
    w.order(B);
    let names: Vec<&str> = w.log.iter().map(|(e, _)| e.name()).collect();
    let one = ["v8.SubmissionNumberingStarted", "v8.WorkSubmitted"];
    assert_eq!(names, [one, one].concat());
    let line = w.line();
    assert_eq!(line.subs.keys().collect::<Vec<_>>(), [&41, &42]);
    assert_eq!(line.subs[&42].from.worktree, "y");
}

/// The store holds of each run whether it pushed its files, and of a push that
/// did not finish what the command said. Such a run counts toward the runs in
/// a row, and the third fails the combination with those words. An end that
/// says nothing of a push reads as not pushed.
#[test]
fn a_failed_push_and_a_pushed_run_read_back_from_the_events() {
    let mut w = waiting(&["a"], &["x"]);
    w.form(A);
    for lost in 1..=3 {
        w.claim(A, &[1]).unwrap();
        w.order(A);
        let words = "quota exceeded".into();
        w.end(A, &[1], "a", How::PushFailed { words });
        w.order(A);
        assert!(w.last_counted());
        let said = last_loss(&w);
        assert!(matches!(said.reason, v8::RunLostReason::PushFailed));
        assert_eq!(said.error_message.as_deref(), Some("quota exceeded"));
        assert_eq!(said.failed_step, None);
        let c = &w.line().doc.candidates[0];
        assert_eq!(c.not_run_runs, lost);
        let ended = c.runs.last().unwrap().ended.clone().unwrap();
        let why = "the push of its files failed: quota exceeded".to_string();
        assert_eq!(
            ended.outcomes["a:test"],
            crate::records::CheckOutcome::None { why }
        );
        w.judge(A, &[1]).unwrap();
        w.order(A);
    }
    let failed = w.line().doc.candidates[0].failed[0].clone();
    let said = failed.not_run.unwrap();
    assert!(said.ends_with("quota exceeded"), "{said}");
    w.make(A, Request::Answer);
    assert_eq!(w.state(1), State::Failed);

    for pushed in [Some(true), Some(false), None] {
        let mut w = waiting(&["a"], &["x"]);
        w.form(A);
        w.claim(A, &[1]).unwrap();
        w.order(A);
        let How::Reported(mut read) = w.report(A, &[1], Outcomes::Pass) else {
            panic!("a report");
        };
        read.files_pushed = pushed;
        w.end(A, &[1], "a", How::Reported(read));
        w.order(A);
        let said = w.log.iter().find_map(|(e, _)| match e {
            Event::RunFinished(e) => Some(e.files_pushed),
            _ => None,
        });
        assert_eq!(said, Some(pushed));
        let c = &w.line().doc.candidates[0];
        assert_eq!(c.runs[0].ended.as_ref().unwrap().files_pushed, pushed);
    }
}
