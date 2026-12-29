//! The push of the files that a run's checks made: a run on a computer signs,
//! pushes and only then is recorded, while the branch goes on
//! (`a-run-takes-the-same-steps-on-every-machine@3b672e481dce`).

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{ResultKind, State};
use sluice_core::Peer;
use sluice_events::v8::RunFinishedCheckResultsItemOutcomeForGate as ForGate;
use sluice_events::Event;
use sluice_fakes::RunPush;

/// The push that the branch's policy names.
pub(crate) const PUSH: &str = "registry push {folder}";

/// `bolt/x` on its remote, whose policy ends in `more`; this host signs as
/// `box`, and each of the checks `a:test` and `b:test` makes a file.
pub(crate) fn of(more: &str) -> Harness {
    let h = on_remote(false, more);
    h.w().makes_files("a:test");
    h.w().makes_files("b:test");
    h
}

/// The same with no check that makes a file, and with `batch` as the policy
/// has it.
pub(crate) fn on_remote(batch: bool, more: &str) -> Harness {
    under(&on_remote_policy(batch, more))
}

/// The policy of [`on_remote`].
pub(crate) fn on_remote_policy(batch: bool, more: &str) -> String {
    policy(batch, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
        + more
}

/// `bolt/x` under `policy`, on this host, which signs as `box`.
pub(crate) fn under(policy: &str) -> Harness {
    let h = Harness::new(policy).as_peer(Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    });
    h.w().be_host("a");
    h.w().signs_as("box");
    h
}

/// The table of a policy that names [`PUSH`].
pub(crate) fn cache() -> String {
    format!("\n[cache]\npush = \"{PUSH}\"\n")
}

/// The branch, whose policy names [`PUSH`].
pub(crate) fn pushing() -> Harness {
    of(&cache())
}

/// Work on `a/lib`, submitted.
pub(crate) fn work_on_a(h: &Harness) -> u64 {
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a")
}

/// Steps until `done`, or fail with what the branch's log holds.
pub(crate) fn until(h: &Harness, what: &str, done: impl Fn() -> bool) {
    for _ in 0..32 {
        if done() {
            return;
        }
        h.step();
    }
    panic!("{what}: {:?}", h.events());
}

/// What each run's end says of its files, in order.
fn said(h: &Harness) -> Vec<Option<bool>> {
    let ended = |e| match e {
        Event::RunFinished(e) => Some(e.files_pushed),
        _ => None,
    };
    h.w().events().into_iter().filter_map(ended).collect()
}

/// Each run that was lost, with the words of the push that lost it.
fn lost(h: &Harness) -> Vec<String> {
    let lost = |e| match e {
        Event::RunLost(e) => Some(e.error_message.unwrap_or_default()),
        _ => None,
    };
    h.w().events().into_iter().filter_map(lost).collect()
}

/// How many signed results the branch's records hold.
fn signed(h: &Harness) -> usize {
    let events = h.w().events();
    let signed = events
        .iter()
        .filter(|e| matches!(e, Event::RunResultSigned(_)));
    signed.count()
}

/// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`: a
/// computer's run is recorded once its push has ended, and reads as running
/// until then, though its checks ended. The push is that of the branch's
/// revision, in a checkout of it, whatever the policy of the work under test
/// names, and it gets each file under its check's key with one signed result.
/// Another combination of the branch starts meanwhile, and the checkout goes.
#[test]
fn a_hosts_run_is_recorded_once_its_push_has_ended() {
    let h = pushing();
    let at = h.tip();
    h.w().push_waits(true);
    let another = h
        .file(&at, POLICY_PATH)
        .unwrap()
        .replace(PUSH, "steal {folder}");
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("a2")), (POLICY_PATH, Some(&another))],
    );
    let one = h.submit("unit/a");
    until(&h, "its push starts", || !h.w().run_pushes().is_empty());
    let runs = h.requests().len();
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    for _ in 0..3 {
        h.step();
    }
    assert!(h.requests().len() > runs, "another combination starts");
    assert_eq!(said(&h), [], "nothing is recorded while it pushes");
    assert_eq!(signed(&h), 0);
    assert_eq!(h.sub(one).state, State::Testing);
    let of_a = h.w().run_pushes()[0].clone();
    let RunPush {
        command,
        at: ran_at,
        files,
        signed: with,
        ..
    } = &of_a;
    assert_eq!((command.as_str(), ran_at), (PUSH, &at));
    assert!(!files.is_empty() && files.iter().all(|f| f.ends_with(".tar.gz")));
    assert_eq!(with.len(), 1);

    h.w().push_waits(false);
    until(&h, "it lands", || h.sub(one).state == State::Landed);
    assert_eq!(said(&h)[0], Some(true));
    let of_run = |p: &RunPush| p.run == of_a.run;
    assert_eq!(h.w().run_pushes().iter().filter(|p| of_run(p)).count(), 1);
    h.settle();
    let left = h.live_places();
    assert!(!left.iter().any(|p| p.ends_with(".push")), "{left:?}");
}

/// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`: a
/// host that stops after it signed, with nothing that says the push ended,
/// signs and pushes again, and one end of the run and one signed result are
/// recorded.
#[test]
fn a_signature_whose_push_did_not_end_is_thrown_away() {
    let h = pushing();
    h.w().push_waits(true);
    let one = work_on_a(&h);
    until(&h, "its push starts", || !h.w().run_pushes().is_empty());
    h.w().stops_in_its_pushes();
    h.step();
    let pushes = h.w().run_pushes();
    assert_eq!(pushes.len(), 2, "the steps are done again");
    assert_eq!(pushes[0].run, pushes[1].run);
    h.w().push_waits(false);
    until(&h, "it lands", || h.sub(one).state == State::Landed);
    assert_eq!((h.w().run_pushes().len(), signed(&h)), (2, 1));
    assert_eq!(said(&h), [Some(true)]);
}

/// satisfies: `a-run-takes-the-same-steps-on-every-machine@3b672e481dce`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a push
/// that fails leaves the run with no outcome and no signed result, in the
/// command's words, and the checks run again. The runner still holds the
/// answers of the run that was lost, and a run that finds them there alone
/// pushes nothing and counts none of them. Three failed pushes fail the
/// combination, whose submission is blamed with those words.
#[test]
fn a_failed_push_gives_a_run_no_outcome() {
    let h = pushing();
    h.w().push_fails(Some("quota exceeded"));
    let one = work_on_a(&h);
    until(&h, "it fails", || h.sub(one).state == State::Failed);
    let lost_with = lost(&h);
    assert_eq!(lost_with.len(), 3, "{lost_with:?}");
    assert!(
        lost_with.iter().all(|w| w.contains("quota exceeded")),
        "{lost_with:?}"
    );
    assert_eq!(h.w().run_pushes().len(), 3);
    nothing_counts(&h);
    let sub = h.sub(one);
    let why = |f: &sluice_core::records::FailedTask| {
        f.not_run
            .as_deref()
            .is_some_and(|w| w.contains("quota exceeded"))
    };
    assert!(sub.failed.iter().any(why), "{:?}", sub.failed);

    // One failure alone is followed by a run that pushes.
    let h = pushing();
    h.w().push_fails(Some("quota exceeded"));
    let one = work_on_a(&h);
    until(&h, "a push fails", || !lost(&h).is_empty());
    h.w().push_fails(None);
    until(&h, "it lands", || h.sub(one).state == State::Landed);
    assert_eq!(said(&h).last(), Some(&Some(true)));

    these_push_nothing();
}

/// No run that was lost has a signed result, and no other run has an answer
/// that counts: each is a replay of a run that no record holds.
fn nothing_counts(h: &Harness) {
    let events = h.w().events();
    let lost = |id: &str| {
        let of = |e: &Event| matches!(e, Event::RunLost(e) if e.run_id == id);
        events.iter().any(of)
    };
    for e in &events {
        match e {
            Event::RunResultSigned(e) => assert!(!lost(&e.run_id), "{e:?}"),
            Event::RunFinished(e) => {
                let keyed = e.check_results.iter().filter(|c| c.cache_key.is_some());
                let of: Vec<_> = keyed.map(|c| &c.outcome_for_gate).collect();
                assert!(!of.is_empty(), "{e:?}");
                assert!(of.iter().all(|o| matches!(o, ForGate::NoResult)), "{e:?}");
            }
            _ => {}
        }
    }
    let results = h.results();
    let replayed =
        |r: &sluice_core::records::ResultLine| r.kind == ResultKind::Replayed && r.made.is_none();
    assert!(results.iter().all(replayed), "{results:?}");
}

/// A run with no files, a run of a branch that names no push, and one whose
/// results count unsigned push nothing, and their records say so. Neither
/// does a session's own run.
fn these_push_nothing() {
    // No check of it makes a file.
    let h = on_remote(false, &cache());
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let one = h.submit("unit/c");
    until(&h, "it lands", || h.sub(one).state == State::Landed);
    assert_eq!((said(&h), h.w().run_pushes().len()), (vec![None], 0));

    // Its files and their digests are named all the same.
    let h = of("");
    let one = work_on_a(&h);
    until(&h, "it lands", || h.sub(one).state == State::Landed);
    assert_eq!((said(&h), h.w().run_pushes().len()), (vec![Some(false)], 0));
    let results = h.results();
    let made = results.iter().find_map(|r| r.made.as_ref()).unwrap();
    assert!(!made.files.is_empty() && !made.pushed, "{made:?}");

    // Results that count unsigned.
    let unsigned = policy(false, "fail", 4) + &cache();
    let h = Harness::new(&unsigned);
    h.w().makes_files("a:test");
    let one = work_on_a(&h);
    until(&h, "it lands", || h.sub(one).state == State::Landed);
    assert_eq!((said(&h), h.w().run_pushes().len()), (vec![None], 0));

    let h = pushing();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.session_run("unit/a");
    assert_eq!(h.w().run_pushes().len(), 0);
}
