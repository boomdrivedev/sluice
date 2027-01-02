//! A run that asks for a container engine, on a host whose engine does
//! not answer: the host claims none of the branch's runs and says why in
//! its state, the run waits for a host whose engine answers, and one no
//! host takes is not passed at its time limit
//! (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`).

use crate::stored;
use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::records::{Event, RunState, State, SystemRun};
use sluice_core::{Peer, Sluice, Started};

/// The host a sluice over the fakes is, as its records name it.
const HOST: &str = "this-host";

/// What the fake's look at a host with no engine says.
const NO_ENGINE: &str = "no container engine answers: no socket at /var/run/docker.sock";

/// The bolt policy, its runs asking for the container engine.
fn docker() -> String {
    policy(false, "fail", 4) + "\n[executor]\ndocker = true\n"
}

/// The runs of the branch's candidates.
fn runs(h: &Harness) -> Vec<SystemRun> {
    h.doc()
        .candidates
        .iter()
        .flat_map(|c| c.runs.clone())
        .collect()
}

/// Each `Declined` line of the branch's log: `(host, why)`.
fn declined(h: &Harness) -> Vec<(String, String)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Declined { host, why, .. } => Some((host, why)),
            _ => None,
        })
        .collect()
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// host whose engine does not answer claims no run that asks for one, looks
/// again once a round where it would claim a run, and claims the run once its
/// engine answers.
#[test]
fn a_host_whose_engine_does_not_answer_claims_no_run_that_asks_for_one() {
    let h = Harness::new(&docker());
    h.w().engine_unmet(Some(NO_ENGINE));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..4 {
        h.step();
    }
    assert!(h.w().made_places().is_empty(), "no checkout is made");
    assert!(h.w().requests().is_empty(), "nothing starts");
    assert!(h.w().results_log().is_empty(), "nothing is recorded");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    let r = runs(&h);
    assert_eq!(r.len(), 1);
    assert_eq!(
        (r[0].state, r[0].holder().map(str::to_string)),
        (RunState::Open, None)
    );
    assert_ne!(h.sub(one).state, State::Failed);
    // Once a round, and only where a run would be claimed.
    assert_eq!(h.w().engine_looks().len(), 4);

    h.w().engine_unmet(None);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// branch that asks for no engine is claimed, and no engine is looked at.
#[test]
fn a_branch_that_asks_no_engine_is_claimed_and_never_looked_at() {
    let h = Harness::bolt();
    h.w().engine_unmet(Some(NO_ENGINE));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h.w().engine_looks().is_empty(), "the host is never asked");
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// host says once for each reason why it turns a run down, in the log and the
/// run's record, and its claim clears its entry.
#[test]
fn a_host_says_once_for_each_reason_and_its_claim_clears_it() {
    let h = Harness::new(&docker());
    h.w().hold_runs(true);
    h.w().engine_unmet(Some(NO_ENGINE));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    for _ in 0..10 {
        h.step();
    }
    let me = HOST.to_string();
    assert_eq!(declined(&h), [(me.clone(), stored(NO_ENGINE))]);
    assert_eq!(
        runs(&h)[0].declined.clone().into_iter().collect::<Vec<_>>(),
        [(me.clone(), stored(NO_ENGINE))]
    );

    let refused = "/var/run/docker.sock refused the connection";
    h.w().engine_unmet(Some(refused));
    h.step();
    h.step();
    assert_eq!(
        declined(&h),
        [
            (me.clone(), stored(NO_ENGINE)),
            (me.clone(), stored(refused))
        ]
    );
    assert_eq!(
        runs(&h)[0].declined.get(&me).map(String::as_str),
        Some(stored(refused).as_str())
    );

    h.w().engine_unmet(None);
    h.step();
    let r = &runs(&h)[0];
    assert_eq!(r.state, RunState::Running);
    assert!(r.declined.is_empty(), "its claim clears its entry");
}

/// A run's record from before `declined` reads as one no host turned
/// down, and one no host turned down is written without it.
#[test]
fn a_run_recorded_without_declined_reads_as_before() {
    let r: SystemRun = serde_json::from_value(serde_json::json!({
        "checks": ["a:test"], "state": "open"
    }))
    .unwrap();
    assert!(r.declined.is_empty());
    let back = serde_json::to_value(&r).unwrap();
    assert!(back.get("declined").is_none(), "{back}");
}

/// The bolt policy with its records on `origin`, one system, trusting the
/// signer `box` and a forge pool.
fn with_pool() -> Harness {
    let p = docker().replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// The bolt policy with its records on `origin`, trusting the signer `box`.
fn peers() -> Harness {
    let p = docker().replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// The instance that keeps the branch, `lead`, signing as `box`, which the
/// branch accepts, with no room of its own, so other hosts and pools take
/// the runs.
fn keeper<'a>(h: &'a Harness) -> Sluice<'a> {
    let s = on(h, "lead", Some("box"));
    h.w().no_room();
    s
}
/// Instance `name` on its own host, signing as `signer` or as no one.
fn on<'a>(h: &'a Harness, name: &str, signer: Option<&str>) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: signer.map(str::to_string),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// Each claim in the branch's log, by host.
fn claims(h: &Harness) -> Vec<String> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Claimed { host, .. } => Some(host),
            _ => None,
        })
        .collect()
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`,
/// `a-run-is-taken-only-by-a-written-claim`: a host whose engine answers
/// takes the run that another turned down.
#[test]
fn a_host_whose_engine_answers_takes_the_run_another_turned_down() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    // A lead with no room of its own opens the run.
    keeper(&h).step(BRANCH).unwrap();
    h.w().be_host("a");
    h.w().engine_unmet(Some(NO_ENGINE));
    for _ in 0..3 {
        on(&h, "a", Some("box")).step(BRANCH).unwrap();
    }
    assert!(claims(&h).is_empty());
    assert_eq!(declined(&h), [("a".to_string(), stored(NO_ENGINE))]);
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    on(&h, "a", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b"]);
    assert_eq!(h.w().requests().len(), 1);
    let r = &runs(&h)[0];
    assert_eq!((r.holder(), r.state), (Some("b"), RunState::Running));
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room`,
/// `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a lead whose
/// engine does not answer offers the run to a live host that may take it, and
/// to the pool where none is live, rather than counting itself.
#[test]
fn a_lead_without_an_engine_leaves_the_run_to_a_live_host_or_the_pool() {
    let h = with_pool();
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.w().engine_unmet(Some(NO_ENGINE));
    on(&h, "lead", Some("box")).step(BRANCH).unwrap();
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(&h, "lead", Some("box")).step(BRANCH).unwrap();
    assert!(h.w().launches().is_empty(), "b has room for it");
    assert!(claims(&h).is_empty(), "the lead claims nothing");
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b"]);

    // With no other host live, the pool takes it.
    let h = with_pool();
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.w().engine_unmet(Some(NO_ENGINE));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(&h, "lead", Some("box")).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1);
    assert!(claims(&h).iter().all(|c| c.starts_with("pool/")));
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// run that no host takes for want of an engine is not passed at its time
/// limit, and nobody is blamed.
#[test]
fn a_run_no_host_takes_for_its_engine_is_not_passed_at_its_time_limit() {
    let h = Harness::new(&docker().replace("timeout = \"20m\"", "timeout = \"30m\""));
    h.w().engine_unmet(Some(NO_ENGINE));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    h.w().advance(chrono::Duration::minutes(29));
    h.step();
    let waited = format!(
        "no host that could run its tests as its policy asks took them: {HOST}: {}",
        stored(NO_ENGINE)
    );
    assert!(!not_passed_for(&h, &waited), "within its time limit");
    h.w().advance(chrono::Duration::minutes(2));
    h.settle();
    // Not passed, nobody blamed, no check failed, each check naming the
    // host that turned it down and why.
    assert!(not_passed_for(&h, &waited), "{:?}", h.events());
    let sub = h.sub(one);
    assert_ne!(sub.state, State::Failed);
    assert!(sub.failed.is_empty(), "{:?}", sub.failed);
    assert!(!h.events().iter().any(|e| matches!(e, Event::Blamed { .. })));
    assert!(h.w().requests().is_empty(), "nothing ever ran");
    assert!(
        h.delivered_to("agent-a").is_empty(),
        "nobody is told of a blame"
    );
    assert!(h.w().results_log().is_empty());
}

