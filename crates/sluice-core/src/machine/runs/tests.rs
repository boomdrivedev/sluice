//! The runs of a branch in the function alone, over records made in memory.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{
    Enforced, FailedBy, NotRun, Outcome as Outcomes, Refused, Rev, RunReport, SignedRun, Source,
    TaskResult,
};
use weir_decide::{Act, End as Ends, Message};

use super::super::forming::{Arrange, Gate, Open, OpenLacking};
use super::super::report::{JobEnd, Report, SignedResult, Unsigned};
use super::super::tests::{asked, submit, Kept};
use super::super::{Change, Job, Merge, Outcome, Refusal, Request, RunRef, Taken};
use super::*;
use crate::policy::Policy;
use crate::records::{ResultLine, State};
use crate::verdict;

const POLICY: &str = r##"
[tests]
runner = "fake"

[branches.main]
require = ["a:test", "b:test"]
parallel = 4
"##;

fn rules() -> Rules {
    let policy = Policy::parse(POLICY).unwrap();
    policy.rules_for("main").unwrap().unwrap().clone()
}

fn gate() -> Gate {
    Gate {
        at: Rev::new("b0"),
        rules: rules(),
        home: None,
        before: None,
    }
}

fn arrange() -> Arrange {
    Arrange {
        gate: gate(),
        awaiting: BTreeSet::new(),
        takes_wait: false,
        unfit: BTreeSet::new(),
        lacking: BTreeSet::new(),
        taken: BTreeSet::new(),
    }
}

fn host() -> Claimer {
    Claimer {
        name: "one".into(),
        signer: None,
        systems: None,
        home: None,
        listed: false,
    }
}

fn at(owner: &str, run: usize) -> RunRef {
    RunRef {
        owner: owner.into(),
        run,
    }
}

/// A branch with the work `a`, `b`, … submitted, a window of four.
fn queue(works: &[&str]) -> Kept {
    let mut kept = Kept::new();
    kept.line.doc.window = 4;
    kept.line.doc.verified = true;
    kept.line.doc.lead = Some("one".into());
    for (n, work) in works.iter().enumerate() {
        kept.make(Request::Submit(submit(work, n as u64 + 1)))
            .unwrap();
    }
    kept
}

/// The merge that `read` asks for next.
fn next(kept: &Kept, read: &Arrange) -> Option<(Act<Job>, Merge)> {
    let asked = asked(Request::Arrange(read.clone()));
    let (_, acts) = kept.ask(&asked).unwrap();
    acts.into_iter().find_map(|act| match act.job().clone() {
        Job::Merge(merge) => Some((act, merge)),
        _ => None,
    })
}

/// Write what the function answers to the end of `act`.
fn ended(kept: &mut Kept, act: Act<Job>, outcome: Outcome) -> Vec<Change> {
    kept.hear(&Message::Ended {
        act,
        end: Ends::Done(outcome),
    })
    .unwrap()
}

/// Form each combination of the queue, a merge at a time.
fn form(kept: &mut Kept) -> Vec<String> {
    while let Some((act, merge)) = next(kept, &arrange()) {
        let made = format!("{}+{}", merge.onto(), merge.head);
        ended(kept, act, Outcome::Merged(Rev::new(made)));
    }
    kept.make(Request::Arrange(arrange())).unwrap();
    let now = kept.read().turn.at;
    super::super::forming::chain(&kept.line, &arrange(), &now).ids
}

/// The queue formed, its combinations under test.
fn testing(works: &[&str]) -> (Kept, Vec<String>) {
    let mut kept = queue(works);
    let chain = form(&mut kept);
    kept.make(Request::Open(Open {
        gate: gate(),
        chain: chain.clone(),
        waits: BTreeSet::new(),
        taken: BTreeMap::new(),
    }))
    .unwrap();
    (kept, chain)
}

