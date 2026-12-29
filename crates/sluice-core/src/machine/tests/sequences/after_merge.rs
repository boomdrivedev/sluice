//! The branch's own list of checks after a merge, as its events give it
//! (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).

use std::collections::BTreeSet;

use super::super::super::asks::{Ask, AskList, OpenAsked, THE_LIST};
use super::super::super::facts::{Accept, Made};
use super::super::super::landing::{BesideFound, BesideRead, FoundLanded};
use super::super::super::takes::Take;
use super::super::Kept;
use super::*;
use crate::asked::AskedFor;
use crate::records::{AskedChecks, BranchDoc, ListAsk, KEPT_ASKED, KEPT_LIST_ASKS};

/// `a` leads the branch, which has had no landing.
fn led(hosts: &[&'static str]) -> World {
    let mut w = World::new(hosts);
    w.take_lead(A);
    w
}

/// What passed lands, by `a`.
fn lands(w: &mut World) -> Rev {
    w.land(A).unwrap();
    w.order(A);
    let landing = w.begun(A).unwrap();
    let came = w.push(A, &landing);
    w.pushed(A, &landing, came);
    w.tip.clone()
}

/// Submission `n` is made, passes and lands: the merged commit.
fn merge(w: &mut World, n: u64) -> Rev {
    w.submit(A, &format!("w{n}"), n);
    w.order(A);
    w.form(A);
    w.test(A, &[n], Outcomes::Pass);
    lands(w)
}

fn named(checks: &[&str]) -> Vec<AskedFor> {
    let of = |check: &&str| AskedFor {
        check: check.to_string(),
        tasks: vec![check.trim_start_matches('#').to_string()],
    };
    checks.iter().map(of).collect()
}

/// The list, `checks`, at `merged`.
fn list(w: &World, merged: &Rev, checks: &[&str]) -> Request {
    Request::AskList(AskList {
        gate: w.gate(A),
        merged: merged.clone(),
        checks: named(checks),
    })
}

/// Ann asks for `checks` at `at`.
fn person(w: &World, at: &Rev, checks: &[&str]) -> Request {
    Request::Ask(Ask {
        gate: w.gate(A),
        revision: at.clone(),
        checks: named(checks),
        by: "ann".into(),
        results: Vec::new(),
        again: false,
    })
}

/// What was asked for at `at`, `--again` apart.
fn entry(w: &World, at: &Rev) -> AskedChecks {
    w.line().doc.asked_at(at).expect("an ask there").clone()
}

/// The lead opens the runs that the ask at `at` wants.
fn open(w: &mut World, at: &Rev) {
    let open = OpenAsked {
        gate: w.gate(A),
        ask: entry(w, at).id,
        results: Vec::new(),
    };
    w.make(A, Request::OpenAsked(open));
}

fn claim(w: &World, host: usize, at: &Rev, run: usize) -> Request {
    Request::Claim(Claim {
        rules: rules("a:test"),
        run: RunRef {
            owner: entry(w, at).id,
            run,
        },
        by: By::Host(Claimer {
            name: w.hosts[host].name.into(),
            signer: None,
            systems: None,
            home: None,
            listed: false,
        }),
        every_check: false,
    })
}

/// Run `run` of the ask at `at`, which `host` holds, came to `outcome`; with
/// none it was lost.
fn ends(w: &mut World, host: usize, at: &Rev, run: usize, outcome: Option<Outcomes>) {
    let entry = entry(w, at);
    let how = match outcome {
        Some(outcome) => stops::reported(&entry.runs[run].checks, at, outcome),
        None => How::Stopped {
            system: None,
            kept: None,
        },
    };
    let end = End {
        run: RunRef {
            owner: entry.id,
            run,
        },
        hold: Hold::Held(w.hosts[host].name.into()),
        rules: rules("a:test"),
        left: true,
        how,
    };
    w.make(host, Request::End(Box::new(end)));
}

/// `a` opens, takes and ends the one run that the ask at `at` wants.
fn runs(w: &mut World, at: &Rev, outcome: Outcomes) {
    open(w, at);
    let last = entry(w, at).runs.len() - 1;
    let claim = claim(w, A, at, last);
    w.make(A, claim);
    ends(w, A, at, last, Some(outcome));
}

/// Each check of the ask at `at`: whether it is wanted, listed and asked for
/// by somebody else.
fn marks(w: &World, at: &Rev) -> Vec<(String, bool, bool, bool)> {
    let checks = entry(w, at).checks.into_iter();
    checks
        .map(|c| (c.check, c.wanted, c.listed, c.others))
        .collect()
}

/// The requests that wait to be ordered on `host`: their check, the branch
/// that they come from and who asks.
fn requested(w: &World, host: usize) -> Vec<(Option<String>, Option<String>, String)> {
    let of = |e: &Event| match e {
        Event::CheckRequested(e) => Some((
            e.check.clone(),
            e.source_branch.clone(),
            e.requested_by.clone(),
        )),
        _ => None,
    };
    w.hosts[host].waiting.iter().filter_map(of).collect()
}

/// The list's ask names the branch that it comes from, and anybody else's
/// names none. What the events give back is what the deciding host held, and
/// a request with no branch, as each was before the list, is somebody else's.
#[test]
fn an_ask_of_the_list_reads_back_as_it_was_decided() {
    let mut w = led(&["a", "b"]);
    let at = merge(&mut w, 1);
    let of_list = list(&w, &at, &["#e2e", "a:tools"]);
    w.ask(A, of_list).unwrap();
    let main = Some("main".to_string());
    let said = requested(&w, A);
    assert_eq!(
        said,
        [
            (Some("#e2e".into()), main.clone(), THE_LIST.to_string()),
            (Some("a:tools".into()), main, THE_LIST.to_string()),
        ]
    );
    let of_ann = person(&w, &at, &["a:lint"]);
    w.ask(A, of_ann).unwrap();
    assert_eq!(
        requested(&w, A)[2],
        (Some("a:lint".into()), None, "ann".into())
    );

    let held = w.seen(A).doc;
    w.order(A);
    let read = w.line().doc;
    assert_eq!(read.asked, held.asked);
    assert_eq!(read.after_merge_asks, held.after_merge_asks);
    assert_eq!(read.merged, Some(at.clone()));
    assert_eq!(read.asked.len(), 1, "one ask at one commit");
    assert_eq!(
        marks(&w, &at),
        [
            ("#e2e".to_string(), true, true, false),
            ("a:tools".to_string(), true, true, false),
            ("a:lint".to_string(), true, false, true),
        ]
    );
    let [ask] = &read.after_merge_asks[..] else {
        panic!("{:?}", read.after_merge_asks);
    };
    assert_eq!(ask.revision, at);
    assert_eq!(ask.checks, ["#e2e", "a:tools"]);

    // Asked for there once, it is not asked for again.
    let again = list(&w, &at, &["#e2e", "a:tools"]);
    w.ask(A, again).unwrap();
    assert!(requested(&w, A).is_empty());
}

/// One check that the list and a person both ask for at a commit has one run,
/// whoever asked first, and none more for the list once it passed or failed.
/// A person's request is written though the list wants or runs the check.
#[test]
fn the_list_and_a_person_ask_for_one_check() {
    for came in [Outcomes::Pass, Outcomes::Fail] {
        let mut w = led(&["a", "b"]);
        let at = merge(&mut w, 1);
        let first = person(&w, &at, &["a:e2e"]);
        w.make(A, first);
        runs(&mut w, &at, came);
        let then = list(&w, &at, &["a:e2e", "a:tools"]);
        w.make(A, then);
        assert_eq!(
            marks(&w, &at),
            [
                ("a:e2e".to_string(), false, true, true),
                ("a:tools".to_string(), true, true, false),
            ],
            "{came:?}"
        );
        open(&mut w, &at);
        assert_eq!(entry(&w, &at).runs[1].checks, ["a:tools"]);
    }

    // The list was first: while it waits for a run, and while one goes on.
    for runs in [false, true] {
        let mut w = led(&["a", "b"]);
        let at = merge(&mut w, 1);
        let of_list = list(&w, &at, &["a:e2e"]);
        w.make(A, of_list);
        if runs {
            open(&mut w, &at);
            let claim = claim(&w, A, &at, 0);
            w.make(A, claim);
        }
        let then = person(&w, &at, &["a:e2e"]);
        w.ask(B, then.clone()).unwrap();
        assert_eq!(requested(&w, B).len(), 1);
        w.order(B);
        assert_eq!(
            marks(&w, &at),
            [("a:e2e".to_string(), !runs, true, true)],
            "{runs}"
        );
        open(&mut w, &at);
        assert_eq!(entry(&w, &at).runs.len(), 1, "no second run");
        w.ask(B, then).unwrap();
        assert!(requested(&w, B).is_empty(), "it is asked for already");
    }
}

/// The commit that a landing of sluice's own made is a merge: one tested, one
/// beside the queue and a take. Nothing else that moves the branch is.
#[test]
fn only_a_landing_of_sluices_own_is_a_merge() {
    let merged = |w: &World| w.line().doc.merged;
    let mut w = led(&["a", "b"]);
    let made = Made {
        from: "trunk".into(),
        at: commit("b0"),
    };
    w.make(A, Request::Made(made));
    w.read_branch(A);
    w.push_by_hand("by hand");
    w.read_branch(A);
    assert_eq!(merged(&w), None);

    // Work that the branch holds already landed elsewhere.
    w.submit(A, "there", 1);
    w.order(A);
    let found = FoundLanded {
        at: w.tip.clone(),
        landed: vec![(1, w.tip.clone())],
    };
    w.make(A, Request::FoundLanded(found));
    assert_eq!(w.state(1), State::Landed);
    assert_eq!(merged(&w), None);

    let tested = merge(&mut w, 2);
    assert_eq!(merged(&w), Some(tested));

    w.submit(A, "beside", 3);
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
    assert_eq!(merged(&w), Some(commit("beside")));

    let take = Take {
        number: 4,
        base: "trunk".into(),
        head: commit("t1"),
        span: None,
        starts: false,
    };
    w.make(A, Request::Take(take));
    w.make(A, Request::Answer);
    w.form(A);
    w.test(A, &[4], Outcomes::Pass);
    let taken = lands(&mut w);
    assert_eq!(merged(&w), Some(taken.clone()));

    // The branch is moved, and a person accepts where it is.
    w.tip = commit("forced");
    w.been = vec![w.tip.clone()];
    w.read_branch(A);
    let accept = Accept {
        revision: commit("forced"),
        lacked: taken.clone(),
        by: "operator".into(),
    };
    w.make(B, Request::Accept(accept));
    w.make(A, Request::Answer);
    w.read_branch(A);
    assert_eq!(w.line().doc.landed, Some(commit("forced")));
    assert_eq!(merged(&w), Some(taken.clone()));

    // A branch that is gone takes its merge and its asks with it.
    let of_list = list(&w, &taken, &["a:e2e"]);
    w.make(A, of_list);
    assert!(w.line().doc.list_asked_at(&taken));
    w.make(A, Request::Removed(Some(commit("forced"))));
    let doc = w.line().doc;
    assert_eq!((doc.merged, doc.after_merge_asks.len()), (None, 0));
    assert!(doc.asked.is_empty());
}

/// The list's ask at a newer merge takes the place of what waits of it at an
/// older one. What a machine took goes on, and what somebody else asked for
/// stays; the order of a claim and the ask decides which of them it was.
#[test]
fn a_newer_ask_of_the_list_takes_the_place_of_what_waits() {
    for claim_first in [true, false] {
        let mut w = led(&["a", "b"]);
        let old = merge(&mut w, 1);
        let of_list = list(&w, &old, &["a:e2e", "a:gpu"]);
        w.make(A, of_list);
        open(&mut w, &old);
        assert_eq!(entry(&w, &old).runs.len(), 1);
        let new = merge(&mut w, 2);
        // The lead asks at the newer merge as another host takes the run.
        let of_list = list(&w, &new, &["a:e2e", "a:gpu"]);
        w.ask(A, of_list).unwrap();
        let claim = claim(&w, B, &old, 0);
        w.ask(B, claim).unwrap();
        let order = match claim_first {
            true => [B, A],
            false => [A, B],
        };
        order.into_iter().for_each(|host| w.order(host));

        let of_old = entry(&w, &old);
        let run = &of_old.runs[0];
        match claim_first {
            true => {
                assert_eq!(run.state, RunState::Claimed);
                assert_eq!(run.checks, ["a:e2e", "a:gpu"]);
                assert!(w.line().doc.list_goes());
                ends(&mut w, B, &old, 0, Some(Outcomes::Pass));
                let of_old = entry(&w, &old);
                assert!(of_old.has_answer("a:e2e") && of_old.ended());
            }
            false => {
                assert!(!w.last_counted(), "nothing is open to take");
                assert_eq!(run.state, RunState::Closed);
                assert!(run.claim.is_none() && run.ended.is_none());
                assert!(of_old.ended(), "nothing of it is tried again");
                assert!(!of_old.has_answer("a:e2e"));
            }
        }
        assert!(entry(&w, &new).checks.iter().all(|c| c.wanted));
        let asks = w.line().doc.after_merge_asks;
        let at: Vec<&Rev> = asks.iter().map(|a| &a.revision).collect();
        assert_eq!(at, [&old, &new]);
    }

    // While a run of the list is under way, the lead asks nowhere newer.
    let mut w = led(&["a", "b"]);
    let old = merge(&mut w, 1);
    let of_list = list(&w, &old, &["a:e2e"]);
    w.make(A, of_list);
    let first = w.log.last().cloned().unwrap();
    assert!(matches!(first.0, Event::CheckRequested(_)));
    open(&mut w, &old);
    let claim = claim(&w, B, &old, 0);
    w.make(B, claim);
    let new = merge(&mut w, 2);
    let of_list = list(&w, &new, &["a:e2e"]);
    w.ask(A, of_list.clone()).unwrap();
    assert!(requested(&w, A).is_empty());
    // Lost, it is to be tried again, and goes on so: before its retry is
    // open, and while that waits for a machine that may take it.
    ends(&mut w, B, &old, 0, None);
    assert!(w.line().doc.list_goes());
    w.make(A, Request::FollowAsked);
    let mut doc = w.line().doc;
    let retry = &doc.asked_at(&old).unwrap().runs[1];
    assert_eq!((retry.state, retry.follows), (RunState::Open, Some(0)));
    assert!(doc.list_goes());
    w.ask(A, of_list).unwrap();
    assert!(requested(&w, A).is_empty());
    // One that no machine may take holds nothing up.
    let asked = doc.asked.iter_mut().find(|a| a.revision == old).unwrap();
    asked.runs[1].no_executor = true;
    assert!(!doc.list_goes());
    // A request of the list for a commit that is the newest merge no more
    // counts for nothing.
    w.log.push(first);
    assert!(!w.last_counted());

    // Somebody else wants one of the two at the older commit: that one stays,
    // in the run and where no run holds it yet.
    for opened in [true, false] {
        let mut w = led(&["a", "b"]);
        let old = merge(&mut w, 1);
        let of_list = list(&w, &old, &["a:e2e", "a:gpu"]);
        w.make(A, of_list);
        if opened {
            open(&mut w, &old);
        }
        let of_ann = person(&w, &old, &["a:gpu"]);
        w.make(B, of_ann);
        let new = merge(&mut w, 2);
        let of_list = list(&w, &new, &["a:e2e", "a:gpu"]);
        w.make(A, of_list);
        open(&mut w, &old);
        let of_old = entry(&w, &old);
        assert_eq!(of_old.runs.len(), 1, "{opened}");
        assert_eq!(of_old.runs[0].checks, ["a:gpu"], "{opened}");
        assert_eq!(of_old.runs[0].state, RunState::Open);
        assert!(entry(&w, &new).checks.iter().all(|c| c.wanted));
    }
}

/// Thirty later asks let go of old ones, and never of the ask that the list's
/// last answer for a check is read from, nor of one since that can have
/// cleared it. The list's own asks are kept apart, the last 200 of them.
#[test]
fn pruning_keeps_what_the_list_last_found() {
    let mut w = led(&["a"]);
    let failed = merge(&mut w, 1);
    let of_list = list(&w, &failed, &["a:e2e"]);
    w.make(A, of_list);
    runs(&mut w, &failed, Outcomes::Fail);
    let by_ann = commit("ann's");
    let ask = person(&w, &by_ann, &["a:e2e"]);
    w.make(A, ask);
    runs(&mut w, &by_ann, Outcomes::Pass);
    // A later ask that fails the check takes the place of neither. It is kept
    // too, since a branch can read its key as passed.
    let since = commit("ann's next");
    let ask = person(&w, &since, &["a:e2e"]);
    w.make(A, ask);
    runs(&mut w, &since, Outcomes::Fail);
    for n in 0..30 {
        let at = commit(&format!("other {n}"));
        let ask = person(&w, &at, &["a:lint"]);
        w.make(A, ask);
        runs(&mut w, &at, Outcomes::Pass);
    }
    let doc = w.line().doc;
    assert_eq!(doc.asked.len(), KEPT_ASKED + 3);
    for kept in [&failed, &by_ann, &since] {
        assert!(entry(&w, kept).has_answer("a:e2e"));
    }
    assert!(doc.asked_at(&commit("other 9")).is_none());
    assert!(doc.asked_at(&commit("other 10")).is_some());

    // Once the list finds something newer, the old answer goes. What Ann asked
    // for since goes with the next: the records do not say whether she asked
    // before the newer commit landed.
    for n in [2, 3] {
        let passed = merge(&mut w, n);
        let of_list = list(&w, &passed, &["a:e2e"]);
        w.make(A, of_list);
        runs(&mut w, &passed, Outcomes::Pass);
        let doc = w.line().doc;
        assert!(doc.asked_at(&failed).is_none());
        for at in [&by_ann, &since] {
            assert_eq!(doc.asked_at(at).is_some(), n == 2, "{n}");
        }
    }

    let mut kept = Kept::new();
    for n in 0..KEPT_LIST_ASKS + 5 {
        merged_again(&mut kept, n, &["a:e2e"]);
    }
    let asks = &kept.line.doc.after_merge_asks;
    assert_eq!(asks.len(), KEPT_LIST_ASKS);
    assert_eq!(asks[0].revision, commit("merge 5"));
    assert!(kept.line.doc.asked.len() <= KEPT_ASKED + 1);
}

/// The list, `checks`, is asked for at merge `n` of a branch that the host
/// keeps, where nothing then runs.
fn merged_again(kept: &mut Kept, n: usize, checks: &[&str]) {
    let merged = commit(&format!("merge {n}"));
    kept.line.doc.merged = Some(merged.clone());
    let ask = AskList {
        gate: Gate {
            at: Rev::new("b0"),
            rules: rules("a:test"),
            home: None,
            before: None,
        },
        merged,
        checks: named(checks),
    };
    kept.make(Request::AskList(ask)).unwrap();
}

/// The asks of the list that its newest answer for `check` is read from.
fn answers(doc: &BranchDoc, check: &str) -> Vec<Rev> {
    let found = doc.list_answers(check).into_iter();
    found.map(|(_, a)| a.revision.clone()).collect()
}

/// A check that failed, and then waits for a machine at more merges than the
/// records keep asks of the list for, is still read from the ask it failed at,
/// until it has an answer at a newer one.
#[test]
fn a_failure_outlives_the_lists_last_asks() {
    let mut w = led(&["a"]);
    let failed = merge(&mut w, 1);
    let of_list = list(&w, &failed, &["a:gpu"]);
    w.make(A, of_list);
    runs(&mut w, &failed, Outcomes::Fail);
    let of_world = w.line().doc;
    let mut kept = Kept::new();
    kept.line.doc.asked = of_world.asked;
    kept.line.doc.after_merge_asks = of_world.after_merge_asks;
    let merges = KEPT_LIST_ASKS + 5;
    for n in 0..merges {
        merged_again(&mut kept, n, &["a:gpu"]);
        assert_eq!(
            answers(&kept.line.doc, "a:gpu"),
            std::slice::from_ref(&failed),
            "{n}"
        );
    }
    let doc = &kept.line.doc;
    assert_eq!(doc.after_merge_asks.len(), KEPT_LIST_ASKS + 1);
    assert_eq!(doc.after_merge_asks[0].revision, failed);
    // What was passed over is read from the last ones alone.
    assert_eq!(doc.last_list_asks()[0].revision, commit("merge 5"));
    assert!(doc.asked.len() <= KEPT_ASKED + 2);

    // It has its answer at the newest, and the old ask goes with the next.
    let newest = commit(&format!("merge {}", merges - 1));
    let of = kept.line.doc.asked.iter_mut();
    let of = of.rev().find(|a| a.revision == newest).unwrap();
    of.checks[0].wanted = false;
    assert_eq!(answers(&kept.line.doc, "a:gpu"), [newest]);
    merged_again(&mut kept, merges, &["a:gpu"]);
    let doc = &kept.line.doc;
    assert_eq!(doc.after_merge_asks.len(), KEPT_LIST_ASKS);
    assert!(!doc.list_asked_at(&failed));

    // One that fails on one system at each merge, and never runs on another,
    // keeps two asks beyond the last ones, however many there were.
    let mut doc = w.line().doc;
    let mut on_one = doc.asked[0].clone();
    let mut waits = on_one.runs[0].clone();
    on_one.runs[0].system = Some("linux-x64".into());
    waits.system = Some("macos-arm64".into());
    waits.state = RunState::Closed;
    (waits.claim, waits.ended) = (None, None);
    on_one.runs.push(waits);
    for n in 0..KEPT_LIST_ASKS + 5 {
        let revision = commit(&format!("merge {n}"));
        doc.after_merge_asks.push(ListAsk {
            revision: revision.clone(),
            checks: vec!["a:gpu".into()],
        });
        doc.asked.push(AskedChecks {
            id: format!("merge {n}"),
            revision,
            ..on_one.clone()
        });
    }
    doc.let_go_of_list_asks();
    let asks: Vec<&Rev> = doc.after_merge_asks.iter().map(|a| &a.revision).collect();
    assert_eq!(asks.len(), KEPT_LIST_ASKS + 2);
    assert_eq!(asks[..2], [&failed, &commit("merge 4")]);
}

/// Somebody asks once more for a check where the list's run of it failed. That
/// failure stays the list's newest answer until the new run ends, and pruning
/// keeps it meanwhile, with the pass that cleared it.
#[test]
fn a_second_ask_leaves_the_lists_answer_until_its_run_ends() {
    let mut w = led(&["a"]);
    let failed = merge(&mut w, 1);
    let of_list = list(&w, &failed, &["a:e2e"]);
    w.make(A, of_list);
    runs(&mut w, &failed, Outcomes::Fail);
    let newer = commit("newer");
    let ask = person(&w, &newer, &["a:e2e"]);
    w.make(A, ask);
    runs(&mut w, &newer, Outcomes::Pass);

    let stands = |w: &World| {
        let doc = crowded(w.line().doc);
        assert_eq!(answers(&doc, "a:e2e"), std::slice::from_ref(&failed));
        assert!(entry(w, &failed).failed_somewhere("a:e2e"));
        assert!(doc.asked_at(&newer).is_some(), "the pass that cleared it");
    };
    stands(&w);
    let ask = person(&w, &failed, &["a:e2e"]);
    w.make(A, ask);
    assert!(entry(&w, &failed).checks[0].wanted);
    stands(&w);
    open(&mut w, &failed);
    assert_eq!(entry(&w, &failed).runs[1].state, RunState::Open);
    stands(&w);
    let claim = claim(&w, A, &failed, 1);
    w.make(A, claim);
    stands(&w);
    ends(&mut w, A, &failed, 1, Some(Outcomes::Pass));
    let of = entry(&w, &failed);
    assert!(of.has_answer("a:e2e") && !of.failed_somewhere("a:e2e"));
}

/// `doc` after thirty more asks of another check ended and it was pruned.
fn crowded(mut doc: BranchDoc) -> BranchDoc {
    let mut of = doc.asked[0].clone();
    of.checks.truncate(1);
    of.checks[0].check = "a:lint".into();
    (of.checks[0].listed, of.checks[0].others) = (false, true);
    of.runs.clear();
    for n in 0..30 {
        doc.asked.push(AskedChecks {
            id: format!("other {n}"),
            revision: commit(&format!("other {n}")),
            ..of.clone()
        });
    }
    doc.prune_asked();
    assert!(doc.asked_at(&commit("other 9")).is_none());
    doc
}

/// The status reads the newest ask of the list with an answer on every system,
/// so pruning keeps that one. A newer one that waits on one system, or was given
/// up there, does not take its place, and one that the results answered with no
/// run does.
#[test]
fn pruning_keeps_the_answer_that_the_status_reads() {
    // The list failed at the first merge, and was asked for at the second.
    let mut w = led(&["a"]);
    let failed = merge(&mut w, 1);
    let of_list = list(&w, &failed, &["a:e2e"]);
    w.make(A, of_list);
    runs(&mut w, &failed, Outcomes::Fail);
    let newer = merge(&mut w, 2);
    let of_list = list(&w, &newer, &["a:e2e"]);
    w.make(A, of_list);
    let asked = w.line().doc;
    let at_newer = |doc: &mut BranchDoc, change: &dyn Fn(&mut AskedChecks)| {
        let of = doc.asked.iter_mut().find(|a| a.revision == newer);
        change(of.unwrap());
    };

    // Given up before any run of it was opened.
    let mut doc = asked.clone();
    at_newer(&mut doc, &|a| a.list_moves_on("later"));
    let doc = crowded(doc);
    assert!(doc.asked_at(&failed).is_some());
    assert!(doc.asked_at(&newer).is_none());

    // The results answered it, and no run was opened.
    let mut doc = asked;
    at_newer(&mut doc, &|a| a.checks[0].wanted = false);
    let doc = crowded(doc);
    assert!(doc.asked_at(&failed).is_none());
    assert!(doc.asked_at(&newer).is_some());

    // It passed on one system and waits on another, and is then given up.
    runs(&mut w, &newer, Outcomes::Pass);
    let mut doc = w.line().doc;
    at_newer(&mut doc, &|a| {
        let mut waits = a.runs[0].clone();
        a.runs[0].system = Some("linux-x64".into());
        waits.system = Some("macos-arm64".into());
        waits.state = RunState::Open;
        (waits.claim, waits.ended, waits.closed) = (None, None, None);
        a.runs.push(waits);
    });
    let waits = crowded(doc.clone());
    assert!(waits.asked_at(&failed).is_some());
    assert!(waits.asked_at(&newer).is_some(), "it has a run to come");
    at_newer(&mut doc, &|a| a.list_moves_on("later"));
    let doc = crowded(doc);
    assert!(doc.asked_at(&failed).is_some());
    assert!(doc.asked_at(&newer).is_none());
}

/// The document of a branch gains four fields and nothing else, each left out
/// where it is empty. One from before them reads and is written back as it
/// was, its checks asked for by somebody other than the list.
#[test]
fn a_branchs_document_from_before_the_list_still_reads() {
    let mut w = led(&["a"]);
    let tip = w.tip.clone();
    let of_ann = person(&w, &tip, &["a:e2e"]);
    w.make(A, of_ann);
    let mut value = serde_json::to_value(w.line().doc).unwrap();
    let check = &mut value["asked"][0]["checks"][0];
    assert_eq!(check["others"], true);
    // As a sluice from before the list wrote it.
    check.as_object_mut().unwrap().remove("others");
    let keys: BTreeSet<&str> = check.as_object().unwrap().keys().map(|k| &**k).collect();
    assert_eq!(
        keys,
        BTreeSet::from(["at", "by", "check", "tasks", "wanted"])
    );
    let old = serde_json::to_string(&value).unwrap();
    for new in ["merged", "after_merge_asks", "listed", "others"] {
        assert!(!old.contains(&format!("\"{new}\"")), "{new} in {old}");
    }
    let read: BranchDoc = serde_json::from_str(&old).unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), value);
    let text = serde_json::to_string(&read).unwrap();
    let back: BranchDoc = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
    assert_eq!(
        (read.merged.as_ref(), read.after_merge_asks.len()),
        (None, 0)
    );
    let mut asked = read.asked[0].checks[0].clone();
    assert!(!asked.of_list_alone());

    // The list then asks for it there too, and it stays somebody else's.
    asked.asked_again(crate::records::AskedCheck {
        listed: true,
        others: false,
        ..asked.clone()
    });
    assert!(asked.listed && asked.others);

    // A landing and an ask of the list write the new fields.
    let at = merge(&mut w, 1);
    let of_list = list(&w, &at, &["a:e2e"]);
    w.make(A, of_list);
    let value = serde_json::to_value(w.line().doc).unwrap();
    assert_eq!(value["merged"], at.as_str());
    let ask = serde_json::json!([{"revision": at.as_str(), "checks": ["a:e2e"]}]);
    assert_eq!(value["after_merge_asks"], ask);
    assert_eq!(value["asked"][1]["checks"][0]["listed"], true);
    assert!(value["asked"][1]["checks"][0].get("others").is_none());
}
