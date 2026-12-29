//! A run whose tests could not be started: recorded with why, its
//! checkout released, nothing under any key and nobody blamed, ended with
//! no outcome and followed up by a run open to any host. Its gate never
//! started, so it counts toward no runs in a row, however many times it is
//! tried, and it is kept as the queue's own fault for its host, with the
//! step that failed and its words
//! (`a-check-the-run-did-not-judge-has-no-outcome`,
//! `a-run-whose-gate-never-started-blames-no-one`,
//! `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`). A run
//! whose checkout could not be made never began, and counts toward
//! nothing; a claimed run's checkout is made at its combination, fetched
//! first where the host lacks it
//! (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).

use crate::stored;
use std::time::Duration;

use serde_json::{from_value, json};
use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Event, RunState, StartFailure, State, SystemRun, SETTINGS_CHECK};
use sluice_core::{JobRead, JobStart, Peer, Requester, Sluice, Started, SubmitRefusal, Unsigned};
use sluice_events::Event as Said;
use sluice_seams::{Job, StartFailed, State as _};

/// What a toolchain that fails to enter says.
const TOOLCHAIN: &str =
    "[tests] toolchain nix develop exited exit status: 1: error: flake.lock is not up to date";

/// What a `[tests] not_run` exit says of a check that could not run.
const NOT_RUN: &str = "exited 77, which [tests] not_run names: it could not run here";