/// Run `n` of `owner`, claimed by this host and running.
fn run(kept: &mut Kept, owner: &str, n: usize) {
    kept.make(Request::Claim(Claim {
        rules: rules(),
        run: at(owner, n),
        by: By::Host(host()),
        every_check: false,
    }))
    .unwrap();
    let started = kept
        .make(Request::Started(Started {
            run: at(owner, n),
            hold: Hold::Claimed("one".into()),
            handle: Some(RunHandle("h".into())),
            since: "2026-12-25T10:00:00Z".into(),
        }))
        .unwrap();
    assert!(!started.is_empty());
}

fn result(task: &str, outcome: Outcomes) -> TaskResult {
    TaskResult {
        task: task.into(),
        hash: format!("{task}-key"),
        outcome,
        source: Source::Ran { host: "one".into() },
        took_ms: None,
        attempts: None,
        tests: None,
        figures: sluice_seams::CheckFigures::default(),
    }
}

/// The end of run `n` of `owner` by its report of `tasks`.
fn report(kept: &Kept, owner: &str, n: usize, tasks: Vec<TaskResult>) -> End {
    let executor = Enforced {
        kind: "open".into(),
        confined: false,
        processors: None,
        memory: None,
        network: None,
        docker: false,
        grant: None,
    };
    let revision = kept.line.owner(owner).unwrap().revision;
    let results = tasks
        .iter()
        .map(|t| {
            let at = "2026-12-25T12:00:01Z";
            ResultLine::of(at, t, &executor, "main", &revision, None, None)
        })
        .collect();
    let report = RunReport {
        tasks,
        executor,
        missing: Vec::new(),
        not_run: Vec::new(),
        dependencies: Vec::new(),
        failed_by: Vec::new(),
        timed_out: false,
        detail: None,
        kept_out: Vec::new(),
        never_cached: Vec::new(),
        refusals_unread: None,
        refused: None,
    };
    End {
        run: at(owner, n),
        hold: Hold::Running("one".into()),
        rules: rules(),
        left: true,
        how: How::Reported(Box::new(Report {
            report,
            system: None,
            home: None,
            proven: None,
            refused: Vec::new(),
            makes_files: Vec::new(),
            lacking: Vec::new(),
            unkept: Vec::new(),
            unkept_replays: Vec::new(),
            proved: false,
            results,
            signed: Vec::new(),
            list: verdict::List::Off,
            kept: None,
            files_pushed: None,
        })),
    }
}

fn judge(kept: &mut Kept, combination: &str) -> Vec<Change> {
    kept.make(Request::Judge(Judge {
        gate: gate(),
        combination: combination.into(),
        may_plan_none: false,
        tree: None,
    }))
    .unwrap()
}

fn state(kept: &Kept, id: &str) -> CandidateState {
    kept.line.candidate(id).unwrap().state
}

#[test]
fn a_queue_is_formed_a_merge_at_a_time_each_on_the_one_before() {
    let mut kept = queue(&["a", "b"]);
    let (act, merge) = next(&kept, &arrange()).unwrap();
    assert_eq!(merge.onto(), &Rev::new("b0"));
    assert_eq!(merge.submissions(), [1]);
    ended(&mut kept, act, Outcome::Merged(Rev::new("c-a")));
    let (act, merge) = next(&kept, &arrange()).unwrap();
    assert_eq!(merge.onto(), &Rev::new("c-a"));
    assert_eq!(merge.submissions(), [1, 2]);
    let changes = ended(&mut kept, act, Outcome::Merged(Rev::new("c-b")));
    assert!(matches!(&changes[..], [Change::Combined { .. }]));
    assert!(next(&kept, &arrange()).is_none());
}

#[test]
fn a_merge_that_the_queue_no_longer_asks_for_changes_nothing() {
    let mut kept = queue(&["a"]);
    let (act, _) = next(&kept, &arrange()).unwrap();
    kept.line.doc.base = Some(Rev::new("b1"));
    let changes = ended(&mut kept, act, Outcome::Merged(Rev::new("c-a")));
    assert_eq!(changes, []);
    assert!(kept.line.doc.candidates.is_empty());
}

