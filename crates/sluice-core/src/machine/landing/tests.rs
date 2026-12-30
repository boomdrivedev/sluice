//! Landings and holds in the function alone, over records made in memory.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{CoveringVerdict, Refused, SettingsRefusal};
use weir_decide::{End as Ends, Message};

use super::super::forming::Arrange;
use super::super::holds::{self, Found, GateRead, Lacks, Read, Tree, Weigh};
use super::super::tests::{asked, submit, Kept};
use super::super::{Job, Outcome, Request};
use super::*;
use crate::policy::Policy;
use crate::records::{Beside, DecidedRecord, HeldEntry};

const POLICY: &str = r#"
[tests]
runner = "fake"

[branches.main]
require = ["a:test"]
parallel = 4
"#;

fn rules(text: &str) -> Rules {
    let policy = Policy::parse(text).unwrap();
    policy.rules_for("main").unwrap().unwrap().clone()
}

fn gate(kept: &Kept) -> Gate {
    Gate {
        at: kept.line.doc.base.clone().unwrap(),
        rules: rules(POLICY),
        home: None,
        before: None,
    }
}

/// A branch covered by a verdict, with the work `a`, `b`, … submitted.
fn queue(works: &[&str]) -> Kept {
    let mut kept = Kept::new();
    kept.line.doc.window = 4;
    kept.line.doc.verified = true;
    kept.line.doc.landed = Some(Rev::new("b0"));
    kept.line.doc.covered_by = Some(CoveringVerdict {
        at: Rev::new("b0"),
        result: "passed".into(),
        ran: 1,
        replayed: 0,
    });
    for (n, work) in works.iter().enumerate() {
        kept.make(Request::Submit(submit(work, n as u64 + 1)))
            .unwrap();
    }
    kept
}

/// Each combination of the queue formed, in order.
fn form(kept: &mut Kept) -> Vec<String> {
    let read = Arrange {
        gate: gate(kept),
        awaiting: BTreeSet::new(),
        takes_wait: false,
        unfit: BTreeSet::new(),
        lacking: BTreeSet::new(),
        taken: BTreeSet::new(),
    };
    loop {
        let asked = asked(Request::Arrange(read.clone()));
        let (_, acts) = kept.ask(&asked).unwrap();
        let merge = acts.into_iter().find_map(|act| match act.job().clone() {
            Job::Merge(merge) => Some((act, merge)),
            _ => None,
        });
        let Some((act, merge)) = merge else {
            let now = kept.read().turn.at;
            return super::super::forming::chain(&kept.line, &read, &now).ids;
        };
        let made = Rev::new(format!("{}+{}", merge.onto(), merge.head));
        let end = Ends::Done(Outcome::Merged(made));
        kept.hear(&Message::Ended { act, end }).unwrap();
    }
}

/// The queue formed, with the first `n` of its combinations passed.
fn passed(works: &[&str], n: usize) -> (Kept, Vec<String>) {
    let mut kept = queue(works);
    let chain = form(&mut kept);
    let run = crate::machine::checks::open_runs(&rules(POLICY), None).remove(0);
    for id in &chain[..n] {
        let c = kept.line.candidate_mut(id).unwrap();
        let mut ended = crate::machine::checks::with_none(&[], "t");
        let pass = crate::records::CheckOutcome::Passed;
        ended.outcomes.insert("a:test".into(), pass);
        c.runs = vec![crate::records::SystemRun {
            state: crate::records::RunState::Closed,
            ended: Some(ended),
            ..run.clone()
        }];
        let planned = crate::machine::log::Planned {
            combination: id.clone(),
            run: 0,
            claim: None,
            every_check: false,
            failed_step: None,
        };
        kept.line
            .doc
            .named
            .runs
            .insert(format!("run-{id}"), planned);
        kept.line.doc.named.planned.insert(id.clone(), 1);
        let c = kept.line.candidate_mut(id).unwrap();
        c.state = CandidateState::Passed;
        c.passed_at = Some("2026-12-25T12:00:00Z".into());
    }
    (kept, chain)
}

