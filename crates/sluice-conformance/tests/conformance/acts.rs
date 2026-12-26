//! The acts outside a branch's queue: each begins with an event that stands
//! before it is made, and ends with one, whatever stops between the two
//! (`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`).

use sluice_conformance::{Crash, Harness, Rig, BRANCH};
use sluice_core::records::State;
use sluice_events::v8;
use sluice_seams::{ActKind, OpenAct};

/// A bolt whose one submission passed, with its landing not pushed yet.
fn ready() -> (Harness, u64) {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    (h, one)
}

/// Each act's beginning and end that the store holds, by the act's id, in
/// order: what it does and acts on, then how it ended.
fn acts(h: &Harness) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for event in h.w().decided() {
        for change in event.changes {
            match change {
                v8::Change::ActStarted { act, kind, target } => {
                    let kind = ActKind::from(&kind);
                    found.push((act.0, format!("{kind:?} {}", target.0)));
                }
                v8::Change::ActEnded { act, outcome, .. } => {
                    found.push((act.0, format!("{outcome:?}")));
                }
                _ => {}
            }
        }
    }
    found
}

fn open(h: &Harness) -> Vec<OpenAct> {
    h.doc().open_acts
}

/// satisfies:
/// `an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`: the
/// push's beginning stands before anything is sent, with what it moves from
/// and to.
#[test]
fn an_acts_begin_is_recorded_before_it_runs() {
    let (h, _) = ready();
    let from = h.tip();
    h.w().crash(Crash::BeforeMove);
    assert!(h.sluice().step(BRANCH).is_err());
    assert_eq!(h.tip(), from, "nothing was pushed");
    let landing = h.doc().landing.expect("a landing decided");
    let target = format!("refs/heads/{BRANCH} {from}..{}", landing.to);
    let begun = open(&h);
    assert_eq!(begun.len(), 1);
    assert_eq!(
        (begun[0].kind, &begun[0].target),
        (ActKind::PushRef, &target)
    );
}

/// satisfies: `a-branch-moves-only-from-the-revision-it-expects`,
/// `an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated`: stopped
/// before the push or after it, the landing is pushed once.
#[test]
fn a_landing_is_never_done_twice() {
    for crash in [Crash::BeforeMove, Crash::AfterMove] {
        let (h, one) = ready();
        h.w().crash(crash);
        assert!(h.sluice().step(BRANCH).is_err());
        h.settle();
        assert_eq!(h.sub(one).state, State::Landed, "{crash:?}");
        assert_eq!(h.w().moves().len(), 1, "{crash:?}");
        assert!(open(&h).is_empty(), "{crash:?}");
    }
}

/// An act with no recorded end keeps its id through a restart: its end is
/// that of the act that began.
#[test]
fn a_restart_keeps_the_id_of_an_act_with_no_end() {
    for crash in [Crash::BeforeMove, Crash::AfterMove] {
        let (h, _) = ready();
        h.w().crash(crash);
        assert!(h.sluice().step(BRANCH).is_err());
        let begun = open(&h).remove(0).id;
        h.settle();
        let acts = acts(&h);
        assert_eq!(acts.len(), 2, "{crash:?}: {acts:?}");
        assert_eq!(acts[1], (begun, "Done".to_string()), "{crash:?}");
    }
}

/// Each push of a landing that the forge refuses is an act of its own, with
/// its own beginning and end.
#[test]
fn a_push_made_again_has_a_new_id_with_its_own_begin_and_end() {
    let (h, one) = ready();
    h.w().forge_refuses(BRANCH, Some("a rule refuses it"));
    h.step();
    h.w().advance(chrono::Duration::minutes(2));
    h.w().forge_refuses(BRANCH, None);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let acts = acts(&h);
    let ends: Vec<&str> = acts.iter().map(|(_, said)| said.as_str()).collect();
    assert_eq!((ends[1], ends[3]), ("Failed", "Done"), "{acts:?}");
    assert_eq!(acts.len(), 4, "{acts:?}");
    assert_eq!(ends[0], ends[2], "the same push");
    assert_eq!((&acts[0].0, &acts[2].0), (&acts[1].0, &acts[3].0));
    assert_ne!(acts[0].0, acts[2].0, "each with an id of its own");
}