#[test]
fn a_conflict_sends_its_submission_back_and_the_next_is_formed_without_it() {
    let mut kept = queue(&["a", "b", "c"]);
    let (act, _) = next(&kept, &arrange()).unwrap();
    ended(&mut kept, act, Outcome::Merged(Rev::new("c-a")));
    let (act, merge) = next(&kept, &arrange()).unwrap();
    assert_eq!(merge.submission, 2);
    let conflict = Outcome::Conflict {
        paths: vec!["file".into()],
        with: Vec::new(),
    };
    ended(&mut kept, act, conflict);
    assert_eq!(kept.line.subs[&2].state, State::Conflict);
    let (_, merge) = next(&kept, &arrange()).unwrap();
    assert_eq!(merge.submissions(), [1, 3]);
}

#[test]
fn a_head_that_is_lacking_ends_the_queue_and_blames_nobody() {
    let kept = queue(&["a", "b"]);
    let read = Arrange {
        lacking: BTreeSet::from([1]),
        ..arrange()
    };
    assert!(next(&kept, &read).is_none());
    let chain = super::super::forming::chain(&kept.line, &read, "2026-12-25T12:00:00Z");
    assert_eq!(chain.unformed, BTreeSet::from([1, 2]));
    let (events, _) = kept.ask(&asked(Request::Arrange(read))).unwrap();
    assert!(events.is_empty());
}

#[test]
fn a_gate_read_at_another_revision_is_read_again() {
    let mut kept = queue(&["a"]);
    kept.line.doc.base = Some(Rev::new("b1"));
    let refused = kept.make(Request::Arrange(arrange()));
    assert_eq!(refused, Err(Refusal::ReadAgain));
}

#[test]
fn a_combination_opens_with_the_run_that_its_host_takes() {
    let mut kept = queue(&["a"]);
    let chain = form(&mut kept);
    let taken = Taken {
        run: 0,
        by: "one".into(),
    };
    kept.make(Request::Open(Open {
        gate: gate(),
        chain: chain.clone(),
        waits: BTreeSet::new(),
        taken: BTreeMap::from([(chain[0].clone(), taken)]),
    }))
    .unwrap();
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.state, CandidateState::Testing);
    assert!(!c.every_check);
    assert_eq!(c.runs[0].state, RunState::Claimed);
    assert_eq!(c.runs[0].holder(), Some("one"));
}

#[test]
fn a_run_is_taken_once() {
    let (mut kept, chain) = testing(&["a"]);
    run(&mut kept, &chain[0], 0);
    let again = kept.make(Request::Claim(Claim {
        rules: rules(),
        run: at(&chain[0], 0),
        by: By::Host(host()),
        every_check: false,
    }));
    assert_eq!(again, Err(Refusal::NotOpen(at(&chain[0], 0))));
}

#[test]
fn a_run_whose_checks_pass_gives_its_combination_a_pass_and_widens_the_window() {
    let (mut kept, chain) = testing(&["a"]);
    kept.line.doc.window = 1;
    run(&mut kept, &chain[0], 0);
    let tasks = vec![
        result("a:test", Outcomes::Pass),
        result("b:test", Outcomes::Pass),
    ];
    let end = report(&kept, &chain[0], 0, tasks);
    kept.make(Request::End(Box::new(end))).unwrap();
    judge(&mut kept, &chain[0]);
    assert_eq!(state(&kept, &chain[0]), CandidateState::Passed);
    assert_eq!(kept.line.doc.window, 2);
}