/// A start's reason for `words`.
fn could_not_start(words: &str) -> String {
    format!("could not start: {words}")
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

/// The runs of the branch's candidates.
fn runs(h: &Harness) -> Vec<SystemRun> {
    h.doc()
        .candidates
        .iter()
        .flat_map(|c| c.runs.clone())
        .collect()
}

/// How many runs in a row of the branch's one candidate left checks not
/// run.
fn in_a_row(h: &Harness) -> u32 {
    h.doc().candidates[0].not_run_runs
}

/// The gate's one entry, not run for `why`.
fn gate_not_run(why: &str) -> Vec<(String, String)> {
    vec![("#gate".to_string(), why.to_string())]
}

/// Whether `r` ended with no outcome for `check`, for `why`, nothing of it
/// left to do: what a run that never ran comes to.
fn ended_with_none(r: &SystemRun, check: &str, why: &str) -> bool {
    use sluice_core::records::CheckOutcome;
    r.state == RunState::Closed
        && r.ended
            .as_ref()
            .is_some_and(|e| e.outcomes.get(check) == Some(&CheckOutcome::None { why: why.into() }))
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a run whose
/// toolchain fails to enter is recorded with its words, its checkout
/// released, and its follow-up holds its checks.
#[test]
fn a_run_whose_toolchain_fails_to_enter_is_recorded_with_its_words() {
    let h = Harness::bolt();
    h.w().start_fails(Some(TOOLCHAIN));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    assert_eq!(not_run(&h), [gate_not_run(&could_not_start(TOOLCHAIN))]);
    assert_eq!(h.w().made_places().len(), 1, "its checkout was made");
    assert!(h.w().live_places().is_empty(), "and released");
    assert!(h.w().results_log().is_empty(), "nothing under any key");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    assert_ne!(h.sub(one).state, State::Failed);
    let r = &runs(&h)[0];
    assert!(
        ended_with_none(r, "#gate", &could_not_start(TOOLCHAIN)),
        "{r:?}"
    );
    // Released once its end was written, then closed.
    assert_eq!(r.state, RunState::Closed);
    assert!(h.doc().release.is_empty(), "nothing left to release");
    // Its follow-up, open to any host, holds its checks.
    h.pass_waits();
    h.step();
    let follow = &runs(&h)[1];
    assert_eq!(
        (follow.follows, follow.checks.as_slice()),
        (Some(0), &["#gate".to_string()][..])
    );

    h.w().start_fails(None);
    h.pass_waits();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a run whose
/// checkout cannot be made never began: its record says why, and it counts
/// toward nothing.
#[test]
fn a_run_whose_checkout_cannot_be_made_is_recorded_with_why() {
    let h = Harness::bolt();
    let words = "no room left on the device";
    h.w().checkout_fails(Some(words));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    assert_eq!(not_run(&h), [gate_not_run(&could_not_start(words))]);
    assert!(h.w().made_places().is_empty(), "no checkout was made");
    assert!(h.w().requests().is_empty(), "nothing started");
    assert!(h.w().results_log().is_empty());
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    assert_ne!(h.sub(one).state, State::Failed);
    let r = &runs(&h)[0];
    assert!(
        ended_with_none(r, "#gate", &could_not_start(words)),
        "{r:?}"
    );
    assert_eq!(r.place, None);
    let lost = r.lost.as_ref().expect("its record says why");
    assert_eq!(lost.not_run[0].reason, could_not_start(words));
    assert_eq!(in_a_row(&h), 0, "it counts toward nothing");

    h.w().checkout_fails(None);
    h.pass_waits();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: checkouts
/// that cannot be made, run after run, blame no one and count toward no runs
/// in a row.
#[test]
fn checkouts_that_cannot_be_made_run_after_run_blame_no_one() {
    let h = Harness::bolt();
    let words = "fatal: invalid reference: 05b3ce00";
    h.w().checkout_fails(Some(words));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..5 {
        h.step();
        h.pass_waits();
    }
    assert_eq!(not_run(&h).len(), 5, "each run that never began says why");
    assert_eq!(in_a_row(&h), 0, "none counts toward the runs in a row");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    assert_ne!(h.sub(one).state, State::Failed);
    let all = runs(&h);
    assert_eq!(all.len(), 5, "each a follow-up of the one before");
    assert!(all
        .iter()
        .all(|r| ended_with_none(r, "#gate", &could_not_start(words))));

    h.w().checkout_fails(None);
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().requests().len(), 1, "its tests ran once");
}

/// satisfies: `a-run-is-recorded-with-what-its-executor-enforced`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a run its executor turns
/// down at its start, as one that cannot hold a memory limit does, is
/// recorded with its words.
#[test]
fn a_run_its_executor_turns_down_at_its_start_is_recorded_with_its_words() {
    let h = Harness::new(&(policy(false, "fail", 4) + "\n[executor]\nmemory = \"4G\"\n"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    let refused = could_not_start("the open executor cannot hold a memory limit");
    assert_eq!(not_run(&h), [gate_not_run(&refused)]);
    assert!(h.w().live_places().is_empty());
    assert!(h.w().results_log().is_empty());
    assert!(h.w().delivered().is_empty());
    assert_ne!(h.sub(one).state, State::Failed);
}

/// The bolt policy with its records on `origin`, trusting the signer
/// `box`.
fn peers() -> Harness {
    let p = policy(false, "fail", 4).replace(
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

/// The bolt policy with its records on `origin`, its runs taken by the
/// signer `box` or launched on the forge's pool.
fn pool_policy() -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n"
}

/// A world under [`pool_policy`], its host signing as `box`.
fn with_pool() -> Harness {
    let h = Harness::new(&pool_policy());
    h.w().signs_as("box");
    h
}

/// A run of `bolt/x` launched on the forge's pool by a lead that signs as
/// no one the gate trusts, no other host live: the pool's claim, and the
/// candidate it holds.
fn launched(h: &Harness) -> (String, String, sluice_seams::Rev) {
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1);
    let claim = claims(h).pop().expect("the pool's claim");
    assert!(claim.starts_with("pool/forge/"), "{claim}");
    let c = h.doc().candidates[0].clone();
    (claim, c.id, c.revision)
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`,
/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a pool's job on a
/// machine that lacks the combination fetches it by its own ref and makes its
/// place at it.
#[test]
fn a_pools_job_makes_its_place_at_a_combination_only_the_remote_holds() {
    let h = with_pool();
    let (claim, id, combination) = launched(&h);
    h.w().be_host("pool-machine");
    h.w().lack(&combination, true);
    let mut releases = Vec::new();
    let started = h
        .sluice()
        .start_claimed(BRANCH, &claim, &mut releases)
        .unwrap();
    assert!(matches!(started, Some(Started::Running(_))), "{started:?}");
    assert_eq!(
        h.w().candidate_fetches(),
        [("pool-machine".to_string(), BRANCH.to_string(), id)],
        "the combination is fetched by its own ref"
    );
    let asked = h.w().requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].revision, combination, "its place is at it");
    let r = &runs(&h)[0];
    assert_eq!(
        (r.state, r.holder()),
        (RunState::Running, Some(claim.as_str()))
    );
    assert!(not_run(&h).is_empty());
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// a claimed run whose combination the remote no longer holds never began,
/// and the lead opens its follow-up.
#[test]
fn a_claimed_run_whose_combination_the_remote_no_longer_holds_never_began() {
    let h = with_pool();
    let (claim, id, combination) = launched(&h);
    h.f.state.unpublish_candidate(BRANCH, &id).unwrap();
    h.w().be_host("pool-machine");
    h.w().lack(&combination, true);
    let mut releases = Vec::new();
    let started = h
        .sluice()
        .start_claimed(BRANCH, &claim, &mut releases)
        .unwrap();
    let why = match started {
        Some(Started::Unmade(why)) => why,
        other => panic!("started {other:?}"),
    };
    assert!(why.contains("invalid reference"), "{why}");
    assert!(h.w().requests().is_empty(), "nothing started");
    // The machine of a pool is no lead, so its word ends nothing. The lead
    // ends the run by what the job handed over.
    assert!(not_run(&h).is_empty());
    assert_eq!(runs(&h)[0].state, RunState::Claimed);
    let failed = StartFailed {
        step: StartFailed::CHECKOUT.into(),
        words: why.clone(),
    };
    let start = JobStart::Failed(&failed);
    ends(&h, &claim, start, Unsigned::Uncounted);
    let why = stored(&why);
    assert_eq!(not_run(&h), [gate_not_run(&why)]);
    assert_eq!(in_a_row(&h), 0, "it counts toward nothing");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    let r = &runs(&h)[0];
    assert!(ended_with_none(r, "#gate", &why), "{r:?}");
    // The lead, whose own clone holds the combination that it formed, opens
    // its follow-up in its next round, and, no host being live, gives it a
    // claim of its own on the pool once that may be tried again.
    h.w().lack(&combination, false);
    h.pass_waits();
    keeper(&h).step(BRANCH).unwrap();
    let follow = &runs(&h)[1];
    assert_eq!(follow.follows, Some(0));
    assert!(follow.holder().is_some_and(|h| h != claim), "{follow:?}");
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one`: a pool that took
/// the start of a run and started no job for it, as one with no machine left
/// does, fails as a pool that refused the start. The run ends with the pool's
/// words, counts toward no runs in a row and blames nobody.
#[test]
fn a_pools_start_with_no_job_is_a_run_that_could_not_start() {
    let h = with_pool();
    let (claim, _, _) = launched(&h);
    let words = "AccountLimitExceededException: no more builds";
    let said = format!("the pool refused its start: {words}");
    let why = words.into();
    h.w().move_job(&claim, sluice_seams::Job::Unstarted { why });
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(not_run(&h), [gate_not_run(&said)]);
    assert_eq!(in_a_row(&h), 0, "it counts toward nothing");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    let r = &runs(&h)[0];
    assert!(ended_with_none(r, "#gate", &said), "{r:?}");
    let faults = h.doc().start_failures;
    assert_eq!(faults.len(), 1, "{faults:?}");
    let f = &faults[0];
    assert_eq!(
        (f.host.as_str(), f.step.as_str(), f.words.as_str()),
        ("pool/forge", "dispatch", words)
    );
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// a host that holds the combination fetches nothing more.
#[test]
fn a_host_that_holds_the_combination_fetches_nothing_more() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    on(&h, "a", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["a"]);
    assert_eq!(h.w().requests().len(), 1);
    assert!(h.w().candidate_fetches().is_empty());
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

/// satisfies: `a-run-is-taken-only-by-a-written-claim`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a run one signing host
/// could not start is followed up by a run that another host takes.
#[test]
fn a_run_one_signing_host_could_not_start_is_taken_by_another() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    // A lead with no room of its own opens the run.
    keeper(&h).step(BRANCH).unwrap();
    h.w().start_fails(Some(TOOLCHAIN));
    on(&h, "a", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["a"]);
    assert_eq!(not_run(&h), [gate_not_run(&could_not_start(TOOLCHAIN))]);
    let r = &runs(&h)[0];
    assert!(
        ended_with_none(r, "#gate", &could_not_start(TOOLCHAIN)),
        "{r:?}"
    );
    assert!(h.w().live_places().is_empty());

    // The lead opens its follow-up, which another host takes.
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(runs(&h)[1].holder(), None, "no host holds it");
    h.w().start_fails(None);
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["a", "b"]);
    let r = &runs(&h)[1];
    assert_eq!((r.state, r.holder()), (RunState::Running, Some("b")));
    assert_eq!(h.w().requests().len(), 1);
}

/// satisfies: `a-check-the-run-did-not-judge-has-no-outcome`: a run the host
/// had no room for at its start is recorded as nothing and counts toward no
/// runs in a row.
#[test]
fn a_run_refused_at_the_bound_is_recorded_as_nothing_and_counts_for_nothing() {
    let h = Harness::bolt();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.w().refuse_next_start();
    h.step();
    let r = &runs(&h)[0];
    assert!(
        ended_with_none(r, "#gate", "the host had no room for it"),
        "{r:?}"
    );
    assert!(not_run(&h).is_empty(), "no record of a run with no result");
    assert_eq!(in_a_row(&h), 0, "it counts toward nothing");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// Each `start-failed` line in the branch's log: its host, step and words.
fn start_failed_lines(h: &Harness) -> Vec<(String, String, String)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::StartFailed {
                host, step, words, ..
            } => Some((host, step, words)),
            _ => None,
        })
        .collect()
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one`,
/// `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`: an
/// equip that fails run after run, past the runs in a row, leaves every
/// submission waiting, blamed on none and told nothing, counted toward no
/// runs in a row; the queue's fault names equip and its words, logged once,
/// and ends when the host starts a run, after which both land.
#[test]
fn an_equip_that_fails_run_after_run_blames_no_one_and_names_equip() {
    let h = Harness::bolt();
    h.w().start_fails(Some(TOOLCHAIN));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let one = h.submit("unit/a");
    let two = h.submit("unit/b");
    // A round starts nothing after a start that failed, and the host waits
    // before it tries the branch again, so each round past a wait makes one
    // checkout.
    for _ in 0..=2 * sluice_core::step::NOT_RUN_BOUND {
        h.pass_waits();
        h.step();
    }
    for id in [one, two] {
        let sub = h.sub(id);
        assert_ne!(sub.state, State::Failed, "#{id}");
        assert!(sub.failed.is_empty(), "#{id}: {:?}", sub.failed);
    }
    assert!(h.w().delivered().is_empty(), "nobody is blamed or told");
    assert!(h.w().results_log().is_empty(), "nothing under any key");
    assert!(
        h.doc().candidates.iter().all(|c| c.not_run_runs == 0),
        "none counts toward the runs in a row"
    );
    assert!(
        h.w().made_places().len() > 2 * sluice_core::step::NOT_RUN_BOUND as usize,
        "tried past the runs in a row"
    );
    // Each round releases the checkout that the round before it left, so
    // only the last round's stands, for the next to release.
    let made = h.w().made_places();
    assert_eq!(
        h.w().live_places(),
        made[made.len() - 1..],
        "each checkout but the last released"
    );
    // The queue's own fault, its step and words.
    let failures = h.doc().start_failures;
    assert_eq!(failures.len(), 1, "{failures:?}");
    let f = &failures[0];
    assert_eq!((f.step.as_str(), f.words.as_str()), ("equip", TOOLCHAIN));
    assert_eq!(f.runs as usize, h.w().made_places().len());
    assert_eq!((f.system.as_deref(), f.asked), (None, false));
    assert_eq!(
        f.wait,
        Some(1800),
        "the longest wait, after {} runs",
        f.runs
    );
    assert_eq!(f.first.as_ref(), Some(&h.doc().candidates[0].revision));
    let lines = start_failed_lines(&h);
    assert_eq!(
        lines,
        [(f.host.clone(), "equip".to_string(), TOOLCHAIN.to_string())],
        "logged once"
    );

    h.w().start_fails(None);
    h.pass_waits();
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(two).state, State::Landed);
    assert!(h.doc().start_failures.is_empty(), "the fault ended");
    assert!(h.w().live_places().is_empty(), "each checkout released");
    let ended = h.events().into_iter().any(|e| {
        matches!(e, Event::StartedAgain { step, runs, .. }
            if step == "equip" && runs == failures[0].runs)
    });
    assert!(ended, "its end is logged");
}

/// satisfies: `a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`,
/// `a-check-the-run-did-not-judge-has-no-outcome`,
/// `a-run-whose-gate-never-started-blames-no-one`: starts that fail count
/// toward nothing beside checks that could not run, which count as before.
#[test]
fn starts_that_fail_count_toward_nothing_beside_checks_that_could_not_run() {
    let h = Harness::bolt();
    h.w().start_fails(Some(TOOLCHAIN));
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.step();
    assert_eq!(in_a_row(&h), 0, "a start that fails counts toward nothing");

    // The second run starts, and leaves its check not run.
    h.w().start_fails(None);
    h.pass_waits();
    h.w().cannot_run("a:test", Some(NOT_RUN));
    h.step();
    assert_eq!(h.w().requests().len(), 1);

    // Its report is read, and the third run's start fails.
    h.w().start_fails(Some(TOOLCHAIN));
    h.step();
    assert_eq!(in_a_row(&h), 1, "only the check that could not run counts");
    assert_eq!(
        not_run(&h),
        [
            gate_not_run(&could_not_start(TOOLCHAIN)),
            vec![("a:test".to_string(), NOT_RUN.to_string())],
            vec![("a:test".to_string(), could_not_start(TOOLCHAIN))],
        ]
    );
    assert_ne!(h.sub(one).state, State::Failed);

    // Its starts succeed, and the check cannot run twice more.
    h.w().start_fails(None);
    h.pass_waits();
    h.settle();
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed);
    let named: Vec<(String, Option<String>)> = sub
        .failed
        .iter()
        .map(|f| (f.task.clone(), f.not_run.clone()))
        .collect();
    assert_eq!(
        named,
        [("a:test".to_string(), Some(NOT_RUN.to_string()))],
        "named with the reason of the run that ended it"
    );
    assert_eq!(h.w().requests().len(), 3, "three runs of its check started");
}

/// The queue's faults of the branch.
fn faults(h: &Harness) -> Vec<StartFailure> {
    h.doc().start_failures
}

/// What the end of the pool's job of `claim` says of its run's start,
/// recorded as the lead records it.
fn ends(h: &Harness, claim: &str, start: JobStart<'_>, unsigned: Unsigned) {
    let read = JobRead {
        start,
        ..JobRead::default()
    };
    let ended = keeper(h)
        .end_read(BRANCH, claim, &[], &[], "no outcome", unsigned, read)
        .unwrap();
    assert!(ended, "{claim} held its run");
}

/// The pool's job of `claim` could not start its run.
fn could_not(h: &Harness, claim: &str) {
    let failed = StartFailed {
        step: StartFailed::EQUIP.into(),
        words: "proto install: could not be run".into(),
    };
    ends(h, claim, JobStart::Failed(&failed), Unsigned::Uncounted);
}

/// Each job the pools were given: its pool, its system and its claim.
fn jobs(h: &Harness) -> Vec<(String, String, String)> {
    h.w()
        .launches()
        .into_iter()
        .map(|l| (l.pool, l.system.expect("a system"), l.claim))
        .collect()
}

/// Rounds of `round` go on until the one wait's next try, each finding what
/// `holds` says; how many did.
fn while_it_waits(h: &Harness, round: impl Fn(), holds: impl Fn()) -> usize {
    let next = faults(h)[0].next_at.clone().expect("a wait");
    let next = chrono::DateTime::parse_from_rfc3339(&next).unwrap();
    for rounds in 0.. {
        round();
        if h.w().now() >= next {
            return rounds;
        }
        holds();
    }
    unreachable!()
}

/// run-outcome's "A run that started and failed", "A job that starts and
/// cannot start its run" and "A job that says nothing": a pool's fault
/// begins at the end of a job whose run could not start, stands through the
/// next job's own start and through a job that says nothing, and ends with
/// one whose run started, whatever it came to.
#[test]
fn a_pools_fault_stands_until_a_run_of_it_starts() {
    let h = with_pool();
    let (first, ..) = launched(&h);
    could_not(&h, &first);
    let stands = |runs: u64| {
        let all = faults(&h);
        assert_eq!(all.len(), 1, "{all:?}");
        let f = &all[0];
        assert_eq!(
            (f.host.as_str(), f.system.as_deref()),
            ("pool/forge", Some("linux-x64"))
        );
        assert_eq!((f.step.as_str(), f.runs), ("equip", runs));
    };
    stands(1);

    // The next job of the pool, once its wait and its usual start, which
    // the lead waits too where it is only full, have passed.
    let next = || {
        h.pass_waits();
        let given = jobs(&h).len();
        for _ in 0..9 {
            keeper(&h).step(BRANCH).unwrap();
            if let Some((.., claim)) = jobs(&h).get(given) {
                return claim.clone();
            }
            h.w().advance(chrono::Duration::minutes(1));
        }
        panic!("no job was given to the pool");
    };

    // The next job's machine starts, and its run then cannot.
    let second = next();
    let since = h.w().now().to_rfc3339();
    h.w().move_job(&second, Job::Running { since });
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(runs(&h)[1].state, RunState::Running, "from the job's start");
    stands(1);
    could_not(&h, &second);
    stands(2);
    assert_eq!(in_a_row(&h), 0, "neither counts toward the runs in a row");

    // A job that hands over nothing is a lapsed claim.
    let third = next();
    ends(&h, &third, JobStart::Unsaid, Unsigned::Lost);
    stands(2);
    let fourth = next();
    assert_eq!(in_a_row(&h), 1, "it counts toward the runs in a row");

    ends(&h, &fourth, JobStart::Started, Unsigned::Lost);
    assert!(faults(&h).is_empty(), "{:?}", faults(&h));
    let again: Vec<_> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::StartedAgain {
                host,
                system,
                step,
                runs,
                ..
            } => Some((host, system, step, runs)),
            _ => None,
        })
        .collect();
    let line = ("pool/forge", "linux-x64", "equip", 2);
    let (host, system, step, runs) = line;
    assert_eq!(
        again,
        [(host.into(), Some(system.into()), step.into(), runs)]
    );
    assert_eq!(start_failed_lines(&h).len(), 1, "it was logged once");
}

/// run-outcome's "A host", "A later combination" and "Another host": a host
/// whose toolchain fails to enter makes no checkout for the branch until a
/// minute has passed, though a later combination's run is open too, and
/// then makes one; while it waits, another host claims the run.
#[test]
fn a_host_waits_before_it_tries_a_branch_again() {
    let h = peers();
    h.w().hold_runs(true);
    h.w().host_limit(1);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/a");
    h.submit("unit/b");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.doc().candidates.len(), 2, "a later combination's run");
    h.w().start_fails(Some(TOOLCHAIN));
    let a = || {
        on(&h, "a", Some("box")).step(BRANCH).unwrap();
    };
    a();
    assert_eq!(h.w().made_places().len(), 1);
    assert_eq!(faults(&h)[0].host, "a");
    keeper(&h).step(BRANCH).unwrap();
    let round = || {
        keeper(&h).step(BRANCH).unwrap();
        a();
    };
    let waited = while_it_waits(&h, a, || {
        assert_eq!(h.w().made_places().len(), 1, "no checkout while it waits");
    });
    assert!(waited > 0, "a round found it waiting");
    round();
    assert_eq!(h.w().made_places().len(), 2, "one more once it has passed");
    assert_eq!((faults(&h)[0].runs, faults(&h)[0].wait), (2, Some(120)));

    // Another host takes the run that waits.
    keeper(&h).step(BRANCH).unwrap();
    h.w().start_fails(None);
    on(&h, "b", Some("box")).step(BRANCH).unwrap();
    let held: Vec<_> = runs(&h)
        .iter()
        .filter(|r| r.state == RunState::Running)
        .map(|r| r.holder().unwrap().to_string())
        .collect();
    assert!(
        !held.is_empty() && held.iter().all(|by| by == "b"),
        "{held:?}"
    );
    assert_eq!(faults(&h)[0].host, "a", "a's fault stands");
}

/// [`with_pool`], with a runner of `linux-arm64` too, and `[pools.github]`
/// after `[pools.forge]`, which runs `linux-x64` alone.
fn with_two_pools() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\", \"linux-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\", linux-arm64 = \"ubuntu-24.04-arm\" }\n\
         \n[pools.github]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         linux-arm64 = { os = \"linux\", arch = \"aarch64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// run-claims' "A second pool" and "One pool alone", and run-outcome's "The
/// waits in a row" and "Another system": a pool alone is given one job
/// after each wait and none between, twice as long each time; the next pool
/// that may take the run is given it at once; and a run on another system
/// goes to the pool that waits on the first.
#[test]
fn a_pool_waits_before_it_gets_a_branchs_run_again() {
    let h = with_pool();
    launched(&h);
    for (n, wait) in [60, 120, 240, 480, 960, 1800, 1800].into_iter().enumerate() {
        assert_eq!(jobs(&h).len(), n + 1);
        could_not(&h, &jobs(&h)[n].2);
        assert_eq!(faults(&h)[0].wait, Some(wait));
        let round = || {
            keeper(&h).step(BRANCH).unwrap();
        };
        for _ in 0..2 {
            round();
            assert_eq!(jobs(&h).len(), n + 1, "none while it waits {wait}");
        }
        assert_eq!(runs(&h).last().unwrap().state, RunState::Open);
        h.pass_waits();
        round();
    }

    let h = with_two_pools();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    let to = |h: &Harness| -> Vec<(String, String)> {
        jobs(h).into_iter().map(|(p, s, _)| (p, s)).collect()
    };
    let job = |pool: &str, system: &str| (pool.to_string(), system.to_string());
    let forge = [job("forge", "linux-arm64"), job("forge", "linux-x64")];
    assert_eq!(to(&h), forge);
    could_not(&h, &jobs(&h)[1].2);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(to(&h)[2..], [job("github", "linux-x64")]);
    // A later combination's run on the other system goes to forge.
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(
        to(&h)[3..],
        [job("forge", "linux-arm64"), job("github", "linux-x64")]
    );
}

/// run-outcome's "The first submission is withdrawn" and "A submission joins
/// behind": a submission behind the first leaves a pool's wait as it is, and
/// once the first is withdrawn the new first combination's run goes to the
/// pool at the next round, the fault standing and its next failure one more
/// in a row.
#[test]
fn a_change_of_the_first_combination_ends_the_wait() {
    let h = with_pool();
    launched(&h);
    let round = || {
        keeper(&h).step(BRANCH).unwrap();
    };
    for n in 0..4 {
        h.pass_waits();
        round();
        could_not(&h, &jobs(&h)[n].2);
    }
    assert_eq!((faults(&h)[0].runs, faults(&h)[0].wait), (4, Some(480)));

    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    for _ in 0..2 {
        round();
    }
    assert_eq!(h.doc().candidates.len(), 2);
    assert_eq!(jobs(&h).len(), 4, "the wait goes on");

    let one = h.doc().candidates[0].submissions[0];
    let withdrawn = h.sluice().withdraw(one, &Requester::Operator).unwrap();
    withdrawn.expect("a queued submission");
    for _ in 0..2 {
        round();
    }
    let c = h.doc().candidates[0].clone();
    assert_eq!(c.submissions, [two]);
    assert_eq!(jobs(&h).len(), 5, "the new first combination's run");
    assert_eq!(c.runs[0].holder(), Some(jobs(&h)[4].2.as_str()));
    assert_eq!(faults(&h)[0].runs, 4, "the fault stands");
    could_not(&h, &jobs(&h)[4].2);
    let f = &faults(&h)[0];
    assert_eq!((f.runs, f.wait), (5, Some(960)), "one more in a row");
    assert_eq!(f.first.as_ref(), Some(&c.revision));
}

/// [`pool_policy`], its pool on GitHub named `github` with `setup`.
fn setup_policy(setup: &str) -> String {
    let table = format!("[pools.github]\nsetup = \"{setup}\"\n");
    pool_policy().replace("[pools.forge]\n", &table)
}

/// The head of `unit` with `policy` as its policy, queued as a sluice that
/// makes no settings check at a submit queues it.
fn queued_with(h: &Harness, unit: &str, agent: &str, policy: &str) -> u64 {
    let head = h.work(unit, agent, &[(POLICY_PATH, Some(policy))]);
    h.work(unit, agent, &[("note", Some(unit))]);
    h.w().submits_unread(&head);
    let id = h.submit(unit);
    h.work(unit, agent, &[(POLICY_PATH, Some(policy))]);
    id
}

/// satisfies: `a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check@61672927766c`,
/// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12: a
/// combination whose tree names a setup sluice does not list, or no such
/// pool, gets no job on GitHub: it fails the settings check, which names the
/// file, the entry, why and the sluice that judged, and its sender is told.
/// It is no start of the pool's that failed, so the queue keeps no fault and
/// no wait, and goes on with the next submission. The round goes on: a check
/// asked for at the landed revision, whose tree names a setup sluice knows,
/// gets its job of the same pool.
#[test]
fn a_tree_whose_setup_sluice_does_not_list_starts_no_job() {
    let landed = setup_policy("proto");
    for (tree, entry, says) in [
        (
            setup_policy("bun"),
            "[pools.github] setup",
            "[pools.github] setup names bun, which sluice does not know; the setups sluice \
             knows are proto, nix and devenv",
        ),
        (
            landed.replace("[pools.github]", "[pools.actions]"),
            "[pools.github]",
            "names no pool github",
        ),
    ] {
        let h = Harness::new(&landed);
        h.w().signs_as("box");
        h.w().tagged_task("a:tools", "a/", "tools");
        h.w().hold_runs(true);
        let base = h.tip();
        let one = queued_with(&h, "unit/a", "agent-a", &tree);
        let asked = h
            .sluice()
            .read_ask(BRANCH, base.as_str(), &["a:tools".to_string()])
            .unwrap()
            .expect("the ask is taken");
        h.sluice().ask_checks(&asked).unwrap();
        let round = || {
            // The host that took the submissions leads: it alone knows whom
            // to tell of them.
            h.w().be_host("this-host");
            h.w().no_room();
            let peer = Peer {
                name: "this-host".into(),
                signer: Some("box".into()),
                version: Some("0.9.1".into()),
                ..Peer::default()
            };
            h.sluice().as_peer(peer).step(BRANCH).unwrap();
        };

        round();
        let launches = h.w().launches();
        assert_eq!(launches.len(), 1, "the asked check's job alone");
        assert_eq!(launches[0].combination, base);

        // The next submission takes its turn while the first is blamed.
        h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
        let two = h.submit("unit/b");
        for _ in 0..3 {
            round();
        }
        let sub = h.sub(one);
        assert_eq!(sub.state, State::Failed, "{sub:?}");
        let [failed] = &sub.failed[..] else {
            panic!("one failure of the settings check: {:?}", sub.failed);
        };
        assert_eq!(failed.task, SETTINGS_CHECK);
        let [why] = &failed.settings[..] else {
            panic!("one entry: {:?}", failed.settings);
        };
        assert_eq!(why.file, POLICY_PATH);
        assert_eq!(why.entry.as_deref(), Some(entry));
        assert!(why.why.contains(says), "{why}");
        assert!(why.to_string().contains("sluice 0.9.1"), "{why}");
        assert_eq!(h.delivered_to("agent-a").len(), 1, "its sender is told");
        assert!(faults(&h).is_empty(), "no start of the pool's failed");
        assert!(start_failed_lines(&h).is_empty());
        assert_eq!(in_a_row(&h), 0, "it counts toward nothing");

        let launches = h.w().launches();
        assert_eq!(launches.len(), 2, "no job for the refused tree");
        let tested = h.doc().candidates.last().cloned().expect("a combination");
        assert_eq!(tested.submissions, [two], "without the blamed one");
        assert_eq!(launches[1].combination, tested.revision);
    }
}

/// actions-pool's "A pool on CodeBuild": such a pool's setup is read from the
/// tree under test, as a pool on GitHub's is. A tree that names one that
/// sluice knows, or none, gets its job, and one that names another, or no
/// such pool, fails the settings check and starts nothing.
#[test]
fn a_codebuild_pools_setup_is_read_from_the_tree_under_test() {
    // 91 bytes, as a P-256 key's public half has.
    let public = "A".repeat(120) + "AA==";
    let on_codebuild = |setup: &str| {
        let policy = pool_policy();
        let (before, rest) = policy.split_once("[signers.forge]").unwrap();
        let (_, systems) = rest.split_once("\n[systems]").unwrap();
        format!(
            "{before}[signers.forge]\nkms = \"arn:aws:kms:us-west-2:111122223333:key/1234abcd\"\n\
             public = \"{public}\"\n\
             \n[pools.forge]\ncodebuild = {{ region = \"us-west-2\", pool = \"acme-pool\" }}\n\
             signer = \"forge\"\nrunners = {{ linux-x64 = \"linux-x64\" }}\n{setup}\
             \n[systems]{systems}"
        )
    };
    let landed = on_codebuild("setup = \"proto\"\n");
    for (tree, refused) in [
        (landed.clone(), None),
        (on_codebuild(""), None),
        (
            on_codebuild("setup = \"bun\"\n"),
            Some("setup names bun, which sluice does not know"),
        ),
        (
            landed.replace("[pools.forge]", "[pools.actions]"),
            Some("names no pool forge"),
        ),
    ] {
        let h = Harness::new(&landed);
        h.w().signs_as("box");
        h.w().hold_runs(true);
        let one = queued_with(&h, "unit/a", "agent-a", &tree);
        for _ in 0..3 {
            keeper(&h).step(BRANCH).unwrap();
        }
        let Some(says) = refused else {
            let launches = h.w().launches();
            assert_eq!(launches.len(), 1, "one job of {tree}");
            assert_eq!(launches[0].kind.0, "codebuild");
            assert_eq!(launches[0].runner, "linux-x64");
            continue;
        };
        assert!(h.w().launches().is_empty(), "no job of {tree}");
        let sub = h.sub(one);
        assert_eq!(sub.state, State::Failed, "{sub:?}");
        assert_eq!(sub.failed[0].task, SETTINGS_CHECK);
        let why = sub.failed[0].settings[0].to_string();
        assert!(why.contains(says), "{why}");
        assert!(faults(&h).is_empty(), "no start of the pool's failed");
    }
}

/// run-outcome's "The setup of the queue's own tree": a check asked for
/// after a combination's tree named a setup sluice does not list gets its
/// job at the next round, that combination failed by the settings check and
/// no wait of the pool begun.
#[test]
fn a_check_asked_for_while_a_trees_setup_waits_gets_its_job() {
    let landed = setup_policy("proto");
    let brings = setup_policy("bun");
    let h = Harness::new(&landed);
    h.w().signs_as("box");
    h.w().tagged_task("a:tools", "a/", "tools");
    h.w().hold_runs(true);
    let base = h.tip();
    // In its worktree it is refused before it enters the queue.
    h.work("unit/w", "agent-w", &[(POLICY_PATH, Some(brings.as_str()))]);
    let refused = h.try_submit("unit/w", &[], 0);
    assert!(
        matches!(&refused, Err(SubmitRefusal::Settings { refusals, .. })
            if refusals[0].entry.as_deref() == Some("[pools.github] setup")),
        "{refused:?}"
    );
    let one = queued_with(&h, "unit/a", "agent-a", &brings);
    keeper(&h).step(BRANCH).unwrap();
    assert!(faults(&h).is_empty(), "the tree's fault is no pool's");
    assert!(h.w().launches().is_empty(), "no job for the combination");

    let asked = h
        .sluice()
        .read_ask(BRANCH, base.as_str(), &["a:tools".to_string()])
        .unwrap()
        .expect("the ask is taken");
    h.sluice().ask_checks(&asked).unwrap();
    keeper(&h).step(BRANCH).unwrap();
    let launches = h.w().launches();
    assert_eq!(launches.len(), 1, "the asked check's job");
    assert_eq!(launches[0].combination, base);
    assert!(faults(&h).is_empty());
    assert_eq!(h.sub(one).state, State::Failed, "blamed all the same");
}

/// satisfies: `a-branch-already-naming-a-check-nothing-gives-blames-no-one`,
/// of a key: where the branch's own revision names a setup sluice does not
/// know, a submission with the same fault waits and is blamed for nothing,
/// the status naming the fault, and one that mends it lands and ends the
/// wait.
#[test]
fn a_setup_the_branch_itself_names_unknown_blames_no_one_and_is_mended() {
    let h = Harness::new(&setup_policy("bun"));
    h.w().signs_as("box");
    // The lead, on the branch's one system, with room of its own.
    let round = || {
        let peer = Peer {
            name: "lead".into(),
            signer: Some("box".into()),
            systems: Some(vec!["linux-x64".into()]),
            ..Peer::default()
        };
        h.w().be_host("lead");
        h.sluice().as_peer(peer).step(BRANCH).unwrap();
    };
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..3 {
        round();
    }
    let says = "[pools.github] setup names bun, which sluice does not know";
    let sub = h.sub(one);
    assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
    assert!(h.started().is_empty() && h.w().launches().is_empty());
    assert!(h.w().delivered().is_empty(), "nobody is told");
    assert!(faults(&h).is_empty());
    let held = h.doc().gate_held.expect("the branch waits");
    assert_eq!(held.ids, [one]);
    assert!(held.entries[0].why.contains(says));
    let status = h.sluice().status(BRANCH).unwrap();
    assert!(
        status.warnings.iter().any(|w| w.contains(says)),
        "{:?}",
        status.warnings
    );

    let mended = setup_policy("proto");
    h.work("unit/b", "agent-b", &[(POLICY_PATH, Some(mended.as_str()))]);
    let two = h.submit("unit/b");
    for _ in 0..8 {
        round();
    }
    let tested = h.sub(two).tested.expect("its combination");
    assert_eq!(tested.submissions, [two], "without what waits");
    assert_eq!(h.sub(two).state, State::Landed, "{:?}", h.sub(two));
    assert!(h.doc().gate_held.is_none(), "the wait ends");
    assert!(h.sluice().status(BRANCH).unwrap().warnings.is_empty());
    assert_eq!(h.sub(one).state, State::Landed, "tested on the mend");
}

/// settings-check's "The pool is removed or renamed": work that mends the
/// branch's own fault by dropping the pool is not blamed. Its run goes to
/// no pool that the fault makes unusable, waits for a host the policy lets
/// take it, and lands from there. Work that names a setup sluice knows gets
/// its job in the pool.
#[test]
fn a_mend_that_drops_the_pool_waits_for_a_host_and_blames_no_one() {
    let own = setup_policy("bun");
    let gone = own.split("\n[pools.github]").next().unwrap().to_string()
        + "\n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
    let renamed = setup_policy("proto").replace("[pools.github]", "[pools.actions]");
    for mend in [gone, renamed] {
        let h = Harness::new(&own);
        h.w().signs_as("box");
        let one = queued_with(&h, "unit/a", "agent-a", &mend);
        let round = |system: &str| {
            let peer = Peer {
                name: "lead".into(),
                signer: Some("box".into()),
                systems: Some(vec![system.into()]),
                ..Peer::default()
            };
            h.w().be_host("lead");
            h.sluice().as_peer(peer).step(BRANCH).unwrap();
        };
        for _ in 0..4 {
            round("macos-arm64");
        }
        let sub = h.sub(one);
        assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
        assert!(h.w().launches().is_empty(), "to no pool");
        assert!(faults(&h).is_empty() && h.doc().gate_held.is_none());
        let run = &runs(&h)[0];
        assert_eq!(run.state, RunState::Open, "{run:?}");
        assert!(run.no_executor, "it waits for a host");
        let says = "work that names a setup that sluice knows lands";
        let status = h.sluice().status(BRANCH).unwrap();
        assert!(status.warnings.iter().any(|w| w.contains(says)));

        for _ in 0..8 {
            round("linux-x64");
        }
        assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    }

    let h = Harness::new(&own);
    h.w().signs_as("box");
    let known = queued_with(&h, "unit/a", "agent-a", &setup_policy("proto"));
    keeper(&h).step(BRANCH).unwrap();
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 1, "its job in the pool");
    assert!(h.sub(known).failed.is_empty());
}

/// Writes the event that `name` makes of `fields` into the branch, as a sluice
/// of another version that runs on the lead's computer: a decision of its
/// term where `decides` is set.
fn says(
    h: &Harness,
    id: &str,
    mut fields: serde_json::Value,
    decides: bool,
    name: impl FnOnce(serde_json::Value) -> serde_json::Result<Said>,
) {
    let mut terms = h.w().events().into_iter().filter_map(|e| match e {
        Said::LeadAcquired(e) => Some(e.lead_term),
        _ => None,
    });
    let term = terms.next_back().expect("a host leads");
    fields["at"] = json!("2026-10-11T09:00:05Z");
    fields["branch"] = json!(BRANCH);
    fields["branch_has_remote"] = json!(true);
    fields["cause"] = json!(null);
    fields["event_id"] = json!(format!("{id}-of-another"));
    fields["host"] = json!("lead");
    fields["repository"] = json!("this-repository");
    if decides {
        fields["lead_term"] = json!(term);
    }
    let event = name(fields).expect("the event's form");
    h.w().be_host("lead");
    h.w().says(BRANCH, event);
}

/// A run that a sluice which knows the setup opened and claimed for the
/// pool, dispatched by one that does not, on a branch that names that setup
/// itself: no job starts, and nobody is blamed for the branch's own fault,
/// whether the combination has it too or drops the pool.
#[test]
fn a_run_another_sluice_claimed_is_not_blamed_for_the_branchs_own_fault() {
    let renamed = setup_policy("proto").replace("[pools.github]", "[pools.actions]");
    for (tree, same) in [(setup_policy("bun"), true), (renamed, false)] {
        let h = Harness::new(&setup_policy("proto"));
        h.w().signs_as("box");
        h.w().hold_runs(true);
        h.elsewhere(&[(POLICY_PATH, Some(&setup_policy("bun")))]);
        let one = queued_with(&h, "unit/a", "agent-a", &tree);
        keeper(&h).step(BRANCH).unwrap();
        // As the sluice that knows `bun` left it: no problem of the branch,
        // and the run claimed for the pool.
        for problem in h.doc().named.problems {
            let fixed = json!({ "problem_id": problem.id, "fixed_revision": null });
            says(&h, "fixed", fixed, true, |f| {
                from_value(f).map(Said::BranchProblemFixed)
            });
        }
        assert!(h.doc().gate_held.is_none());
        let revision = h.w().work(
            &h.tip(),
            &[(POLICY_PATH, Some(&tree)), ("a/lib", Some("a2"))],
        );
        let formed = json!({
            "combination_id": "c9",
            "branch_revision": h.tip(),
            "combined_revision": revision,
            "submission_ids": [h.sub(one).uid],
        });
        says(&h, "formed", formed, true, |f| {
            from_value(f).map(Said::CombinationFormed)
        });
        let planned = json!({
            "run_id": "c9-run",
            "combination_id": "c9",
            "check_request_id": null,
            "branch_revision": null,
            "planned_run_count": 1,
            "checks": ["#gate"],
            "platform": "linux-x64",
            "ignore_cache": false,
            "retry_of_run_id": null,
            "runs_every_check": false,
        });
        says(&h, "planned", planned, true, |f| {
            from_value(f).map(Said::RunPlanned)
        });
        let claimed = json!({
            "run_id": "c9-run",
            "pool": "github",
            "pool_job_number": 1,
            "runs_every_check": false,
        });
        says(&h, "claimed", claimed, false, |f| {
            from_value(f).map(Said::RunClaimed)
        });
        let claim = runs(&h)[0].holder().map(str::to_string);
        let by = format!("pool/github/1-{}", &revision.as_str()[..12]);
        assert_eq!(claim, Some(by), "the pool has it");
        for _ in 0..3 {
            keeper(&h).step(BRANCH).unwrap();
        }
        let sub = h.sub(one);
        assert!(!sub.state.is_out() && sub.failed.is_empty(), "{sub:?}");
        assert!(h.w().launches().is_empty(), "no job starts");
        assert!(h.w().delivered().is_empty(), "nobody is told");
        let held = h.doc().gate_held.map(|g| g.ids);
        assert_eq!(held, same.then(|| vec![one]), "held for the same fault");
    }
}

/// The branch's wait on a setup that another sluice did not know, which
/// this one reads: the wait ends at the same revision, and what waited is
/// tested.
#[test]
fn a_wait_on_a_setup_ends_once_a_sluice_that_knows_it_leads() {
    let h = Harness::new(&setup_policy("proto"));
    h.w().signs_as("box");
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let tip = h.tip();
    // As an older sluice, to which `proto` was unknown, left it.
    keeper(&h).keeps(BRANCH).unwrap();
    let moved = json!({ "from_revision": null, "to_revision": tip });
    says(&h, "moved", moved, true, |f| {
        from_value(f).map(Said::BranchMoved)
    });
    let found = json!({
        "problem_id": "p1",
        "reason": "settings_invalid",
        "check": "[pools.github] setup",
        "file": POLICY_PATH,
        "error_message": "[pools.github] setup names proto, which sluice does not know",
        "branch_revision": tip,
        "waiting_submission_ids": [h.sub(one).uid],
    });
    says(&h, "found", found, true, |f| {
        from_value(f).map(Said::BranchProblemFound)
    });
    let held = h.doc().gate_held.expect("the branch waits");
    assert_eq!((held.at, held.ids), (tip.clone(), vec![one]));
    keeper(&h).step(BRANCH).unwrap();
    assert!(h.doc().gate_held.is_none(), "the wait ends");
    assert_eq!(h.tip(), tip, "at the same revision");
    let tested = h.doc().candidates.last().cloned().expect("a combination");
    assert_eq!(tested.submissions, [one]);
}
