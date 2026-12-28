//! The checks asked for at a landed revision
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).

use std::time::Duration;

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::records::{
    to_line, AskedChecks, CheckOutcome, Event, ResultKind, ResultLine, RunState, State, SystemRun,
    RESULT_SCHEMA,
};
use sluice_core::step::Wait;
use sluice_core::{
    Answer, AskRefusal, Asked, Cause, JobRead, JobStart, Peer, RunAnswer, SignedResult, Sluice,
    Stands, Started, Step, Unsigned,
};
use sluice_seams::{
    Enforced, FailedBy, Job, NotRun, Outcome, QuarantineRow, QuarantineState, Rev, RunReport,
    StartFailed, TaskTests,
};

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

/// [`asking`], its records on `origin`, trusting the signer `box` this host
/// signs as, its policy ending in `more`.
fn signed(more: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
        + more;
    let h = asking(&p);
    h.w().signs_as("box");
    h
}

/// [`signed`], its checks needing `macos-arm64`, which no host is, with a
/// pool `forge` that runs them.
fn pooled() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"macos-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { macos-arm64 = \"macos-15\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let h = asking(&p);
    h.w().signs_as("box");
    h
}

/// Instance `name` of the rig, on its own host, with a lease of five
/// minutes and a sign of life bound of two.
fn on<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    signing(h, name, "box")
}

/// Instance `name`, on a host of its own, that signs as `signer`.
fn signing<'a>(h: &'a Harness, name: &str, signer: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some(signer.into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// Instance `a`, leading with no room of its own, so other hosts and pools
/// take its runs.
fn lead(h: &Harness) -> Sluice<'_> {
    let s = on(h, "a");
    h.w().no_room();
    s
}

/// What an ask reads now, asking nothing.
fn answer(h: &Harness, at: &Rev, checks: &[&str]) -> Answer {
    let asked = read(h, at.as_str(), checks).expect("the ask is taken");
    h.sluice().answer(&asked).expect("the answer reads")
}

/// The one run of the one ask.
fn only(h: &Harness) -> SystemRun {
    let asked = asked(h);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].runs.len(), 1, "{asked:?}");
    asked[0].runs[0].clone()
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
        made: None,
        again: false,
    }
}

