//! Submission and order, and the driver's operations.

use sluice_conformance::{shared, Harness, Rig, BRANCH};
use sluice_core::ops::{Launched, SubmitHead};
use sluice_core::records::{Event, State};
use sluice_core::{Accepted, AmendRefusal, Requester, SubmitRequest, WithdrawRefusal, Withdrew};
use sluice_events::Event as Said;

/// satisfies: `a-session-submits-a-head-and-never-moves-a-branch`,
/// `a-submission-names-its-after-entries-its-priority-and-its-submitter`,
/// `sluice-runs-no-check-of-its-own`,
/// `a-driver-acts-on-the-queue-only-through-sluices-commands`
#[test]
fn a_submission_names_its_after_priority_and_submitter_and_does_nothing_more() {
    shared::a_submission_names_its_after_priority_and_submitter_and_does_nothing_more(
        &Harness::bolt(),
    );
}

/// satisfies: `a-submit-at-its-live-entrys-head-gives-that-entry-back`,
/// `a-new-submission-from-a-place-withdraws-its-earlier-entry`
#[test]
fn a_submit_asked_again_at_its_entrys_head_gives_that_entry_back() {
    shared::a_submit_asked_again_at_its_entrys_head_gives_that_entry_back(&Harness::bolt());
}

/// satisfies: `a-submit-at-its-live-entrys-head-gives-that-entry-back`,
/// `sluice-never-bounds-how-often-a-session-submits-again`
#[test]
fn a_blamed_head_submitted_again_is_a_new_submission() {
    shared::a_blamed_head_submitted_again_is_a_new_submission(&Harness::bolt());
}

/// The submission `number` of the launch's work in `unit/a`, by its caller's
/// own numbers.
fn launched(h: &Harness, lease: Option<u64>, event: Option<u64>, number: u64) -> Accepted {
    launched_as(h, "launch-1", lease, event, number)
}

/// [`launched`], under a launch of this id.
fn launched_as(
    h: &Harness,
    id: &str,
    lease: Option<u64>,
    event: Option<u64>,
    number: u64,
) -> Accepted {
    let request = SubmitRequest {
        head: SubmitHead::Worktree(h.place("unit/a")),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: Some("d1".into()),
    };
    let launch = Launched {
        launch: lease.map(|_| id.into()),
        place: "place-1".into(),
        lease,
        launch_event: event,
        submission: number,
    };
    let submitted = h
        .sluice()
        .submit_launched(&request, Some(launch), None)
        .unwrap();
    submitted.expect("accepted")
}

/// `sluice-host-decides-each-branchs-events-in-turn`: a submit that its caller
/// numbers is one submission however often it comes, while it waits, once it
/// landed and with its place gone; its next number is another one where the
/// head is new.
#[test]
fn the_same_numbered_submit_is_one_submission_after_its_landing_too() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = launched(&h, Some(2), Some(7), 1);
    assert!(!first.already_submitted);
    let written = h.w().events();
    // The number of the launch's event is no part of what the submission is.
    let again = launched(&h, Some(2), None, 1);
    assert_eq!((again.id, again.already_submitted), (first.id, true));
    assert_eq!(h.w().events().len(), written.len(), "it wrote nothing");
    let work = written.into_iter().find_map(|e| match e {
        Said::WorkSubmitted(e) => Some(e),
        _ => None,
    });
    let work = work.expect("the work's event");
    assert_eq!(work.launch_id.as_deref(), Some("launch-1"));
    assert_eq!(
        (work.lease_number, work.launch_event_number),
        (Some(2), Some(7))
    );

    // The same head is submitted once while it waits, whatever its number.
    let same = launched(&h, Some(2), Some(7), 2);
    assert_eq!((same.id, same.already_submitted), (first.id, true));
    // Its caller follows the id that the answer names, not one of its own.
    assert!(first.submission_id.is_some());
    assert_eq!(same.submission_id, first.submission_id);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a3"))]);
    // A new head under a number that was used is submitted by no one, and the
    // answer says which commit that number holds.
    let used = launched(&h, Some(2), Some(7), 1);
    assert_eq!((used.id, &used.head), (first.id, &first.head));
    let next = launched(&h, Some(2), Some(7), 3);
    assert_ne!(next.head, first.head);
    assert_ne!(next.id, first.id, "newer work is another submission");
    assert_eq!(next.withdrew, vec![first.id]);

    h.settle();
    assert_eq!(h.sub(next.id).state, State::Landed);
    h.w().remove_worktree(&h.place("unit/a"));
    let written = h.w().events().len();
    for (id, number) in [(first.id, 1), (next.id, 3)] {
        let again = launched(&h, Some(2), Some(7), number);
        assert_eq!((again.id, again.already_submitted), (id, true));
        assert_ne!(again.submission_id, None);
        assert_eq!(again.head, h.sub(id).head);
    }
    assert_eq!(h.w().events().len(), written, "it wrote nothing");
}

