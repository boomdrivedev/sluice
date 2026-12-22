//! The checks asked for at a landed revision
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{to_line, AskedChecks, ResultKind, ResultLine, State, RESULT_SCHEMA};
use sluice_core::{Answer, AskRefusal, Asked, Stands};
use sluice_seams::{Enforced, Outcome, Rev};

/// The rig with checks no branch requires: `a:tools`, and `a:e2e` and
/// `b:e2e` under one tag.
fn asking(policy: &str) -> Harness {
    let h = Harness::new(policy);
    h.w().tagged_task("a:tools", "a/", "tools");
    h.w().tagged_task("a:e2e", "a/", "e2e");
    h.w().tagged_task("b:e2e", "b/", "e2e");
    h
}

fn read(h: &Harness, revision: &str, checks: &[&str]) -> Result<Asked, AskRefusal> {
    let checks: Vec<String> = checks.iter().map(|c| c.to_string()).collect();
    h.sluice()
        .read_ask(BRANCH, revision, &checks)
        .expect("the ask reads")
}

fn ask(h: &Harness, at: &Rev, checks: &[&str]) -> Answer {
    let asked = read(h, at.as_str(), checks).expect("the ask is taken");
    h.sluice().ask_checks(&asked).expect("the ask is written")
}

fn asked(h: &Harness) -> Vec<AskedChecks> {
    h.doc().asked
}

/// The checks asked for that wait for a round, by their revision.
fn wanted(h: &Harness) -> Vec<(Rev, String)> {
    asked(h)
        .into_iter()
        .flat_map(|a| {
            let at = a.revision;
            a.checks
                .into_iter()
                .filter(|c| c.wanted)
                .map(move |c| (at.clone(), c.check))
        })
        .collect()
}

/// A result of `task` at `at`, as a run on a trusted executor records it.
fn result(at: &Rev, task: &str, hash: &str, outcome: Outcome, when: &str) -> ResultLine {
    ResultLine {
        schema: RESULT_SCHEMA.into(),
        at: when.into(),
        kind: ResultKind::Ran,
        task: task.into(),
        hash: hash.into(),
        outcome,
        host: Some("a-host".into()),
        executor: Some(Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        }),
        branch: BRANCH.into(),
        combination: at.clone(),
        worktree: None,
        system: None,
        signer: None,
        took_ms: Some(1_000),
        attempts: None,
        tests: None,
        figures: Default::default(),
    }
}

fn record(h: &Harness, line: &ResultLine) {
    h.sluice()
        .seams()
        .state
        .record_results(&to_line(line))
        .expect("the result records");
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// an ask is refused, with nothing written, where the branch does not hold
/// the revision or no run would run anything of a name; and one that is
/// taken wants only what no run holds and no result there answers.
#[test]
fn an_ask_opens_only_what_has_not_passed() {
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    let before = h.version();

    // The revision is one that the branch holds.
    let head = h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let refused = read(&h, head.as_str(), &["a:tools"]).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with(&format!("{BRANCH} does not hold {head}")),
        "{refused}"
    );
    assert_eq!(
        read(&h, BRANCH, &["a:tools"]),
        Err(AskRefusal::BranchNamed(BRANCH.into()))
    );
    assert!(matches!(
        read(&h, "v9", &["a:tools"]),
        Err(AskRefusal::NoCommit { .. })
    ));
    h.w().tag("v0.42.0", &tip);
    assert_eq!(read(&h, "v0.42.0", &["a:tools"]).unwrap().revision, tip);

    // A name that no task has refuses the whole ask, and so does one whose
    // every task the runner keeps out of its CI mode.
    let refused = read(&h, tip.as_str(), &["a:tools", "#soak"]).unwrap_err();
    assert!(refused.to_string().ends_with("has #soak"), "{refused}");
    h.w().keeps_out("a:tools");
    let refused = read(&h, tip.as_str(), &["#tools"]).unwrap_err();
    assert!(refused.to_string().ends_with("by the runner: a:tools"));
    h.w().lets_run("a:tools");
    assert_eq!(h.version(), before, "a refusal writes nothing");
    assert!(asked(&h).is_empty());

    // Asked twice at once, one ask stands.
    let answer = ask(&h, &tip, &["a:tools"]);
    assert_eq!(answer.checks[0].state, Stands::Waiting);
    let version = h.version();
    ask(&h, &tip, &["a:tools"]);
    assert_eq!(h.version(), version, "a second ask of it writes nothing");
    assert_eq!(wanted(&h), [(tip.clone(), "a:tools".to_string())]);

    // One of two passed: the other alone is wanted, with its tasks.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    let pass = result(&tip, "a:tools", "k1", Outcome::Pass, "2026-12-15T09:00:00Z");
    record(&h, &pass);
    let answer = ask(&h, &tip, &["a:tools", "#e2e"]);
    assert_eq!(answer.checks[0].state, Stands::Passed);
    let run = &answer.checks[0].runs[0];
    assert_eq!(run.ended_at.as_deref(), Some("2026-12-15T09:00:00Z"));
    assert_eq!(run.host.as_deref(), Some("a-host"));
    assert_eq!(answer.checks[1].state, Stands::Waiting);
    assert_eq!(answer.checks[1].tasks, ["a:e2e", "b:e2e"]);
    assert_eq!(wanted(&h), [(tip.clone(), "#e2e".to_string())]);

    // A worktree's pass counts for nothing here, nor does one of half its
    // tasks.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    let mut session = result(&tip, "a:tools", "k1", Outcome::Pass, "2026-12-15T09:00:00Z");
    session.worktree = Some("unit/1".into());
    record(&h, &session);
    let half = result(&tip, "a:e2e", "k2", Outcome::Pass, "2026-12-15T09:00:00Z");
    record(&h, &half);
    ask(&h, &tip, &["a:tools", "#e2e"]);
    assert_eq!(wanted(&h).len(), 2);

    // A check that failed there runs again when asked again. Once its key
    // has a pass too, it reads as the policy says and is wanted no more.
    for (flaky, reads) in [("fail", Stands::Failed), ("pass", Stands::Passed)] {
        let h = asking(&policy(false, flaky, 4));
        let tip = h.tip();
        let fail = result(&tip, "a:tools", "k1", Outcome::Fail, "2026-12-15T09:00:00Z");
        record(&h, &fail);
        ask(&h, &tip, &["a:tools"]);
        assert_eq!(wanted(&h), [(tip.clone(), "a:tools".to_string())]);

        let h = asking(&policy(false, flaky, 4));
        let tip = h.tip();
        let pass = result(&tip, "a:tools", "k1", Outcome::Pass, "2026-12-15T10:00:00Z");
        record(&h, &fail_at(&fail, &tip));
        record(&h, &pass);
        let answer = ask(&h, &tip, &["a:tools"]);
        assert_eq!(answer.checks[0].state, reads);
        assert!(answer.checks[0].runs[0].flaky);
        assert!(asked(&h).is_empty());
    }

    // A pass at the merge is another commit's.
    let h = asking(&policy(false, "fail", 4));
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let landed = h.tip();
    ask(&h, &landed, &["a:test"]);
    assert_eq!(wanted(&h), [(landed, "a:test".to_string())]);
}

fn fail_at(line: &ResultLine, at: &Rev) -> ResultLine {
    ResultLine {
        combination: at.clone(),
        ..line.clone()
    }
}
