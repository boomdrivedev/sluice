//! A key the tree does not bear out holds the branch: on a branch whose
//! records are on its remote, a check whose key names a file the
//! combination's tree does not hold blames no submission. The branch holds
//! with the check and the file named, its entries stay queued, and they
//! are formed again at the first revision of the branch that changes the
//! check's inputs (`a-key-the-tree-does-not-bear-out-holds-the-branch`).

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::deliveries::StoreKey;
use sluice_core::records::{CheckOutcome, Event, KeyHold, State};
use sluice_core::{Collect, ConfirmAs, Peer, Requester, Sluice};
use sluice_seams::Decided;

/// The file `a:test`'s key names, which the branch's tree does not hold.
const FILE: &str = "a/settings";

/// The bolt policy, its gate the `gate` tag, on `origin`, its runs
/// counted through the signer `box`.
fn signed() -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
}

/// The three projects on a signed branch, this host signing as `box`, and
/// `a:test`'s key naming [`FILE`].
fn rig() -> Harness {
    let h = Harness::new(&signed());
    h.w().signs_as("box");
    h.w().lacks("a:test", Some(FILE));
    h
}

/// This host, `this-host`, as the signer `box`.
fn signer(h: &Harness) -> Sluice<'_> {
    host(h, "this-host")
}

/// The host `name`, as the signer `box`.
fn host<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// Step as the signer until a step changes nothing.
fn settle(h: &Harness) {
    for _ in 0..64 {
        let v = h.w().version(BRANCH);
        let delivered = h.w().delivered().len();
        let places = h.w().made_places().len();
        signer(h).step(BRANCH).expect("a step runs");
        if v == h.w().version(BRANCH)
            && delivered == h.w().delivered().len()
            && places == h.w().made_places().len()
        {
            return;
        }
    }
    panic!("{BRANCH} never settled");
}

/// Each `key_held` line's check, file and entries, in order.
fn held_lines(h: &Harness) -> Vec<(String, String, Vec<u64>)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::KeyHeld {
                check, file, ids, ..
            } => Some((check, file, ids)),
            _ => None,
        })
        .collect()
}

/// Each `key_hold_ended` line's check and revision, in order.
fn ended_lines(h: &Harness) -> Vec<(String, Option<sluice_seams::Rev>)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::KeyHoldEnded { check, revision } => Some((check, revision)),
            _ => None,
        })
        .collect()
}