/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// a submit whose push of its head got no answer, or was refused, writes
/// nothing, and the two are told apart. The same number submitted again, each
/// time, is one submission with its head on the remote once, and a third
/// delivery pushes and writes nothing.
#[test]
fn a_numbered_submit_after_a_push_with_no_answer_makes_nothing_twice() {
    use sluice_fakes::{HeadPush, Unread};
    let declined = || HeadPush::Refused("pre-receive hook declined".into());
    for (how, unanswered, reached) in [
        (HeadPush::Unread(Unread::Lost), true, false),
        (HeadPush::Unread(Unread::Made), true, true),
        (declined(), false, false),
    ] {
        let h = Harness::new(&crate::pushes::on_remote_policy(false, ""));
        let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let before = h.w().events().len();
        h.w().next_head_push(how.clone());
        let request = SubmitRequest {
            head: SubmitHead::Worktree(h.place("unit/a")),
            branch: BRANCH.into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: Some("d1".into()),
        };
        let launch = Launched {
            launch: Some("launch-1".into()),
            place: "place-1".into(),
            lease: Some(2),
            launch_event: Some(7),
            submission: 1,
        };
        let failed = h.sluice().submit_launched(&request, Some(launch), None);
        let failed = failed.expect_err("the push failed");
        let told = sluice_seams::push_unanswered(&failed);
        assert_eq!(told.is_some(), unanswered, "{how:?}: {failed:#}");
        if let Some(push) = told {
            assert_eq!(push.name, format!("refs/sluice/heads/{head}"));
            assert_eq!(push.head, head);
        }
        assert_eq!(h.w().events().len(), before, "{how:?}: it wrote nothing");
        assert_eq!(h.w().head_pushes(), usize::from(reached), "{how:?}");

        let first = launched(&h, Some(2), Some(7), 1);
        assert!(!first.already_submitted, "{how:?}");
        assert_eq!(first.head, head);
        let written = h.w().events().len();
        let again = launched(&h, Some(2), Some(7), 1);
        assert_eq!((again.id, again.already_submitted), (first.id, true));
        assert_eq!(h.w().events().len(), written, "{how:?}: written once");
        assert_eq!(h.w().head_pushes(), 1, "{how:?}: on the remote once");
        assert_eq!(h.w().remote_heads(), std::slice::from_ref(&head));
    }
}

/// Work of an older launch leaves the queue, whatever the newer one's id reads
/// as.
#[test]
fn work_of_an_older_launch_leaves_whatever_the_newer_ones_id() {
    let newer = "Kq3vXz8RtB1mWp6LsY0dHc5NfJ2gUa9E";
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    launched_as(&h, newer, Some(1), Some(9), 1);
    h.settle();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a3"))]);
    let older = launched_as(&h, "launch-1", Some(1), Some(3), 1);
    h.settle();
    assert_eq!(h.sub(older.id).state, State::Withdrawn);
    let left = h.w().events().into_iter().find_map(|e| match e {
        Said::SubmissionWithdrawn(e) => e.error_message,
        _ => None,
    });
    let left = left.expect("why it left");
    assert!(left.ends_with("is newer, and its work came"), "{left}");
    assert!(!left.contains(newer), "{left}");
}