fn land(
    kept: &mut Kept,
    chain: &[String],
    commits: &[(u64, &str)],
) -> Result<Vec<Change>, Refusal> {
    let gate = gate(kept);
    kept.make(Request::Land(Land {
        gate,
        chain: chain.to_vec(),
        commits: commits.iter().map(|(n, c)| (*n, Rev::new(*c))).collect(),
    }))
}

fn pushed(kept: &mut Kept, to: &str, came: Came) -> Vec<Change> {
    kept.make(Request::Pushed(Pushed {
        from: kept.line.doc.base.clone().unwrap(),
        to: Rev::new(to),
        came,
    }))
    .unwrap()
}

fn holds_it() -> Came {
    Came::Holds { changed: None }
}

fn state(kept: &Kept, id: u64) -> State {
    kept.line.subs[&id].state
}

#[test]
fn what_passed_lands_in_order_and_what_did_not_stays() {
    let (mut kept, chain) = passed(&["a", "b", "c"], 2);
    let changes = land(&mut kept, &chain, &[(1, "l1"), (2, "l2")]).unwrap();
    assert!(matches!(&changes[..], [Change::LandingStarted(l)] if l.ids == [1, 2]));
    let landing = kept.line.doc.landing.clone().unwrap();
    assert_eq!(landing.to, Rev::new("l2"));
    pushed(&mut kept, "l2", holds_it());
    assert_eq!(
        (state(&kept, 1), state(&kept, 2)),
        (State::Landed, State::Landed)
    );
    assert!(!state(&kept, 3).is_out());
    // What stood behind it holds the tree that it held, on the new revision.
    let c = kept.line.candidate(&chain[2]).unwrap();
    assert_eq!(
        (c.on.clone(), c.submissions.clone()),
        (Rev::new("l2"), vec![3])
    );
}

#[test]
fn a_landing_whose_commits_are_of_other_submissions_is_read_again() {
    let (mut kept, chain) = passed(&["a", "b"], 2);
    let refused = land(&mut kept, &chain, &[(1, "l1")]);
    assert_eq!(refused, Err(Refusal::ReadAgain));
    assert!(kept.line.doc.landing.is_none());
}

#[test]
fn nothing_lands_that_has_no_pass() {
    let (mut kept, chain) = passed(&["a"], 0);
    let refused = land(&mut kept, &chain, &[(1, "l1")]);
    assert_eq!(refused, Err(Refusal::ReadAgain));
}

#[test]
fn a_landing_keeps_the_gate_before_it_to_compare_with_its_own() {
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    let came = Came::Holds { changed: None };
    pushed(&mut kept, "l1", came);
    assert_eq!(kept.line.doc.named.before.as_deref(), Some("b0"));
}

#[test]
fn a_landing_the_forge_refused_is_held_once_for_each_of_its_words() {
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    pushed(&mut kept, "l1", Came::Refused(crate::told::Words::of("no")));
    pushed(&mut kept, "l1", Came::Refused(crate::told::Words::of("no")));
    assert_eq!(state(&kept, 1), State::Refused);
    let told = |o: &&crate::records::OutboxItem| matches!(o.outcome, DecidedRecord::Refused { .. });
    assert_eq!(kept.line.doc.outbox.iter().filter(told).count(), 1);
    // Its submission leaves the queue, and the landing goes with it.
    kept.line.sub_mut(1).state = State::Withdrawn;
    let changes = kept.make(Request::Clear(Clear::default())).unwrap();
    assert_eq!(changes, [Change::LandingDropped(WhyDropped::Left)]);
    assert!(kept.line.doc.landing.is_none());
}