#[test]
fn a_failure_sends_back_the_newest_submission_of_the_first_failed_combination() {
    let (mut kept, chain) = testing(&["a", "b"]);
    for (id, outcome) in chain.iter().zip([Outcomes::Pass, Outcomes::Fail]) {
        run(&mut kept, id, 0);
        let tasks = vec![result("a:test", outcome), result("b:test", Outcomes::Pass)];
        let end = report(&kept, id, 0, tasks);
        kept.make(Request::End(Box::new(end))).unwrap();
        judge(&mut kept, id);
    }
    assert_eq!(state(&kept, &chain[1]), CandidateState::Failed);
    let changes = kept.make(Request::Arrange(arrange())).unwrap();
    assert!(
        matches!(&changes[..], [Change::Blamed { submission: 2, .. }]),
        "{changes:?}"
    );
    assert_eq!(kept.line.doc.window, 2);
    assert_eq!(kept.line.subs[&2].state, State::Failed);
    assert_ne!(kept.line.subs[&1].state, State::Failed);
}

#[test]
fn a_check_with_no_outcome_is_run_again_alone() {
    let (mut kept, chain) = testing(&["a"]);
    run(&mut kept, &chain[0], 0);
    let end = report(&kept, &chain[0], 0, vec![result("a:test", Outcomes::Pass)]);
    kept.make(Request::End(Box::new(end))).unwrap();
    judge(&mut kept, &chain[0]);
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.state, CandidateState::Testing);
    assert_eq!(c.runs[1].checks, ["b:test"]);
    assert_eq!(c.runs[1].follows, Some(0));
}

#[test]
fn a_run_that_stops_has_no_outcome_until_the_bound_reads_it_failed() {
    let (mut kept, chain) = testing(&["a"]);
    for n in 0..NOT_RUN_BOUND as usize {
        assert_eq!(state(&kept, &chain[0]), CandidateState::Testing, "run {n}");
        run(&mut kept, &chain[0], n);
        kept.make(Request::End(Box::new(End {
            run: at(&chain[0], n),
            hold: Hold::Running("one".into()),
            rules: rules(),
            left: true,
            how: How::Stopped {
                system: None,
                kept: None,
            },
        })))
        .unwrap();
        judge(&mut kept, &chain[0]);
    }
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.state, CandidateState::Failed);
    assert!(c.failed.iter().all(|f| f.not_run.is_some()));
}

#[test]
fn a_run_that_could_not_start_counts_toward_nothing_and_is_the_hosts_fault() {
    let (mut kept, chain) = testing(&["a"]);
    kept.make(Request::Claim(Claim {
        rules: rules(),
        run: at(&chain[0], 0),
        by: By::Host(host()),
        every_check: false,
    }))
    .unwrap();
    let end = End {
        run: at(&chain[0], 0),
        hold: Hold::Claimed("one".into()),
        rules: rules(),
        left: false,
        how: How::NotStarted {
            host: "one".into(),
            failed: StartFailed {
                step: StartFailed::EQUIP.into(),
                words: "no toolchain".into(),
            },
            not_run: lost(&["a:test".into(), "b:test".into()], "could not start"),
        },
    };
    kept.make(Request::End(Box::new(end))).unwrap();
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.not_run_runs, 0);
    assert_eq!(c.runs[0].state, RunState::Closed);
    assert_eq!(kept.line.doc.start_failures[0].step, StartFailed::EQUIP);
}

#[test]
fn the_end_of_a_run_that_is_held_otherwise_changes_nothing() {
    let (mut kept, chain) = testing(&["a"]);
    run(&mut kept, &chain[0], 0);
    let end = End {
        run: at(&chain[0], 0),
        hold: Hold::Held("another".into()),
        rules: rules(),
        left: false,
        how: How::Lapsed {
            system: None,
            why: "another's claim lapsed".into(),
        },
    };
    assert_eq!(kept.make(Request::End(Box::new(end))), Ok(Vec::new()));
}