/// Work with no launch is one submission by its place and its number.
#[test]
fn a_numbered_submit_with_no_launch_is_one_submission() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = launched(&h, None, None, 1);
    let again = launched(&h, None, None, 1);
    assert_eq!((again.id, again.already_submitted), (first.id, true));
    assert_ne!(launched(&h, Some(1), None, 1).id, first.id);
}

/// satisfies: `a-head-is-submitted-only-from-a-place-that-holds-only-its-commits`
#[test]
fn a_place_holding_more_than_its_commits_is_refused_and_named() {
    shared::a_place_holding_more_than_its_commits_is_refused_and_named(&Harness::bolt());
}

/// satisfies: `a-new-submission-from-a-place-withdraws-its-earlier-entry`,
/// `sluice-never-bounds-how-often-a-session-submits-again`,
/// `an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`
#[test]
fn a_resubmission_withdraws_the_earlier_submission_which_stays_readable() {
    shared::a_resubmission_withdraws_the_earlier_submission_which_stays_readable(&Harness::bolt());
}

/// satisfies: `a-landing-stands-once-the-branch-holds-its-work`,
/// `an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`
#[test]
fn work_another_landing_took_is_landed_as_the_commit_that_landed_it() {
    shared::work_another_landing_took_is_landed_as_the_commit_that_landed_it(&Harness::bolt());
}

/// satisfies: `a-landing-stands-once-the-branch-holds-its-work`,
/// `a-candidate-is-the-branchs-revision-and-the-entries-ahead-in-order`: a
/// combination under test whose work another queue's landing took is dropped
/// and its checkout released; its submission is landed as that landing, and
/// the one behind it is formed again on the branch as moved.
#[test]
fn a_combination_whose_work_another_landing_took_is_dropped() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    let head = h.work("unit/a", "agent-a", &[("a/one", Some("1"))]);
    h.work("unit/b", "agent-b", &[("a/two", Some("2"))]);
    let one = h.submit("unit/a");
    let two = h.submit("unit/b");
    h.step();
    assert_eq!(h.tested(), vec![vec![one], vec![one, two]]);
    let landing = match h.sluice().seams().branch.form(&h.tip(), &head).unwrap() {
        sluice_seams::Formed::Revision(rev) => rev,
        other => panic!("{other:?}"),
    };
    h.branch_at(BRANCH, &landing);
    h.step();
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Landed);
    assert_eq!(sub.landed_as, Some(landing.clone()));
    let doc = h.doc();
    assert!(doc
        .candidates
        .iter()
        .all(|c| c.on == landing && c.submissions == vec![two]));
    assert_eq!(h.sub(two).state, State::Testing);
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(two).state, State::Landed);
    assert!(!h.sub(two).landed_elsewhere);
}

/// satisfies: `entries-are-ordered-by-priority-then-by-submission`
#[test]
fn priority_never_displaces_a_combination_under_test() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/one", Some("1"))]);
    h.work("unit/b", "agent-b", &[("a/two", Some("2"))]);
    let one = h.submit("unit/a");
    let two = h.submit("unit/b");
    h.step();
    assert_eq!(h.tested(), vec![vec![one], vec![one, two]]);

    // Submitted later with a higher priority: it goes behind what is
    // under test, never ahead of it.
    h.work("unit/c", "agent-c", &[("a/three", Some("3"))]);
    let three = h.try_submit("unit/c", &[], 9).unwrap().id;
    h.step();
    assert_eq!(
        h.tested(),
        vec![vec![one], vec![one, two], vec![one, two, three]]
    );

    // Among submissions not under test, priority orders.
    h.work("unit/d", "agent-d", &[("a/four", Some("4"))]);
    h.work("unit/e", "agent-e", &[("a/five", Some("5"))]);
    let four = h.submit("unit/d");
    let five = h.try_submit("unit/e", &[], 1).unwrap().id;
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let landed: Vec<u64> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Landed { ids, .. } => Some(ids),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(landed, vec![one, two, three, five, four]);
}

