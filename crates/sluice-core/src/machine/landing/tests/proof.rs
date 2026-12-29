//! What proves a check at a landing: the gate, the signers and the keys of
//! the branch's current revision.

use sluice_seams::Outcome as Outcomes;

use super::super::super::checks::{open_runs, with_none};
use super::super::super::runs::Claimer;
use super::*;
use crate::records::{CheckOutcome, ResultKind, SystemRun, RESULT_SCHEMA};

/// `main` on a remote, its policy naming the signers `box` and `new`, and
/// `trust` as its table's line of whom it trusts.
fn signed(trust: &str) -> Rules {
    rules(&format!(
        "[tests]\nrunner = \"fake\"\n\n[branches.main]\nrequire = [\"a:test\"]\n\
         parallel = 4\nremote = \"origin\"\n{trust}\n\
         [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n\
         [signers.new]\nssh = \"new ssh-ed25519 BBBB\"\n"
    ))
}

/// One combination that passed on the pass of `a:test` that `box` signed,
/// and what proves it under the gate `rules` read at `at`.
fn passed_by_box(rules: Rules, at: &str) -> (Kept, Prove) {
    let (mut kept, chain) = passed(&["a"], 1);
    let run = open_runs(&rules, None).remove(0);
    let mut ended = with_none(&[], "t");
    let outcomes = &mut ended.outcomes;
    outcomes.insert("a:test".into(), CheckOutcome::Passed);
    let c = kept.line.candidate_mut(&chain[0]).unwrap();
    c.runs = vec![SystemRun {
        ended: Some(ended),
        ..run
    }];
    let result = ResultLine {
        schema: RESULT_SCHEMA.into(),
        at: "2026-12-25T12:00:00Z".into(),
        kind: ResultKind::Ran,
        task: "a:test".into(),
        hash: "k".into(),
        outcome: Outcomes::Pass,
        host: Some("one".into()),
        executor: None,
        branch: "main".into(),
        combination: c.revision.clone(),
        worktree: None,
        system: None,
        signer: Some("box".into()),
        took_ms: None,
        attempts: None,
        tests: None,
        figures: Default::default(),
        made: None,
        again: false,
    };
    let prove = Prove {
        gate: Gate {
            at: Rev::new(at),
            rules,
            home: None,
            before: None,
        },
        chain,
        results: vec![result],
        policy: format!("main's policy at {at}"),
        list: verdict::List::Off,
        unaffected: BTreeMap::new(),
        making: BTreeMap::new(),
        before: BTreeMap::new(),
        unchanged: BTreeMap::new(),
        repairs: Vec::new(),
    };
    (kept, prove)
}

/// Why `prove` counts no pass of `a:test`, which it reads failed.
fn why_unsigned(kept: &mut Kept, prove: Prove) -> String {
    let combination = prove.chain[0].clone();
    let changes = kept.make(Request::Prove(prove)).unwrap();
    let [Change::PassUnsigned { failed, .. }] = &changes[..] else {
        panic!("{changes:?}");
    };
    let c = kept.line.candidate(&combination).unwrap();
    assert_eq!(c.state, CandidateState::Failed);
    assert!(c.failed[0].unsigned_pass.is_some());
    failed[0].unsigned_pass.clone().expect("why")
}

/// landing-proof's "A key that left the policy": a gate read at an older
/// revision proves and lands nothing, and under the current one, which
/// trusts `box` no more, `box`'s pass is missing.
#[test]
fn a_landing_reads_the_gate_of_the_current_revision() {
    let old = signed("trust = [\"box\"]\n");
    let (mut kept, prove) = passed_by_box(old.clone(), "b0");
    assert_eq!(kept.make(Request::Prove(prove.clone())), Ok(Vec::new()));

    // The branch moves on to a policy that trusts another signer alone.
    kept.line.doc.base = Some(Rev::new("b1"));
    kept.line.candidate_mut(&prove.chain[0]).unwrap().on = Rev::new("b1");
    let refused = kept.make(Request::Prove(prove.clone()));
    assert_eq!(refused, Err(Refusal::ReadAgain));
    let refused = kept.make(Request::Land(Land {
        gate: prove.gate.clone(),
        chain: prove.chain.clone(),
        commits: vec![(1, Rev::new("l1"))],
    }));
    assert_eq!(refused, Err(Refusal::ReadAgain));

    let current = Prove {
        gate: Gate {
            at: Rev::new("b1"),
            rules: signed("trust = [\"new\"]\n"),
            home: None,
            before: None,
        },
        policy: "main's policy at b1".into(),
        ..prove
    };
    let why = why_unsigned(&mut kept, current);
    assert!(
        why.contains("signed by box, which main's policy at b1 does not trust: it trusts new"),
        "{why}"
    );
}

/// signer-trust's "No list": with signers, a remote and no `trust`, no
/// signer's result counts, and no host takes a run.
#[test]
fn signers_with_no_trust_list_trust_nothing() {
    let none = signed("");
    assert!(none.signed && none.trust.is_empty());
    let run = open_runs(&none, None).remove(0);
    for signer in ["box", "new"] {
        assert!(!none.trusts_signed(signer, true, None), "{signer}");
        let host = Claimer {
            name: "one".into(),
            signer: Some(signer.into()),
            systems: None,
            home: None,
            listed: true,
        };
        assert!(!host.counts(&run, &none), "{signer}");
    }
    let (mut kept, prove) = passed_by_box(none, "b0");
    let why = why_unsigned(&mut kept, prove);
    assert!(why.contains("signed by box, which main's policy"), "{why}");
}
