//! What a run's end takes from results that its gate does not trust.

use super::*;

/// landing-proof's "An unlisted key failed the check": a fail by a signer
/// that the gate does not trust leaves its check with no outcome, run again,
/// and blames nobody. The same fail by a trusted one sends the work back.
#[test]
fn an_untrusted_result_is_missing_and_never_a_fail() {
    let text = POLICY.replace(
        "parallel = 4\n",
        "parallel = 4\nremote = \"origin\"\ntrust = [\"box\"]\n\n\
         [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n\
         [signers.other]\nssh = \"other ssh-ed25519 BBBB\"\n",
    );
    let policy = Policy::parse(&text).unwrap();
    let signed = policy.rules_for("main").unwrap().unwrap().clone();
    let gate = || Gate {
        rules: signed.clone(),
        ..gate()
    };
    for (signer, trusted) in [("other", false), ("box", true)] {
        let (mut kept, chain) = testing(&["a"]);
        run(&mut kept, &chain[0], 0);
        let tasks = vec![
            result("a:test", Outcomes::Fail),
            result("b:test", Outcomes::Pass),
        ];
        let mut end = report(&kept, &chain[0], 0, tasks);
        end.rules = signed.clone();
        if let How::Reported(report) = &mut end.how {
            report.proven = Some(vec!["a:test".into(), "b:test".into()]);
            for line in &mut report.results {
                line.signer = Some(signer.into());
            }
        }
        kept.make(Request::End(Box::new(end))).unwrap();
        kept.make(Request::Judge(Judge {
            gate: gate(),
            combination: chain[0].clone(),
            may_plan_none: false,
            tree: None,
        }))
        .unwrap();
        kept.make(Request::Arrange(Arrange {
            gate: gate(),
            ..arrange()
        }))
        .unwrap();
        let sub = &kept.line.subs[&1];
        if trusted {
            assert_eq!(sub.state, State::Failed, "{signer}");
            continue;
        }
        assert_ne!(sub.state, State::Failed, "{signer}");
        assert_eq!(sub.sent_back, None);
        let c = kept.line.candidate(&chain[0]).unwrap();
        assert!(c.failed.is_empty(), "{:?}", c.failed);
        let ended = c.runs[0].ended.as_ref().unwrap();
        assert!(matches!(
            ended.outcomes["a:test"],
            CheckOutcome::None { .. }
        ));
        assert_eq!(c.runs[1].follows, Some(0), "it is run again");
    }
}
