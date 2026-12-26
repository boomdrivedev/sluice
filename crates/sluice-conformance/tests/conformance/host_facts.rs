//! What is so on one computer alone is in its own store, and no event of the
//! branch says it: what was left open there when a process stopped, and a
//! store that takes nothing, over the fakes.

use sluice_conformance::{Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Event, State};
use sluice_events::host::v1::HostProblemFound;
use sluice_events::host::Event as HostEvent;

/// The name of the harness's own host.
const HOST: &str = "this-host";

const NOT_FOUND: &str = "remote: Repository not found.";
const UNAVAILABLE: &str = "The requested URL returned error: 503";

/// The log's lines of a read that was refused or made again: the words of the
/// first, and none for the second.
fn reads(h: &Harness) -> Vec<Option<String>> {
    let events = h.events().into_iter();
    let reads = events.filter_map(|e| match e {
        Event::ReadRefused { said, .. } => Some(Some(said)),
        Event::ReadAgain { .. } => Some(None),
        _ => None,
    });
    reads.collect()
}

fn queued() -> (Harness, u64) {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    (h, id)
}

/// Rule 44c: a problem that a process left open goes on in the next one. The
/// same words say nothing anew, others take its place, and the read that
/// succeeds ends it.
#[test]
fn a_problem_left_open_goes_on_after_a_restart() {
    let (h, id) = queued();
    let round = || h.sluice().step(BRANCH);
    h.w().refuse_reads(BRANCH, Some(NOT_FOUND));
    round().unwrap_err();
    h.w().restarts(HOST);
    round().unwrap_err();
    assert_eq!(reads(&h), [Some(NOT_FOUND.to_string())]);

    h.w().refuse_reads(BRANCH, Some(UNAVAILABLE));
    round().unwrap_err();
    let both = [NOT_FOUND, UNAVAILABLE].map(|said| Some(said.to_string()));
    assert_eq!(reads(&h), both, "one end for the one that goes on");

    h.w().restarts(HOST);
    h.w().refuse_reads(BRANCH, None);
    h.settle();
    assert_eq!(reads(&h), [&both[..], &[None]].concat());
    assert_eq!(h.sub(id).state, State::Landed);
}

/// Rule 44a: a store of this computer that takes nothing stops no work, says
/// so while it lasts, and has what waited in memory once it takes it again.
#[test]
fn a_store_that_takes_nothing_stops_no_work() {
    let (h, id) = queued();
    h.w().refuses_facts(Some("the disk is full"));
    h.w().refuse_reads(BRANCH, Some(NOT_FOUND));
    h.sluice().step(BRANCH).unwrap_err();
    let one = [Some(NOT_FOUND.to_string())];
    assert_eq!(reads(&h), one, "kept in memory");
    h.sluice().step(BRANCH).unwrap_err();
    assert_eq!(reads(&h), one, "the same cause is met again");
    let refused = || h.sluice().seams().state.facts_refused();
    assert_eq!(refused().as_deref(), Some("the disk is full"));
    h.w().refuse_reads(BRANCH, None);
    h.settle();
    assert_eq!(h.sub(id).state, State::Landed);
    assert!(h.w().host_events().is_empty());

    h.w().refuses_facts(None);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    let written = h.w().host_events();
    let written: Vec<&str> = written.iter().map(|(_, e)| e.name()).collect();
    let all = [
        "v1.HostProblemFound",
        "v1.HostProblemFixed",
        "v1.CheckoutReleased",
    ];
    assert_eq!(written, all);
    assert_eq!(reads(&h), [Some(NOT_FOUND.to_string()), None]);
}

/// Rule 44c: a problem that nothing tries any more is ended: one of a remote
/// that the branch has not.
#[test]
fn a_problem_that_nothing_tries_any_more_is_ended() {
    let (h, _) = queued();
    h.w().refuse_reads(BRANCH, Some(NOT_FOUND));
    h.sluice().step(BRANCH).unwrap_err();
    let open = || h.sluice().seams().state.with_problems().unwrap();
    assert_eq!(open(), [BRANCH]);
    h.w().restarts(HOST);
    // The policy of this branch names no remote.
    h.sluice().end_untried().unwrap();
    assert!(open().is_empty());
    assert_eq!(reads(&h), [Some(NOT_FOUND.to_string()), None]);
}

/// A branch whose policy is refused keeps no later branch's problems from
/// ending.
#[test]
fn a_refused_policy_keeps_no_other_branch_from_ending_its_problems() {
    let (h, _) = queued();
    let first = "bolt/a";
    let refused = h.w().work(&h.tip(), &[("a/lib", Some("a3"))]);
    h.w().refuse_reads(BRANCH, Some(NOT_FOUND));
    h.sluice().step(BRANCH).unwrap_err();
    h.w().reads_as(&refused, POLICY_PATH, "no = \"policy\"");
    h.w().set_branch(first, &refused);
    let Some((_, HostEvent::HostProblemFound(found))) = h.w().host_events().pop() else {
        panic!("no problem was found");
    };
    let event = HostEvent::HostProblemFound(HostProblemFound {
        branch: first.into(),
        ..found
    });
    let fakes = h.sluice();
    let state = fakes.seams().state;
    state
        .keep_facts(first, vec![event], Default::default())
        .unwrap();
    h.w().restarts(HOST);
    h.sluice().end_untried().unwrap();
    assert_eq!(state.with_problems().unwrap(), [first]);
}
