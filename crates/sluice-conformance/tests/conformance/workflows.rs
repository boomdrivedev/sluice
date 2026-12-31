//! Work that changes the forge's workflows, on a computer whose access to the
//! repository may not: refused as it is submitted where the forge says so, and
//! sent back by the landing that the forge refuses where nothing says.

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{State, SETTINGS_CHECK};
use sluice_core::workflows::BARRED;
use sluice_core::{SubmitHead, SubmitRefusal, SubmitRequest};
use sluice_seams::Rev;

const CI: &str = ".github/workflows/ci.yml";

/// The submit of `unit` as it is answered.
fn asked(h: &Harness, unit: &str) -> Result<u64, SubmitRefusal> {
    let request = SubmitRequest {
        head: SubmitHead::Worktree(h.place(unit)),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    let answered = h.sluice().submit(&request).expect("the submit is answered");
    answered.map(|accepted| accepted.id)
}

/// `unit`'s head merged with `other`, holding the files of both.
fn takes_in(h: &Harness, unit: &str, on: &Rev, other: &Rev, files: &[(&str, Option<&str>)]) {
    let merged = h.w().merge_ours(on, other, "take the branch in");
    let head = h.w().work(&merged, files);
    h.w().session(unit, unit, &head);
}

/// Submission `id` failed for the workflow alone, in the words that a refused
/// submit says.
fn sent_back(h: &Harness, id: u64) {
    let sub = h.sub(id);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let [failed] = &sub.failed[..] else {
        panic!("one failure, not {:?}", sub.failed);
    };
    assert_eq!(failed.task, SETTINGS_CHECK);
    let [why] = &failed.settings[..] else {
        panic!("one reason, not {:?}", failed.settings);
    };
    assert_eq!((why.file.as_str(), why.why.as_str()), (CI, BARRED));
}

#[test]
fn a_submission_that_changes_a_workflow_is_refused_where_the_forge_bars_it() {
    let h = Harness::bolt();
    h.w().bars_workflows(Some(false));
    for change in [Some("on: push"), Some("on: pull_request")] {
        h.work("unit/a", "agent-a", &[(CI, change), ("a/lib", Some("a2"))]);
        let refused = asked(&h, "unit/a").expect_err("refused at once");
        assert_eq!(refused, SubmitRefusal::Workflows(vec![CI.into()]));
    }
    assert!(h.started().is_empty());

    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let other = h.submit("unit/b");
    h.settle();
    assert_eq!(h.sub(other).state, State::Landed);
}

/// A person merges a pull request at GitHub that changes a workflow: the
/// branch goes on from there, and work that takes it in lands.
#[test]
fn a_workflow_that_a_person_merged_at_the_forge_is_taken_in() {
    let h = Harness::bolt();
    h.w().bars_workflows(Some(false));
    let cut = h.tip();
    h.work("unit/before", "agent-b", &[("b/lib", Some("b2"))]);
    let before = h.submit("unit/before");
    let merged = h.w().hand_commit(BRANCH, &[(CI, Some("on: push"))]);

    let own = h.w().work(&cut, &[("a/lib", Some("a2"))]);
    let files = [(CI, Some("on: push")), ("a/lib", Some("a2"))];
    takes_in(&h, "unit/a", &own, &merged, &files);
    let after = asked(&h, "unit/a").expect("the workflow is no change of its own");
    h.settle();
    assert_eq!(h.sub(before).state, State::Landed);
    assert_eq!(h.sub(after).state, State::Landed);
    assert!(h.w().is_ancestor(&merged, &h.tip()));
    assert_eq!(h.file(&h.tip(), CI).as_deref(), Some("on: push"));
    assert!(h.w().refused_moves().is_empty());
}

/// A workflow that stands in the default branch alone is no change of the work
/// that takes the default branch in; one that the work changes further is.
#[test]
fn a_workflow_that_comes_from_the_default_branch_is_no_change_of_the_works() {
    let h = Harness::bolt();
    h.w().bars_workflows(Some(false));
    let main = h.w().work(&h.tip(), &[(CI, Some("on: push"))]);
    h.w().set_branch("main", &main);
    h.w().set_head("main");
    let own = h.w().work(&h.tip(), &[("a/lib", Some("a2"))]);
    let files = [(CI, Some("on: push")), ("a/lib", Some("a2"))];
    takes_in(&h, "unit/a", &own, &main, &files);
    assert!(asked(&h, "unit/a").is_ok());

    takes_in(&h, "unit/b", &own, &main, &[(CI, Some("on: other"))]);
    let refused = asked(&h, "unit/b").expect_err("its own change");
    assert_eq!(refused, SubmitRefusal::Workflows(vec![CI.into()]));
}

/// Where nothing says that the right is lacking, the landing that the forge
/// refuses for it sends the work back in the same words, and what is ahead of
/// it and behind it lands.
#[test]
fn a_landing_refused_for_a_workflow_is_sent_back_and_holds_nobody() {
    for batch in [false, true] {
        let h = Harness::new(&policy(batch, "fail", 4));
        h.w().bars_workflows(None);
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.work("unit/b", "agent-b", &[(CI, Some("on: push"))]);
        h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
        let [a, b, c] = ["unit/a", "unit/b", "unit/c"].map(|unit| h.submit(unit));
        h.settle();
        sent_back(&h, b);
        assert_eq!(h.sub(a).state, State::Landed, "batch {batch}");
        assert_eq!(h.sub(c).state, State::Landed, "batch {batch}");
        assert!(h.doc().landing.is_none());
        assert_eq!(h.file(&h.tip(), CI), None);
        assert_eq!(h.w().delivered_to("agent-b").len(), 1);
    }
}

/// Work that no check reads would land beside the queue, in no combination: a
/// workflow takes the queue, so its refused landing is sent back too.
#[test]
fn a_workflow_that_no_check_reads_is_sent_back_too() {
    let h = Harness::bolt();
    h.work("unit/w", "agent-w", &[("c/lib", Some("c2"))]);
    h.submit("unit/w");
    h.settle();
    assert!(h.doc().verified);
    h.w().bars_workflows(None);
    h.work("unit/a", "agent-a", &[(CI, Some("on: push"))]);
    let a = h.submit("unit/a");
    h.settle();
    sent_back(&h, a);
    assert!(h.doc().landing.is_none());
}