/// Words that the store keeps in another form, since they hold a path or are
/// very long, are no news when they come again.
#[test]
fn words_that_the_store_keeps_cleaned_and_cut_are_told_once() {
    let words = format!("no: /Users/ann/x {}", "x".repeat(3000));
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    let refused = || Came::Refused(crate::told::Words::of(&words));
    assert_eq!(pushed(&mut kept, "l1", refused()).len(), 1);
    assert_eq!(pushed(&mut kept, "l1", refused()), []);

    let (mut kept, chain) = passed(&["a"], 0);
    let key = crate::settings::GateEntry {
        gate: "main".into(),
        entry: "[pools.x] setup /Users/ann/x".into(),
        line: None,
        why: Some(words.clone()),
    };
    let tree = Tree::Held {
        entries: vec![HeldEntry::of("main", &key)],
        ahead: Vec::new(),
    };
    let held = read(&mut kept, &chain[0], Found::Fails(tree.clone()));
    assert!(held.iter().any(|c| matches!(c, Change::GateHeld { .. })));
    let hold = kept.line.doc.gate_held.clone().unwrap();
    let Tree::Held { entries, .. } = tree else {
        unreachable!();
    };
    assert_eq!(hold.entries, entries);

    let mut kept = queue(&["a"]);
    let ask = crate::machine::asks::Ask {
        again: false,
        gate: gate(&kept),
        revision: Rev::new("b0"),
        checks: vec![crate::asked::AskedFor {
            check: "a:test".into(),
            tasks: vec!["a:test".into()],
        }],
        by: "ann".into(),
        results: Vec::new(),
    };
    kept.make(Request::Ask(ask)).unwrap();
    let stepped = || {
        Request::AsksStepped(crate::machine::asks::AsksStepped {
            failed: Some(crate::told::Words::of(&words)),
        })
    };
    assert_eq!(kept.make(stepped()).unwrap().len(), 1);
    assert_eq!(kept.make(stepped()), Ok(Vec::new()));
}

#[test]
fn a_landing_that_found_the_branch_elsewhere_goes_back_into_the_queue() {
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    pushed(&mut kept, "l1", Came::Elsewhere(Some(Rev::new("x"))));
    assert!(kept.line.doc.landing.is_none());
    // The branch goes on from where it was found, so its combination is
    // formed again there.
    assert_eq!(kept.line.doc.base, Some(Rev::new("x")));
    assert_eq!(state(&kept, 1), State::Queued);
    // What the push of a landing that no longer stands came to says nothing.
    assert_eq!(pushed(&mut kept, "l1", holds_it()), []);
}

#[test]
fn a_branch_that_lacks_its_last_landing_is_held_and_keeps_its_combinations() {
    let (mut kept, chain) = passed(&["a"], 1);
    let read = |tip: &str, holds_last| {
        Request::BranchRead(BranchRead {
            tip: Rev::new(tip),
            holds_last,
        })
    };
    let changes = kept.make(read("x", false)).unwrap();
    assert!(matches!(&changes[..], [Change::BranchHeld { .. }]));
    assert_eq!(kept.make(read("x", false)), Ok(Vec::new()));
    assert_eq!(
        kept.make(read("b0", true)),
        Ok(vec![Change::BranchReleased])
    );
    assert_eq!(kept.line.doc.base, Some(Rev::new("b0")));
    assert!(kept.line.candidate(&chain[0]).is_some());
    kept.make(read("b1", true)).unwrap();
    assert_eq!(kept.line.doc.base, Some(Rev::new("b1")));
    assert!(!kept.line.doc.verified);
}

fn beside(kept: &Kept, read: Vec<(u64, BesideFound)>) -> BesideRead {
    BesideRead {
        gate: gate(kept),
        passed_over: BTreeSet::new(),
        waiting_takes: BTreeSet::new(),
        missing: Vec::new(),
        read,
    }
}