#[test]
fn a_key_that_the_tree_does_not_bear_out_leaves_its_check_with_no_outcome() {
    let (mut kept, chain) = testing(&["a"]);
    run(&mut kept, &chain[0], 0);
    let mut end = report(&kept, &chain[0], 0, vec![result("a:test", Outcomes::Pass)]);
    if let How::Reported(report) = &mut end.how {
        report.lacking.push(Refused {
            task: "b:test".into(),
            key: "b:test-key".into(),
            why: "its key names a file".into(),
            file: Some("file".into()),
        });
    }
    kept.make(Request::End(Box::new(end))).unwrap();
    let c = kept.line.candidate(&chain[0]).unwrap();
    let outcomes = &c.runs[0].ended.as_ref().unwrap().outcomes;
    assert_eq!(outcomes["a:test"], CheckOutcome::Passed);
    assert!(matches!(outcomes["b:test"], CheckOutcome::None { .. }));
    assert!(c.failed.is_empty());
}

#[test]
fn checks_that_a_combination_cannot_change_pass_in_a_run_of_their_own() {
    let (mut kept, chain) = testing(&["a"]);
    kept.make(Request::Spare(Spare {
        gate: gate(),
        run: at(&chain[0], 0),
        checks: Some(vec!["b:test".into()]),
    }))
    .unwrap();
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.runs[0].checks, ["a:test"]);
    assert_eq!(c.runs[0].state, RunState::Open);
    let ended = c.runs[1].ended.as_ref().unwrap();
    assert_eq!(ended.outcomes["b:test"], CheckOutcome::Passed);
    assert_eq!(c.runs[1].state, RunState::Closed);
}

#[test]
fn a_run_that_no_live_executor_may_take_ends_at_its_time_limit_and_blames_nobody() {
    let (mut kept, chain) = testing(&["a"]);
    let mut gate = gate();
    gate.rules.timeout = Some(std::time::Duration::from_secs(60));
    let look = |takeable| {
        Request::Look(Look {
            gate: gate.clone(),
            owner: chain[0].clone(),
            takeable: BTreeMap::from([(0, takeable)]),
        })
    };
    // A clock that went back a little ends no wait early.
    let opened = |kept: &mut Kept, at: &str| {
        let run = &mut kept.line.doc.candidates[0].runs[0];
        run.opened.replace(at.into())
    };
    let was = opened(&mut kept, "2026-12-25T12:59:00Z");
    let now = kept.read().turn.at;
    opened(&mut kept, &now.replace(":00Z", ":30Z"));
    let fresh = kept.line.clone();
    kept.make(look(false)).unwrap();
    assert_eq!(state(&kept, &chain[0]), CandidateState::Testing);
    // One that went back further than the limit prolongs none.
    kept.line = fresh.clone();
    opened(&mut kept, "2026-12-25T13:59:00Z");
    kept.make(look(false)).unwrap();
    let c = kept.line.candidate(&chain[0]);
    assert!(c.is_none_or(|c| c.state == CandidateState::NotPassed));
    kept.line = fresh;
    kept.line.doc.candidates[0].runs[0].opened = was;
    let changes = kept.make(look(false)).unwrap();
    assert!(matches!(
        changes[0],
        Change::RunUnplaceable { none: true, .. }
    ));
    // Each turn of the harness is a minute after the one before it.
    kept.make(look(false)).unwrap();
    let c = kept.line.candidate(&chain[0]);
    assert!(c.is_none_or(|c| c.state == CandidateState::NotPassed));
    assert_eq!(kept.line.subs[&1].sent_back, None);
    assert!(!kept.line.subs[&1].state.is_out());
}

/// A clock that went back ends the hold of a landing.
#[test]
fn a_hold_ends_when_the_clock_goes_back() {
    let (kept, chain) = testing(&["a", "b"]);
    assert_eq!(chain.len(), 2);
    let mut combinations = kept.line.doc.candidates.clone();
    combinations[0].passed_at = Some("2026-12-25T12:10:00Z".into());
    let hold = Some(std::time::Duration::from_secs(300));
    for (now, holds) in [("12:14:59", true), ("12:15:00", false), ("12:09:59", false)] {
        let now = format!("2026-12-25T{now}Z");
        let held = super::super::checks::held(&combinations, 1, hold, &now);
        assert_eq!(held.is_some(), holds, "{now}");
    }
}