/// satisfies: `a-waiting-entry-holds-no-other-entry`
#[test]
fn a_submission_waits_for_its_after_and_holds_no_one() {
    shared::a_submission_waits_for_its_after_and_holds_no_one(&Harness::bolt());
}

/// satisfies: `an-entry-is-judged-only-as-a-candidate-with-the-entries-ahead-of-it`,
/// `a-candidate-is-the-branchs-revision-and-the-entries-ahead-in-order`
#[test]
fn every_submission_is_tested_on_top_of_every_one_ahead() {
    shared::every_submission_is_tested_on_top_of_every_one_ahead(&Harness::bolt());
}

/// satisfies: `a-driver-acts-on-the-queue-only-through-sluices-commands`,
/// `a-submission-names-its-after-entries-its-priority-and-its-submitter`,
/// `entries-are-ordered-by-priority-then-by-submission`
#[test]
fn amend_changes_order_only_for_a_submission_not_under_test() {
    let h = Harness::new(&sluice_conformance::policy(false, "fail", 1));
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/one", Some("1"))]);
    h.work("unit/b", "agent-b", &[("a/two", Some("2"))]);
    h.work("unit/c", "agent-c", &[("a/three", Some("3"))]);
    let (one, two, three) = (h.submit("unit/a"), h.submit("unit/b"), h.submit("unit/c"));
    h.step();
    assert_eq!(h.tested(), vec![vec![one]]);

    let s = h.sluice();
    assert_eq!(
        s.amend(one, &Requester::Planner, None, Some(5)).unwrap(),
        Err(AmendRefusal::UnderTest)
    );
    // A session may not change another's order.
    assert_eq!(
        s.amend(three, &Requester::Session("agent-b".into()), None, Some(5))
            .unwrap(),
        Err(AmendRefusal::NotYours)
    );
    assert_eq!(
        s.amend(three, &Requester::Planner, None, Some(5)).unwrap(),
        Ok(())
    );
    assert_eq!(
        s.amend(
            two,
            &Requester::Session("agent-b".into()),
            Some(vec![three]),
            None
        )
        .unwrap(),
        Ok(())
    );
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let landed: Vec<u64> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Landed { ids, .. } => Some(ids),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(landed, vec![one, three, two]);
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Amended { id, .. } if *id == three)));
}

/// satisfies: `a-driver-acts-on-the-queue-only-through-sluices-commands`,
/// `an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`,
/// `a-removed-entry-leaves-the-chain`,
/// `a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`
#[test]
fn withdrawal_by_submitter_planner_or_operator_only() {
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/one", Some("1"))]);
    h.work("unit/b", "agent-b", &[("a/two", Some("2"))]);
    let (one, two) = (h.submit("unit/a"), h.submit("unit/b"));
    h.step();
    let s = h.sluice();
    assert_eq!(
        s.withdraw(one, &Requester::Session("agent-b".into()))
            .unwrap(),
        Err(WithdrawRefusal::NotYours)
    );
    assert_eq!(
        s.withdraw(one, &Requester::Session("agent-a".into()))
            .unwrap(),
        Ok(Withdrew::Now)
    );
    // Asked again, it was withdrawn already; still not another's to ask.
    assert_eq!(
        s.withdraw(one, &Requester::Session("agent-a".into()))
            .unwrap(),
        Ok(Withdrew::Already)
    );
    assert_eq!(
        s.withdraw(one, &Requester::Session("agent-b".into()))
            .unwrap(),
        Err(WithdrawRefusal::NotYours)
    );
    // Withdrawn while under test: its place is released and #2 is formed
    // again without it.
    h.step();
    assert!(h.tested().contains(&vec![two]));
    assert_eq!(h.w().live_places().len(), 1);
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(two).state, State::Landed);
    assert_eq!(
        s.withdraw(two, &Requester::Operator).unwrap(),
        Err(WithdrawRefusal::Final(State::Landed))
    );
    assert_eq!(h.sub(one).withdrawn.unwrap().by, "agent-a");
}