#[test]
fn work_no_check_reads_lands_beside_the_queue() {
    let mut kept = queue(&["a", "b", "c"]);
    let mut read = Vec::new();
    let found = |id: u64| match id {
        1 => BesideFound::Lands {
            formed: Rev::new("f1"),
            commit: Rev::new("l1"),
        },
        2 => BesideFound::Behind(3, BesideWhy::Read),
        _ => BesideFound::Queue,
    };
    let mut ahead = Vec::new();
    while let Some(next) = next_beside(&kept.line, &beside(&kept, read.clone())) {
        read.push((next.submission, found(next.submission)));
        ahead.push(next.ahead);
    }
    // What lands so is ahead of nothing.
    assert_eq!(ahead, [vec![], vec![], vec![2]]);
    kept.make(Request::Beside(beside(&kept, read))).unwrap();
    let landing = kept.line.doc.landing.clone().unwrap();
    assert!(landing.beside);
    assert_eq!(landing.ids, [1]);
    pushed(&mut kept, "l1", holds_it());
    assert!(kept.line.doc.verified);
    assert_eq!(kept.line.subs[&1].beside, Some(Beside::Landed));
}

#[test]
fn nothing_lands_beside_on_a_revision_that_no_verdict_covers() {
    let mut kept = queue(&["a"]);
    kept.line.doc.verified = false;
    assert_eq!(next_beside(&kept.line, &beside(&kept, Vec::new())), None);
}

fn refusal(entry: &str) -> SettingsRefusal {
    SettingsRefusal {
        entry: Some(entry.into()),
        why: "no task gives it".into(),
        ..SettingsRefusal::default()
    }
}

fn entry(name: &str) -> HeldEntry {
    HeldEntry {
        check: name.into(),
        why: format!("main has no task {name}"),
    }
}

fn read(kept: &mut Kept, combination: &str, found: Found) -> Vec<Change> {
    let gate = gate(kept);
    kept.make(Request::TreeRead(Read {
        gate,
        combination: combination.into(),
        found,
    }))
    .unwrap()
}

#[test]
fn a_tree_that_fails_the_settings_check_fails_its_combination() {
    let (mut kept, chain) = passed(&["a"], 0);
    let tree = Tree::Refused(vec![refusal("a:test")]);
    read(&mut kept, &chain[0], Found::Fails(tree));
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.state, CandidateState::Failed);
    assert_eq!(c.failed.len(), 1);
}

#[test]
fn a_fault_the_branch_names_itself_keeps_its_submissions_waiting_until_it_is_mended() {
    let (mut kept, chain) = passed(&["a", "b"], 0);
    let tree = Tree::Held {
        entries: vec![entry("x:test"), entry("y:test")],
        ahead: vec![1],
    };
    read(&mut kept, &chain[1], Found::Fails(tree));
    let c = kept.line.candidate(&chain[1]);
    assert!(c.is_none_or(|c| c.state == CandidateState::NotPassed));
    assert!(!state(&kept, 1).is_out() && !state(&kept, 2).is_out());
    let weigh = |at: &str, gate: Option<GateRead>| {
        Request::Weigh(Weigh {
            at: Rev::new(at),
            key_changed: false,
            gate,
        })
    };
    assert_eq!(kept.make(weigh("b0", None)), Ok(Vec::new()));
    // The branch gives one of them, and one submission no longer fails.
    kept.line.doc.base = Some(Rev::new("b1"));
    let left = GateRead {
        left: vec![entry("y:test")],
        clear: BTreeSet::from([1]),
    };
    kept.make(weigh("b1", Some(left))).unwrap();
    let hold = kept.line.doc.gate_held.clone().unwrap();
    assert_eq!((hold.entries, hold.ids), (vec![entry("y:test")], vec![2]));
    kept.make(weigh("b1", Some(GateRead::default()))).unwrap();
    assert!(kept.line.doc.gate_held.is_none());
}

