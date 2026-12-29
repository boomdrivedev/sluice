//! The signed results that landing commits name, and which pass answers a
//! check that makes files, on a branch that pushes its runs' files.

use std::collections::BTreeMap;
use std::time::Duration;

use sluice_conformance::{Harness, Rig, BRANCH};
use sluice_core::machine::landing::signed::Trailers;
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{ResultKind, ResultLine, State};
use sluice_core::text::signed_results_of;
use sluice_core::{Peer, SubmitHead, SubmitRequest};
use sluice_seams::{Outcome, Rev};

use crate::pushes::{cache, of, on_remote, pushing, until, work_on_a};

/// Work on `path` by the session `unit/<name>`, submitted.
pub(crate) fn work(h: &Harness, name: &str, path: &str, content: &str) -> u64 {
    let worktree = format!("unit/{name}");
    h.work(
        &worktree,
        &format!("agent-{name}"),
        &[(path, Some(content))],
    );
    h.submit(&worktree)
}

pub(crate) fn lands(h: &Harness, id: u64) -> Rev {
    until(h, "it lands", || h.sub(id).state == State::Landed);
    h.sub(id).landed_as.expect("landed")
}

/// The lines of `rev`'s message that say its signed results.
fn said_by(h: &Harness, rev: &Rev) -> Vec<String> {
    let message = h.message(rev);
    let lines = message.lines();
    let lines = lines.filter_map(|l| l.strip_prefix("Sluice-Signed-Result: "));
    lines.map(str::to_string).collect()
}

/// The signed results that `rev` names, by their checks alone.
pub(crate) fn named(h: &Harness, rev: &Rev) -> BTreeMap<String, String> {
    let named: Trailers = signed_results_of(&h.message(rev));
    let named = named.into_iter().map(|((check, _), hash)| (check, hash));
    named.collect()
}

/// The passes of `task` for the combination `at`.
fn passes(h: &Harness, task: &str, at: &Rev) -> Vec<ResultLine> {
    let of = |r: &ResultLine| r.task == task && r.combination == *at && r.outcome == Outcome::Pass;
    h.results().into_iter().filter(of).collect()
}

/// The runs asked for of the combination `at`, each with its checks and
/// whether it may take a saved answer.
fn runs_of(h: &Harness, at: &Rev) -> Vec<(Vec<String>, bool)> {
    let of = h.requests().into_iter().filter(|r| r.revision == *at);
    of.map(|r| (r.required, r.replay)).collect()
}

/// `a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`: a session's
/// own pass pushed nothing, so the saved answer of its key does not prove the
/// check: a follow-up holds that check alone with no saved answer, nobody is
/// blamed, and the commit names the pass of that run.
#[test]
fn a_replay_of_a_pass_that_pushed_nothing_runs_again() {
    let h = pushing();
    let first = work(&h, "first", "c/lib", "c2");
    lands(&h, first);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.session_run("unit/a");
    let one = h.submit("unit/a");
    let landed = lands(&h, one);
    let tested = h.sub(one).tested.unwrap().combination;
    assert_eq!(
        runs_of(&h, &tested),
        [
            (vec!["#gate".to_string()], true),
            (vec!["a:test".to_string()], false),
        ]
    );
    let of = passes(&h, "a:test", &tested);
    let kinds: Vec<ResultKind> = of.iter().map(|r| r.kind).collect();
    assert!(kinds.contains(&ResultKind::Ran), "{kinds:?}");
    let ran = of.iter().find(|r| r.kind == ResultKind::Ran).unwrap();
    let made = ran.made.as_ref().expect("its files");
    assert!(made.pushed);
    assert_eq!(named(&h, &landed)["a:test"], made.signed);
    assert_eq!(h.sub(one).attempt, 1);

    // On a branch that pushes nothing the same saved answer counts.
    let h = of_none();
    let first = work(&h, "first", "c/lib", "c2");
    lands(&h, first);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.session_run("unit/a");
    let one = h.submit("unit/a");
    let landed = lands(&h, one);
    let tested = h.sub(one).tested.unwrap().combination;
    assert_eq!(runs_of(&h, &tested).len(), 1);
    assert_eq!(said_by(&h, &landed), ["none"]);
}

