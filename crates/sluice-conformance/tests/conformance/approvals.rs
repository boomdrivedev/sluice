//! A submission to a manual branch waits, untested and holding no other,
//! until an approval that the gate counts names its head; the gate counts
//! the approvals at each round, and a round whose approvals cannot be read
//! starts, drops and lands nothing on the branch, over the fakes
//! (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`).

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{Beside, State};
use sluice_core::{Seams, Sluice, Step, SubmitHead, SubmitRequest};
use sluice_seams::NoApprovals;

/// The approver a manual branch names, and a member it does not.
const APPROVER: &str = "member-7f3a";
const OTHER: &str = "member-91c2";
/// A third member, for a branch that names three approvers.
const THIRD: &str = "member-c044";

/// The bolt's gate, manual, naming `approvers` as TOML writes the list.
fn manual_policy(approvers: &str) -> String {
    policy(false, "fail", 4) + &format!("policy = \"manual\"\napprovers = {approvers}\n")
}

/// A bolt whose policy is manual, naming `approvers`.
fn manual(approvers: &str) -> Harness {
    Harness::new(&manual_policy(approvers))
}

/// The bolt's manual gate, naming `approvers` and asking for `approvals`.
fn asking_policy(approvers: &str, approvals: usize) -> String {
    manual_policy(approvers) + &format!("approvals = {approvals}\n")
}

/// A bolt whose manual gate names `approvers` and asks for `approvals`.
fn asking(approvers: &str, approvals: usize) -> Harness {
    Harness::new(&asking_policy(approvers, approvals))
}

/// The three approvers a branch that asks for more than one names, as
/// TOML writes the list.
fn three() -> String {
    format!("[\"{APPROVER}\", \"{OTHER}\", \"{THIRD}\"]")
}

/// The full head of submission `id`.
fn head(h: &Harness, id: u64) -> String {
    h.sub(id).head.as_str().to_string()
}

