//! A submit that names the commit that it is for: sluice takes that commit or
//! takes nothing. What is compared is the commit that the submission records,
//! at each reading of its head.

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::ops::{Launched, OtherHead};
use sluice_core::records::State;
use sluice_core::{Accepted, GroupRequest, SubmitHead, SubmitRefusal, SubmitRequest};
use sluice_seams::{Named, Rev};

type Taken = Result<Vec<Accepted>, Vec<(String, SubmitRefusal)>>;

/// A submit of `heads` as one act, for the commits `expects`.
fn submit(h: &Harness, heads: &[SubmitHead], expects: &[&str]) -> Taken {
    let req = GroupRequest {
        branch: BRANCH.into(),
        heads: heads.to_vec(),
        after: Vec::new(),
        priority: 0,
        subjects: Vec::new(),
        trace: None,
        drive: None,
        launch: None,
        expects: expects.iter().map(|c| c.to_string()).collect(),
    };
    h.sluice().submit_group(&req).expect("submit runs")
}

/// [`submit`] of `unit/a`'s worktree alone.
fn submit_a(h: &Harness, expected: &str) -> Taken {
    submit(h, &[place(h, "unit/a")], &[expected])
}

fn place(h: &Harness, worktree: &str) -> SubmitHead {
    SubmitHead::Worktree(h.place(worktree))
}

/// The refusal of a submit for `expected` whose head is `head`.
fn other(expected: &Rev, head: &Rev) -> SubmitRefusal {
    unclear(expected.as_str(), Named::Commit(expected.clone()), head)
}

/// The refusal of a submit for `given`, which names `expected`.
fn unclear(given: &str, expected: Named, head: &Rev) -> SubmitRefusal {
    SubmitRefusal::OtherHead(OtherHead {
        given: given.into(),
        expected,
        head: head.clone(),
        by_name: None,
        submission: None,
    })
}

/// `unit/a` with a commit to submit.
fn with_work() -> (Harness, Rev) {
    let h = Harness::bolt();
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    (h, head)
}

/// A commit made, with the target moved, between two readings of one submit
/// is in the second reading alone. It is refused there, and the place's live
/// entry stays as it was.
#[test]
fn a_commit_made_between_two_readings_is_not_taken() {
    let (h, first) = with_work();
    let live = h.submit("unit/a");
    let seen = h.w().work(&first, &[("a/lib", Some("a3"))]);
    h.w().session("unit/a", "agent-a", &seen);
    let later = h.w().work(&seen, &[("a/lib", Some("a4"))]);
    let (events, made) = (h.w().events().len(), later.clone());
    h.w().before_read(move |world| {
        world.session("unit/a", "agent-a", &made);
        world.hand_commit(BRANCH, &[("other", Some("moved"))]);
    });
    let refused = submit_a(&h, seen.as_str()).expect_err("another head");
    assert_eq!(refused, [(h.place("unit/a"), other(&seen, &later))]);
    assert_eq!(h.w().events().len(), events, "it wrote nothing");
    assert_eq!(h.sub(live).state, State::Queued);
    assert_eq!(h.sub(live).head, first);
}

/// A commit made after the reading that the submission is made of is in no
/// submission.
#[test]
fn a_commit_made_after_the_reading_is_not_in_the_submission() {
    let (h, head) = with_work();
    let later = h.w().work(&head, &[("a/lib", Some("a3"))]);
    h.w()
        .before_read(move |world| world.session("unit/a", "agent-a", &later));
    let taken = submit_a(&h, head.as_str()).expect("accepted");
    assert_eq!(taken[0].head, head);
    assert_eq!(h.sub(taken[0].id).head, head);
}

/// The target alone moves while the submit is taken: the head is read again,
/// and is still the one that the submit names.
#[test]
fn a_target_that_moves_meanwhile_refuses_nothing() {
    let (h, head) = with_work();
    h.w().before_read(|world| {
        world.hand_commit(BRANCH, &[("other", Some("moved"))]);
    });
    let taken = submit_a(&h, head.as_str()).expect("accepted");
    assert_eq!(h.sub(taken[0].id).head, head);
}

/// A submit at the head of the live entry gives it back where it names that
/// commit, and is refused where it names another; the entry stays.
#[test]
fn a_live_entry_stays_where_another_commit_is_named() {
    let (h, head) = with_work();
    let live = h.submit("unit/a");
    let events = h.w().events().len();
    let refused = submit_a(&h, h.tip().as_str()).expect_err("another head");
    assert_eq!(refused[0].1, other(&h.tip(), &head));
    let again = submit_a(&h, head.as_str()).expect("accepted");
    assert_eq!((again[0].id, again[0].already_submitted), (live, true));
    assert_eq!(h.w().events().len(), events, "neither wrote a thing");
    assert_eq!(h.sub(live).state, State::Queued);
}

/// Several worktrees have one commit each, in their order. Each that is at
/// another refuses the act, and none is taken.
#[test]
fn several_worktrees_are_taken_all_or_none() {
    let (h, a) = with_work();
    let b = h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let heads = [place(&h, "unit/a"), place(&h, "unit/b")];
    let events = h.w().events().len();
    let refused = submit(&h, &heads, &[a.as_str(), a.as_str()]).expect_err("one is another");
    assert_eq!(refused, [(h.place("unit/b"), other(&a, &b))]);
    let refused = submit(&h, &heads, &[b.as_str(), a.as_str()]).expect_err("both are");
    assert_eq!(
        refused,
        [
            (h.place("unit/a"), other(&b, &a)),
            (h.place("unit/b"), other(&a, &b)),
        ]
    );
    assert_eq!(h.w().events().len(), events, "nothing was submitted");
    let taken = submit(&h, &heads, &[a.as_str(), b.as_str()]).expect("accepted");
    assert_eq!([&taken[0].head, &taken[1].head], [&a, &b]);
}