/// The branch with no push in its policy.
fn of_none() -> Harness {
    of("")
}

/// `a-result-belongs-to-its-key-and-its-system@824260cddb62`: a pass that
/// answered as the run ended and is more than seven days old by the landing
/// leaves the combination standing. One run holds that check alone with no
/// saved answer, nobody is blamed, and the work lands once it passed.
#[test]
fn a_pass_too_old_by_the_landing_runs_again_before_it() {
    let h = pushing();
    let first = work_on_a(&h);
    lands(&h, first);
    let away = work(&h, "b", "a/lib", "a3");
    lands(&h, away);
    let week = chrono::Duration::days(7);
    h.w().advance(week - chrono::Duration::minutes(5));

    // Work on `c/` ahead of the work that goes back to what `first` tested.
    h.w().hold_runs(true);
    let ahead = work(&h, "c", "c/lib", "c2");
    let back = work(&h, "back", "a/lib", "a2");
    until(&h, "both are tested", || h.w().live_runs() == 2);
    let of = |id: u64| {
        let doc = h.doc();
        let c = doc.candidates.iter().find(|c| c.newest() == id);
        c.expect("its combination").revision.clone()
    };
    let (of_ahead, of_back) = (of(ahead), of(back));
    h.w().complete(&of_back);
    until(&h, "it passed", || h.sub(back).state == State::Passed);
    let asked = runs_of(&h, &of_back).len();
    assert_eq!(asked, 1, "the saved answer counted");

    h.w().advance(chrono::Duration::minutes(10));
    h.w().hold_runs(false);
    h.w().complete(&of_ahead);
    let landed = lands(&h, back);
    lands(&h, ahead);
    let sub = h.sub(back);
    assert_eq!((sub.attempt, sub.failed.len()), (1, 0));
    let tested = sub.tested.unwrap().combination;
    assert_eq!(tested, of_back, "the combination stands");
    let runs = runs_of(&h, &of_back);
    assert_eq!(runs[1..], [(vec!["a:test".to_string()], false)]);
    let ran = passes(&h, "a:test", &of_back);
    let ran = ran.iter().find(|r| r.kind == ResultKind::Ran).unwrap();
    assert_eq!(
        named(&h, &landed)["a:test"],
        ran.made.clone().unwrap().signed
    );
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// of submissions that land on the last one's result, each commit before the
/// last says that a later one names the results, on a branch that pushes and
/// on one that does not; of those that land each on its own, every commit
/// names its own, and copies the rest from the commit before it.
#[test]
fn entries_that_land_together_name_the_results_on_the_last() {
    for (more, last) in [(cache(), None), (String::new(), Some("none"))] {
        let h = on_remote(true, &more);
        h.w().makes_files("a:test");
        h.w().makes_files("b:test");
        let ids = [
            work(&h, "a", "a/lib", "a2"),
            work(&h, "b", "b/lib", "b2"),
            work(&h, "c", "c/lib", "c2"),
        ];
        let commits = ids.map(|id| lands(&h, id));
        assert_eq!(h.moves(), 1);
        for commit in &commits[..2] {
            assert_eq!(said_by(&h, commit), ["later-entry"]);
        }
        match last {
            Some(last) => assert_eq!(said_by(&h, &commits[2]), [last]),
            None => {
                let named = named(&h, &commits[2]);
                let checks: Vec<&str> = named.keys().map(String::as_str).collect();
                assert_eq!(checks, ["a:test", "b:test"]);
            }
        }
    }

    let h = pushing();
    let first = work(&h, "first", "c/lib", "c2");
    let first = named(&h, &lands(&h, first));
    let moves = h.moves();
    h.w().hold_runs(true);
    let (one, two) = (work(&h, "a", "a/lib", "a2"), work(&h, "b", "b/lib", "b2"));
    until(&h, "both are tested", || h.w().live_runs() == 2);
    let tested = h.w().started();
    h.w().hold_runs(false);
    for rev in tested.iter().rev().take(2) {
        h.w().complete(rev);
    }
    let (of_one, of_two) = (lands(&h, one), lands(&h, two));
    assert_eq!(h.moves(), moves + 1, "one push");
    let (of_one, of_two) = (named(&h, &of_one), named(&h, &of_two));
    assert_ne!(of_one["a:test"], first["a:test"]);
    assert_eq!(of_one["b:test"], first["b:test"], "copied");
    assert_ne!(of_two["b:test"], first["b:test"]);
    assert_ne!(of_two["a:test"], first["a:test"]);
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`,
/// `each-required-check-of-a-landing-is-satisfied-by-trusted-results@58d621bb6377`:
/// work that takes out again what the work ahead of it in the queue changed
/// leaves the check out of its run, which was read against the revision before
/// both. Whether the two land in one push or in two, its commit never copies
/// the result of the work that it took out: the check runs for it.
#[test]
fn work_that_undoes_the_work_ahead_never_names_its_result() {
    for together in [true, false] {
        let h = pushing();
        let first = work_on_a(&h);
        let before = named(&h, &lands(&h, first));
        h.w().hold_runs(true);
        let changed = h.work("unit/one", "agent-one", &[("a/lib", Some("a3"))]);
        let one = h.submit("unit/one");
        let undone = [("a/lib", Some("a2")), ("c/lib", Some("c2"))];
        let undone = h.w().work(&changed, &undone);
        h.w().session("unit/two", "agent-two", &undone);
        let two = h.submit("unit/two");
        until(&h, "both are tested", || h.w().live_runs() == 2);
        let of = |id: u64| {
            let doc = h.doc();
            let c = doc.candidates.iter().find(|c| c.newest() == id);
            c.expect("its combination").revision.clone()
        };
        let (of_one, of_two) = (of(one), of(two));
        if together {
            h.w().complete(&of_two);
            until(&h, "it passed", || h.sub(two).state == State::Passed);
        }
        // What starts from here on ends by itself.
        h.w().hold_runs(false);
        h.w().complete(&of_one);
        let by_one = named(&h, &lands(&h, one));
        assert_ne!(by_one["a:test"], before["a:test"]);
        if !together {
            h.w().complete(&of_two);
        }
        let by_two = named(&h, &lands(&h, two));

        assert_ne!(by_two["a:test"], by_one["a:test"], "{together}");
        assert_eq!(by_two["b:test"], before["b:test"], "copied");
        let sub = h.sub(two);
        assert_eq!((sub.attempt, sub.failed.len()), (1, 0));
        assert_eq!(sub.tested.unwrap().combination, of_two, "it stands");
        assert_eq!(
            runs_of(&h, &of_two),
            [
                (vec!["#gate".to_string()], true),
                (vec!["a:test".to_string()], false),
            ]
        );
        let ran = passes(&h, "a:test", &of_two);
        let ran = ran.iter().find(|r| r.kind == ResultKind::Ran).unwrap();
        assert_eq!(by_two["a:test"], ran.made.clone().unwrap().signed);
    }
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// a check that passed on another branch, and that the runner answers from
/// what it saved, is named by the signed result of the run that made the
/// files. A second host, which ran nothing of that, writes the same.
#[test]
fn a_saved_answer_is_named_by_the_run_that_made_the_files() {
    let h = pushing();
    let other = "bolt/y";
    h.w().set_branch(other, &h.tip());
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let s = h.sluice();
    let on_other = s
        .submit(&SubmitRequest {
            head: SubmitHead::Worktree("unit/a".into()),
            branch: other.into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .expect("accepted")
        .id;
    let mut landed = None;
    for _ in 0..32 {
        s.step(other).unwrap();
        landed = s.state(on_other).unwrap().unwrap().landed_as;
        if landed.is_some() {
            break;
        }
    }
    let of_other = named(&h, &landed.expect("it lands on the other branch"));
    assert_eq!(of_other.len(), 2);

    // Another host, with the same signer, takes the work to this branch.
    let peer = Peer {
        name: "b".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    };
    let h = h.as_peer(peer);
    h.w().be_host("b");
    h.w().signs_as("box");
    h.w().session("unit/again", "agent-again", &head);
    let one = h.submit("unit/again");
    let landed = lands(&h, one);
    assert_eq!(named(&h, &landed), of_other);
    // Both branches formed the same revision, so the records tell the two
    // runs of it apart by their branch.
    let tested = h.sub(one).tested.unwrap().combination;
    for task in ["a:test", "b:test"] {
        let all = passes(&h, task, &tested);
        let (here, there): (Vec<_>, Vec<_>) = all.into_iter().partition(|r| r.branch == BRANCH);
        let [replay] = &here[..] else {
            panic!("one answer on this branch: {here:?}");
        };
        assert_eq!(replay.kind, ResultKind::Replayed);
        assert_eq!(replay.made, None, "a replay made no files");
        let [ran] = &there[..] else {
            panic!("one run on the other branch: {there:?}");
        };
        assert_eq!((ran.kind, ran.branch.as_str()), (ResultKind::Ran, other));
        let made = ran.made.as_ref().expect("its files");
        assert!(made.pushed);
        assert_eq!(of_other[task], made.signed, "the run that made them");
    }
    let took = runs_of(&h, &tested);
    let whole = (vec!["#gate".to_string()], true);
    assert_eq!(took, [whole.clone(), whole], "one on each branch, no more");
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// work that no check reads copies each signed result that the branch's
/// revision names, one after another alike, whatever its age, with nothing
/// run; on a branch that does not push, it says that there is none.
#[test]
fn work_beside_the_queue_keeps_each_signed_result() {
    for (h, pushes) in [(pushing(), true), (of_none(), false)] {
        let first = work_on_a(&h);
        let first = lands(&h, first);
        let before = said_by(&h, &first);
        assert_eq!(before.len(), if pushes { 2 } else { 1 });
        assert_eq!(before == ["none"], !pushes);
        let runs = h.requests().len();
        h.w().advance(chrono::Duration::days(30));
        let (one, two) = (
            work(&h, "one", "docs/one", "1"),
            work(&h, "two", "docs/two", "2"),
        );
        for id in [one, two] {
            let landed = lands(&h, id);
            assert_eq!(said_by(&h, &landed), before);
            assert!(h.message(&landed).contains("beside the queue"));
        }
        assert_eq!(h.requests().len(), runs, "nothing runs");
    }
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// where the branch's revision names no signed result of a required check that
/// makes files, work that no check reads takes the queue; its run holds those
/// checks and no other, with no saved answer that pushed nothing; its commit
/// names them, and the next such work lands beside the queue.
#[test]
fn a_missing_trailer_sends_work_beside_into_the_queue() {
    let h = of_none();
    let first = work_on_a(&h);
    assert_eq!(said_by(&h, &lands(&h, first)), ["none"]);
    // The policy names the push from this landing on, which the gate before it
    // judged.
    let policy = h.file(&h.tip(), POLICY_PATH).unwrap() + &cache();
    let push = work(&h, "push", POLICY_PATH, &policy);
    assert_eq!(said_by(&h, &lands(&h, push)), ["none"]);

    let page = work(&h, "page", "docs/one", "1");
    let landed = lands(&h, page);
    assert!(!h.message(&landed).contains("beside the queue"));
    let tested = h.sub(page).tested.unwrap().combination;
    let ran: std::collections::BTreeSet<String> = h
        .results()
        .into_iter()
        .filter(|r| r.combination == tested)
        .map(|r| r.task)
        .collect();
    assert_eq!(ran.into_iter().collect::<Vec<_>>(), ["a:test", "b:test"]);
    assert_eq!(named(&h, &landed).len(), 2);

    let next = work(&h, "next", "docs/two", "2");
    let after = lands(&h, next);
    assert!(h.message(&after).contains("beside the queue"));
    assert_eq!(said_by(&h, &after), said_by(&h, &landed));
    assert_eq!(h.sub(next).branch, BRANCH);
}