fn record(h: &Harness, line: &ResultLine) {
    h.w().record_results(&to_line(line));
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

/// The policy of [`placed`], its `[runs_on]` and all after it as `more`.
fn placed_policy(more: &str) -> String {
    policy(false, "fail", 1).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         linux-arm64 = { os = \"linux\", arch = \"aarch64\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n"
        + more
}

/// A runner of the pool `forge` for `linux-x64`, and `#e2e` kept to it.
const E2E_ON_FORGE: &str =
    "runners = { linux-x64 = \"ubuntu-24.04\" }\n\n[runs_on]\n\"#e2e\" = [\"forge\"]\n";

/// The bolt with `parallel = 1`, its records on `origin`, hosts of
/// `linux-x64` signing as `box`, and a pool `forge` under `more`.
fn placed(more: &str) -> Harness {
    let h = asking(&placed_policy(more));
    h.w().signs_as("box");
    h
}

/// The one run that holds `check`.
fn run_of(h: &Harness, check: &str) -> SystemRun {
    let runs: Vec<SystemRun> = asked(h)
        .into_iter()
        .flat_map(|a| a.runs)
        .filter(|r| r.checks.iter().any(|c| c == check))
        .collect();
    assert_eq!(runs.len(), 1, "{runs:?}");
    runs[0].clone()
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `a-policy-lists-where-a-check-may-run@840893b4924b`: an asked run is of
/// the asked revision's files, whole, under the policy the branch has now;
/// a tag kept to a pool goes there though no branch requires it, and so does
/// a task of it left with no result, which no host claims.
#[test]
fn an_asked_check_goes_where_runs_on_says() {
    let h = placed("runners = { linux-x64 = \"ubuntu-24.04\" }\n");
    h.w().hold_runs(true);
    let old = h.tip();
    // main moves on, and its policy keeps `#e2e` to the pool only since.
    h.elsewhere(&[("a/lib", Some("a9"))]);
    h.elsewhere(&[(
        ".config/sluice.toml",
        Some(placed_policy(E2E_ON_FORGE).as_str()),
    )]);
    ask(&h, &old, &["a:tools", "#e2e"]);
    on(&h, "a").step(BRANCH).unwrap();

    // This host takes the one, on the old files, and reads no change.
    let tools = run_of(&h, "a:tools");
    assert_eq!(tools.state, RunState::Running);
    assert_eq!(tools.system.as_deref(), Some("linux-x64"));
    let requests = h.w().requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].revision, old);
    assert_eq!(requests[0].required, ["a:tools"]);
    assert_eq!(requests[0].since, None, "every check it holds runs");
    assert!(requests[0].limit.is_some(), "under the branch's limit");

    // The pool takes the other, on the system the policy asks it on.
    let launches = h.w().launches();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].pool, "forge");
    assert_eq!(launches[0].combination, old);
    assert_eq!(launches[0].system.as_deref(), Some("linux-x64"));
    let e2e = run_of(&h, "#e2e");
    assert_eq!(e2e.holder(), Some(launches[0].claim.as_str()));

    // One of its tasks passes there and the other has no result. Hosts with
    // room step, and it goes to the pool again, alone.
    let pass = SignedResult {
        check: "a:e2e".into(),
        outcome: Outcome::Pass,
        replayed: false,
    };
    let left = NotRun {
        task: "b:e2e".into(),
        reason: "its machine stopped".into(),
        key: None,
        file: None,
    };
    assert!(on(&h, "a")
        .end_claimed(
            BRANCH,
            &launches[0].claim,
            &[pass],
            &[left],
            "its machine stopped",
            Unsigned::Lost,
        )
        .unwrap());
    for name in ["b", "a", "b"] {
        on(&h, name).step(BRANCH).unwrap();
    }
    let again = run_of(&h, "b:e2e");
    assert_eq!(again.checks, ["b:e2e"]);
    assert!(again.follows.is_some());
    assert!(
        again
            .holder()
            .is_some_and(|by| by.starts_with("pool/forge/")),
        "{again:?}"
    );
    assert_eq!(h.w().launches().len(), 2);
    assert_eq!(h.w().requests().len(), 1, "no host took it");
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`: no
/// submission, combination or landing waits for an asked check, and one that
/// fails, or cannot go on, changes nothing of the queue's.
#[test]
fn no_merge_waits_for_an_asked_check() {
    // A landing beside a run in the pool, with `parallel = 1`.
    let h = placed(E2E_ON_FORGE);
    let tip = h.tip();
    ask(&h, &tip, &["#e2e"]);
    on(&h, "a").step(BRANCH).unwrap();
    let claim = run_of(&h, "#e2e").claim.unwrap().by;
    h.w().move_job(
        &claim,
        Job::Running {
            since: "2026-12-15T09:03:00Z".into(),
        },
    );
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    for _ in 0..5 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(run_of(&h, "#e2e").state, RunState::Running);

    // Room for one: the combination's run starts, and the asked one after.
    let h = asking(&policy(false, "fail", 4));
    h.w().hold_runs(true);
    h.w().host_limit(1);
    let tip = h.tip();
    ask(&h, &tip, &["a:tools"]);
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    for _ in 0..3 {
        h.step();
    }
    assert_eq!(h.w().started().len(), 1);
    assert_eq!(h.sub(one).state, State::Testing);
    assert_eq!(only(&h).state, RunState::Open);
    h.w().complete_all();
    for _ in 0..4 {
        h.step();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().started().last(), Some(&tip));

    // A small asked run beside a large one that the host has no room for:
    // it would fit, and waits.
    let costs = "\n[costs]\n\"#gate\" = { cores = 8 }\n\"a:tools\" = { cores = 1 }\n";
    let h = asking(&(policy(false, "fail", 4) + costs));
    h.w().hold_runs(true);
    h.w().host_allocation(8, 64 << 30, 4);
    h.w().other_runs(1);
    ask(&h, &h.tip(), &["a:tools"]);
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    for _ in 0..3 {
        h.step();
    }
    assert!(h.w().started().is_empty(), "{:?}", h.w().started());
    assert_eq!(only(&h).state, RunState::Open);
    h.w().other_runs(0);
    h.step();
    assert_eq!(h.w().started().len(), 1);
    assert_eq!(h.sub(one).state, State::Testing);

    // A failure touches no submission, and the branch lands as before.
    let h = asking(&policy(false, "fail", 4));
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    let tip = h.tip();
    ask(&h, &tip, &["#e2e"]);
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    h.settle();
    let checks = answer(&h, &tip, &["#e2e"]).checks;
    assert_eq!(checks[0].state, Stands::Failed);
    let sub = h.sub(one);
    assert_eq!((sub.state, sub.failed.len()), (State::Landed, 0));
    let blamed = |e: &Event| matches!(e, Event::Blamed { .. });
    assert!(!h.events().iter().any(blamed));

    // A round that the queue ends early takes the step: a branch held on a
    // key, and one whose landing the forge refused.
    let held: fn(&Harness) = |h| h.w().lacks("a:test", Some("a/gone"));
    let refused: fn(&Harness) = |h| h.w().forge_refuses(BRANCH, Some("a rule declines it"));
    for ends in [held, refused] {
        let h = signed("");
        let tip = h.tip();
        ends(&h);
        h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
        h.submit("unit/1");
        for _ in 0..8 {
            on(&h, "a").step(BRANCH).unwrap();
        }
        let stopped = h.doc().key_held.is_some() || h.doc().landing.is_some();
        assert!(stopped && h.tip() == tip, "the queue is stopped");
        ask(&h, &tip, &["a:tools"]);
        for _ in 0..3 {
            on(&h, "a").step(BRANCH).unwrap();
        }
        let checks = answer(&h, &tip, &["a:tools"]).checks;
        assert_eq!(checks[0].state, Stands::Passed);
        assert_eq!(h.tip(), tip, "and still is");
    }

    // An error of the step fails no round, and stands with the ask until a
    // round takes it whole.
    let h = signed("");
    let tip = h.tip();
    h.w().asked_unpublished(Some("the remote hung up"));
    ask(&h, &tip, &["a:tools"]);
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    for _ in 0..5 {
        on(&h, "a").step(BRANCH).expect("no round fails");
    }
    assert_eq!(h.sub(one).state, State::Landed);
    let run = &answer(&h, &tip, &["a:tools"]).checks[0].runs[0];
    assert_eq!(run.state, Stands::Waiting);
    let why = run.why.as_deref().unwrap();
    assert!(
        why.starts_with("the last round could not go on with it")
            && why.ends_with("the remote hung up"),
        "{why}"
    );
    h.w().asked_unpublished(None);
    for _ in 0..3 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(asked(&h)[0].error, None);
    let checks = answer(&h, &tip, &["a:tools"]).checks;
    assert_eq!(checks[0].state, Stands::Passed);
}

/// The one run of the one check's answer.
fn run_answer(h: &Harness, at: &Rev, check: &str) -> RunAnswer {
    let answer = answer(h, at, &[check]);
    assert_eq!(answer.checks[0].runs.len(), 1);
    assert_eq!(answer.checks[0].state, answer.checks[0].runs[0].state);
    answer.checks[0].runs[0].clone()
}

/// satisfies: `a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@5ef2c0fd8f59`,
/// `a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`:
/// an asked check that its runner never caches reads by its results at the
/// revision alone, whatever its key came to at another, and a pass and a
/// fail there read as the policy says; a cached one reads across both.
#[test]
fn a_never_cached_asked_check_reads_at_its_revision_alone() {
    use Outcome::{Fail, Pass};
    // The check at a first revision ends in `outcomes[0]`, and at a second,
    // which gives it the same key, in each of the rest, asked for once each.
    let reads = |flaky: &str, cached: bool, outcomes: &[Outcome]| {
        let h = asking(&policy(false, flaky, 4));
        if !cached {
            h.w().never_caches("a:tools");
        }
        h.w().flaky("a:tools", outcomes);
        let first = h.tip();
        ask(&h, &first, &["a:tools"]);
        h.settle();
        h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
        let id = h.submit("unit/b");
        h.settle();
        assert_eq!(h.sub(id).state, State::Landed);
        let second = h.tip();
        for _ in &outcomes[1..] {
            ask(&h, &second, &["a:tools"]);
            h.settle();
        }
        let bytes = h.sluice().seams().state;
        let lines = bytes
            .results_for(BRANCH, &sluice_seams::ResultAsk::default().task("a:tools"))
            .unwrap();
        let lines: Vec<ResultLine> = sluice_core::records::parse_lines(&lines).unwrap();
        let ran: Vec<(&Rev, Outcome)> = lines.iter().map(|l| (&l.combination, l.outcome)).collect();
        let mut expected = vec![(&first, outcomes[0])];
        expected.extend(outcomes[1..].iter().map(|o| (&second, *o)));
        assert_eq!(ran, expected);
        assert!(lines.iter().all(|l| l.hash == lines[0].hash), "one key");
        let run = run_answer(&h, &second, "a:tools");
        (run.state, run.flaky)
    };
    assert_eq!(reads("pass", false, &[Pass, Fail]), (Stands::Failed, false));
    assert_eq!(reads("fail", false, &[Fail, Pass]), (Stands::Passed, false));
    // Both at one revision.
    let both = [Pass, Fail, Pass];
    assert_eq!(reads("pass", false, &both), (Stands::Passed, true));
    assert_eq!(reads("fail", false, &both), (Stands::Failed, true));
    // One its runner caches.
    assert_eq!(reads("pass", true, &[Pass, Fail]), (Stands::Passed, true));
    assert_eq!(reads("fail", true, &[Fail, Pass]), (Stands::Failed, true));
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`: an
/// asked run's end reads what stands for each check as a combination's does.
/// A replay whose manifest is gone runs again with no replay, though its key
/// passed at another revision, so the answer is a signed result there.
#[test]
fn an_asked_replay_whose_manifest_is_gone_runs_again_with_no_replay() {
    let h = signed("");
    let settle = || {
        for _ in 0..12 {
            on(&h, "a").step(BRANCH).unwrap();
        }
    };
    let first = h.tip();
    ask(&h, &first, &["a:tools"]);
    settle();
    assert_eq!(run_answer(&h, &first, "a:tools").state, Stands::Passed);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let id = h.submit("unit/b");
    settle();
    assert_eq!(h.sub(id).state, State::Landed);

    let second = h.tip();
    let before = h.w().requests().len();
    h.w().record_gone(&["a:tools"], "a:tools");
    ask(&h, &second, &["a:tools"]);
    settle();
    let replays: Vec<bool> = h.w().requests()[before..]
        .iter()
        .map(|r| r.replay)
        .collect();
    assert_eq!(replays, [true, false]);
    assert_eq!(run_answer(&h, &second, "a:tools").state, Stands::Passed);
    assert!(h.results().iter().any(|r| r.task == "a:tools"
        && r.combination == second
        && r.kind == ResultKind::Ran
        && r.signer.as_deref() == Some("box")));
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a check reads as
/// passed only by a pass the gate counts, and as failed with why where its
/// run failed, ran out of time, or gave no result as often as a
/// combination's may.
#[test]
fn only_a_pass_reads_as_passed() {
    // A signer the branch does not trust.
    let h = signed("");
    let tip = h.tip();
    h.w().signs_as("stranger");
    let mut pass = result(&tip, "a:tools", "k1", Outcome::Pass, "2026-12-15T09:00:00Z");
    pass.signer = Some("stranger".into());
    record(&h, &pass);
    h.w().signs_as("box");
    ask(&h, &tip, &["a:tools"]);
    assert_eq!(wanted(&h).len(), 1);
    assert_eq!(run_answer(&h, &tip, "a:tools").state, Stands::Waiting);

    // A failure, with its log apart from the combinations' logs.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    h.w().flaky("a:e2e", &[Outcome::Fail]);
    ask(&h, &tip, &["#e2e"]);
    h.settle();
    let run = run_answer(&h, &tip, "#e2e");
    assert_eq!(
        (run.state, run.cause),
        (Stands::Failed, Some(Cause::Failed))
    );
    assert_eq!(run.why.as_deref(), Some("a:e2e failed"));
    assert_eq!(run.failed.len(), 1);
    assert_eq!(run.failed[0].task, "a:e2e");
    let log = run.failed[0].log.as_deref().expect("its log");
    let kept = h.kept_log(log).expect("kept where the answer says");
    assert!(kept.contains("a:e2e"), "{kept}");

    // Its time limit.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    h.w().runs_past_the_limit(true);
    ask(&h, &tip, &["a:tools"]);
    h.settle();
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(run.cause, Some(Cause::TimeLimit));
    assert_eq!(
        run.why.as_deref(),
        Some("its run went past bolt/x's time limit of 20m")
    );

    // No result, tried again within the bound and then failed with why; and
    // asked again, it runs again.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    h.w().hold_runs(true);
    ask(&h, &tip, &["a:tools"]);
    for n in 1..=3 {
        h.settle();
        assert_eq!(h.w().started().len(), n);
        let run = run_answer(&h, &tip, "a:tools");
        assert_eq!(run.state, Stands::Running, "try {n}");
        h.w().lose(&tip);
    }
    h.settle();
    assert_eq!(h.w().started().len(), 3, "no try past the bound");
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(
        (run.state, run.cause),
        (Stands::Failed, Some(Cause::NoResult))
    );
    let why = run.why.unwrap();
    assert!(why.starts_with("a:tools gave no result: "), "{why}");
    assert!(asked(&h)[0].ended());
    ask(&h, &tip, &["a:tools"]);
    h.settle();
    assert_eq!(h.w().started().len(), 4);
    h.w().complete_all();
    h.settle();
    assert_eq!(run_answer(&h, &tip, "a:tools").state, Stands::Passed);

    // A failure of a quarantined test alone.
    let h = asking(&(policy(false, "fail", 4) + "\n[quarantine]\n"));
    let tip = h.tip();
    let refund = "app::cli::refund_rounds_down";
    h.f.quarantine.set(vec![QuarantineRow {
        task: "a:tools".into(),
        test: refund.into(),
        state: QuarantineState::Quarantined,
        branch: Some(BRANCH.into()),
        combination: Some("c0".into()),
        found_at: "2026-12-14T10:00:00Z".into(),
        quarantined_at: Some("2026-12-14T10:00:00Z".into()),
        approvers: Vec::new(),
        passes: 0,
        released_at: None,
        moved: false,
        cause: None,
    }]);
    h.w().flaky("a:tools", &[Outcome::Fail]);
    h.w().tests_next(
        "a:tools",
        &[TaskTests::Read {
            failed: vec![refund.into()],
            flaky: Vec::new(),
            passed: Vec::new(),
        }],
    );
    ask(&h, &tip, &["a:tools"]);
    h.settle();
    assert_eq!(run_answer(&h, &tip, "a:tools").state, Stands::Failed);

    // A key the tree does not bear out: no result, no branch held, and no
    // submission touched.
    let h = signed("");
    let tip = h.tip();
    h.w().lacks("a:tools", Some("a/gone"));
    ask(&h, &tip, &["a:tools"]);
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    let one = h.submit("unit/1");
    for _ in 0..12 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(run.cause, Some(Cause::NoResult));
    assert!(run.why.unwrap().contains("a/gone is not in the tree"));
    assert_eq!(h.doc().key_held, None);
    let sub = h.sub(one);
    assert_eq!((sub.state, sub.failed.len()), (State::Landed, 0));
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a tag whose jobs
/// are each lost reads failed with no result and why, by its tasks; and one
/// whose second job passes each of them reads passed.
#[test]
fn a_tag_whose_pool_jobs_are_lost_is_read_by_its_tasks() {
    let lose = |h: &Harness, claim: &str| {
        let ended = Job::Ended {
            recorded: false,
            why: Some("its job was cancelled".into()),
        };
        h.w().move_job(claim, ended);
        on(h, "a").step(BRANCH).unwrap();
    };
    let h = placed(E2E_ON_FORGE);
    let tip = h.tip();
    ask(&h, &tip, &["#e2e"]);
    on(&h, "a").step(BRANCH).unwrap();
    for n in 1..=3 {
        assert_eq!(h.w().launches().len(), n);
        lose(&h, &h.w().launches()[n - 1].claim);
    }
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 3, "no job past the bound");
    let run = run_answer(&h, &tip, "#e2e");
    assert_eq!(run.cause, Some(Cause::NoResult));
    let failed: Vec<&str> = run.failed.iter().map(|f| f.task.as_str()).collect();
    assert_eq!(failed, ["a:e2e", "b:e2e"]);
    assert!(run.why.unwrap().ends_with("its job was cancelled"));

    let h = placed(E2E_ON_FORGE);
    let tip = h.tip();
    ask(&h, &tip, &["#e2e"]);
    on(&h, "a").step(BRANCH).unwrap();
    lose(&h, &h.w().launches()[0].claim);
    let claim = h.w().launches()[1].claim.clone();
    let pass = |check: &str| SignedResult {
        check: check.into(),
        outcome: Outcome::Pass,
        replayed: false,
    };
    let signed = [pass("a:e2e"), pass("b:e2e")];
    assert!(on(&h, "a")
        .end_claimed(BRANCH, &claim, &signed, &[], "", Unsigned::Uncounted)
        .unwrap());
    for _ in 0..3 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert!(asked(&h)[0].ended());
    assert_eq!(h.w().launches().len(), 2, "nothing of it is left to run");
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`: a
/// check that failed on one system, or gave no result there as often as it is
/// tried, runs there again when it is asked for again, and not on the system
/// that it passed on last.
#[test]
fn a_check_that_failed_on_one_system_is_asked_for_again() {
    for fails in [true, false] {
        let h = placed(
            "runners = { linux-x64 = \"ubuntu-24.04\", linux-arm64 = \"ubuntu-24.04-arm\" }\n\
             \n[runs_on]\n\"a:tools\" = [\"forge\"]\n\
             \n[branches.\"bolt/*\".systems_for]\n\"a:tools\" = [\"linux-arm64\", \"linux-x64\"]\n",
        );
        let tip = h.tip();
        let on_system = |system: &str| -> Vec<String> {
            let launches = h.w().launches().into_iter();
            let there = launches.filter(|l| l.system.as_deref() == Some(system));
            there.map(|l| l.claim).collect()
        };
        ask(&h, &tip, &["a:tools"]);
        on(&h, "a").step(BRANCH).unwrap();
        let end = |system: &str, outcome| {
            let signed = SignedResult {
                check: "a:tools".into(),
                outcome,
                replayed: false,
            };
            let claim = on_system(system).pop().expect("its job");
            let uncounted = Unsigned::Uncounted;
            let ended = on(&h, "a").end_claimed(BRANCH, &claim, &[signed], &[], "", uncounted);
            assert!(ended.unwrap());
        };
        match fails {
            true => end("linux-arm64", Outcome::Fail),
            false => {
                for n in 1..=3 {
                    let claims = on_system("linux-arm64");
                    assert_eq!(claims.len(), n);
                    let lost = Job::Ended {
                        recorded: false,
                        why: Some("its job was cancelled".into()),
                    };
                    h.w().move_job(&claims[n - 1], lost);
                    on(&h, "a").step(BRANCH).unwrap();
                }
            }
        }
        // The run that passed is the last that holds the check.
        end("linux-x64", Outcome::Pass);
        h.w().signs_as("forge");
        let mut pass = result(&tip, "a:tools", "k1", Outcome::Pass, "2026-12-15T09:00:00Z");
        pass.signer = Some("forge".into());
        pass.system = Some("linux-x64".into());
        record(&h, &pass);
        h.w().signs_as("box");
        on(&h, "a").step(BRANCH).unwrap();
        let checks = answer(&h, &tip, &["a:tools"]).checks;
        assert_eq!(checks[0].state, Stands::Failed);
        assert!(asked(&h)[0].ended());

        let before = (on_system("linux-arm64").len(), on_system("linux-x64").len());
        ask(&h, &tip, &["a:tools"]);
        assert_eq!(wanted(&h), [(tip.clone(), "a:tools".to_string())]);
        on(&h, "a").step(BRANCH).unwrap();
        let after = (on_system("linux-arm64").len(), on_system("linux-x64").len());
        assert_eq!(after, (before.0 + 1, before.1), "where it failed alone");
    }
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`: a
/// check that failed runs again for the ask that comes as the next round tries
/// another check of its run again.
#[test]
fn an_ask_beside_another_checks_retry_is_not_lost() {
    let h = placed(
        "runners = { linux-x64 = \"ubuntu-24.04\" }\n\n[runs_on]\n\
         \"a:tools\" = [\"forge\"]\n\"b:e2e\" = [\"forge\"]\n",
    );
    let tip = h.tip();
    ask(&h, &tip, &["a:tools", "b:e2e"]);
    on(&h, "a").step(BRANCH).unwrap();
    let launches = h.w().launches();
    assert_eq!(launches.len(), 1, "one run holds both");
    let failed = SignedResult {
        check: "a:tools".into(),
        outcome: Outcome::Fail,
        replayed: false,
    };
    let (claim, why) = (&launches[0].claim, "its machine stopped");
    assert!(on(&h, "a")
        .end_claimed(BRANCH, claim, &[failed], &[], why, Unsigned::Lost)
        .unwrap());
    ask(&h, &tip, &["a:tools"]);
    assert_eq!(wanted(&h), [(tip.clone(), "a:tools".to_string())]);
    on(&h, "a").step(BRANCH).unwrap();
    let again: Vec<String> = h.w().launches()[1..]
        .iter()
        .flat_map(|l| l.checks.clone())
        .collect();
    assert!(again.contains(&"a:tools".to_string()), "{again:?}");
    assert!(again.contains(&"b:e2e".to_string()), "its retry: {again:?}");
    assert!(wanted(&h).is_empty());
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`: a
/// check that passed on each system it was asked on, which the policy asks on
/// one more since, ends its wait: the answer names that system and what runs
/// the check there, and nothing is written.
#[test]
fn an_ask_on_a_system_that_the_policy_adds_ends_with_why() {
    let on_systems = |systems: &str| {
        placed_policy(&format!(
            "runners = {{ linux-x64 = \"ubuntu-24.04\", linux-arm64 = \"ubuntu-24.04-arm\" }}\n\
             \n[runs_on]\n\"a:tools\" = [\"forge\"]\n\
             \n[branches.\"bolt/*\".systems_for]\n\"a:tools\" = [{systems}]\n"
        ))
    };
    let h = asking(&on_systems("\"linux-x64\""));
    h.w().signs_as("box");
    let tip = h.tip();
    ask(&h, &tip, &["a:tools"]);
    on(&h, "a").step(BRANCH).unwrap();
    let signed = SignedResult {
        check: "a:tools".into(),
        outcome: Outcome::Pass,
        replayed: false,
    };
    let claim = h.w().launches()[0].claim.clone();
    assert!(on(&h, "a")
        .end_claimed(BRANCH, &claim, &[signed], &[], "", Unsigned::Uncounted)
        .unwrap());
    h.w().signs_as("forge");
    let mut pass = result(&tip, "a:tools", "k1", Outcome::Pass, "2026-12-15T09:00:00Z");
    pass.signer = Some("forge".into());
    pass.system = Some("linux-x64".into());
    record(&h, &pass);
    h.w().signs_as("box");
    assert_eq!(run_answer(&h, &tip, "a:tools").state, Stands::Passed);

    let both = on_systems("\"linux-x64\", \"linux-arm64\"");
    h.elsewhere(&[(".config/sluice.toml", Some(both.as_str()))]);
    on(&h, "a").step(BRANCH).unwrap();
    let version = h.version();
    let answer = ask(&h, &tip, &["a:tools"]);
    assert_eq!(h.version(), version, "nothing is written");
    let check = &answer.checks[0];
    assert!(check.ended(), "nobody waits: {check:?}");
    assert_eq!(
        (check.state, check.cause),
        (Stands::Failed, Some(Cause::NoResult))
    );
    let states: Vec<(Option<&str>, Stands)> = check
        .runs
        .iter()
        .map(|r| (r.system.as_deref(), r.state))
        .collect();
    assert_eq!(
        states,
        [
            (Some("linux-x64"), Stands::Passed),
            (Some("linux-arm64"), Stands::Failed)
        ]
    );
    let why = check.why.as_deref().unwrap();
    assert!(why.contains("on linux-arm64"), "{why}");
    assert!(why.ends_with("a submission runs it"), "{why}");
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// what a pool's job reports of the checks it signed nothing of tells how
/// its run ended: a check failed by a task it depends on failed, the time
/// limit ended those it cut off, and one that never has a result is tried
/// as often as a lost job is.
#[test]
fn a_pools_report_tells_how_its_asked_run_ended() {
    let report = || RunReport {
        tasks: Vec::new(),
        executor: Enforced {
            kind: "open".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        },
        missing: Vec::new(),
        not_run: Vec::new(),
        dependencies: Vec::new(),
        failed_by: Vec::new(),
        timed_out: false,
        detail: None,
        kept_out: Vec::new(),
        never_cached: Vec::new(),
        refusals_unread: None,
        refused: None,
    };
    let signed = |check: &str, outcome| SignedResult {
        check: check.into(),
        outcome,
        replayed: false,
    };
    let end = |h: &Harness, signed: &[SignedResult], report: &RunReport| {
        let claim = h.w().launches().last().unwrap().claim.clone();
        let read = JobRead {
            report: Some(report),
            at: Some("https://example.com/runs/7"),
            start: JobStart::Started,
            signature: None,
            files_pushed: None,
        };
        let why = "the sign job signed no outcome for it";
        let uncounted = Unsigned::Uncounted;
        assert!(on(h, "a")
            .end_read(BRANCH, &claim, signed, &[], why, uncounted, read)
            .unwrap());
        for _ in 0..2 {
            on(h, "a").step(BRANCH).unwrap();
        }
    };
    let start = || {
        let h = placed(E2E_ON_FORGE);
        let tip = h.tip();
        ask(&h, &tip, &["#e2e"]);
        on(&h, "a").step(BRANCH).unwrap();
        (h, tip)
    };
    let tasks =
        |run: &RunAnswer| -> Vec<String> { run.failed.iter().map(|f| f.task.clone()).collect() };

    let (h, tip) = start();
    let mut by = report();
    by.failed_by = vec![FailedBy {
        task: "b:e2e".into(),
        by: vec!["b:build".into()],
    }];
    // `c:lint` is no task of the check and failed none of it: it is left out
    // (`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`).
    by.failed_by.push(FailedBy {
        task: "c:test".into(),
        by: vec!["c:lint".into()],
    });
    let results = [
        signed("a:e2e", Outcome::Pass),
        signed("b:build", Outcome::Fail),
        signed("c:lint", Outcome::Fail),
    ];
    end(&h, &results, &by);
    let run = run_answer(&h, &tip, "#e2e");
    assert_eq!(run.cause, Some(Cause::Failed));
    assert_eq!(tasks(&run), ["b:build", "b:e2e"]);
    assert_eq!(run.log.as_deref(), Some("https://example.com/runs/7"));
    assert_eq!(h.w().launches().len(), 1);

    // The end keeps which of its checks the runner never caches.
    let (h, _) = start();
    let mut live = report();
    live.tasks = vec![sluice_seams::TaskResult {
        task: "a:e2e".into(),
        hash: "k1".into(),
        outcome: Outcome::Pass,
        source: sluice_seams::Source::Ran {
            host: "forge".into(),
        },
        took_ms: None,
        attempts: None,
        tests: None,
        figures: Default::default(),
    }];
    live.never_cached = vec!["a:e2e".into()];
    end(&h, &[signed("a:e2e", Outcome::Pass)], &live);
    let ended = asked(&h)[0].runs[0].ended.clone().expect("it ended");
    assert_eq!(ended.never_cached, ["a:e2e"]);

    let (h, tip) = start();
    let mut late = report();
    late.timed_out = true;
    end(&h, &[signed("a:e2e", Outcome::Pass)], &late);
    let run = run_answer(&h, &tip, "#e2e");
    assert_eq!(run.cause, Some(Cause::TimeLimit));
    assert_eq!(tasks(&run), ["b:e2e"]);
    assert_eq!(run.log.as_deref(), Some("https://example.com/runs/7"));
    assert_eq!(h.w().launches().len(), 1, "it is not tried again");

    let (h, tip) = start();
    end(&h, &[signed("a:e2e", Outcome::Pass)], &report());
    assert_eq!(run_of(&h, "b:e2e").checks, ["b:e2e"], "tried again alone");
    end(&h, &[], &report());
    end(&h, &[], &report());
    let run = run_answer(&h, &tip, "#e2e");
    assert_eq!(run.cause, Some(Cause::NoResult));
    assert_eq!(tasks(&run), ["b:e2e"]);
    assert_eq!(h.w().launches().len(), 3, "no job past the bound");
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`: a pass
/// counts only from a signer that the check's `[runs_on]` admits, though the
/// branch trusts the other: a tag's task by the places of its tag.
#[test]
fn a_pass_from_outside_a_checks_places_answers_no_ask() {
    let h = placed(E2E_ON_FORGE);
    let tip = h.tip();
    let passed_by = |signer: &str, when: &str| {
        h.w().signs_as(signer);
        for (task, hash) in [("a:e2e", "k1"), ("b:e2e", "k2")] {
            let mut pass = result(&tip, task, hash, Outcome::Pass, when);
            pass.signer = Some(signer.into());
            pass.system = Some("linux-x64".into());
            record(&h, &pass);
        }
        h.w().signs_as("box");
    };
    passed_by("box", "2026-12-15T09:00:00Z");
    ask(&h, &tip, &["#e2e"]);
    assert_eq!(wanted(&h), [(tip.clone(), "#e2e".to_string())]);
    assert_eq!(run_answer(&h, &tip, "#e2e").state, Stands::Waiting);

    passed_by("forge", "2026-12-15T10:00:00Z");
    let run = run_answer(&h, &tip, "#e2e");
    assert_eq!(run.state, Stands::Passed);
    assert_eq!(run.signer.as_deref(), Some("forge"));
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `a-policy-lists-where-a-check-may-run@840893b4924b`: a check kept to a
/// pool of hosts is claimed by a host that signs as the pool alone, and waits
/// with why while none is live.
#[test]
fn an_asked_check_kept_to_a_pool_of_hosts_waits_for_one_of_them() {
    let policy = placed_policy(
        "runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\n\
         \n[pools.studio]\nhosts = {}\nsigner = \"studio\"\n\
         \n[runs_on]\n\"a:tools\" = [\"studio\"]\n",
    )
    .replace(
        "trust = [\"box\", \"forge\"]",
        "trust = [\"box\", \"forge\", \"studio\"]",
    );
    let h = asking(&policy);
    h.w().signs_as("box");
    h.w().hold_runs(true);
    let tip = h.tip();
    ask(&h, &tip, &["a:tools"]);
    for _ in 0..2 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(run.state, Stands::Waiting);
    assert_eq!(
        run.why.as_deref(),
        Some(
            "no machine may run it now: it may run only in the pool studio, \
             none of whose hosts is live for linux-x64"
        )
    );
    assert!(h.w().started().is_empty() && h.w().launches().is_empty());

    on(&h, "b").step(BRANCH).unwrap();
    assert_eq!(run_of(&h, "a:tools").holder(), None, "b signs as box");
    h.w().signs_as("studio");
    signing(&h, "c", "studio").step(BRANCH).unwrap();
    assert_eq!(run_of(&h, "a:tools").holder(), Some("c"));
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`: a
/// check that no machine may run waits, under no time limit, with no result
/// and with why, and starts once the policy lets a machine take it, with no
/// new ask.
#[test]
fn a_check_no_machine_may_run_waits_and_never_passes() {
    let arm = |runners: &str| {
        placed_policy(&format!(
            "runners = {{ {runners} }}\n\n[runs_on]\n\"a:tools\" = [\"forge\"]\n\
             \n[branches.\"bolt/*\".systems_for]\n\"a:tools\" = [\"linux-arm64\"]\n"
        ))
    };
    let x64 = "linux-x64 = \"ubuntu-24.04\"";
    let h = asking(&arm(x64));
    h.w().signs_as("box");
    let tip = h.tip();
    ask(&h, &tip, &["a:tools"]);
    for _ in 0..24 {
        on(&h, "a").step(BRANCH).unwrap();
        h.w().advance(chrono::Duration::hours(1));
    }
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(run.state, Stands::Waiting);
    assert_eq!(run.system.as_deref(), Some("linux-arm64"));
    assert_eq!(
        run.why.as_deref(),
        Some(
            "no machine may run it now: it may run only in the pool forge, \
             which has no runner for linux-arm64"
        )
    );
    assert!(h.results().is_empty());
    assert!(
        !on(&h, "a").in_play(BRANCH).unwrap(),
        "it keeps no idle repository busy"
    );

    // The policy gives the pool a runner for it.
    let both = arm(&format!("{x64}, linux-arm64 = \"ubuntu-24.04-arm\""));
    h.elsewhere(&[(".config/sluice.toml", Some(both.as_str()))]);
    on(&h, "a").step(BRANCH).unwrap();
    let launches = h.w().launches();
    assert_eq!(launches.len(), 1);
    assert_eq!(launches[0].system.as_deref(), Some("linux-arm64"));
    assert_eq!(launches[0].combination, tip);

    // Two keys that leave it no place.
    let h = placed(
        "runners = { linux-x64 = \"ubuntu-24.04\" }\n\n[runs_on]\n\
         \"a:tools\" = [\"forge\"]\n\"a:*\" = [\"hosts\"]\n",
    );
    let tip = h.tip();
    ask(&h, &tip, &["a:tools"]);
    for _ in 0..3 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(run.state, Stands::Waiting);
    assert_eq!(
        run.why.as_deref(),
        Some("its [runs_on] keys have no place in common: a:* and a:tools")
    );
    assert!(h.w().started().is_empty() && h.w().launches().is_empty());
}

/// A tag of many tasks that is asked for again finds the run that holds them,
/// and a name that the forms can not hold is refused at its ask.
#[test]
fn a_tag_of_many_tasks_asked_for_again_opens_no_second_run() {
    let h = asking(&policy(false, "fail", 4));
    for n in 1..=51 {
        h.w().tagged_task(&format!("a:many-{n:02}"), "a/", "many");
    }
    h.w().hold_runs(true);
    let tip = h.tip();
    ask(&h, &tip, &["#many"]);
    h.sluice().step(BRANCH).unwrap();
    let started = h.w().started().len();
    assert!(started > 0);
    let runs = asked(&h)[0].runs.len();
    assert_eq!(asked(&h)[0].checks[0].tasks.len(), 51);
    ask(&h, &tip, &["#many"]);
    h.sluice().step(BRANCH).unwrap();
    assert_eq!(asked(&h).len(), 1);
    assert_eq!(asked(&h)[0].runs.len(), runs);
    assert_eq!(h.w().started().len(), started);

    let refused = read(&h, tip.as_str(), &["data/sk-4f8a1c9b2d7e6a5f3b0c8d1e"]);
    let Err(AskRefusal::Unfit(why)) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(why, "the check's name holds a secret");
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`,
/// `one-lead-advances-a-branch-at-a-time`: an ask made on one host is taken
/// up by the host that leads, and run by any that may, after the queue's
/// runs; with no host leading it stands, and says so.
#[test]
fn another_host_asks_and_another_runs_it() {
    let h = signed("");
    h.w().hold_runs(true);
    let tip = h.tip();
    lead(&h).step(BRANCH).unwrap();
    let asks = read(&h, tip.as_str(), &["a:tools"]).unwrap();
    on(&h, "c").ask_checks(&asks).unwrap();
    // The request names who asked, and its event the host that it came from.
    assert_eq!(asked(&h)[0].checks[0].by, "operator");
    let from: Vec<String> = h
        .w()
        .events()
        .into_iter()
        .filter_map(|e| match e {
            sluice_events::Event::CheckRequested(e) => Some(e.host),
            _ => None,
        })
        .collect();
    assert_eq!(from, ["c"]);
    assert_eq!(h.doc().lead.as_deref(), Some("a"), "asking takes no lead");
    h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    h.submit("unit/1");
    lead(&h).step(BRANCH).unwrap();
    assert_eq!(only(&h).state, RunState::Open);

    // b has room for one, and takes the queue's.
    let b = || {
        let b = on(&h, "b");
        h.w().host_limit(1);
        b
    };
    b().step(BRANCH).unwrap();
    assert_eq!(h.w().started().len(), 1);
    assert_ne!(h.w().started()[0], tip);
    assert_eq!(only(&h).state, RunState::Open);
    h.w().complete_all();
    for _ in 0..3 {
        b().step(BRANCH).unwrap();
        lead(&h).step(BRANCH).unwrap();
    }
    let run = only(&h);
    assert_eq!((run.state, run.holder()), (RunState::Running, Some("b")));
    h.w().complete_all();
    b().step(BRANCH).unwrap();
    lead(&h).step(BRANCH).unwrap();
    let run = run_answer(&h, &tip, "a:tools");
    assert_eq!(run.state, Stands::Passed);
    assert_eq!(run.signer.as_deref(), Some("box"));

    // No host leads: the ask stands, and says so to a machine that may not
    // lead, until one leads.
    let h = signed("");
    let tip = h.tip();
    let machine = || {
        h.w().be_host("d");
        h.sluice().as_peer(Peer {
            signer: None,
            name: "d".into(),
            repository: "this-repository".into(),
            lease: Duration::from_secs(300),
            alive: Duration::from_secs(120),
            systems: None,
            expire_after: sluice_core::EXPIRE_AFTER,
            version: None,
        })
    };
    let asks = read(&h, tip.as_str(), &["a:tools"]).unwrap();
    let answer = machine().ask_checks(&asks).unwrap();
    assert_eq!(answer.checks[0].state, Stands::Waiting);
    assert_eq!(
        answer.checks[0].runs[0].why.as_deref(),
        Some("no host leads bolt/x")
    );
    machine().step(BRANCH).unwrap();
    assert!(h.w().started().is_empty());
    for _ in 0..3 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(run_answer(&h, &tip, "a:tools").state, Stands::Passed);
}

/// What a status of `checks` reads at `revision`, as the host holds the
/// branch.
fn status(h: &Harness, revision: &str, checks: &[&str]) -> Result<Answer, AskRefusal> {
    let checks: Vec<String> = checks.iter().map(|c| c.to_string()).collect();
    h.sluice()
        .holding()
        .checks_status(BRANCH, revision, &checks)
        .expect("the status reads")
}

/// The one check's status, its state that of its one run.
fn run_status(h: &Harness, at: &Rev, check: &str) -> RunAnswer {
    let answer = status(h, at.as_str(), &[check]).expect("a status");
    assert_eq!(answer.checks[0].runs.len(), 1);
    assert_eq!(answer.checks[0].state, answer.checks[0].runs[0].state);
    answer.checks[0].runs[0].clone()
}

/// satisfies: `a-read-of-sluice-changes-nothing`: a status refuses a
/// revision that the branch does not hold as this host last read it, a
/// branch's name, and a tag that this host lacks, asking the remote for
/// none; an ask reads the remote's tag as before.
#[test]
fn a_status_refuses_a_revision_the_branch_does_not_hold() {
    let h = signed("");
    h.w().on_remote(BRANCH);
    let tip = h.tip();
    let head = h.work("unit/1", "agent-1", &[("a/one", Some("1"))]);
    h.w().tag_on_remote("v0.42.0", &tip);
    let version = h.version();
    let fetches = h.w().fetches();

    let refused = status(&h, head.as_str(), &["a:tools"]).unwrap_err();
    assert!(matches!(refused, AskRefusal::NotHeld { .. }), "{refused}");
    assert!(
        refused
            .to_string()
            .starts_with(&format!("{BRANCH} does not hold {head}")),
        "{refused}"
    );
    assert_eq!(
        status(&h, BRANCH, &["a:tools"]),
        Err(AskRefusal::BranchNamed(BRANCH.into()))
    );
    let refused = status(&h, "v0.42.0", &["a:tools"]).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "this host holds no commit and no tag v0.42.0, and a status asks no remote: name the \
         commit"
    );
    assert_eq!(h.w().fetches(), fetches, "the remote was asked");
    assert_eq!(h.version(), version);

    // An ask reads the tag of the remote, and a status the host's own.
    assert_eq!(read(&h, "v0.42.0", &["a:tools"]).unwrap().revision, tip);
    assert!(h.w().fetches() > fetches);
    h.w().tag("v0.42.0", &tip);
    assert_eq!(status(&h, "v0.42.0", &["a:tools"]).unwrap().revision, tip);

    // A commit that landed and that this host has not fetched is one the
    // branch does not hold here yet.
    let landed = h.elsewhere(&[("a/lib", Some("a9"))]);
    assert!(matches!(
        status(&h, landed.as_str(), &["a:tools"]),
        Err(AskRefusal::NotHeld { .. })
    ));
    h.tip();
    assert_eq!(
        status(&h, landed.as_str(), &["a:tools"]).unwrap().revision,
        landed
    );
}

/// satisfies: `a-read-of-sluice-changes-nothing`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a status says where
/// each check stands from the results that count and the asks in the
/// records, whether or not anyone asked: passed, failed, running, waiting
/// with why, or not asked, where neither a result nor an ask is.
#[test]
fn a_status_says_where_each_check_stands() {
    // Nobody asked, and nothing ran.
    let h = placed(E2E_ON_FORGE);
    let tip = h.tip();
    let answer = status(&h, tip.as_str(), &["a:tools", "#e2e", "a:tools", "a:gone"]).unwrap();
    let read: Vec<(&str, Stands, usize)> = answer
        .checks
        .iter()
        .map(|c| (c.check.as_str(), c.state, c.tasks.len()))
        .collect();
    assert_eq!(
        read,
        [
            ("a:tools", Stands::NotAsked, 1),
            ("#e2e", Stands::NotAsked, 0),
            ("a:gone", Stands::NotAsked, 1),
        ]
    );
    assert_eq!(answer.checks[0].tasks, ["a:tools"]);
    assert_eq!(answer.checks[0].why, None);
    assert_eq!(
        answer.checks[0].runs[0].system.as_deref(),
        Some("linux-x64")
    );

    // A pass that nobody asked for: by a signer the branch trusts, and by
    // one it does not.
    let passed_by = |h: &Harness, task: &str, system: &str, signer: &str| {
        h.w().signs_as(signer);
        let when = "2026-12-15T09:00:00Z";
        let mut pass = result(&h.tip(), task, "k1", Outcome::Pass, when);
        pass.signer = Some(signer.into());
        pass.system = Some(system.into());
        record(h, &pass);
        h.w().signs_as("box");
    };
    passed_by(&h, "a:tools", "linux-x64", "stranger");
    assert_eq!(run_status(&h, &tip, "a:tools").state, Stands::NotAsked);
    passed_by(&h, "a:tools", "linux-x64", "forge");
    let run = run_status(&h, &tip, "a:tools");
    assert_eq!(run.state, Stands::Passed);
    assert_eq!(run.signer.as_deref(), Some("forge"));
    assert_eq!(run.host.as_deref(), Some("a-host"));
    assert_eq!(run.ended_at.as_deref(), Some("2026-12-15T09:00:00Z"));

    // Every task of a tag passed: each reads so, and the tag, whose tasks
    // no ask recorded, does not. Once asked for, it does.
    passed_by(&h, "a:e2e", "linux-x64", "forge");
    passed_by(&h, "b:e2e", "linux-x64", "forge");
    assert_eq!(run_status(&h, &tip, "#e2e").state, Stands::NotAsked);
    assert_eq!(run_status(&h, &tip, "a:e2e").state, Stands::Passed);
    assert_eq!(run_status(&h, &tip, "b:e2e").state, Stands::Passed);

    // A tag that was asked for: its tasks wait with it before a round takes
    // the ask up, run with it, and pass with it.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    h.w().hold_runs(true);
    ask(&h, &tip, &["#e2e"]);
    let run = run_status(&h, &tip, "a:e2e");
    assert_eq!(run.state, Stands::Waiting);
    assert_eq!(
        run.why.as_deref(),
        Some("the next round of bolt/x opens its run")
    );
    assert!(run.asked_at.is_some());
    assert_eq!(run_status(&h, &tip, "a:tools").state, Stands::NotAsked);
    h.step();
    assert_eq!(run_status(&h, &tip, "a:e2e").state, Stands::Running);
    assert_eq!(run_status(&h, &tip, "#e2e").state, Stands::Running);
    h.w().complete_all();
    h.settle();
    let answer = status(&h, tip.as_str(), &["#e2e"]).unwrap();
    assert_eq!(answer.checks[0].state, Stands::Passed);
    assert_eq!(answer.checks[0].tasks, ["a:e2e", "b:e2e"]);

    // One runs in the pool and one waits for a machine, in the order named.
    let h = placed(
        "runners = { linux-x64 = \"ubuntu-24.04\" }\n\n[runs_on]\n\
         \"a:tools\" = [\"forge\"]\n\"#e2e\" = [\"forge\"]\n\
         \n[branches.\"bolt/*\".systems_for]\n\"#e2e\" = [\"linux-arm64\"]\n",
    );
    let tip = h.tip();
    ask(&h, &tip, &["a:tools", "#e2e"]);
    on(&h, "a").step(BRANCH).unwrap();
    let since = "2026-12-15T09:00:00Z".to_string();
    h.w()
        .move_job(&h.w().launches()[0].claim, Job::Running { since });
    on(&h, "a").step(BRANCH).unwrap();
    let answer = status(&h, tip.as_str(), &["a:tools", "#e2e"]).unwrap();
    assert_eq!(answer.checks[0].state, Stands::Running);
    assert_eq!(answer.checks[0].runs[0].pool.as_deref(), Some("forge"));
    assert_eq!(answer.checks[1].state, Stands::Waiting);
    assert_eq!(
        answer.checks[1].why.as_deref(),
        Some(
            "no machine may run it now: it may run only in the pool forge, \
             which has no runner for linux-arm64"
        )
    );

    // One that failed reads so each time, and runs once.
    let h = asking(&policy(false, "fail", 4));
    let tip = h.tip();
    h.w().flaky("a:tools", &[Outcome::Fail]);
    ask(&h, &tip, &["a:tools"]);
    h.settle();
    for _ in 0..2 {
        let run = run_status(&h, &tip, "a:tools");
        assert_eq!(run.state, Stands::Failed);
        assert_eq!(run.why.as_deref(), Some("a:tools failed"));
        assert!(run.failed[0].log.is_some());
        h.settle();
    }
    assert_eq!(h.w().started().len(), 1);

    // It passed on one system of two.
    let h = placed(
        "runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[branches.\"bolt/*\".systems_for]\n\"a:tools\" = [\"linux-x64\", \"linux-arm64\"]\n",
    );
    passed_by(&h, "a:tools", "linux-x64", "forge");
    let answer = status(&h, h.tip().as_str(), &["a:tools"]).unwrap();
    let one = &answer.checks[0];
    assert_eq!(one.state, Stands::NotAsked);
    let runs: Vec<(Option<&str>, Stands)> = one
        .runs
        .iter()
        .map(|r| (r.system.as_deref(), r.state))
        .collect();
    assert_eq!(
        runs,
        [
            (Some("linux-x64"), Stands::Passed),
            (Some("linux-arm64"), Stands::NotAsked)
        ]
    );
}

/// satisfies: `a-read-of-sluice-changes-nothing`: a status over a branch on
/// a remote that another host leads leaves the records and this host's note
/// of the lead's sign of life as they were, fetches nothing and asks the
/// runner nothing; and the lead's round after it opens no run.
#[test]
fn a_status_changes_nothing() {
    let h = signed("");
    h.w().on_remote(BRANCH);
    let tip = h.tip();
    lead(&h).step(BRANCH).unwrap();
    // The machine that reads may not lead, so it reads the lead's sign of
    // life.
    let reader = || {
        h.w().be_host("d");
        h.sluice()
            .as_peer(Peer {
                signer: None,
                name: "d".into(),
                repository: "this-repository".into(),
                lease: Duration::from_secs(300),
                alive: Duration::from_secs(120),
                systems: None,
                expire_after: sluice_core::EXPIRE_AFTER,
                version: None,
            })
            .holding()
    };
    let stands = |check: &str| {
        let checks = [check.to_string()];
        let answer = reader().checks_status(BRANCH, tip.as_str(), &checks);
        answer.unwrap().unwrap().checks[0].clone()
    };
    let noted = || {
        let s = reader();
        let beat = s.seams().state.observed_beat("a").unwrap();
        (h.files(), h.version(), beat)
    };

    // One that never ran, with no note of the lead yet.
    let before = noted();
    assert_eq!(before.2, None);
    let (fetches, runner) = (h.w().fetches(), h.w().tasks_asked());
    assert_eq!(stands("a:tools").state, Stands::NotAsked);
    assert_eq!(stands("#e2e").state, Stands::NotAsked);
    assert_eq!(
        (h.w().fetches(), h.w().tasks_asked()),
        (fetches, runner),
        "a status asked the remote or the runner"
    );
    assert_eq!(noted(), before);
    lead(&h).step(BRANCH).unwrap();
    assert!(asked(&h).is_empty() && h.w().started().is_empty());

    // One that waits, its lead quiet since: with no note it is taken as
    // alive, and with one of an older sign of life too.
    let asks = read(&h, tip.as_str(), &["a:tools"]).unwrap();
    on(&h, "c").ask_checks(&asks).unwrap();
    lead(&h).step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(6));
    let no_lead = Some(format!("no host leads {BRANCH}"));
    for note in [None, Some("an older one")] {
        if let Some(marker) = note {
            let s = reader();
            let at = "2026-01-01T00:00:00Z";
            s.seams().state.observe_beat("a", marker, at).unwrap();
        }
        let before = noted();
        let (fetches, runner) = (h.w().fetches(), h.w().tasks_asked());
        let waits = stands("a:tools");
        assert_eq!(waits.state, Stands::Waiting);
        assert_ne!(waits.why, no_lead);
        assert_eq!((h.w().fetches(), h.w().tasks_asked()), (fetches, runner));
        assert_eq!(noted(), before);
    }

    // Noted by a command that may, the quiet lead is said.
    let s = reader();
    let marker = s.seams().state.beats().unwrap()["a"].0.clone();
    let at = "2026-01-01T00:00:00Z";
    s.seams().state.observe_beat("a", &marker, at).unwrap();
    assert_eq!(stands("a:tools").why, no_lead);
}

/// One test for each walk that is about runs, each with an asked run and no
/// submission: a walk that finds a combination's runs alone would miss it.
mod walks {
    use super::*;

    /// A branch in the host's own files, `a:tools` asked for at its tip, its
    /// runs held until they are told to end.
    fn held() -> (Harness, Rev) {
        let h = asking(&policy(false, "fail", 4));
        h.w().hold_runs(true);
        let tip = h.tip();
        ask(&h, &tip, &["a:tools"]);
        (h, tip)
    }

    /// `perform_starts`, `poll` and the fetch of what a run needs: an asked
    /// run is opened, started at the revision and read to its end.
    #[test]
    fn a_round_opens_starts_and_reads_an_asked_run() {
        let (h, tip) = held();
        h.step();
        let run = only(&h);
        assert_eq!((run.state, run.follows), (RunState::Running, None));
        assert_eq!(h.w().started(), std::slice::from_ref(&tip));
        assert_eq!(run.checks, ["a:tools"]);
        // Its end closes it for every reader of the branch: its checkout is
        // this host's alone, and no event says it.
        h.w().complete_all();
        h.step();
        let run = only(&h);
        assert_eq!(run.state, RunState::Closed);
        assert_eq!(
            run.ended.unwrap().outcomes.get("a:tools"),
            Some(&CheckOutcome::Passed)
        );
        assert!(asked(&h)[0].ended());
        assert_eq!(
            answer(&h, &tip, &["a:tools"]).checks[0].state,
            Stands::Passed
        );
    }

    /// `perform_starts`, over a claim a stopped step left: its checkout is
    /// used, and it is started once.
    #[test]
    fn a_claimed_asked_run_is_started_by_the_next_round() {
        let (h, _) = held();
        h.w().crash(Crash::AfterCheckout);
        assert!(h.sluice().step(BRANCH).is_err(), "the step stopped");
        assert_eq!(only(&h).state, RunState::Claimed);
        h.step();
        assert_eq!(only(&h).state, RunState::Running);
        assert_eq!(h.w().started().len(), 1);
        assert_eq!(h.w().made_places().len(), 1);
    }

    /// `left_places`: a checkout is kept while its run holds it, whatever
    /// rounds pass and whichever instance looks.
    #[test]
    fn a_checkout_is_kept_while_its_asked_run_holds_it() {
        let h = signed("");
        h.w().hold_runs(true);
        ask(&h, &h.tip(), &["a:tools"]);
        on(&h, "a").step(BRANCH).unwrap();
        let place = only(&h).place.expect("its checkout");
        for _ in 0..3 {
            h.w().advance(chrono::Duration::minutes(1));
            on(&h, "a").step(BRANCH).unwrap();
        }
        assert_eq!(h.w().live_places(), std::slice::from_ref(&place));
        assert_eq!(h.releases_of(&place), 0);
        assert_eq!(only(&h).state, RunState::Running);
    }

    /// `release_round` and `untried`: an ended asked run whose step stopped at
    /// its release is closed for every reader, since no event says a checkout,
    /// and its checkout is released once, whatever rounds follow.
    #[test]
    fn an_ended_asked_runs_checkout_is_released_and_the_run_closed() {
        let (h, _) = held();
        h.step();
        let place = only(&h).place.expect("its checkout");
        h.w().complete_all();
        h.w().crash(Crash::AfterRelease);
        assert!(
            (0..3).any(|_| h.sluice().step(BRANCH).is_err()),
            "the step stopped"
        );
        assert_eq!(only(&h).state, RunState::Closed);
        h.step();
        assert_eq!(only(&h).state, RunState::Closed);
        assert_eq!(h.releases_of(&place), 1);
        assert!(h.w().live_places().is_empty());
    }

    /// `in_play`: an ask, and then its run, is work of the branch, and
    /// nothing is once it ended.
    #[test]
    fn an_ask_and_its_run_are_work_in_play() {
        let h = asking(&policy(false, "fail", 4));
        h.w().hold_runs(true);
        h.step();
        assert!(!h.sluice().in_play(BRANCH).unwrap());
        ask(&h, &h.tip(), &["a:tools"]);
        assert!(h.sluice().in_play(BRANCH).unwrap());
        h.step();
        assert_eq!(only(&h).state, RunState::Running);
        assert!(h.sluice().in_play(BRANCH).unwrap());
        h.w().complete_all();
        h.step();
        assert!(h.sluice().in_play(BRANCH).unwrap(), "its checkout stands");
        h.step();
        assert!(!h.sluice().in_play(BRANCH).unwrap());
    }

    /// `keep_lead`: a lead keeps the branch past a lease while only an asked
    /// run runs.
    #[test]
    fn a_lead_keeps_the_branch_past_a_lease_while_only_an_asked_run_runs() {
        let h = signed("");
        h.w().hold_runs(true);
        ask(&h, &h.tip(), &["a:tools"]);
        on(&h, "a").step(BRANCH).unwrap();
        for _ in 0..8 {
            h.w().advance(chrono::Duration::minutes(1));
            on(&h, "a").step(BRANCH).unwrap();
            assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
        }
        assert_eq!(h.doc().lead.as_deref(), Some("a"));
        assert_eq!(h.w().started().len(), 1);
    }

    /// `has_work`: a branch whose lead went quiet with an ask and nothing
    /// else is taken by another host, which starts it.
    #[test]
    fn a_branch_with_an_ask_alone_is_taken_from_a_quiet_lead() {
        let h = signed("");
        on(&h, "a").keeps(BRANCH).unwrap();
        ask(&h, &h.tip(), &["a:tools"]);
        assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
        h.w().advance(chrono::Duration::minutes(6));
        assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Stepped);
        assert_eq!(h.doc().lead.as_deref(), Some("b"));
        assert_eq!(h.w().started().len(), 1);
    }

    /// `waits_on`: a round waits on the remote for an asked run that another
    /// host holds, and on nothing for this host's own.
    #[test]
    fn a_round_waits_on_an_asked_run_another_host_holds() {
        let h = signed("");
        h.w().hold_runs(true);
        ask(&h, &h.tip(), &["a:tools"]);
        lead(&h).step(BRANCH).unwrap();
        on(&h, "b").step(BRANCH).unwrap();
        assert_eq!(only(&h).holder(), Some("b"));
        assert_eq!(on(&h, "a").waits_on(BRANCH).unwrap(), Some(Wait::Verdict));
        assert_eq!(on(&h, "b").waits_on(BRANCH).unwrap(), None);
    }

    /// `execute`: a host that does not lead claims an asked run at a
    /// revision it lacks, fetches it, runs it, and writes its end.
    #[test]
    fn a_host_that_does_not_lead_runs_an_asked_run() {
        let h = signed("");
        let tip = h.tip();
        ask(&h, &tip, &["a:tools"]);
        lead(&h).step(BRANCH).unwrap();
        assert_eq!(only(&h).state, RunState::Open);
        h.w().lack(&tip, true);
        for _ in 0..3 {
            on(&h, "b").step(BRANCH).unwrap();
        }
        assert_eq!(h.w().started(), std::slice::from_ref(&tip));
        let run = only(&h);
        assert_eq!(run.holder(), Some("b"));
        assert!(run.state.done(), "{run:?}");
        lead(&h).step(BRANCH).unwrap();
        assert_eq!(
            answer(&h, &tip, &["a:tools"]).checks[0].state,
            Stands::Passed
        );
    }

    /// `note_declined`: a host that lacks what the run asks says so on it.
    #[test]
    fn a_host_that_turns_an_asked_run_down_says_so_on_it() {
        let h = signed("\n[executor]\ndocker = true\n");
        h.w().be_host("b");
        h.w().engine_unmet(Some("no engine answers"));
        ask(&h, &h.tip(), &["a:tools"]);
        lead(&h).step(BRANCH).unwrap();
        on(&h, "b").step(BRANCH).unwrap();
        let run = only(&h);
        assert_eq!(run.state, RunState::Open);
        assert_eq!(
            run.declined.get("b").map(String::as_str),
            Some("no engine answers")
        );
    }

    /// `perform_dispatches`: a pool's claim on an asked run, written by a
    /// step that stopped, is given to the pool once by the next.
    #[test]
    fn an_asked_run_is_claimed_for_a_pool_before_its_job_is_dispatched() {
        let h = pooled();
        ask(&h, &h.tip(), &["a:tools"]);
        h.w().crash(Crash::BeforeDispatch);
        assert!(lead(&h).step(BRANCH).is_err(), "the step stopped");
        let claim = only(&h).claim.expect("the pool's claim, written");
        assert!(claim.by.starts_with("pool/forge/"), "{claim:?}");
        assert!(h.w().launches().is_empty());
        for _ in 0..3 {
            lead(&h).step(BRANCH).unwrap();
        }
        let launches = h.w().launches();
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].claim, claim.by);
        assert!(only(&h).claim.unwrap().dispatched.is_some());
    }

    /// run-outcome's "A check asked for at an old revision" and "The queue's
    /// own wait": an asked run that could not start holds the pool's asked
    /// runs alone, and a combination's holds the asked runs of its system
    /// too.
    #[test]
    fn an_asked_run_that_could_not_start_holds_no_combination() {
        let failed = StartFailed {
            step: StartFailed::EQUIP.into(),
            words: "proto install: could not be run".into(),
        };
        let could_not = |h: &Harness, claim: &str| {
            let read = JobRead {
                start: JobStart::Failed(&failed),
                signature: None,
                ..JobRead::default()
            };
            let uncounted = Unsigned::Uncounted;
            assert!(on(h, "a")
                .end_read(BRANCH, claim, &[], &[], "no outcome", uncounted, read)
                .unwrap());
        };
        let revisions = |h: &Harness| -> Vec<Rev> {
            let launches = h.w().launches();
            launches.into_iter().map(|l| l.combination).collect()
        };
        let submitted = |h: &Harness, place: &str, file: &str| {
            h.w().hold_runs(true);
            h.work(place, place, &[(file, Some("two"))]);
            h.submit(place);
        };
        let combination = |h: &Harness, n: usize| h.doc().candidates[n].revision.clone();

        let h = pooled();
        let tip = h.tip();
        ask(&h, &tip, &["a:tools"]);
        lead(&h).step(BRANCH).unwrap();
        submitted(&h, "unit/a", "a/lib");
        lead(&h).step(BRANCH).unwrap();
        let mut given = vec![tip.clone(), combination(&h, 0)];
        assert_eq!(revisions(&h), given);
        could_not(&h, &h.w().launches()[0].claim);
        assert!(h.doc().start_failures[0].asked);
        submitted(&h, "unit/b", "b/lib");
        lead(&h).step(BRANCH).unwrap();
        given.push(combination(&h, 1));
        assert_eq!(revisions(&h), given, "the queue's run, and no asked one");
        h.pass_waits();
        lead(&h).step(BRANCH).unwrap();
        given.push(tip);
        assert_eq!(revisions(&h), given);

        let h = pooled();
        let tip = h.tip();
        submitted(&h, "unit/a", "a/lib");
        lead(&h).step(BRANCH).unwrap();
        let combination = combination(&h, 0);
        could_not(&h, &h.w().launches()[0].claim);
        ask(&h, &tip, &["a:tools"]);
        for _ in 0..2 {
            lead(&h).step(BRANCH).unwrap();
        }
        assert_eq!(revisions(&h), std::slice::from_ref(&combination));
        h.pass_waits();
        lead(&h).step(BRANCH).unwrap();
        assert_eq!(revisions(&h)[1..], [combination, tip]);
    }

    /// `start_claimed` and `end_claimed`: a pool's job starts the asked run
    /// under its claim, and what it signed ends it.
    #[test]
    fn a_pools_job_starts_and_ends_an_asked_run() {
        let h = pooled();
        h.w().hold_runs(true);
        let tip = h.tip();
        ask(&h, &tip, &["#e2e"]);
        lead(&h).step(BRANCH).unwrap();
        let claim = only(&h).claim.unwrap().by;
        h.w().be_host("pool-machine");
        let started = h
            .sluice()
            .start_claimed(BRANCH, &claim, &mut Vec::new())
            .unwrap();
        assert!(matches!(started, Some(Started::Running(_))), "{started:?}");
        assert_eq!(h.w().started(), std::slice::from_ref(&tip));

        let signed = |check: &str, outcome| SignedResult {
            check: check.into(),
            outcome,
            replayed: false,
        };
        let ended = on(&h, "a")
            .end_claimed(
                BRANCH,
                &claim,
                &[
                    signed("a:e2e", Outcome::Pass),
                    signed("b:e2e", Outcome::Fail),
                ],
                &[],
                "",
                Unsigned::Uncounted,
            )
            .unwrap();
        assert!(ended);
        let answer = answer(&h, &tip, &["#e2e"]);
        assert_eq!(answer.checks[0].state, Stands::Failed);
        let run = &answer.checks[0].runs[0];
        assert_eq!(run.pool.as_deref(), Some("forge"));
        let failed: Vec<&str> = run.failed.iter().map(|f| f.task.as_str()).collect();
        assert_eq!(failed, ["b:e2e"]);
    }
}