#[test]
fn a_key_that_names_a_file_the_tree_lacks_holds_the_branch_and_tells_once() {
    let (mut kept, chain) = passed(&["a", "b"], 0);
    let refused = Refused {
        task: "a:test".into(),
        key: "k".into(),
        why: "its key names a file".into(),
        file: Some("file".into()),
    };
    let lacks = |combination: &String| {
        Request::Lacks(Lacks {
            combination: combination.clone(),
            lacking: vec![(0, vec![refused.clone()])],
        })
    };
    let changes = kept.make(lacks(&chain[0])).unwrap();
    assert!(matches!(&changes[..], [Change::KeyHeld { .. }]));
    let changes = kept.make(lacks(&chain[1])).unwrap();
    assert_eq!(
        changes,
        [Change::KeyHoldJoined {
            submissions: vec![2]
        }]
    );
    // Each of the two is told once, by the change that put it behind the hold.
    let hold = kept.line.doc.key_held.clone().unwrap();
    assert_eq!(hold.told, [1, 2]);
    let told: Vec<String> = kept.line.doc.outbox.iter().map(|o| o.id.clone()).collect();
    assert_eq!(told, [hold.notice_key(1), hold.notice_key(2)]);
    // It ends where the branch changes what the check reads.
    kept.line.doc.base = Some(Rev::new("b1"));
    let weigh = |key_changed| {
        Request::Weigh(Weigh {
            at: Rev::new("b1"),
            key_changed,
            gate: None,
        })
    };
    assert_eq!(kept.make(weigh(false)), Ok(Vec::new()));
    assert_eq!(kept.line.doc.outbox.len(), 2);
    kept.make(weigh(true)).unwrap();
    assert!(kept.line.doc.key_held.is_none());
}

/// The branch moved past the combination before its run's end is read: the
/// hold keeps the revision that the combination was formed on, so the push
/// that brought the file ends it.
#[test]
fn a_key_hold_read_after_its_mend_ends_with_it() {
    let (mut kept, chain) = passed(&["a"], 0);
    kept.line.doc.base = Some(Rev::new("b1"));
    let refused = Refused {
        task: "a:test".into(),
        key: "k".into(),
        why: "its key names a file".into(),
        file: Some("file".into()),
    };
    kept.make(Request::Lacks(Lacks {
        combination: chain[0].clone(),
        lacking: vec![(0, vec![refused])],
    }))
    .unwrap();
    let hold = kept.line.doc.key_held.clone().unwrap();
    assert_eq!(hold.at, Rev::new("b0"));
    kept.make(Request::Weigh(Weigh {
        at: Rev::new("b1"),
        key_changed: true,
        gate: None,
    }))
    .unwrap();
    assert!(kept.line.doc.key_held.is_none());
}

/// A landing whose commit is on a lost lead's computer alone is formed
/// again, and is not told of as refused.
#[test]
fn a_landing_whose_commit_is_elsewhere_goes_back_to_the_queue() {
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    assert_eq!(state(&kept, 1), State::Landing);
    let changes = pushed(&mut kept, "l1", Came::Lost);
    assert_eq!(changes, [Change::LandingDropped(WhyDropped::Lost)]);
    assert_eq!(state(&kept, 1), State::Passed);
    assert!(kept.line.doc.landing.is_none());
    assert!(kept.line.doc.outbox.is_empty(), "nobody is told");
}

/// A landing of which one may not land any more goes back to the queue before
/// it is pushed, its passes kept, and is not told of as refused.
#[test]
fn a_landing_withheld_before_its_push_goes_back_to_the_queue() {
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    let changes = pushed(&mut kept, "l1", Came::Withheld);
    assert_eq!(changes, [Change::LandingDropped(WhyDropped::Left)]);
    assert_eq!(state(&kept, 1), State::Passed);
    assert!(kept.line.doc.landing.is_none());
    assert!(kept.line.doc.outbox.is_empty(), "nobody is told");
}

#[test]
fn work_the_branch_holds_already_is_landed() {
    let mut kept = queue(&["a", "b"]);
    kept.make(Request::FoundLanded(FoundLanded {
        at: Rev::new("b0"),
        landed: vec![(2, Rev::new("x"))],
    }))
    .unwrap();
    assert_eq!(state(&kept, 2), State::Landed);
    assert!(kept.line.subs[&2].landed_elsewhere);
    assert_eq!(state(&kept, 1), State::Queued);
}