#[test]
fn a_combination_that_lacks_a_check_of_a_changed_gate_is_tested_again() {
    let (mut kept, chain) = testing(&["a"]);
    run(&mut kept, &chain[0], 0);
    let tasks = vec![
        result("a:test", Outcomes::Pass),
        result("b:test", Outcomes::Pass),
    ];
    let end = report(&kept, &chain[0], 0, tasks);
    kept.make(Request::End(Box::new(end))).unwrap();
    judge(&mut kept, &chain[0]);
    let policy = Policy::parse(&POLICY.replace("\"b:test\"]", "\"b:test\", \"c:test\"]")).unwrap();
    let mut gate = gate();
    gate.rules = policy.rules_for("main").unwrap().unwrap().clone();
    assert_eq!(super::super::forming::lacking(&kept.line, &gate), chain);
    kept.make(Request::OpenLacking(OpenLacking {
        gate,
        combination: chain[0].clone(),
        dropped: Some(Vec::new()),
    }))
    .unwrap();
    let c = kept.line.candidate(&chain[0]).unwrap();
    assert_eq!(c.state, CandidateState::Testing);
    assert_eq!(c.runs[1].checks, ["c:test"]);
}

#[test]
fn a_pools_job_ends_its_run_by_what_it_signed() {
    let (mut kept, chain) = testing(&["a"]);
    let revision = kept.line.owner(&chain[0]).unwrap().revision;
    let claim = &*crate::machine::pool_claim("linux", 1, &revision);
    kept.make(Request::Claim(Claim {
        rules: rules(),
        run: at(&chain[0], 0),
        by: By::Pool(claim.into()),
        every_check: false,
    }))
    .unwrap();
    let End {
        how: How::Reported(read),
        ..
    } = report(&kept, &chain[0], 0, vec![result("a:test", Outcomes::Fail)])
    else {
        unreachable!("a reported end");
    };
    let signature = SignedRun {
        signer: "forge".into(),
        payload_type: "application/vnd.in-toto+json".into(),
        payload: "e30=".into(),
        signatures: vec![(None, "c2ln".into())],

        material: Some(crate::machine::log::results::material_of(
            serde_json::json!({ "certificate": { "rawBytes": "AA==" } }),
        )),
    };
    let job = JobEnd {
        claim: claim.into(),
        signed: vec![SignedResult {
            check: "a:test".into(),
            outcome: Outcomes::Fail,
            replayed: false,
        }],
        left: Vec::new(),
        why: "it was never reached".into(),
        unsigned: Unsigned::Uncounted,
        unstarted: None,
        started: true,
        report: Some(read.report),
        failed_by: Vec::<FailedBy>::new(),
        at: None,
        signature: Some(signature.clone()),
        files_pushed: None,
    };
    let changes = kept
        .make(Request::End(Box::new(End {
            run: at(&chain[0], 0),
            hold: Hold::Held(claim.into()),
            rules: rules(),
            left: false,
            how: How::Job(Box::new(job)),
        })))
        .unwrap();
    // The end records what was signed, with the signature beside it.
    let recorded = changes.iter().filter_map(|change| match change {
        Change::ResultRecorded { result, signer, .. } => {
            Some((result.task.as_str(), signer.as_deref()))
        }
        _ => None,
    });
    assert_eq!(recorded.collect::<Vec<_>>(), [("a:test", Some("forge"))]);
    assert!(changes.iter().any(|change| {
        matches!(change, Change::ResultSigned { signed, .. } if **signed == signature)
    }));
    let run = &kept.line.candidate(&chain[0]).unwrap().runs[0];
    let ended = run.ended.as_ref().unwrap();
    assert_eq!(ended.outcomes["a:test"], CheckOutcome::Failed);
    assert_eq!(
        ended.outcomes["b:test"],
        CheckOutcome::None {
            why: "it was never reached".into()
        }
    );
    assert_eq!(run.state, RunState::Closed);
}