/// Whether the branch's log says a run of a combination ended at the time
/// limit for `why`, and the combination was read not passed.
fn not_passed_for(h: &Harness, why: &str) -> bool {
    let events = h.events();
    events
        .iter()
        .any(|e| matches!(e, Event::Ended { why: Some(w), .. } if w == why))
        && events
            .iter()
            .any(|e| matches!(e, Event::Result { result, failed, .. } if result == "not passed" && failed.is_empty()))
}

/// What the macOS sandbox's look says of a memory limit.
const SANDBOX_MEMORY: &str =
    "[executor] memory = 4294967296 bytes: the sandbox executor on macOS cannot hold a memory limit";

/// What the open executor's look says of a memory limit.
const OPEN_MEMORY: &str =
    "[executor] memory = 4294967296 bytes: the open executor cannot hold a memory limit";

/// The bolt policy with `[executor]` holding `table`.
fn executor(table: &str) -> String {
    policy(false, "fail", 4) + "\n[executor]\n" + table
}

/// What the branch's view says its combinations under test wait for,
/// by host.
fn waiting(h: &Harness) -> Vec<(String, String)> {
    h.sluice()
        .branch_view_of(BRANCH)
        .unwrap()
        .candidates
        .into_iter()
        .flat_map(|c| c.waiting)
        .collect()
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`: a host
/// whose executor cannot hold the policy's limits claims none of its runs,
/// and says why, naming the limit.
#[test]
fn a_host_whose_executor_cannot_hold_the_limits_claims_none_and_says_why() {
    let h = Harness::new(&executor("kind = \"sandbox\"\nmemory = \"4G\"\n"));
    h.w().memory_unmet(Some(SANDBOX_MEMORY));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..4 {
        h.step();
    }
    assert!(claims(&h).is_empty(), "nothing is claimed");
    assert!(h.w().made_places().is_empty(), "no checkout is made");
    assert!(h.w().requests().is_empty(), "nothing starts");
    assert!(h.w().results_log().is_empty(), "nothing is recorded");
    assert!(h.w().engine_looks().is_empty(), "no engine is looked for");
    assert_eq!(
        declined(&h),
        [(HOST.to_string(), SANDBOX_MEMORY.to_string())]
    );
    let r = &runs(&h)[0];
    assert_eq!(
        (r.state, r.holder().map(str::to_string)),
        (RunState::Open, None)
    );
    assert_ne!(h.sub(one).state, State::Failed);
    assert_eq!(
        waiting(&h),
        [(HOST.to_string(), SANDBOX_MEMORY.to_string())],
        "status says what the combination waits for"
    );
}

/// satisfies: `a-check-never-reaches-a-credential-of-its-host`: a host that
/// cannot keep its credentials from a run claims none, whatever the policy
/// asks, and says why once, which the submission's status reads. Nothing is
/// recorded and nobody is blamed, and the work lands once the host can.
#[test]
fn a_host_that_cannot_hold_a_run_claims_none_and_says_why_once() {
    let why = "`bwrap` is missing from sluice's PATH";
    let h = Harness::bolt();
    h.w().unheld(Some(why));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..4 {
        h.step();
    }
    assert!(claims(&h).is_empty(), "nothing is claimed");
    assert!(h.w().made_places().is_empty(), "no checkout is made");
    assert!(h.w().requests().is_empty(), "nothing starts");
    assert!(h.w().results_log().is_empty(), "nothing is recorded");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    assert_ne!(h.sub(one).state, State::Failed);
    let said = [(HOST.to_string(), why.to_string())];
    assert_eq!(declined(&h), said, "said once in four rounds");
    assert_eq!(waiting(&h), said, "status says what it waits for");

    h.w().unheld(None);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// What a host that cannot keep its credentials from a run says of it.
const UNHELD: &str = "this computer cannot keep its credentials from the checks, so it runs none";

/// What the only host of `h`'s branch is said to lack for its submission,
/// after rounds in which that host turned the run down for `UNHELD`.
fn turned_down_for_good(h: &Harness) -> Option<String> {
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.w().be_host("a");
    h.w().unheld(Some(UNHELD));
    let a = on(h, "a", Some("box"));
    assert_eq!(a.no_host_can_run(BRANCH, one).unwrap(), None, "not tried");
    for _ in 0..2 {
        a.step(BRANCH).unwrap();
    }
    a.no_host_can_run(BRANCH, one)
        .unwrap()
        .map(|n| n.to_string())
}

/// satisfies: `a-check-never-reaches-a-credential-of-its-host`: where the one
/// host that may take a run cannot keep its credentials from it, no waiting
/// brings the submission its result, nor one behind it, and the host says so
/// until it is mended. Mended, with no room, it is waited for again, whatever
/// the records still say of it.
#[test]
fn a_run_that_its_one_host_can_not_hold_is_said_to_have_no_host() {
    let h = Harness::new(&policy(false, "fail", 1));
    h.w().unheld(Some(UNHELD));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let (one, two) = (h.submit("unit/a"), h.submit("unit/b"));
    let said = |id| {
        let no_host = h.sluice().no_host_can_run(BRANCH, id).unwrap();
        no_host.map(|n| n.to_string())
    };
    assert_eq!(said(one), None, "nothing was tried yet");
    h.step();
    h.step();
    let lacks = Some(format!("{HOST}: {UNHELD}"));
    assert_eq!([said(one), said(two)], [lacks.clone(), lacks]);
    assert_ne!(h.sub(one).state, State::Failed);

    h.w().unheld(None);
    h.w().no_room();
    h.step();
    assert!(!declined(&h).is_empty(), "the records still say it");
    assert_eq!([said(one), said(two)], [None, None], "a full host");
    h.w().has_room();
    h.settle();
    assert_eq!(h.sub(two).state, State::Landed);
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`: a
/// host whose engine does not answer is waited for, since the engine can be
/// started; one whose executor cannot hold a limit is not.
#[test]
fn a_host_with_no_engine_is_waited_for_and_one_that_holds_no_limit_is_not() {
    let after = |h: &Harness| {
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let one = h.submit("unit/a");
        h.step();
        h.step();
        assert_eq!(declined(h).len(), 1);
        let no_host = h.sluice().no_host_can_run(BRANCH, one).unwrap();
        no_host.map(|n| n.to_string())
    };
    let h = Harness::new(&docker());
    h.w().engine_unmet(Some(NO_ENGINE));
    assert_eq!(after(&h), None);
    let h = Harness::new(&executor("memory = \"4G\"\n"));
    h.w().memory_unmet(Some(OPEN_MEMORY));
    assert_eq!(after(&h), Some(format!("{HOST}: {OPEN_MEMORY}")));
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`: on a
/// branch that hosts share, a run has no host only where the gate counts no
/// key but this host's. A key of another host, which may be asleep, a file of
/// keys, a pool and another host that signs with this one's key are waited
/// for.
#[test]
fn a_run_that_another_key_may_sign_is_waited_for() {
    let lacks = Some(format!("a: {UNHELD}"));
    assert_eq!(turned_down_for_good(&peers()), lacks);

    let shared = |trust: &str, box_key: &str, more: &str| {
        let p = policy(false, "fail", 4).replace(
            "trust = [\"open\", \"sandbox\", \"container\"]\n",
            &format!("trust = [{trust}]\nremote = \"origin\"\n"),
        ) + &format!("\n[signers.box]\nssh = \"{box_key}\"\n{more}");
        let h = Harness::new(&p);
        h.w().signs_as("box");
        h
    };
    let key = "box ssh-ed25519 AAAA";
    let other = "\n[signers.other]\nssh = \"other ssh-ed25519 BBBB\"\n";
    let h = shared("\"box\"", key, other);
    assert_eq!(turned_down_for_good(&h), lacks, "a key it does not trust");
    let h = shared("\"box\", \"other\"", key, other);
    assert_eq!(turned_down_for_good(&h), None, "a key of another host");
    let h = shared("\"box\"", ".config/keys", "");
    assert_eq!(turned_down_for_good(&h), None, "a file of keys");
    let pool = "\n[pools.macs]\nhosts = {}\nsigner = \"box\"\n";
    let h = shared("\"box\"", key, pool);
    assert_eq!(turned_down_for_good(&h), None, "a pool of hosts");
    let h = shared("\"box\"", key, "");
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(turned_down_for_good(&h), None, "a host with the same key");
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`,
/// `a-run-is-taken-only-by-a-written-claim`: a host whose executor holds the
/// limits takes the run that another turned down.
#[test]
fn a_host_whose_executor_holds_the_limits_takes_the_run_another_turned_down() {
    let p = executor("memory = \"4G\"\n").replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    h.w().be_host("a");
    h.w().memory_unmet(Some(SANDBOX_MEMORY));
    for _ in 0..3 {
        on(&h, "a", Some("box")).step(BRANCH).unwrap();
    }
    assert!(claims(&h).is_empty());
    assert_eq!(
        declined(&h),
        [("a".to_string(), SANDBOX_MEMORY.to_string())]
    );
    h.w().be_host("b");
    h.w().holds_memory();
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    on(&h, "a", Some("box")).step(BRANCH).unwrap();
    assert_eq!(
        claims(&h),
        ["b"],
        "the host that can claims it, and a nothing"
    );
    let r = &runs(&h)[0];
    assert_eq!((r.holder(), r.state), (Some("b"), RunState::Running));
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`: a host
/// claims a branch whose limits its executor holds, and looks at no engine.
#[test]
fn a_host_claims_a_branch_whose_limits_its_executor_holds() {
    let h = Harness::new(&executor("network = \"allowed\"\n"));
    h.w().memory_unmet(Some(OPEN_MEMORY));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(declined(&h).is_empty());
    assert!(h.w().engine_looks().is_empty());
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`: a branch
/// whose limits the host cannot hold ends no round, and another branch of the
/// host lands.
#[test]
fn a_branch_whose_limits_the_host_cannot_hold_ends_no_round() {
    let h = Harness::new(&executor("memory = \"4G\"\n"));
    h.w().memory_unmet(Some(OPEN_MEMORY));
    let other = "bolt/y";
    h.w().init(
        other,
        &[
            (".config/sluice.toml", &policy(false, "fail", 4)),
            ("a/lib", "a1"),
        ],
    );
    h.work("unit/x", "agent-x", &[("a/lib", Some("x"))]);
    let x = h.submit("unit/x");
    let head = h.w().work(&h.w().tip(other), &[("a/lib", Some("y"))]);
    h.w().session("unit/y", "agent-y", &head);
    let s = h.sluice();
    let y = s
        .submit(&sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/y".into()),
            branch: other.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id;
    for _ in 0..4 {
        s.step(BRANCH)
            .expect("the round of the branch it cannot run ends well");
        s.step(other).unwrap();
    }
    assert_eq!(s.state(y).unwrap().unwrap().state, State::Landed);
    assert_ne!(h.sub(x).state, State::Landed);
    assert_eq!(declined(&h), [(HOST.to_string(), OPEN_MEMORY.to_string())]);
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`: a run
/// whose limit no host can hold is not passed at its time limit, and nobody
/// is blamed.
#[test]
fn a_run_no_host_can_hold_the_limit_of_is_not_passed_at_its_time_limit() {
    let h = Harness::new(
        &executor("memory = \"4G\"\n").replace("timeout = \"20m\"", "timeout = \"30m\""),
    );
    h.w().memory_unmet(Some(OPEN_MEMORY));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    h.w().advance(chrono::Duration::minutes(29));
    h.step();
    let waited = format!(
        "no host that could run its tests as its policy asks took them: {HOST}: {OPEN_MEMORY}"
    );
    assert!(!not_passed_for(&h, &waited), "within its time limit");
    h.w().advance(chrono::Duration::minutes(2));
    h.settle();
    // Not passed, nobody blamed, no check failed.
    assert!(not_passed_for(&h, &waited), "{:?}", h.events());
    let sub = h.sub(one);
    assert_ne!(sub.state, State::Failed);
    assert!(sub.failed.is_empty(), "{:?}", sub.failed);
    assert!(h.w().requests().is_empty(), "nothing ever ran");
    assert!(h.delivered_to("agent-a").is_empty());
}

/// The checks each run that left checks not run named, with why, in
/// order.
fn not_run(h: &Harness) -> Vec<Vec<(String, String)>> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Lost { not_run, .. } if !not_run.is_empty() => {
                Some(not_run.into_iter().map(|n| (n.task, n.reason)).collect())
            }
            _ => None,
        })
        .collect()
}

/// A run of `bolt/x` launched on the forge pool by a lead whose engine
/// does not answer, no other host live: the pool's claim.
fn launched(h: &Harness) -> String {
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.w().engine_unmet(Some(NO_ENGINE));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(h, "lead", Some("box")).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1);
    let claim = claims(h).pop().expect("the pool's claim");
    assert!(claim.starts_with("pool/forge/"), "{claim}");
    claim
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-run-whose-gate-never-started-blames-no-one`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: a pool's
/// job on a machine with no engine runs nothing, and its run ends with no
/// outcome, counts toward no runs in a row, and is kept as the machine's
/// failure to start, at its executor.
#[test]
fn a_pools_job_on_a_machine_with_no_engine_runs_nothing_and_counts_toward_nothing() {
    let h = with_pool();
    let claim = launched(&h);
    h.w().be_host("pool-machine");
    h.w().engine_unmet(Some(NO_ENGINE));
    let mut releases = Vec::new();
    let started = h
        .sluice()
        .start_claimed(BRANCH, &claim, &mut releases)
        .unwrap();
    let why = NO_ENGINE.to_string();
    let failed = sluice_seams::StartFailed {
        step: sluice_seams::StartFailed::EXECUTOR.into(),
        words: why.clone(),
    };
    let failed_so = failed.clone();
    assert_eq!(started, Some(Started::NotRun { why, failed }));
    // The job hands over how its start failed, and the lead writes it.
    let read = sluice_core::JobRead {
        start: sluice_core::JobStart::Failed(&failed_so),
        ..Default::default()
    };
    let uncounted = sluice_core::Unsigned::Uncounted;
    h.w().be_host("lead");
    assert!(on(&h, "lead", Some("box"))
        .end_read(BRANCH, &claim, &[], &[], "no outcome", uncounted, read)
        .unwrap());
    assert!(h.w().made_places().is_empty(), "no checkout is made");
    assert!(h.w().requests().is_empty(), "nothing starts");
    assert!(h.w().results_log().is_empty(), "nothing under any key");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    assert_eq!(
        not_run(&h),
        [vec![("#gate".to_string(), stored(NO_ENGINE))]]
    );
    assert_eq!(
        h.doc().candidates[0].not_run_runs,
        0,
        "it counts toward nothing"
    );
    let failures = h.doc().start_failures;
    assert_eq!(
        failures
            .iter()
            .map(|f| (f.step.as_str(), f.words.as_str()))
            .collect::<Vec<_>>(),
        [("executor", stored(NO_ENGINE).as_str())]
    );
    // The run ends with no outcome, its follow-up the lead's to open.
    let r = &runs(&h)[0];
    assert_eq!(
        (r.state, r.holder().map(str::to_string)),
        (RunState::Closed, Some(claim.clone()))
    );
    assert!(r
        .ended
        .as_ref()
        .is_some_and(|e| e.why.as_deref() == Some(stored(NO_ENGINE).as_str())));

    // Nothing of the claim waits to start any more.
    let again = h.sluice().start_claimed(BRANCH, &claim, &mut releases);
    assert_eq!(again.unwrap(), None);
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a
/// pool's job on a machine whose engine answers starts its tests.
#[test]
fn a_pools_job_on_a_machine_whose_engine_answers_starts_its_tests() {
    let h = with_pool();
    let claim = launched(&h);
    h.w().be_host("pool-machine");
    let mut releases = Vec::new();
    let started = h
        .sluice()
        .start_claimed(BRANCH, &claim, &mut releases)
        .unwrap();
    assert!(matches!(started, Some(Started::Running(_))), "{started:?}");
    assert_eq!(h.w().requests().len(), 1);
    let r = &runs(&h)[0];
    assert_eq!(
        (r.state, r.holder()),
        (RunState::Running, Some(claim.as_str()))
    );
    assert!(not_run(&h).is_empty());
}

/// satisfies: `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a run claimed in one round
/// reads the host again at its start, and where the engine went between, it
/// ends with no outcome and its follow-up is open.
#[test]
fn a_run_claimed_in_one_round_reads_the_host_again_at_its_start() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    // Host a claims the run and makes its checkout, and its round ends
    // before the tests start.
    h.w().unanswer_starts(1);
    assert!(on(&h, "a", Some("box")).step(BRANCH).is_err());
    let r = &runs(&h)[0];
    assert_eq!((r.state, r.holder()), (RunState::Claimed, Some("a")));
    assert_eq!(h.w().made_places().len(), 1);

    h.w().engine_unmet(Some(NO_ENGINE));
    on(&h, "a", Some("box")).step(BRANCH).unwrap();
    assert_eq!(h.w().made_places().len(), 1, "no checkout is made");
    assert!(h.w().live_places().is_empty(), "the one left is released");
    assert!(h.w().requests().is_empty());
    assert_eq!(
        not_run(&h),
        [vec![("#gate".to_string(), stored(NO_ENGINE))]]
    );
    // The run ends with no outcome, and the lead opens its follow-up, which
    // no host holds.
    let r = &runs(&h)[0];
    assert_eq!(r.state, RunState::Closed);
    assert!(r
        .ended
        .as_ref()
        .is_some_and(|e| e.why.as_deref() == Some(stored(NO_ENGINE).as_str())));
    keeper(&h).step(BRANCH).unwrap();
    let follow = &runs(&h)[1];
    assert_eq!(
        (follow.state, follow.holder(), follow.follows),
        (RunState::Open, None, Some(0))
    );
}

/// The results log, as the fake keeps it.
fn results(h: &Harness) -> Vec<sluice_core::records::ResultLine> {
    sluice_core::records::parse_lines(h.w().results_log().as_bytes()).unwrap()
}

/// satisfies: `a-task-that-failed-a-check-fails-it-under-its-own-key`,
/// `a-run-that-needs-an-engine-goes-only-to-a-host-with-one`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: where the engine went
/// after a run, a check that a task it depends on failed has no outcome, and
/// nobody is blamed.
#[test]
fn an_engine_gone_leaves_a_check_failed_by_a_dependency_unjudged() {
    const GONE: &str = "no container engine answers: /var/run/docker.sock refused the connection";
    let h = Harness::new(&docker().replace(
        "require = [\"#gate\"]",
        "require = [\"root:integration\", \"b:test\"]",
    ));
    h.w().task("api:integration", "a/");
    h.w().task("root:integration", "r/");
    h.f.tests.depends_on("root:integration", "api:integration");
    h.w().hold_runs(true);
    h.fails_with("api:integration", "a/lib", "broken");
    h.work(
        "unit/a",
        "agent-a",
        &[("a/lib", Some("broken")), ("b/lib", Some("b2"))],
    );
    let one = h.submit("unit/a");
    h.step();
    assert_eq!(h.w().started().len(), 1);
    h.w().engine_unmet(Some(GONE));
    h.w().complete_all();
    h.step();
    assert_eq!(
        not_run(&h),
        [vec![(
            "root:integration".to_string(),
            stored(&format!("after the run, {GONE}"))
        )]]
    );
    let lines = results(&h);
    assert!(
        lines.iter().all(|r| r.task != "api:integration"),
        "{lines:?}"
    );
    assert!(lines.iter().all(|r| r.task != "root:integration"));
    assert!(lines
        .iter()
        .any(|r| r.task == "b:test" && r.outcome == sluice_seams::Outcome::Pass));
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
}