/// satisfies: `a-driver-acts-on-the-queue-only-through-sluices-commands`,
/// `an-entrys-state-is-readable-from-every-host-that-submits-to-its-branch`
#[test]
fn state_and_status_read_the_records_with_no_step_running() {
    shared::state_and_status_read_the_records_with_no_step_running(&Harness::bolt());
}

/// satisfies: `the-hosts-bound-is-one-count-that-sluice-host-keeps`: the
/// bound is the host's, across every repository: another repository's run
/// on the host leaves one run of a bound of two, whatever `main`'s window
/// allows.
#[test]
fn another_repositorys_run_leaves_less_of_the_hosts_bound() {
    let h = Harness::bolt();
    h.w().host_limit(2);
    h.w().hold_runs(true);
    h.w().other_runs(1);
    for n in 1..=3 {
        h.work(
            &format!("unit/{n}"),
            "agent",
            &[(&format!("a/{n}"), Some("ok"))],
        );
        h.submit(&format!("unit/{n}"));
    }
    h.step();
    assert_eq!(h.w().started().len(), 1);
    assert_eq!(h.w().live_runs(), 1);
}

/// satisfies: `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`,
/// `each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`: a round holds each
/// run's part at the cost its checks declare in the policy at the
/// branch's revision, so on an allocation of twelve cores a run of a gate
/// costing eight holds eight cores and 12 GiB, and no second such run
/// starts beside it, though the window and a count of runs would allow
/// three.
#[test]
fn a_run_holds_the_cost_of_its_checks() {
    let costed = format!(
        "{}\n[costs]\n\"#gate\" = {{ cores = 8, memory = \"12G\" }}\n",
        sluice_conformance::policy(false, "fail", 4)
    );
    let h = Harness::new(&costed);
    h.w().host_allocation(12, 48 << 30, 3);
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
    let release = sluice_seams::Cost {
        cores: 8,
        memory: 12 << 30,
    };
    assert_eq!(h.w().started_costs(), [release]);
    assert_eq!(h.w().live_runs(), 1);
    // Each run that ends frees its cost, and the next takes it, one at a
    // time, until each submission lands.
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let started = h.w().started_costs();
    assert!(started.len() >= 3, "{started:?}");
    assert!(started.iter().all(|c| *c == release), "{started:?}");
}

/// satisfies: check-costs' "Measurements decide nothing"
/// (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`,
/// `each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`): a check that
/// declares two cores, whose runs measure six cores and 40 GiB, is counted
/// and started at two cores and no memory each time it runs, so three of
/// its runs go at once on an allocation of twelve cores and 48 GiB, where
/// what they measured would have room for one.
#[test]
fn a_check_that_uses_more_than_it_declares_is_counted_at_its_cost() {
    let costed = format!(
        "{}\n[costs]\n\"#gate\" = {{ cores = 2 }}\n",
        sluice_conformance::policy(false, "fail", 4)
    );
    let h = Harness::new(&costed);
    h.w().host_allocation(12, 48 << 30, 3);
    h.w().takes("a:test", 60_000, 1);
    h.w().measures(
        "a:test",
        sluice_seams::CheckFigures {
            cpu_ms: Some(360_000),
            peak_memory: Some(40 << 30),
            ..Default::default()
        },
    );
    let declared = sluice_seams::Cost {
        cores: 2,
        memory: 0,
    };
    h.work("unit/0", "agent", &[("a/0", Some("ok"))]);
    let first = h.submit("unit/0");
    h.settle();
    assert_eq!(h.sub(first).state, State::Landed);
    assert_eq!(h.w().started_costs(), [declared]);
    // Its result keeps what it measured.
    let lines = sluice_core::records::parse_lines::<sluice_core::records::ResultLine>(
        h.w().results_log().as_bytes(),
    )
    .unwrap();
    assert_eq!(lines[0].figures.cpu_ms, Some(360_000), "{lines:?}");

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
    assert_eq!(h.w().started_costs(), [declared; 4]);
    assert_eq!(h.w().live_runs(), 3);
}

