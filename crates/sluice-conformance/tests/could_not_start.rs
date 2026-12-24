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

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::POLICY_PATH;
use sluice_core::records::{Event, RunState, State, SystemRun};
use sluice_core::{Peer, Sluice, Started};
use sluice_seams::State as _;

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
    h.w().start_fails(Some(TOOLCHAIN));
    h.step();
    let follow = &runs(&h)[1];
    assert_eq!(
        (follow.follows, follow.checks.as_slice()),
        (Some(0), &["#gate".to_string()][..])
    );

    h.w().start_fails(None);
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
    assert_eq!(not_run(&h), [gate_not_run(&why)]);
    assert_eq!(in_a_row(&h), 0, "it counts toward nothing");
    assert!(h.w().delivered().is_empty(), "nobody is blamed");
    let r = &runs(&h)[0];
    assert!(ended_with_none(r, "#gate", &why), "{r:?}");
    // The lead's next round opens its follow-up, and, no host being live,
    // gives it a claim of its own on the pool.
    keeper(&h).step(BRANCH).unwrap();
    let follow = &runs(&h)[1];
    assert_eq!(follow.follows, Some(0));
    assert!(follow.holder().is_some_and(|h| h != claim), "{follow:?}");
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
            Event::StartFailed { host, step, words } => Some((host, step, words)),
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
    // A round starts nothing after a start that failed, so each round makes
    // one checkout.
    for _ in 0..=2 * sluice_core::step::NOT_RUN_BOUND {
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
    let lines = start_failed_lines(&h);
    assert_eq!(
        lines,
        [(f.host.clone(), "equip".to_string(), TOOLCHAIN.to_string())],
        "logged once"
    );

    h.w().start_fails(None);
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

/// [`pool_policy`], its pool on GitHub named `github` with `setup`.
fn setup_policy(setup: &str) -> String {
    let table = format!("[pools.github]\nsetup = \"{setup}\"\n");
    pool_policy().replace("[pools.forge]\n", &table)
}

/// satisfies: `a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`,
/// `a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 12: a
/// combination whose tree names a setup sluice does not list, or no such
/// pool, gets no job on GitHub, round after round: its run ends with no
/// outcome, counts toward no runs in a row and blames nobody, and the queue
/// keeps the fault for the pool, at `setup`, with the words, logged once.
/// The round goes on: a check asked for at the landed revision, whose tree
/// names a setup sluice knows, gets its job of the same pool.
#[test]
fn a_tree_whose_setup_sluice_does_not_list_starts_no_job() {
    let landed = setup_policy("proto");
    for (tree, says) in [
        (
            setup_policy("bun"),
            "is refused: [pools.github] setup names bun, which sluice does not know; the \
             setups sluice knows are proto, nix and devenv",
        ),
        (
            landed.replace("[pools.github]", "[pools.actions]"),
            "names no pool github",
        ),
    ] {
        let h = Harness::new(&landed);
        h.w().signs_as("box");
        h.w().tagged_task("a:tools", "a/", "tools");
        h.w().hold_runs(true);
        let base = h.tip();
        h.work("unit/a", "agent-a", &[(POLICY_PATH, Some(tree.as_str()))]);
        let one = h.submit("unit/a");
        let asked = h
            .sluice()
            .read_ask(BRANCH, base.as_str(), &["a:tools".to_string()])
            .unwrap()
            .expect("the ask is taken");
        h.sluice().ask_checks(&asked).unwrap();

        keeper(&h).step(BRANCH).unwrap();
        let launches = h.w().launches();
        assert_eq!(launches.len(), 1, "the asked check's job alone");
        assert_eq!(launches[0].combination, base);
        let combination = h.doc().candidates[0].revision.clone();
        let why = format!("the policy at {combination} {says}");
        let fault = |runs| {
            let failures = h.doc().start_failures;
            assert_eq!(failures.len(), 1, "{failures:?}");
            let f = &failures[0];
            assert_eq!(
                (f.host.as_str(), f.step.as_str(), f.words.as_str(), f.runs),
                ("pool/github", "setup", why.as_str(), runs)
            );
        };
        fault(1);
        assert!(ended_with_none(
            &runs(&h)[0],
            "#gate",
            &could_not_start(&why)
        ));

        // Tried again, by a follow-up that starts no job either.
        keeper(&h).step(BRANCH).unwrap();
        fault(2);
        assert_eq!(runs(&h)[1].follows, Some(0));
        assert_eq!(h.w().launches().len(), 1, "no job started for it");
        assert_eq!(
            start_failed_lines(&h),
            [("pool/github".to_string(), "setup".to_string(), why.clone())],
            "logged once"
        );
        assert_eq!(in_a_row(&h), 0, "it counts toward nothing");
        assert!(h.w().delivered().is_empty(), "nobody is blamed");
        assert_ne!(h.sub(one).state, State::Failed);
    }
}

/// satisfies: `a-pool-names-the-setup-of-its-machines@6ba3a963658c`: only a
/// pool on GitHub has a setup, so a CodeBuild pool's job starts with
/// nothing read of the combination's tree, which names no pool of its name.
#[test]
fn a_codebuild_pools_job_reads_no_setup_of_the_tree() {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"fleet\"]\nremote = \"origin\"\nsystems = [\"linux-x64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.fleet]\nkms = { key = \"arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab\", public = \"MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEg44RRacS1htcK8s6X92E7lTYn8f6s5LC4GIxCQv+9fg1UWxDvETlpCR7yLWZ337t0Q/nT0nGEvEP5rLDBHhtTg==\" }\n\
         systems = [\"linux-x64\"]\n\
         \n[pools.fleet]\ncodebuild = { region = \"us-east-1\", sign = \"sluice-sign\" }\nsigner = \"fleet\"\n\
         runners = { linux-x64 = \"sluice-run-linux-x64\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h.w().hold_runs(true);
    let renamed = p.replace("[pools.fleet]", "[pools.builds]");
    h.work(
        "unit/a",
        "agent-a",
        &[(POLICY_PATH, Some(renamed.as_str()))],
    );
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    let launches = h.w().launches();
    assert_eq!(launches.len(), 1, "its job starts");
    assert_eq!(launches[0].pool, "fleet");
    assert_eq!(launches[0].combination, h.doc().candidates[0].revision);
    assert!(h.doc().start_failures.is_empty());
}
