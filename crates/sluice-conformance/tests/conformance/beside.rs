//! Work no required check reads lands beside the chain at once, and the
//! combinations under test keep their runs and land with it
//! (`work-no-required-check-reads-lands-beside-the-chain`).

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::records::{Beside, BesideWhy, Event, State};
use sluice_seams::{Changes, Decided, Rev};

/// What a landing beside's `Sluice-Result` says before the result that
/// covers it.
const BESIDE: &str =
    "passed (0 run, 0 replayed) beside the queue: no required check reads its changes";

/// A branch whose revision is covered by a verdict: one submission landed
/// through the chain first.
fn verified() -> Harness {
    let h = Harness::bolt();
    h.work("unit/w", "agent-w", &[("c/lib", Some("c2"))]);
    h.submit("unit/w");
    h.settle();
    assert!(h.doc().verified);
    h
}

/// A landing commit's `Sluice-Result`, read from its message.
fn result_of(h: &Harness, rev: &Rev) -> String {
    let m = h.message(rev);
    let lines: Vec<&str> = m
        .lines()
        .filter_map(|l| l.strip_prefix("Sluice-Result: "))
        .collect();
    assert_eq!(lines.len(), 1, "{m}");
    lines[0].to_string()
}

/// The `Sluice-Result` of a landing beside covered by the result at `at`,
/// in full, with that landing's own words.
fn covered_by(h: &Harness, at: &Rev) -> String {
    format!(
        "{BESIDE}; covered by the result at {at}, {}",
        result_of(h, at)
    )
}

/// Two code submissions under test together, held until completed.
fn two_under_test(h: &Harness) -> (u64, u64) {
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let b = h.submit("unit/b");
    h.step();
    assert_eq!(h.sub(a).state, State::Testing);
    assert_eq!(h.sub(b).state, State::Testing);
    (a, b)
}

/// Work that git merges onto the branch, and can not merge onto a combination
/// under test, waits by itself: the combination lands, and the work after it.
#[test]
fn work_that_git_can_not_merge_onto_a_combination_holds_nobody_else() {
    let h = verified();
    let (a, b) = two_under_test(&h);
    let tested = h.doc().candidates;
    let deepest = tested.iter().max_by_key(|c| c.submissions.len()).unwrap();
    let head = h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    h.w()
        .form_fails_onto(&deepest.revision, &head, "it took too long");
    let d = h.submit("unit/d");
    for _ in 0..3 {
        h.step();
    }
    assert!(!h.sub(d).state.is_out(), "{:?}", h.sub(d).state);
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert_eq!(h.sub(b).state, State::Landed);
    h.w().advance(chrono::TimeDelta::minutes(11));
    h.settle();
    assert_eq!(h.sub(d).state, State::Landed);
}

/// Work landed beside two under test, and git fails to merge it onto them for
/// a while: they stand, and land with the runs that they have.
#[test]
fn a_combination_stands_while_git_fails_for_a_while() {
    let h = verified();
    let (a, b) = two_under_test(&h);
    let ids = |h: &Harness| -> Vec<String> {
        let formed = h.doc().candidates;
        formed.into_iter().map(|c| c.id).collect()
    };
    let tested = ids(&h);
    let head = h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_eq!(h.sub(d).state, State::Landed);

    h.w().form_fails(&head, Some("no space left on device"));
    h.step();
    h.w().hold_runs(false);
    h.w().complete_all();
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(ids(&h), tested);
    assert_eq!(h.sub(a).state, State::Passed);
    let started = h.started().len();
    h.w().form_fails(&head, None);
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert_eq!(h.sub(b).state, State::Landed);
    assert_eq!(h.started().len(), started, "nothing tested again");
}