/// The run states of `main`'s candidates' runs, with whether each has a
/// checkout here.
fn run_states(h: &Harness) -> Vec<(sluice_core::records::RunState, bool)> {
    let s = h.sluice();
    let line =
        sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
    line.doc
        .candidates
        .iter()
        .flat_map(|c| &c.runs)
        .map(|r| (r.state, r.place.is_some()))
        .collect()
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: two rounds race
/// for one free run: a start the check seam refuses at the host's bound runs
/// nothing, releases its place, records no run and blames no one; the run
/// ends with no outcome, and a later round starts its follow-up.
#[test]
fn a_start_refused_at_the_bound_waits_for_a_later_round() {
    use sluice_core::records::RunState;
    let h = Harness::bolt();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    // Another repository takes the host's last run after this round counts.
    h.w().refuse_next_start();
    h.step();
    assert!(h.w().started().is_empty(), "nothing of it ran");
    assert!(h.w().live_places().is_empty(), "its place was released");
    assert_eq!(run_states(&h), [(RunState::Closed, false)]);
    assert!(h.w().results_log().is_empty(), "no run is recorded");
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Blamed { .. } | Event::Ran { .. })));
    assert_eq!(h.sub(one).state, State::Testing);

    h.step();
    assert_eq!(h.w().started().len(), 1);
    assert_eq!(
        run_states(&h),
        [(RunState::Closed, false), (RunState::Running, true)]
    );
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a start refused
/// at the bound starts no further run that round: the run decided behind it
/// ends with no outcome, no place made for it, and its follow-up starts in a
/// later round.
#[test]
fn a_refused_start_starts_no_further_run_that_round() {
    use sluice_core::records::RunState;
    let h = Harness::bolt();
    h.w().host_limit(2);
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/a");
    h.submit("unit/b");
    h.w().refuse_next_start();
    h.step();
    assert!(h.w().started().is_empty());
    assert_eq!(h.w().made_places().len(), 1, "only the refused run's place");
    assert_eq!(
        run_states(&h),
        [(RunState::Closed, false), (RunState::Closed, false)]
    );
    h.step();
    assert_eq!(h.w().started().len(), 2);
}

/// A branch sluice lands on, submitted by name from no worktree, as its
/// policy holds it, and the branches it is refused for, writing nothing
/// (`a-submission-by-name-is-the-branchs-own-work`).
mod by_name {
    use sluice_conformance::{policy, Harness, Rig, BRANCH};
    use sluice_core::records::State;
    use sluice_core::SubmitRefusal;
    use sluice_seams::{Rev, Submitter};

    /// Another bolt, a branch sluice lands on by the policy's `bolt/*`.
    const NAMED: &str = "bolt/w";

    /// `NAMED` at a commit on the target's revision applying `changes`;
    /// its revision.
    fn named_at(h: &Harness, changes: &[(&str, Option<&str>)]) -> Rev {
        let at = h.w().work(&h.tip(), changes);
        h.branch_at(NAMED, &at);
        at
    }