/// The outcomes of a pool's run that was given `#gate` alone, whose job
/// signed a pass of `b:test` and handed over its report as `says` changes it.
fn tag_ended(says: impl FnOnce(&mut RunReport)) -> BTreeMap<String, CheckOutcome> {
    let (mut kept, chain) = testing(&["a"]);
    kept.line.doc.candidates[0].runs[0].checks = vec!["#gate".into()];
    let revision = kept.line.owner(&chain[0]).unwrap().revision;
    let claim = &*crate::machine::pool_claim("linux", 1, &revision);
    kept.make(Request::Claim(Claim {
        rules: rules(),
        run: at(&chain[0], 0),
        by: By::Pool(claim.into()),
        every_check: false,
    }))
    .unwrap();
    let tasks = vec![result("b:test", Outcomes::Pass)];
    let How::Reported(mut read) = report(&kept, &chain[0], 0, tasks).how else {
        unreachable!("a reported end");
    };
    says(&mut read.report);
    let job = JobEnd {
        claim: claim.into(),
        signed: vec![SignedResult {
            check: "b:test".into(),
            outcome: Outcomes::Pass,
            replayed: false,
        }],
        left: Vec::new(),
        why: "nothing signed of it".into(),
        unsigned: Unsigned::Uncounted,
        unstarted: None,
        started: true,
        report: Some(read.report),
        failed_by: Vec::new(),
        at: None,
        signature: None,
        files_pushed: None,
    };
    kept.make(Request::End(Box::new(End {
        run: at(&chain[0], 0),
        hold: Hold::Held(claim.into()),
        rules: rules(),
        left: false,
        how: How::Job(Box::new(job)),
    })))
    .unwrap();
    let run = &kept.line.candidate(&chain[0]).unwrap().runs[0];
    run.ended.as_ref().unwrap().outcomes.clone()
}

#[test]
fn a_tag_of_a_pools_run_never_passes_for_a_check_that_did_not_finish() {
    let none = |why: &str| CheckOutcome::None { why: why.into() };
    let unsigned = none("nothing signed of it");
    let passed = CheckOutcome::Passed;
    let of = |outcomes: &[(&str, &CheckOutcome)]| -> BTreeMap<String, CheckOutcome> {
        let each = outcomes.iter().map(|(c, o)| (c.to_string(), (*o).clone()));
        each.collect()
    };
    assert_eq!(
        tag_ended(|_| {}),
        of(&[("#gate", &passed), ("b:test", &passed)]),
        "every check of it finished"
    );
    let missing = |r: &mut RunReport| r.missing = vec!["a:test".into()];
    let left = of(&[
        ("#gate", &passed),
        ("a:test", &unsigned),
        ("b:test", &passed),
    ]);
    assert_eq!(tag_ended(missing), left);
    let failed_by = |r: &mut RunReport| {
        r.failed_by = vec![FailedBy {
            task: "a:test".into(),
            by: vec!["a:build".into()],
        }];
    };
    assert_eq!(tag_ended(failed_by), left);
    let not_run = |r: &mut RunReport| {
        r.not_run = vec![NotRun {
            task: "a:test".into(),
            reason: "its tool could not start".into(),
            key: None,
            file: None,
        }];
    };
    let why = none("its tool could not start");
    assert_eq!(
        tag_ended(not_run),
        of(&[("#gate", &passed), ("a:test", &why), ("b:test", &passed)])
    );
    // A check that the time limit kept from starting is named nowhere.
    assert_eq!(
        tag_ended(|r| r.timed_out = true),
        of(&[("#gate", &unsigned), ("b:test", &passed)])
    );
}

#[test]
fn one_state_and_one_message_give_one_decision() {
    let (kept, chain) = testing(&["a", "b"]);
    let message = asked(Request::Claim(Claim {
        rules: rules(),
        run: at(&chain[1], 0),
        by: By::Host(host()),
        every_check: false,
    }));
    let first = kept.ask(&message).unwrap();
    assert!(!first.0.is_empty());
    assert_eq!(kept.ask(&message).unwrap(), first);
}

mod proof;