/// Whether any combination run or still held names submission `id`.
fn in_a_combination(h: &Harness, id: u64) -> bool {
    h.tested().iter().any(|c| c.contains(&id))
        || h.doc()
            .candidates
            .iter()
            .any(|c| c.submissions.contains(&id))
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `promotion-policy@f4be8621a512`, `a-waiting-entry-holds-no-other-entry@860efbabce8b`:
/// a submission with no approval waits untested, and one submitted after
/// it whose head is approved is tested and lands past it, in no
/// combination with it.
#[test]
fn a_submission_to_a_manual_branch_waits_untested_and_holds_no_other() {
    let h = manual(&format!("[\"{APPROVER}\"]"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let b = h.submit("unit/b");
    h.approve(&head(&h, b), APPROVER);
    h.settle();

    assert_eq!(h.sub(b).state, State::Landed);
    assert_eq!(h.sub(a).state, State::Waiting);
    assert!(!in_a_combination(&h, a), "{:?}", h.tested());
    assert_eq!(h.file(&h.tip(), "b/lib").as_deref(), Some("b2"));
    assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a1"));
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `an-approval-lets-through-only-the-artifact-it-names@65f106971a42`:
/// a waiting submission starts nothing; once one of the gate's approvers
/// approves its head, the next round tests it, and it lands once its
/// required checks pass.
#[test]
fn once_its_head_is_approved_a_waiting_submission_is_tested_and_lands() {
    let h = manual(&format!("[\"{APPROVER}\"]"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(a).state, State::Waiting);
    assert!(h.started().is_empty() && h.tested().is_empty());

    h.approve(&head(&h, a), APPROVER);
    h.w().hold_runs(true);
    h.step();
    assert_eq!(h.sub(a).state, State::Testing);
    assert_eq!(h.tested(), [vec![a]]);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a2"));
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `a-branchs-gate-is-read-from-its-current-revision@69972742d595`: a
/// submission that sets the branch's policy to auto waits under the gate it
/// changes, and once it lands, the gate it set holds nothing.
#[test]
fn a_submission_that_sets_the_policy_to_auto_waits_under_the_gate_it_changes() {
    let h = manual("[]");
    let auto = policy(false, "fail", 4) + "policy = \"auto\"\n";
    h.work(
        "unit/p",
        "agent-p",
        &[(".config/sluice.toml", Some(auto.as_str()))],
    );
    let p = h.submit("unit/p");
    h.settle();
    assert_eq!(h.sub(p).state, State::Waiting);
    assert!(h.started().is_empty());

    h.approve(&head(&h, p), OTHER);
    h.settle();
    assert_eq!(h.sub(p).state, State::Landed);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
}

/// satisfies: `an-approval-lets-through-only-the-artifact-it-names@65f106971a42`:
/// a new head is a new artifact, and waits for an approval of its own,
/// whatever an approval of the work's earlier head says.
#[test]
fn an_approval_of_an_earlier_head_counts_for_nothing() {
    let h = manual(&format!("[\"{APPROVER}\"]"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let first = h.submit("unit/a");
    let earlier = head(&h, first);
    h.approve(&earlier, APPROVER);
    h.work_on("unit/a", &h.tip(), &[("a/lib", Some("a3"))]);
    let again = h.submit("unit/a");
    assert_ne!(head(&h, again), earlier);
    h.settle();

    assert_eq!(h.sub(again).state, State::Waiting);
    assert!(!in_a_combination(&h, again));
    assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a1"));
}

/// satisfies: `an-approval-lets-through-only-the-artifact-it-names@65f106971a42`,
/// `approver@1740f16fe7e9`: an approval counts only by one of the gate's
/// approvers; where the gate names none, any member's counts.
#[test]
fn an_approval_counts_only_by_an_approver_the_gate_names_or_any_where_it_names_none() {
    let named = manual(&format!("[\"{APPROVER}\"]"));
    named.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = named.submit("unit/a");
    named.approve(&head(&named, a), OTHER);
    named.settle();
    assert_eq!(named.sub(a).state, State::Waiting);
    assert!(named.started().is_empty());

    let anyone = manual("[]");
    anyone.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = anyone.submit("unit/a");
    anyone.approve(&head(&anyone, a), OTHER);
    anyone.settle();
    assert_eq!(anyone.sub(a).state, State::Landed);
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `a-branchs-gate-is-read-from-its-current-revision@69972742d595`: the
/// gate counts the approvals at each round; once the branch's revision no
/// longer names the approver, the submission's combination is dropped and
/// it waits for an approval by one the branch names.
#[test]
fn an_approver_the_branch_no_longer_names_lets_nothing_through() {
    let h = manual(&format!("[\"{APPROVER}\"]"));
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.approve(&head(&h, a), APPROVER);
    h.step();
    assert_eq!(h.sub(a).state, State::Testing);
    let started = h.started().len();

    let removed = manual_policy(&format!("[\"{OTHER}\"]"));
    h.elsewhere(&[(".config/sluice.toml", Some(removed.as_str()))]);
    h.step();
    assert_eq!(h.sub(a).state, State::Waiting);
    assert!(h.doc().candidates.is_empty(), "{:?}", h.doc().candidates);
    assert_eq!(h.started().len(), started, "nothing started for it");

    h.approve(&head(&h, a), OTHER);
    h.w().hold_runs(false);
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`:
/// a combination under test that holds a submission whose approval no
/// longer counts is obsolete: the round drops it before it reads any run,
/// so its passed run is never read, and the submission waits in the queue.
#[test]
fn a_combination_holding_a_submission_whose_approval_no_longer_counts_is_dropped_unread() {
    let h = manual(&format!("[\"{APPROVER}\", \"{OTHER}\"]"));
    h.w().hold_runs(true);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let b = h.submit("unit/b");
    h.approve(&head(&h, b), OTHER);
    h.step();
    assert_eq!(h.sub(b).state, State::Testing);
    h.w().complete_all();
    let results = h.results().len();

    let without = manual_policy(&format!("[\"{APPROVER}\"]"));
    h.elsewhere(&[(".config/sluice.toml", Some(without.as_str()))]);
    h.step();
    assert_eq!(h.results().len(), results, "no run of it was read");
    assert!(!h
        .doc()
        .candidates
        .iter()
        .any(|c| c.submissions.contains(&b)));
    assert_eq!(h.sub(b).state, State::Waiting);
    assert_eq!(h.sub(b).landed_as, None);
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`: a round
/// whose approvals cannot be read starts, drops, lands and writes nothing
/// on the manual branch, though its combination passed, and holds no
/// other branch; the next round that reads them lands it.
#[test]
fn approvals_that_cannot_be_read_hold_the_manual_branchs_round_alone() {
    let text = policy(false, "fail", 4)
        + "\n[branches.\"bolt/x\"]\nrequire = [\"#gate\"]\npolicy = \"manual\"\n";
    let h = Harness::new(&text);
    let other = "bolt/a";
    h.w().init(
        other,
        &[(".config/sluice.toml", text.as_str()), ("a/lib", "a1")],
    );
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.approve(&head(&h, a), APPROVER);
    h.step();
    assert_eq!(h.sub(a).state, State::Testing);
    h.w().complete_all();
    h.w().hold_runs(false);

    h.unread(Some("rollway_local could not be read: the store is locked"));
    let (version, tip) = (h.version(), h.tip());
    assert_eq!(h.step(), Step::Stepped);
    assert_eq!(h.version(), version, "nothing written on {BRANCH}");
    assert_eq!(h.tip(), tip);
    assert_eq!(h.sub(a).state, State::Testing);
    let status = h.sluice().status(BRANCH).expect("status reads");
    assert_eq!(
        status.approvals_unread.as_deref(),
        Some("rollway_local could not be read: the store is locked")
    );

    // bolt/a's round lands as before.
    let on_a = h.w().work(&h.w().tip(other), &[("a/other", Some("x"))]);
    h.w().session("unit/o", "agent-o", &on_a);
    let o = h
        .sluice()
        .submit(&SubmitRequest {
            head: SubmitHead::Worktree("unit/o".into()),
            branch: other.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .expect("submit runs")
        .expect("accepted")
        .id;
    for _ in 0..16 {
        h.sluice().step(other).expect("a step runs");
    }
    let landed = h.sluice().state(o).unwrap().expect("the submission");
    assert_eq!(landed.state, State::Landed);

    h.unread(None);
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`:
/// on a host whose binding reads no approvals, every submission to a manual
/// branch waits untested, and its status says that this host reads none.
#[test]
fn a_host_that_reads_no_approvals_holds_every_submission_to_a_manual_branch() {
    let h = manual("[]");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.approve(&head(&h, a), OTHER);
    let s = Sluice::new(
        Seams {
            approvals: &NoApprovals,
            quarantine: &sluice_seams::NoQuarantine,
            ..h.f.seams()
        },
        &h.f.clock,
    );
    // The first round takes the lead.
    s.step(BRANCH).expect("a step runs");
    let version = h.version();
    for _ in 0..4 {
        s.step(BRANCH).expect("a step runs");
    }
    assert!(h.started().is_empty());
    assert!(!in_a_combination(&h, a));
    assert_eq!(h.version(), version, "nothing written on {BRANCH}");
    let status = s.status(BRANCH).expect("status reads");
    assert_eq!(
        status.approvals_unread.as_deref(),
        Some("this host reads no approvals")
    );
    let waiting: Vec<u64> = status
        .awaiting_approval
        .iter()
        .map(|w| w.submission)
        .collect();
    assert_eq!(waiting, [a]);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`:
/// work no required check reads lands beside a manual branch only once an
/// approval names its head, with nothing run; until then its status says
/// it waits for an approval of its head.
#[test]
fn docs_land_beside_a_manual_branch_only_once_approved() {
    let h = manual(&format!("[\"{APPROVER}\"]"));
    h.work("unit/w", "agent-w", &[("c/lib", Some("c2"))]);
    let w = h.submit("unit/w");
    h.approve(&head(&h, w), APPROVER);
    h.settle();
    assert!(h.doc().verified);
    let (started, places, before) = (h.started().len(), h.made_places().len(), h.tip());

    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.settle();
    assert_eq!(h.sub(d).state, State::Waiting);
    assert_eq!(h.sub(d).beside, None);
    assert_eq!(h.tip(), before);
    assert_eq!(h.started().len(), started);
    let status = h.sluice().status(BRANCH).expect("status reads");
    let waits: Vec<(u64, String)> = status
        .awaiting_approval
        .iter()
        .map(|w| (w.submission, w.artifact.as_str().to_string()))
        .collect();
    assert_eq!(waits, [(d, head(&h, d))]);

    h.approve(&head(&h, d), APPROVER);
    h.step();
    let sd = h.sub(d);
    assert_eq!(sd.state, State::Landed);
    assert_eq!(sd.beside, Some(Beside::Landed));
    assert_eq!(h.started().len(), started, "nothing run");
    assert_eq!(h.made_places().len(), places);
}

/// satisfies:
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`:
/// on a branch kept on a remote, rounds whose only work waits for an
/// approval ask the remote nothing, nor once an approval the gate does not
/// count names its head. Once one it counts does, the round that forms the
/// head's combination asks the remote first, in one call, and forms it on
/// the revision another host landed since this host last asked.
#[test]
fn a_round_asks_once_an_approval_lets_a_waiting_submission_through() {
    let h = manual(&format!("[\"{APPROVER}\"]"));
    h.w().on_remote(BRANCH);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(a).state, State::Waiting);
    let s = h.sluice();
    // Rounds as the host process runs them, one each second: the calls the
    // remote took meanwhile.
    let rounds_each_second = |seconds: usize| {
        let calls = h.w().calls();
        for _ in 0..seconds {
            h.w().advance(chrono::Duration::seconds(1));
            s.round(BRANCH).expect("a round runs");
        }
        h.w().calls() - calls
    };
    assert_eq!(rounds_each_second(120), 0, "asked while #{a} waits");

    h.approve(&head(&h, a), OTHER);
    assert_eq!(
        rounds_each_second(120),
        0,
        "asked on an approval the gate does not count"
    );
    assert_eq!(h.sub(a).state, State::Waiting);

    let landed = h.elsewhere(&[("c/lib", Some("landed elsewhere"))]);
    h.approve(&head(&h, a), APPROVER);
    h.w().hold_runs(true);
    assert_eq!(rounds_each_second(1), 1, "one call, before the write");
    assert_eq!(h.sub(a).state, State::Testing);
    assert_eq!(h.doc().base.as_ref(), Some(&landed));
    let formed = h
        .doc()
        .candidates
        .into_iter()
        .find(|c| c.submissions.contains(&a))
        .expect("the approved head's combination");
    assert_eq!(formed.on, landed, "formed on the revision the ask brought");
}

/// satisfies:
/// `a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`,
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
/// `an-approval-lets-through-only-the-artifact-it-names@65f106971a42`,
/// `approver@1740f16fe7e9`: on a branch that asks for two of three
/// approvers, a submission whose head one approver approved twice still
/// waits, untested, having one approval of the two; once a second approver
/// approves its head, the next round tests it, and it lands once its
/// required checks pass. On a branch that names no approvers and asks for
/// three, it lands only once three members of the drive approve its head.
#[test]
fn a_submission_lands_once_the_approvals_its_gate_asks_for_name_its_head() {
    // Two of three approvers; one approver twice.
    let h = asking(&three(), 2);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.approve(&head(&h, a), APPROVER);
    h.approve(&head(&h, a), APPROVER);
    h.settle();
    assert_eq!(h.sub(a).state, State::Waiting);
    assert!(h.started().is_empty() && h.tested().is_empty());
    assert!(!in_a_combination(&h, a));

    // Its second approval comes.
    h.approve(&head(&h, a), OTHER);
    h.w().hold_runs(true);
    h.step();
    assert_eq!(h.sub(a).state, State::Testing);
    assert_eq!(h.tested(), [vec![a]]);
    h.w().complete_all();
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
    assert_eq!(h.file(&h.tip(), "a/lib").as_deref(), Some("a2"));

    // Any member of the drive.
    let anyone = asking("[]", 3);
    anyone.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = anyone.submit("unit/a");
    for member in [APPROVER, OTHER] {
        anyone.approve(&head(&anyone, a), member);
        anyone.settle();
        assert_eq!(anyone.sub(a).state, State::Waiting, "after {member}");
        assert!(anyone.started().is_empty());
    }
    anyone.approve(&head(&anyone, a), THIRD);
    anyone.settle();
    assert_eq!(anyone.sub(a).state, State::Landed);
}

/// satisfies:
/// `a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`,
/// `a-branchs-gate-is-read-from-its-current-revision@69972742d595`,
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`:
/// the gate counts against the number the branch's current revision asks
/// for; once a landing raises it, a combination under test that holds a
/// submission with fewer approvals is obsolete: the round drops it before
/// it reads any run, so its passed run is never read, and the submission
/// waits for one more approval of its head, then lands.
#[test]
fn the_number_raised_drops_a_combination_with_fewer_approvals() {
    let h = manual(&three());
    h.w().hold_runs(true);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let b = h.submit("unit/b");
    h.approve(&head(&h, b), APPROVER);
    h.step();
    assert_eq!(h.sub(b).state, State::Testing);
    h.w().complete_all();
    let (results, started) = (h.results().len(), h.started().len());

    let raised = asking_policy(&three(), 2);
    h.elsewhere(&[(".config/sluice.toml", Some(raised.as_str()))]);
    h.step();
    assert_eq!(h.results().len(), results, "no run of it was read");
    assert!(!h
        .doc()
        .candidates
        .iter()
        .any(|c| c.submissions.contains(&b)));
    assert_eq!(h.sub(b).state, State::Waiting);
    assert_eq!(h.sub(b).landed_as, None);
    assert_eq!(h.started().len(), started, "nothing started for it");

    h.approve(&head(&h, b), OTHER);
    h.w().hold_runs(false);
    h.settle();
    assert_eq!(h.sub(b).state, State::Landed);
}

/// satisfies:
/// `a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`,
/// `a-branchs-gate-is-read-from-its-current-revision@69972742d595`: a
/// submission that lowers the number its branch asks for waits under the
/// number it changes, so one approval of its head leaves it waiting for a
/// second; once it lands, the number it set holds the next submission.
#[test]
fn the_number_lowered_by_a_submission_holds_it_under_the_number_it_changes() {
    let h = asking(&three(), 2);
    let lowered = asking_policy(&three(), 1);
    h.work(
        "unit/p",
        "agent-p",
        &[(".config/sluice.toml", Some(lowered.as_str()))],
    );
    let p = h.submit("unit/p");
    h.approve(&head(&h, p), APPROVER);
    h.settle();
    assert_eq!(h.sub(p).state, State::Waiting);
    assert!(h.started().is_empty());

    h.approve(&head(&h, p), OTHER);
    h.settle();
    assert_eq!(h.sub(p).state, State::Landed);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let a = h.submit("unit/a");
    h.approve(&head(&h, a), THIRD);
    h.settle();
    assert_eq!(h.sub(a).state, State::Landed);
}

/// satisfies: `work-no-required-check-reads-lands-beside-the-chain`,
/// `a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`,
/// `a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`:
/// on a branch that asks for two approvals, work no required check reads
/// lands nothing and starts no run with one approval of its head; once a
/// second approver approves it, the round after lands it beside the queue,
/// with nothing run.
#[test]
fn work_beside_a_branch_that_asks_for_two_lands_once_two_approve() {
    let h = asking(&three(), 2);
    h.work("unit/w", "agent-w", &[("c/lib", Some("c2"))]);
    let w = h.submit("unit/w");
    h.approve(&head(&h, w), APPROVER);
    h.approve(&head(&h, w), OTHER);
    h.settle();
    assert!(h.doc().verified);
    let (started, places, before) = (h.started().len(), h.made_places().len(), h.tip());

    h.work("unit/d", "agent-d", &[("docs/guide.md", Some("guide"))]);
    let d = h.submit("unit/d");
    h.approve(&head(&h, d), APPROVER);
    h.settle();
    assert_eq!(h.sub(d).state, State::Waiting);
    assert_eq!(h.sub(d).beside, None);
    assert_eq!(h.tip(), before);
    assert_eq!(h.started().len(), started);

    h.approve(&head(&h, d), THIRD);
    h.step();
    let sd = h.sub(d);
    assert_eq!(sd.state, State::Landed);
    assert_eq!(sd.beside, Some(Beside::Landed));
    assert_eq!(h.started().len(), started, "nothing run");
    assert_eq!(h.made_places().len(), places);
}