/// #1, changing `a/lib`, submitted and held on `a:test`'s key.
fn held(h: &Harness) -> u64 {
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    settle(h);
    one
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`: a key that
/// names a file the combination's tree does not hold blames no one, and holds
/// the branch.
#[test]
fn a_key_naming_a_file_the_tree_lacks_blames_no_one_and_holds_the_branch() {
    let h = rig();
    let one = held(&h);
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Waiting, "{sub:?}");
    assert!(sub.failed.is_empty(), "{sub:?}");
    assert!(
        h.results().iter().all(|r| r.task != "a:test"),
        "nothing is recorded under a:test's key"
    );
    let hold = h.doc().key_held.expect("the branch holds");
    assert_eq!(
        (hold.check.as_str(), hold.file.as_str(), hold.ids.as_slice()),
        ("a:test", FILE, [one].as_slice())
    );
    assert_eq!(hold.why, format!("a:test: {FILE} is not in the tree"));
    assert_eq!(
        held_lines(&h),
        [("a:test".to_string(), FILE.to_string(), vec![one])]
    );
    let status = h.sluice().status(BRANCH).unwrap();
    assert_eq!(status.key_held.map(|k| k.ids), Some(vec![one]));
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`: a held
/// entry is not run again while the branch holds.
#[test]
fn a_held_entry_is_not_run_again_while_the_branch_holds() {
    let h = rig();
    let one = held(&h);
    let runs = h.requests().len();
    for _ in 0..5 {
        signer(&h).step(BRANCH).unwrap();
    }
    assert_eq!(h.requests().len(), runs, "nothing is run again");
    assert_eq!(h.sub(one).state, State::Waiting);
    assert_eq!(held_lines(&h).len(), 1, "the hold is logged once");
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`: a move of
/// the branch that does not change the check's inputs keeps the hold, and
/// nothing is formed again.
#[test]
fn a_move_that_does_not_change_the_checks_inputs_keeps_the_hold() {
    let h = rig();
    let one = held(&h);
    let runs = h.requests().len();
    h.elsewhere(&[("c/lib", Some("c2"))]);
    settle(&h);
    assert_eq!(h.requests().len(), runs, "nothing is formed again");
    assert_eq!(h.sub(one).state, State::Waiting);
    assert!(h.doc().key_held.is_some());
    assert!(ended_lines(&h).is_empty());
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`: a revision
/// of the branch that changes the check's inputs ends the hold, and the held
/// entries are formed again and land.
#[test]
fn a_revision_that_changes_the_checks_inputs_takes_the_entries_again() {
    let h = rig();
    let one = held(&h);
    let fixed = h.elsewhere(&[(FILE, Some("1"))]);
    settle(&h);
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(ended_lines(&h), [("a:test".to_string(), Some(fixed))]);
    assert_eq!(h.doc().key_held, None);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`,
/// `work-submitted-while-a-branch-holds-on-a-key-is-tested-once`: an entry
/// that changes the check's inputs lands first and ends the hold.
#[test]
fn an_entry_that_changes_the_checks_inputs_lands_and_ends_the_hold() {
    let h = rig();
    let one = held(&h);
    h.work("unit/b", "agent-b", &[(FILE, Some("1"))]);
    let two = h.submit("unit/b");
    settle(&h);
    assert_eq!(h.sub(two).state, State::Landed);
    assert_eq!(h.sub(one).state, State::Landed);
    let landed: Vec<Vec<u64>> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Landed { ids, .. } => Some(ids),
            _ => None,
        })
        .collect();
    assert_eq!(
        landed,
        [vec![two], vec![one]],
        "the work that ends the hold lands first"
    );
    assert_eq!(ended_lines(&h).len(), 1);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`,
/// `work-submitted-while-a-branch-holds-on-a-key-is-tested-once`: an entry
/// refused alike joins the hold, and nobody is blamed.
#[test]
fn an_entry_refused_alike_joins_the_hold() {
    let h = rig();
    let one = held(&h);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    settle(&h);
    assert_eq!(h.sub(two).state, State::Waiting);
    assert!(h.sub(two).failed.is_empty());
    let hold: KeyHold = h.doc().key_held.expect("the branch holds");
    assert_eq!(hold.ids, [one, two]);
    assert_eq!(held_lines(&h).len(), 1);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`,
/// `an-entry-leaves-only-by-landing-withdrawal-or-a-bound-the-policy-states`:
/// a held entry stays its submitter's to withdraw, and the hold ends with its
/// last entry.
#[test]
fn a_held_entry_is_withdrawn_and_the_hold_ends_with_its_last() {
    let h = rig();
    let one = held(&h);
    signer(&h)
        .withdraw(one, &Requester::Operator)
        .unwrap()
        .unwrap();
    settle(&h);
    assert_eq!(h.sub(one).state, State::Withdrawn);
    assert_eq!(h.doc().key_held, None);
    assert_eq!(ended_lines(&h), [("a:test".to_string(), None)]);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`:
/// a key the tree does not bear out for any cause but a file it does not hold
/// is blamed as before, and holds nothing.
#[test]
fn a_forged_key_holds_nothing() {
    let h = rig();
    h.w().lacks("a:test", None);
    h.w().forges("a:test");
    let one = held(&h);
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(h.doc().key_held, None);
    assert!(held_lines(&h).is_empty());
}

/// [`rig`], with a task `a:format` tagged `gate` that fails where `a/lib`
/// holds `unformatted`.
fn formatted() -> Harness {
    let h = rig();
    h.w().task("a:format", "a/");
    h.fails_with("a:format", "a/lib", "unformatted");
    h
}

/// The tasks submission `id` is blamed for.
fn blamed_for(h: &Harness, id: u64) -> Vec<String> {
    h.sub(id).failed.into_iter().map(|f| f.task).collect()
}

/// The keys `agent`'s sessions were told under, in order.
fn told(h: &Harness, agent: &str) -> Vec<String> {
    h.delivered_to(agent).into_iter().map(|n| n.id).collect()
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// a check that failed on files the combination has is reported, whatever
/// check beside it has a key naming a file the tree does not hold, and the
/// branch does not hold.
#[test]
fn a_failure_beside_a_key_the_tree_lacks_is_told_and_holds_nothing() {
    let h = formatted();
    h.work("unit/a", "agent-a", &[("a/lib", Some("unformatted"))]);
    let one = h.submit("unit/a");
    settle(&h);
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(blamed_for(&h, one), ["a:format"]);
    assert_eq!(told(&h, "agent-a"), [format!("{one}:failed")]);
    assert!(h.results().iter().all(|r| r.task != "a:test"));
    assert!(held_lines(&h).is_empty());
    assert_eq!(h.doc().key_held, None);
    let log = String::from_utf8(h.files()["log"].clone()).unwrap();
    assert!(!log.contains("the branch holds"), "{log}");
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`,
/// `a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`:
/// the work behind the one blamed is tested again without it, and the branch
/// then holds with that work alone.
#[test]
fn the_work_behind_a_failure_holds_alone() {
    let h = formatted();
    h.work("unit/a", "agent-a", &[("a/lib", Some("unformatted"))]);
    let one = h.submit("unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    settle(&h);
    assert_eq!(h.tested(), [vec![one], vec![one, two], vec![two]]);
    assert_eq!(blamed_for(&h, one), ["a:format"]);
    assert_eq!(h.sub(two).state, State::Waiting);
    assert!(blamed_for(&h, two).is_empty());
    assert_eq!(
        held_lines(&h),
        [("a:test".to_string(), FILE.to_string(), vec![two])]
    );
    assert_eq!(h.doc().key_held.map(|k| k.ids), Some(vec![two]));
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// a combination whose later work mends what an entry ahead broke does not
/// take that entry into a hold before it is blamed.
#[test]
fn a_failure_ahead_is_blamed_before_the_work_that_mends_it_holds() {
    let h = rig();
    h.w().task("x:format", "");
    h.w().fails_when("x:format", |t| {
        t.get("a/lib").is_some_and(|l| l == "unformatted")
            && t.get("b/lib").is_none_or(|l| l != "mends")
    });
    h.work("unit/a", "agent-a", &[("a/lib", Some("unformatted"))]);
    let one = h.submit("unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("mends"))]);
    let two = h.submit("unit/b");
    settle(&h);
    assert_eq!(blamed_for(&h, one), ["x:format"]);
    assert_eq!(told(&h, "agent-a"), [format!("{one}:failed")]);
    assert_eq!(h.sub(two).state, State::Waiting);
    assert_eq!(h.doc().key_held.map(|k| k.ids), Some(vec![two]));
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`,
/// `work-submitted-while-a-branch-holds-on-a-key-is-tested-once`: work that
/// fails its own check while the branch holds is blamed for it, and does not
/// join the hold.
#[test]
fn an_entry_that_fails_while_the_branch_holds_is_blamed() {
    let h = rig();
    h.fails_with("b:test", "b/lib", "broken");
    let one = held(&h);
    h.work("unit/b", "agent-b", &[("b/lib", Some("broken"))]);
    let two = h.submit("unit/b");
    settle(&h);
    assert_eq!(h.sub(two).state, State::Failed);
    assert_eq!(blamed_for(&h, two), ["b:test"]);
    assert_eq!(h.sub(one).state, State::Waiting);
    assert_eq!(h.doc().key_held.map(|k| k.ids), Some(vec![one]));
    assert_eq!(held_lines(&h).len(), 1);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`,
/// `a-run-past-its-time-limit-ends-and-reads-as-failed`: a run its time limit
/// ended is a failure, so its submission is blamed and the branch does not
/// hold.
#[test]
fn a_run_past_its_time_limit_holds_nothing() {
    let h = rig();
    h.w().hangs("b:test");
    let one = held(&h);
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed);
    assert_eq!(sub.result.as_deref(), Some("timed out"));
    assert_eq!(told(&h, "agent-a"), [format!("{one}:failed")]);
    assert_eq!(h.doc().key_held, None);
    assert!(held_lines(&h).is_empty());
}

/// #1, changing `a/lib` to `content`, tested by the host `other`, which
/// reports it, while the host `lead`, with no room of its own, leads.
fn reported_elsewhere(h: &Harness, content: &str) -> u64 {
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some(content))]);
    let one = h.submit("unit/a");
    lead(h).step(BRANCH).unwrap();
    host(h, "other").step(BRANCH).unwrap();
    h.w().complete_all();
    host(h, "other").step(BRANCH).unwrap();
    one
}

/// The host that leads the branch, with no room of its own.
fn lead(h: &Harness) -> Sluice<'_> {
    let s = host(h, "lead");
    h.w().no_room();
    s
}

/// The why of `task`'s end in each run of the branch's candidates.
fn whys_of(h: &Harness, task: &str) -> Vec<String> {
    let doc = h.doc();
    doc.candidates
        .iter()
        .flat_map(|c| &c.runs)
        .filter_map(|r| r.ended.as_ref()?.outcomes.get(task))
        .filter_map(|o| match o {
            CheckOutcome::None { why } => Some(why.clone()),
            _ => None,
        })
        .collect()
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// the report of a host that does not lead the branch opens no hold beside a
/// failure, and the lead blames its submission; one with no failure has the
/// lead open it, with what the check's end says.
#[test]
fn a_failure_another_host_reports_is_told_before_a_hold() {
    let h = formatted();
    let one = reported_elsewhere(&h, "unformatted");
    assert_eq!(h.doc().key_held, None, "its report holds nothing");
    assert_eq!(
        whys_of(&h, "a:test"),
        [format!("a:test: {FILE} is not in the tree")]
    );
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(blamed_for(&h, one), ["a:format"]);
    // The computer that it was submitted on tells its session.
    signer(&h).step(BRANCH).unwrap();
    assert_eq!(told(&h, "agent-a"), [format!("{one}:failed")]);
    assert!(held_lines(&h).is_empty());

    let h = formatted();
    let one = reported_elsewhere(&h, "a2");
    lead(&h).step(BRANCH).unwrap();
    let hold = h.doc().key_held.expect("the lead holds the branch");
    assert_eq!(hold.ids, [one]);
    assert_eq!(hold.why, format!("a:test: {FILE} is not in the tree"));
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// a forged key is no failure on files the combination has, so beside a key
/// naming a file the tree does not hold the branch holds, and nobody is
/// blamed while it does.
#[test]
fn a_forged_key_beside_one_the_tree_lacks_holds() {
    let h = rig();
    h.w().forges("b:test");
    let one = held(&h);
    assert_eq!(h.sub(one).state, State::Waiting);
    assert!(blamed_for(&h, one).is_empty());
    assert_eq!(h.doc().key_held.map(|k| k.ids), Some(vec![one]));
    // Formed again once the hold ends, it is blamed for the forged key.
    h.elsewhere(&[(FILE, Some("1"))]);
    settle(&h);
    assert_eq!(h.sub(one).state, State::Failed);
    assert_eq!(blamed_for(&h, one), ["b:test"]);
}

/// Each submission's three facts of a held one: waiting, blamed for
/// nothing.
fn waits_unblamed(h: &Harness, id: u64) {
    let sub = h.sub(id);
    assert_eq!(sub.state, State::Waiting, "{sub:?}");
    assert!(sub.failed.is_empty(), "{sub:?}");
}

/// The key of the standing hold's notice to submission `id`.
fn hold_key(h: &Harness, id: u64) -> String {
    h.doc().key_held.expect("the branch holds").notice_key(id)
}

/// The messages of every delivery `local`'s store holds for submission
/// `id`'s hold notices, by key.
fn hold_messages(h: &Harness, id: u64) -> Vec<(String, String)> {
    h.deliveries()
        .into_iter()
        .filter_map(|n| match n.event {
            weir_delivery::Event::Delivery(d) => {
                let key = StoreKey::read(d.key().as_str())?;
                (key.id == id && KeyHold::is_notice_key(&key.printed()))
                    .then(|| (key.printed(), d.message().to_string()))
            }
            _ => None,
        })
        .collect()
}

/// What `sluice inbox` in place `worktree` gives, by key, with what each
/// decided.
fn inbox(h: &Harness, worktree: &str) -> Vec<(String, Decided)> {
    let s = signer(h);
    let me = s.seams().driver.session(&h.place(worktree)).unwrap().from;
    let owed = s.owed(&me, Collect::All).unwrap();
    owed.outcomes
        .iter()
        .map(|o| (o.key.clone(), o.decided.clone()))
        .collect()
}

/// The hold's notice, as what it decided.
fn a_test_held() -> Decided {
    Decided::Held {
        check: "a:test".into(),
        file: FILE.into(),
    }
}

/// Five more rounds of the lead.
fn five_rounds(h: &Harness) {
    for _ in 0..5 {
        signer(h).step(BRANCH).unwrap();
    }
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// each session whose submission a hold keeps waiting is told of it once,
/// its notice naming its own submission, the check and the file, and nobody
/// is blamed.
#[test]
fn a_hold_is_told_once_to_each_waiting_session() {
    let h = rig();
    let works = [
        ("unit/a", "agent-a", "a/lib"),
        ("unit/b", "agent-b", "b/lib"),
        ("unit/c", "agent-c", "c/lib"),
    ];
    let ids = works.map(|(worktree, agent, file)| {
        h.work(worktree, agent, &[(file, Some("2"))]);
        h.submit(worktree)
    });
    settle(&h);
    five_rounds(&h);
    for (id, (_, agent, _)) in ids.into_iter().zip(works) {
        waits_unblamed(&h, id);
        let key = hold_key(&h, id);
        assert_eq!(told(&h, agent), [key.as_str()]);
        assert_eq!(h.delivered_to(agent)[0].decided, a_test_held());
        let messages = hold_messages(&h, id);
        let [(under, message)] = &messages[..] else {
            panic!("one delivery: {messages:?}");
        };
        assert_eq!(*under, key);
        assert!(
            message.starts_with(&format!(
                "[sluice] #{id} waits on {BRANCH}, and nobody is blamed"
            )) && message.contains("a:test")
                && message.contains(FILE),
            "{message}"
        );
    }
    let mut told = h.doc().key_held.expect("the branch holds").told;
    told.sort();
    assert_eq!(told, ids);
    assert!(h.undelivered().is_empty());
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// a submission that joins a hold is told of it, and those told before are
/// told nothing more.
#[test]
fn an_entry_that_joins_a_hold_is_told_alone() {
    let h = rig();
    let one = held(&h);
    assert_eq!(told(&h, "agent-a"), [hold_key(&h, one)]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    settle(&h);
    five_rounds(&h);
    waits_unblamed(&h, two);
    assert_eq!(told(&h, "agent-b"), [hold_key(&h, two)]);
    assert_eq!(told(&h, "agent-a"), [hold_key(&h, one)]);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// a submission queued after a held one waits on the hold too: it is told,
/// and not tested.
#[test]
fn an_entry_queued_after_a_held_one_is_told() {
    let h = rig();
    let one = held(&h);
    let runs = h.requests().len();
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.try_submit("unit/b", &[one], 0).expect("accepted").id;
    settle(&h);
    five_rounds(&h);
    assert_eq!(h.requests().len(), runs, "it is not tested");
    waits_unblamed(&h, two);
    assert_eq!(told(&h, "agent-b"), [hold_key(&h, two)]);
    assert_eq!(h.doc().key_held.map(|k| k.ids), Some(vec![one]));
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// a second hold of one submission, started later, is told once under its
/// own key.
#[test]
fn a_second_hold_is_told_again() {
    let h = rig();
    let one = held(&h);
    let first = hold_key(&h, one);
    // Another file of its inputs is lacking now, so the revision that ends
    // the first hold brings a second.
    h.w().lacks("a:test", Some("a/more"));
    h.w().advance(chrono::Duration::minutes(10));
    h.elsewhere(&[(FILE, Some("1"))]);
    settle(&h);
    five_rounds(&h);
    waits_unblamed(&h, one);
    assert_eq!(held_lines(&h).len(), 2);
    let second = hold_key(&h, one);
    assert_ne!(first, second);
    assert_eq!(told(&h, "agent-a"), [first, second]);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`,
/// `a-submission-by-name-is-the-branchs-own-work`: a submission by name that
/// a hold keeps has no session, so no delivery is recorded and nobody is
/// told.
#[test]
fn a_held_submission_by_name_is_told_to_no_one() {
    let h = rig();
    let at = h.w().work(&h.tip(), &[("a/lib", Some("a2"))]);
    h.branch_at("bolt/w", &at);
    let one = h.submit_by_name("bolt/w");
    settle(&h);
    five_rounds(&h);
    waits_unblamed(&h, one);
    assert_eq!(h.doc().key_held.map(|k| k.ids), Some(vec![one]));
    assert!(h.w().delivered().is_empty());
    assert!(h.w().undelivered().is_empty());
    assert!(h.deliveries().is_empty());
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`,
/// `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`: a hold's
/// notice whose push was refused is collected by the inbox while the hold
/// stands, until its reader confirms it.
#[test]
fn a_holds_notice_is_collected_while_it_stands() {
    let h = rig();
    h.w().not_delivering("agent-a");
    let one = held(&h);
    let key = hold_key(&h, one);
    assert_eq!(h.w().undelivered().len(), 1, "pushed once, and refused");
    assert_eq!(inbox(&h, "unit/a"), [(key.clone(), a_test_held())]);
    five_rounds(&h);
    assert_eq!(h.w().undelivered().len(), 1);
    assert_eq!(inbox(&h, "unit/a"), [(key.clone(), a_test_held())]);
    let s = signer(&h);
    let me = s.seams().driver.session("unit/a").unwrap().from;
    s.confirm(&[key], &ConfirmAs::Folder(me)).unwrap();
    assert!(inbox(&h, "unit/a").is_empty());
    waits_unblamed(&h, one);
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// once the hold has ended its notice is handed over no more, and the inbox
/// gives the submission's landing under its own key.
#[test]
fn an_ended_holds_notice_is_handed_over_no_more() {
    let h = rig();
    h.w().not_delivering("agent-a");
    let one = held(&h);
    assert_eq!(inbox(&h, "unit/a").len(), 1);
    h.elsewhere(&[(FILE, Some("1"))]);
    settle(&h);
    assert_eq!(h.sub(one).state, State::Landed);
    let given = inbox(&h, "unit/a");
    let [(key, Decided::Landed { .. })] = &given[..] else {
        panic!("its landing alone: {given:?}");
    };
    assert_eq!(*key, format!("{one}:landed"));
}

/// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
/// the host's log says a hold once, naming the repository, the branch, the
/// check and the file, whatever joins it and however many rounds run.
#[test]
fn a_hold_is_said_once_on_the_hosts_log() {
    let said = |h: &Harness| -> Vec<String> {
        h.said()
            .into_iter()
            .filter(|l| l.contains(" holds on "))
            .collect()
    };
    let h = rig();
    held(&h);
    assert_eq!(said(&h).len(), 1);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    settle(&h);
    five_rounds(&h);
    let lines = said(&h);
    let [line] = &lines[..] else {
        panic!("one line: {lines:?}");
    };
    for named in [
        "this-repository",
        BRANCH,
        "a:test",
        FILE,
        "nobody is blamed",
    ] {
        assert!(line.contains(named), "{named}: {line}");
    }

    // A round whose write is refused says nothing, and the next says it.
    let h = rig();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    signer(&h).step(BRANCH).unwrap();
    h.w().complete_all();
    h.w().interfere_next_write();
    signer(&h).step(BRANCH).unwrap();
    assert_eq!(h.doc().key_held, None, "its write was refused");
    assert!(said(&h).is_empty(), "{:?}", said(&h));
    settle(&h);
    assert_eq!(said(&h).len(), 1);
}