/// Commits that are not one for each head are the caller's error.
#[test]
fn a_count_of_commits_that_is_not_the_heads_is_an_error() {
    let (h, a) = with_work();
    let request = GroupRequest {
        branch: BRANCH.into(),
        heads: vec![place(&h, "unit/a")],
        after: Vec::new(),
        priority: 0,
        subjects: Vec::new(),
        trace: None,
        drive: None,
        launch: None,
        expects: vec![a.to_string(), a.to_string()],
    };
    let e = h.sluice().submit_group(&request).unwrap_err();
    assert!(e.to_string().contains("2 commits for 1 heads"), "{e:#}");
}

/// A shortened commit is the one that begins with it, in capitals too. One
/// that several begin with is refused, the head among them or not, and so is
/// one that none does.
#[test]
fn a_shortened_commit_is_resolved_or_refused() {
    let (h, base) = with_work();
    let mut seen = std::collections::BTreeMap::new();
    let mut n = 0;
    let (one, two) = loop {
        n += 1;
        let next = h.w().work(&base, &[("a/lib", Some(&format!("n{n}")))]);
        if let Some(twin) = seen.insert(next.as_str()[..4].to_string(), next.clone()) {
            break (twin, next);
        }
    };
    h.w().session("unit/a", "agent-a", &two);
    let short = &two.as_str()[..4];
    let refused = submit_a(&h, short).expect_err("two commits begin so");
    assert_eq!(refused[0].1, unclear(short, Named::NotUnique, &two));
    let none = "0".repeat(12);
    let refused = submit_a(&h, &none).expect_err("no commit begins so");
    assert_eq!(refused[0].1, unclear(&none, Named::Nothing, &two));
    let other_one = &one.as_str()[..12];
    let refused = submit_a(&h, other_one).expect_err("another head");
    let is = Named::Commit(one.clone());
    assert_eq!(refused[0].1, unclear(other_one, is, &two));
    let taken = submit_a(&h, &two.as_str()[..12].to_uppercase()).expect("accepted");
    assert_eq!(taken[0].head, two);
}

/// A tag whose name reads as a shortened commit says nothing of the commit.
#[test]
fn a_tag_is_no_shortened_commit() {
    let (h, head) = with_work();
    h.w().tag("decade", &head);
    let refused = submit_a(&h, "decade").expect_err("no commit begins so");
    assert_eq!(refused[0].1, unclear("decade", Named::Nothing, &head));
}

/// A head that only took its base in since is another commit.
#[test]
fn a_head_ahead_by_a_merge_of_its_base_is_another() {
    let (h, head) = with_work();
    let base = h.w().hand_commit(BRANCH, &[("other", Some("moved"))]);
    let merged = h.w().merge_ours(&head, &base, "take the base in");
    h.w().session("unit/a", "agent-a", &merged);
    let refused = submit_a(&h, head.as_str()).expect_err("another head");
    assert_eq!(refused[0].1, other(&head, &merged));
}

/// A worktree on a branch that sluice lands on submits that branch as its
/// remote holds it, so the remote's commit is the one that is compared.
#[test]
fn a_branch_sluice_lands_on_is_compared_as_its_remote_holds_it() {
    let table = "trust = [\"open\", \"sandbox\", \"container\"]\n";
    let here = policy(false, "fail", 4).replace(table, &format!("{table}remote = \"origin\"\n"));
    let other_branch = "\n[branches.\"bolt/y\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\n";
    let h = Harness::new(&(here + other_branch));
    h.w().on_remote(BRANCH);
    h.w().set_branch("bolt/y", &h.tip());
    h.w().on_remote("bolt/y");
    let remote = h.w().hand_commit("bolt/y", &[("a/lib", Some("a2"))]);
    let copy = h.w().work(&remote, &[("a/lib", Some("a3"))]);
    h.w().session("bolt/y", "agent-y", &copy);
    let heads = [place(&h, "bolt/y")];
    let refused = submit(&h, &heads, &[copy.as_str()]).expect_err("the remote's is another");
    assert_eq!(refused[0].1, other(&copy, &remote));
    let taken = submit(&h, &heads, &[remote.as_str()]).expect("accepted");
    assert_eq!(taken[0].head, remote);
}

/// A submit whose number made a submission before gives that one back where
/// it holds the commit named, whatever the place holds now. Where it holds
/// another, the refusal names the submission and what it holds.
#[test]
fn a_number_used_before_answers_for_the_commit_that_it_took() {
    let (h, head) = with_work();
    let launched = |expected: &Rev| {
        let request = SubmitRequest {
            head: place(&h, "unit/a"),
            branch: BRANCH.into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        let launch = Launched {
            launch: Some("launch-1".into()),
            place: "place-1".into(),
            lease: Some(1),
            launch_event: Some(1),
            submission: 1,
        };
        h.sluice()
            .submit_launched(&request, Some(launch), Some(expected.to_string()))
            .expect("submit runs")
    };
    let first = launched(&head).expect("accepted");
    let later = h.work("unit/a", "agent-a", &[("a/lib", Some("a3"))]);
    let again = launched(&head).expect("given back");
    assert_eq!((again.id, &again.head), (first.id, &head));
    let SubmitRefusal::OtherHead(refused) = launched(&later).expect_err("it holds another") else {
        panic!("another refusal");
    };
    assert_eq!(refused.expected, Named::Commit(later));
    assert_eq!((refused.head, refused.submission), (head, Some(first.id)));
}