    /// The target's records as they stand, to show a refusal wrote none.
    fn records(h: &Harness) -> (u64, std::collections::BTreeMap<String, Vec<u8>>) {
        (h.version(), h.files())
    }

    /// satisfies: `a-submission-by-name-is-the-branchs-own-work`,
    /// `a-session-submits-a-head-and-never-moves-a-branch`
    #[test]
    fn a_branch_by_name_is_submitted_at_its_revision() {
        let h = Harness::bolt();
        let at = named_at(&h, &[("a/lib", Some("a2"))]);
        // A worktree beside it holding changes beyond its commits: nothing
        // of any worktree is read for a branch named.
        h.work("unit/a", "agent-a", &[("b/lib", Some("b2"))]);
        h.dirty("unit/a", &["untracked"]);
        let tip = h.tip();
        let accepted = h.try_submit_by_name(NAMED).expect("accepted");
        assert_eq!(accepted.ahead, Vec::<u64>::new());
        assert_eq!(accepted.withdrew, Vec::<u64>::new());
        assert_eq!(accepted.warnings, Vec::<String>::new());
        assert_eq!(accepted.copy, None);
        let sub = h.sub(accepted.id);
        assert_eq!(sub.head, at);
        assert_eq!(sub.state, State::Queued);
        assert_eq!(sub.attempt, 1);
        assert_eq!(
            sub.from,
            Submitter {
                agent: NAMED.into(),
                worktree: NAMED.into(),
                path: None,
                head: Some(NAMED.into()),
                host: Some(h.host()),
                session: None,
            }
        );
        assert!(sub.from.by_name());
        assert_eq!(h.tip(), tip, "the target is where it was");
        assert_eq!(h.moves(), 0);

        // The agent the session's harness names, where it names one.
        h.w().harness_names(Some("planner"));
        let again = h.try_submit_by_name(NAMED).expect("accepted");
        assert_eq!(h.sub(again.id).from.agent, "planner");
        assert_eq!(again.withdrew, vec![accepted.id]);

        h.settle();
        assert_eq!(h.sub(again.id).state, State::Landed);
        assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a2"));
        assert_eq!(h.w().tip(NAMED), at, "the branch named is where it was");
    }

    /// satisfies: `a-submission-by-name-is-the-branchs-own-work`,
    /// `a-submit-pushes-nothing-to-a-branch-sluice-lands-on`: kept on a
    /// remote, the remote's revision, with nothing said of this host's copy
    /// and nothing moved.
    #[test]
    fn a_branch_by_name_on_a_remote_is_submitted_at_the_remotes_revision() {
        let h = Harness::new(&policy(false, "fail", 4).replace(
            "trust = [\"open\", \"sandbox\", \"container\"]\n",
            "trust = [\"open\", \"sandbox\", \"container\"]\nremote = \"origin\"\n",
        ));
        h.w().on_remote(BRANCH);
        let copy = named_at(&h, &[("a/lib", Some("a2"))]);
        h.w().on_remote(NAMED);
        h.w().set_copy(NAMED, Some(&copy));
        let remote = h.w().work(&copy, &[("b/lib", Some("b2"))]);
        h.branch_at(NAMED, &remote);
        let accepted = h.try_submit_by_name(NAMED).expect("accepted");
        assert_eq!(h.sub(accepted.id).head, remote);
        assert_eq!(accepted.copy, None, "nothing said of this host's copy");
        assert_eq!(h.w().copy_of(NAMED), Some(copy), "this host's copy unmoved");
        assert_eq!(h.w().tip(NAMED), remote, "the remote's branch unmoved");
        assert_eq!(h.moves(), 0);
    }

    /// satisfies: `a-submission-by-name-is-the-branchs-own-work`
    #[test]
    fn a_branch_sluice_lands_on_nowhere_is_refused_by_name() {
        let h = Harness::bolt();
        let at = h.w().work(&h.tip(), &[("a/lib", Some("a2"))]);
        h.branch_at("unit/a", &at);
        let before = records(&h);
        assert_eq!(
            h.try_submit_by_name("unit/a"),
            Err(SubmitRefusal::NotLandedOn)
        );
        assert_eq!(records(&h), before, "nothing written");
    }