/// One that git fails on for ten minutes is formed again.
#[test]
fn a_combination_that_git_fails_on_for_long_is_formed_again() {
    let h = verified();
    two_under_test(&h);
    let tested = h.doc().candidates[0].id.clone();
    let head = h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    h.submit("unit/d");
    h.step();
    h.w().form_fails(&head, Some("no space left on device"));
    h.step();
    assert_eq!(h.doc().candidates[0].id, tested);
    h.w().advance(chrono::TimeDelta::minutes(11));
    h.step();
    assert!(h.doc().candidates.iter().all(|c| c.id != tested));
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-candidate-is-the-branchs-revision-and-the-entries-ahead-in-order`,
/// `a-landing-beside-names-its-own-verdict-passed-with-nothing-run`,
/// `a-landing-moves-the-branch-only-from-the-revision-it-expects`: the docs
/// name the result that covers them, the combination's landing its own, and
/// docs after it are covered by the combination's. The docs name the
/// revision before them as the one whose gate judged them, and both of the
/// combination's commits, landed in one push, name the docs' landing.
#[test]
fn docs_land_beside_two_code_submissions_under_test_and_they_land_carrying_them() {
    let h = verified();
    let covering = h.doc().covered_by.expect("the landing names its result");
    assert_eq!(covering.at, h.tip());
    let (a, b) = two_under_test(&h);
    let started = h.started().len();
    let places = h.made_places().len();
    let before = h.tip();

    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();

    // Landed at the first round that read it, with nothing run and no
    // checkout taken, the combination still under test.
    let sd = h.sub(d);
    assert_eq!(sd.state, State::Landed);
    assert_eq!(sd.beside, Some(Beside::Landed));
    let docs = sd.landed_as.clone().unwrap();
    assert_eq!(h.tip(), docs);
    assert_eq!(h.parents(&docs)[0], before);
    assert_eq!(h.started().len(), started);
    assert_eq!(h.made_places().len(), places);
    assert_eq!(h.sub(a).state, State::Testing);
    assert_eq!(h.sub(b).state, State::Testing);
    assert_eq!(result_of(&h, &docs), covered_by(&h, &before));
    assert_eq!(h.judged_at(&docs), before);
    assert_eq!(h.sub(d).covered_by.as_ref(), Some(&covering));
    assert_eq!(
        h.w().delivered_to("agent-d")[0].decided,
        Decided::Landed {
            landed_as: docs.clone(),
            beside: true,
            covered_by: Some(covering.clone()),
        }
    );
    assert!(h.events().iter().any(|e| matches!(
        e,
        Event::Landed { ids, beside: true, .. } if *ids == [d]
    )));

    // The combination passes and lands from the docs' revision, carrying
    // them, nothing tested again.
    let moves = h.moves();
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert_eq!(h.sub(b).state, State::Landed);
    assert_eq!(h.started().len(), started, "nothing tested again");
    let la = h.sub(a).landed_as.unwrap();
    let lb = h.sub(b).landed_as.unwrap();
    assert_eq!(h.parents(&la)[0], docs);
    assert_eq!(h.tip(), lb);
    assert_eq!(h.file(&lb, "docs/guide.md").as_deref(), Some("guide"));
    assert_eq!(h.file(&lb, "a/lib").as_deref(), Some("a2"));
    assert_eq!(h.file(&lb, "b/lib").as_deref(), Some("b2"));
    assert_eq!(h.file(&la, "docs/guide.md").as_deref(), Some("guide"));
    // Named as the docs' revision extended by its entries.
    assert_eq!(h.sub(b).tested.unwrap().on, docs);
    // Each names its own combination and its own result, and the docs'
    // landing, which the one push moved the branch from.
    assert_eq!(h.moves(), moves + 1, "one push lands both");
    for l in [&la, &lb] {
        assert_eq!(h.judged_at(l), docs);
        assert!(
            h.message(l).contains("\nSluice-Tested: "),
            "{}",
            h.message(l)
        );
        let words = result_of(&h, l);
        assert!(words.starts_with("passed ("), "{words}");
        assert!(!words.contains("beside the queue"), "{words}");
    }
    assert_eq!(
        h.w().delivered_to("agent-a")[0].decided,
        Decided::Landed {
            landed_as: la,
            beside: false,
            covered_by: None,
        }
    );

    // Docs after it are covered by the combination's landing, in its words.
    h.work("unit/e", "agent-e", &[("docs/more.md", Some("more"))]);
    let e = h.submit("unit/e");
    h.step();
    let le = h.sub(e).landed_as.expect("landed beside");
    assert_eq!(h.sub(e).beside, Some(Beside::Landed));
    assert_eq!(result_of(&h, &le), covered_by(&h, &lb));
}

/// satisfies: `a-landing-beside-names-its-own-verdict-passed-with-nothing-run`,
/// `work-no-required-check-reads-lands-beside-the-chain`: the docs' landing
/// opens with its own result, passed with nothing run, names no combination,
/// and names the result that covers it by the revision it landed as, in full,
/// and that landing's own words.
#[test]
fn a_landing_beside_names_its_result_and_the_result_that_covers_it() {
    let h = verified();
    let l = h.tip();
    let words = result_of(&h, &l);
    assert!(words.starts_with("passed ("), "{words}");
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    let docs = h.sub(d).landed_as.expect("landed beside");
    let m = h.message(&docs);
    assert!(!m.contains("Sluice-Tested"), "{m}");
    assert!(m.contains(&format!("\nSluice-Submission: {d}\n")), "{m}");
    assert_eq!(
        result_of(&h, &docs),
        format!("{BESIDE}; covered by the result at {l}, {words}")
    );
    // The branch is covered by the same result, which the next names.
    assert_eq!(h.doc().covered_by.map(|c| c.at), Some(l));
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-landing-beside-names-its-own-verdict-passed-with-nothing-run`: a
/// covered branch whose state names no covering result, as an older sluice
/// wrote it, lands the docs through the queue once, and the docs after are
/// covered by that landing.
#[test]
fn state_that_names_no_covering_result_takes_the_queue_once() {
    let h = verified();
    forget_covering(&h);
    assert!(h.doc().verified);
    assert_eq!(h.doc().covered_by, None);
    h.work("unit/d", "agent-d", &[("docs/one.md", Some("one"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_ne!(h.sub(d).state, State::Landed);
    h.settle();
    assert_eq!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(d).beside, None);
    let ld = h.sub(d).landed_as.unwrap();
    assert!(
        h.message(&ld).contains("\nSluice-Tested: "),
        "{}",
        h.message(&ld)
    );
    assert_eq!(h.doc().covered_by.map(|c| c.at), Some(ld.clone()));

    h.work("unit/e", "agent-e", &[("docs/two.md", Some("two"))]);
    let e = h.submit("unit/e");
    h.step();
    assert_eq!(h.sub(e).beside, Some(Beside::Landed));
    let le = h.sub(e).landed_as.expect("landed beside");
    assert_eq!(result_of(&h, &le), covered_by(&h, &ld));
}

/// The branch's document as an older sluice left it, before a landing beside named
/// the result that covers it: covered, naming no result.
fn forget_covering(h: &Harness) {
    let s = h.sluice();
    let _lock = s
        .seams()
        .state
        .wait_lock(BRANCH)
        .expect("the branch's lock");
    let snap = s.seams().state.read(BRANCH).expect("records read");
    let mut doc: serde_json::Value =
        serde_json::from_slice(&snap.files["branch"]).expect("the document parses");
    doc.as_object_mut()
        .expect("an object")
        .remove("covered_by")
        .expect("a landing named its result");
    let mut changes = Changes::default();
    changes.put.insert(
        "branch".into(),
        serde_json::to_vec_pretty(&doc).expect("serializes"),
    );
    h.w().rewrite(BRANCH, snap.version, changes);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-landing-beside-names-its-own-verdict-passed-with-nothing-run`: both
/// name the one result that covers them, never the landing beside before,
/// which the second names only as the revision whose gate judged it.
#[test]
fn two_landings_beside_in_a_row_both_land_with_the_combination() {
    let h = verified();
    let l = h.tip();
    let (_, b) = two_under_test(&h);
    let started = h.started().len();
    h.work("unit/d", "agent-d", &[("docs/one.md", Some("one"))]);
    let d = h.submit("unit/d");
    h.step();
    h.work("unit/e", "agent-e", &[("docs/two.md", Some("two"))]);
    let e = h.submit("unit/e");
    h.step();
    assert_eq!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(e).state, State::Landed);
    let (ld, le) = (h.sub(d).landed_as.unwrap(), h.sub(e).landed_as.unwrap());
    assert_eq!(h.parents(&le)[0], ld);
    assert_eq!(result_of(&h, &ld), covered_by(&h, &l));
    assert_eq!(result_of(&h, &le), covered_by(&h, &l));
    let words = result_of(&h, &le);
    assert!(!words.contains(ld.as_str()), "{words}");
    assert_eq!(h.judged_at(&le), ld);
    h.w().complete_all();
    h.settle();
    let lb = h.sub(b).landed_as.unwrap();
    assert_eq!(h.tip(), lb);
    assert_eq!(h.file(&lb, "docs/one.md").as_deref(), Some("one"));
    assert_eq!(h.file(&lb, "docs/two.md").as_deref(), Some("two"));
    assert_eq!(h.started().len(), started);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-conflict-is-found-at-forming-and-removes-only-its-entry`,
/// `a-conflict-names-what-is-contested-and-every-entry-it-is-contested-with`
#[test]
fn docs_that_conflict_with_an_entry_ahead_wait_behind_it() {
    let h = verified();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.work(
        "unit/b",
        "agent-b",
        &[("b/lib", Some("b2")), ("docs/notes.md", Some("b's"))],
    );
    let b = h.submit("unit/b");
    h.step();
    h.work("unit/d", "agent-d", &[("docs/notes.md", Some("d's"))]);
    let d = h.submit("unit/d");
    h.step();
    let sd = h.sub(d);
    assert_ne!(sd.state, State::Landed);
    assert_eq!(
        sd.beside,
        Some(Beside::Behind {
            behind: b,
            why: BesideWhy::Conflict
        })
    );
    // Formed on that entry as any submission, where it conflicts.
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(d).state, State::Conflict);
    assert_eq!(h.sub(b).state, State::Landed);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`
#[test]
fn docs_a_combinations_checks_would_read_wait_behind_it_and_land_after() {
    let h = verified();
    h.w().hold_runs(true);
    // a's work makes its check read the docs.
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("a2")), ("a/reads", Some("docs/"))],
    );
    let a = h.submit("unit/a");
    h.step();
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_eq!(
        h.sub(d).beside,
        Some(Beside::Behind {
            behind: a,
            why: BesideWhy::Read
        })
    );
    assert_ne!(h.sub(d).state, State::Landed);
    h.w().complete_all();
    h.settle();
    h.w().complete_all();
    h.settle();
    let la = h.sub(a).landed_as.unwrap();
    let ld = h.sub(d).landed_as.unwrap();
    assert_eq!(h.parents(&ld)[0], la, "lands after a, through the chain");
    // Tested with what reads it.
    assert!(h.tested().iter().any(|t| t.contains(&d)));
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects`
#[test]
fn work_a_check_reads_at_the_branchs_revision_takes_the_chain_whole() {
    let h = verified();
    h.work(
        "unit/m",
        "agent-m",
        &[("docs/guide.md", Some("guide")), ("a/lib", Some("a2"))],
    );
    let m = h.submit("unit/m");
    h.step();
    assert_eq!(h.sub(m).beside, None);
    assert_ne!(h.sub(m).state, State::Landed);
    h.settle();
    assert_eq!(h.sub(m).state, State::Landed);
    assert!(h.tested().iter().any(|t| *t == [m]));
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-branchs-gate-is-read-from-its-current-revision`
#[test]
fn the_policy_never_lands_beside() {
    let h = verified();
    let text = h.file(&h.tip(), ".config/sluice.toml").unwrap();
    h.work(
        "unit/p",
        "agent-p",
        &[(".config/sluice.toml", Some(&format!("{text}# more\n")))],
    );
    let p = h.submit("unit/p");
    h.step();
    assert_ne!(h.sub(p).state, State::Landed);
    h.settle();
    assert_eq!(h.sub(p).state, State::Landed);
    assert_eq!(h.sub(p).beside, None);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `an-uncovered-revision-runs-every-required-check`
#[test]
fn nothing_lands_beside_on_a_revision_no_verdict_covers() {
    let h = Harness::bolt();
    assert!(!h.doc().verified);
    assert_eq!(h.doc().covered_by, None);
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_ne!(h.sub(d).state, State::Landed);
    assert_eq!(h.doc().covered_by, None);
    assert_eq!(h.sub(d).covered_by, None);
    assert!(h.w().read_pairs().is_empty(), "nothing asked");
    h.settle();
    assert_eq!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(d).beside, None);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-run-runs-the-checks-its-candidate-affects`
#[test]
fn a_runner_that_reads_every_check_lands_nothing_beside() {
    let h = verified();
    h.w().reads_every(true);
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_ne!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(d).beside, None);
    h.settle();
    assert_eq!(h.sub(d).state, State::Landed);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`
#[test]
fn a_reading_that_fails_takes_the_chain_and_the_round_goes_on() {
    let h = verified();
    h.w().reads_fail(Some("moon is not on the path"));
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_ne!(h.sub(d).state, State::Landed);
    h.settle();
    assert_eq!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(d).beside, None);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `several-heads-submitted-as-one-act-are-taken-all-or-none`: both land in
/// one push, and each names the revision before it as the one whose gate
/// judged it.
#[test]
fn a_groups_leading_docs_heads_land_beside_in_the_acts_order() {
    let h = verified();
    h.work("unit/d1", "agent-d", &[("docs/one.md", Some("one"))]);
    h.work("unit/d2", "agent-d", &[("docs/two.md", Some("two"))]);
    let ids = h.submit_group(&["unit/d1", "unit/d2"]);
    let (before, moves) = (h.tip(), h.moves());
    h.step();
    let (l1, l2) = (
        h.sub(ids[0]).landed_as.unwrap(),
        h.sub(ids[1]).landed_as.unwrap(),
    );
    assert_eq!(h.parents(&l2)[0], l1);
    assert_eq!(h.tip(), l2);
    assert_eq!(h.moves(), moves + 1, "landed in one push");
    assert_eq!(h.judged_at(&l1), before);
    assert_eq!(h.judged_at(&l2), before);
    assert!(h.tested().iter().all(|t| !t.contains(&ids[0])));
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `several-heads-submitted-as-one-act-are-taken-all-or-none`,
/// `entries-are-ordered-by-priority-then-by-submission`
#[test]
fn a_docs_head_after_a_code_head_takes_the_chain() {
    let h = verified();
    h.work("unit/c", "agent-c", &[("a/lib", Some("a2"))]);
    h.work("unit/d", "agent-c", &[("docs/guide.md", Some("guide"))]);
    let ids = h.submit_group(&["unit/c", "unit/d"]);
    h.step();
    assert_ne!(h.sub(ids[1]).state, State::Landed);
    h.settle();
    let (lc, ld) = (
        h.sub(ids[0]).landed_as.unwrap(),
        h.sub(ids[1]).landed_as.unwrap(),
    );
    assert_eq!(h.parents(&ld)[0], lc);
    assert_eq!(h.sub(ids[1]).beside, None);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-landing-moves-the-branch-only-from-the-revision-it-expects`,
/// `a-branch-moves-only-from-the-revision-it-expects`
#[test]
fn a_landing_beside_that_finds_the_branch_moved_is_refused_and_read_again() {
    let h = verified();
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.w().crash(Crash::BeforeMove);
    assert!(h.sluice().step(BRANCH).is_err());
    assert_eq!(h.sub(d).state, State::Landing);
    h.w().hand_commit(BRANCH, &[("c/lib", Some("c3"))]);
    h.step();
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Refused { ids, .. } if *ids == [d])));
    assert_ne!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(d).covered_by, None);
    assert_eq!(h.doc().covered_by, None);
    h.settle();
    assert_eq!(h.sub(d).state, State::Landed);
    assert_eq!(
        h.file(&h.tip(), "c/lib").as_deref(),
        Some("c3"),
        "never moved over"
    );
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-branchs-window-grows-on-a-pass-and-shrinks-on-a-failure`
#[test]
fn a_landing_beside_takes_no_window_and_no_run_on_a_one_wide_branch() {
    let h = Harness::new(&policy(false, "fail", 1));
    h.work("unit/w", "agent-w", &[("c/lib", Some("c2"))]);
    h.submit("unit/w");
    h.settle();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.step();
    assert_eq!(h.sub(a).state, State::Testing);
    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.step();
    assert_eq!(h.sub(d).state, State::Landed);
    assert_eq!(h.sub(a).state, State::Testing);
}