#[test]
fn a_pass_that_no_signed_result_bears_out_is_read_failed_with_why() {
    let (mut kept, chain) = passed(&["a"], 0);
    let gate = gate(&kept);
    let run = super::super::checks::open_runs(&gate.rules, None).remove(0);
    let c = kept.line.candidate_mut(&chain[0]).unwrap();
    c.state = CandidateState::Passed;
    let mut ended = super::super::checks::with_none(&[], "t");
    ended
        .outcomes
        .insert("a:test".into(), crate::records::CheckOutcome::Passed);
    c.runs = vec![crate::records::SystemRun {
        ended: Some(ended),
        ..run
    }];
    let prove = Prove {
        gate,
        chain: chain.clone(),
        results: Vec::new(),
        policy: "main's policy at b0".into(),
        list: verdict::List::Off,
        unaffected: BTreeMap::new(),
        making: BTreeMap::new(),
        before: BTreeMap::new(),
        unchanged: BTreeMap::new(),
        repairs: Vec::new(),
    };
    // This host's own reading that nothing of it can change it is enough.
    let reading = Unaffected {
        checks: BTreeSet::from(["a:test".to_string()]),
        nothing_read: true,
    };
    let read = Prove {
        unaffected: BTreeMap::from([(chain[0].clone(), reading)]),
        ..prove.clone()
    };
    assert_eq!(kept.make(Request::Prove(read)), Ok(Vec::new()));
    let changes = kept.make(Request::Prove(prove)).unwrap();
    assert!(matches!(&changes[..], [Change::PassUnsigned { .. }]));
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.state, CandidateState::Failed);
    assert!(c.failed[0].unsigned_pass.is_some());
}

#[test]
fn a_hold_is_read_again_only_where_the_branch_moved_or_it_names_a_key() {
    let (mut kept, chain) = passed(&["a"], 0);
    assert!(!holds::gate_to_read(&kept.line, &Rev::new("b0")));
    let tree = Tree::Held {
        entries: vec![entry("x:test")],
        ahead: Vec::new(),
    };
    read(&mut kept, &chain[0], Found::Fails(tree));
    assert!(!holds::gate_to_read(&kept.line, &Rev::new("b0")));
    assert!(holds::gate_to_read(&kept.line, &Rev::new("b1")));
}

/// A push that found the lead lost changes nothing: the landing stands, and
/// nobody is told.
#[test]
fn a_push_that_found_the_lead_lost_decides_nothing() {
    let (mut kept, chain) = passed(&["a"], 1);
    land(&mut kept, &chain, &[(1, "l1")]).unwrap();
    assert!(pushed(&mut kept, "l1", Came::LeadLost).is_empty());
    assert_eq!(state(&kept, 1), State::Landing);
    assert!(kept.line.doc.landing.is_some());
    assert!(kept.line.doc.outbox.is_empty(), "nobody is told");
}

/// More than one landing's event can hold land in as many landings as they
/// need, in order.
#[test]
fn a_landing_past_its_bound_lands_what_fits() {
    let most = crate::line::LANDS_AT_ONCE;
    let works: Vec<String> = (0..=most).map(|n| format!("unit/{n}")).collect();
    let works: Vec<&str> = works.iter().map(String::as_str).collect();
    let (kept, chain) = passed(&works, most + 1);
    let gate = gate(&kept);
    let Ready::Lands(first) = ready(&kept.line, &gate.rules, &chain, "2026-12-25T12:00:00Z") else {
        panic!("the front of the queue passed");
    };
    let ids: Vec<&String> = first.iter().map(|c| &c.id).collect();
    assert_eq!(ids, chain[..most].iter().collect::<Vec<_>>());
    let mut line = kept.line;
    line.doc.window = 0;
    assert_eq!(line.window(1_000), most, "no more than that is tested");
}

mod proof;