    /// satisfies: `a-submission-by-name-is-the-branchs-own-work`
    #[test]
    fn a_branch_is_not_submitted_to_itself() {
        let h = Harness::bolt();
        let before = records(&h);
        assert_eq!(h.try_submit_by_name(BRANCH), Err(SubmitRefusal::ToItself));
        assert_eq!(records(&h), before, "nothing written");
    }

    /// satisfies: `a-submission-by-name-is-the-branchs-own-work`
    #[test]
    fn no_branch_to_submit_by_name() {
        let h = Harness::bolt();
        let before = records(&h);
        assert_eq!(
            h.try_submit_by_name("bolt/gone"),
            Err(SubmitRefusal::NoHead("bolt/gone".into()))
        );
        assert_eq!(records(&h), before, "nothing written");
    }

    /// satisfies: `a-new-submission-from-a-place-withdraws-its-earlier-entry`,
    /// `sluice-never-bounds-how-often-a-session-submits-again`,
    /// `a-submission-by-name-is-the-branchs-own-work`: a retry by name after
    /// a fix lands on the branch withdraws the blamed submission, and counts
    /// its attempt.
    #[test]
    fn a_retry_by_name_withdraws_the_blamed_one() {
        let h = Harness::bolt();
        h.fails_with("a:test", "a/lib", "broken");
        let broken = named_at(&h, &[("a/lib", Some("broken"))]);
        let first = h.submit_by_name(NAMED);
        h.settle();
        assert_eq!(h.sub(first).state, State::Failed);

        let fixed = h.w().work(&broken, &[("a/lib", Some("fixed"))]);
        h.branch_at(NAMED, &fixed);
        let again = h.try_submit_by_name(NAMED).expect("accepted");
        assert_eq!(again.withdrew, vec![first]);
        let old = h.sub(first);
        assert_eq!(old.state, State::Withdrawn);
        assert_eq!(old.withdrawn.map(|w| w.by).as_deref(), Some("resubmission"));
        let new = h.sub(again.id);
        assert_eq!(new.head, fixed);
        assert_eq!(new.attempt, 2);
        h.settle();
        assert_eq!(h.sub(again.id).state, State::Landed);
    }

    /// satisfies: `a-new-submission-from-a-place-withdraws-its-earlier-entry`,
    /// `a-submission-by-name-is-the-branchs-own-work`: a submission by name
    /// and one from a worktree on its branch are one work, each withdrawing
    /// the other's.
    #[test]
    fn a_worktree_on_the_branch_withdraws_a_submission_by_name() {
        let h = Harness::bolt();
        let at = named_at(&h, &[("a/lib", Some("a2"))]);
        let by_name = h.submit_by_name(NAMED);
        // A worktree that has checked out the branch named.
        h.w().session(NAMED, "agent-w", &at);
        let from_worktree = h.try_submit(NAMED, &[], 0).expect("accepted");
        assert_eq!(from_worktree.withdrew, vec![by_name]);
        h.step();
        let old = h.sub(by_name);
        assert_eq!(old.state, State::Withdrawn);
        assert_eq!(old.withdrawn.map(|w| w.by).as_deref(), Some("resubmission"));
        assert_eq!(h.sub(from_worktree.id).attempt, 2);
        assert!(!h.sub(from_worktree.id).from.by_name());

        // And by name again, after it.
        let again = h.try_submit_by_name(NAMED).expect("accepted");
        assert_eq!(again.withdrew, vec![from_worktree.id]);
        h.step();
        assert_eq!(h.sub(from_worktree.id).state, State::Withdrawn);
        assert_eq!(h.sub(again.id).attempt, 3);
    }
}
