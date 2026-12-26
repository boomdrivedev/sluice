//! What proves a landing, whose results a gate trusts, and which host or
//! pool takes a run.

use std::time::Duration;

use sluice_conformance::{policy, Harness, Rig, BRANCH};
use sluice_core::policy::Policy;
use sluice_core::records::{Event, RunState, State};
use sluice_core::{Peer, Sluice, Step};

/// `bolt/x` on its remote under a policy that trusts `trust` and ends in
/// `more`.
fn on_remote(trust: &str, more: &str) -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        &format!("{trust}remote = \"origin\"\n"),
    ) + more
}

/// `box`, a signer of hosts, and `forge`, the signer of pools' jobs.
const SIGNERS: &str = "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
    \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
    \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
    macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";

/// A gate that trusts both, on `linux-x64`.
const BOTH: &str = "trust = [\"box\", \"forge\"]\nsystems = [\"linux-x64\"]\n";

/// A pool on GitHub, `name`, whose table says `more` too.
fn pool(name: &str, more: &str) -> String {
    format!(
        "\n[pools.{name}]\ngithub = {{ workflow = \".github/workflows/sluice.yml\" }}\n\
         signer = \"forge\"\n{more}\n"
    )
}

/// The peer `name`, which signs as `signer` or as no one.
fn peer(name: &str, signer: Option<&str>) -> Peer {
    Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: signer.map(str::to_string),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    }
}

fn host<'a>(h: &'a Harness, name: &str, signer: Option<&str>) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(peer(name, signer))
}

/// Who claimed each run, in order.
fn claims(h: &Harness) -> Vec<String> {
    let events = h.events().into_iter();
    let claimed = events.filter_map(|e| match e {
        Event::Claimed { host, .. } => Some(host),
        _ => None,
    });
    claimed.collect()
}

/// The pool of each job started, in order.
fn pools(h: &Harness) -> Vec<String> {
    h.w().launches().iter().map(|l| l.pool.clone()).collect()
}

/// landing-proof's "A trusted fail of an affected check" and "A fail of a
/// check it does not affect": `b:test` fails on what the branch holds, and
/// work on `a/` is not blamed for it; it is for `a:test`.
#[test]
fn only_a_trusted_fail_of_an_affected_check_blames() {
    let h =
        Harness::new(&on_remote("trust = [\"box\"]\n", SIGNERS)).as_peer(peer("a", Some("box")));
    h.w().be_host("a");
    h.w().signs_as("box");
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let first = h.submit("unit/c");
    h.settle();
    assert_eq!(h.sub(first).state, State::Landed);
    assert!(h.doc().verified);

    h.w().fails_with("b:test", "b/lib", "b1");
    h.w().fails_with("a:test", "a/lib", "broken");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let fine = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(fine).state, State::Landed, "{:?}", h.sub(fine));

    h.work("unit/a", "agent-a", &[("a/lib", Some("broken"))]);
    let broken = h.submit("unit/a");
    h.settle();
    let sub = h.sub(broken);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    let failed: Vec<&str> = sub.failed.iter().map(|f| f.task.as_str()).collect();
    assert!(failed.contains(&"a:test"), "{failed:?}");
    assert!(!failed.contains(&"b:test"), "{failed:?}");
}

/// signer-trust's "Signers and no remote": the policy names signers, the
/// branch has no remote and the host has no key; its own run counts, signed
/// by nobody, and the work lands.
#[test]
fn a_branch_with_no_remote_asks_no_key() {
    let h = Harness::new(&(policy(false, "fail", 4) + SIGNERS)).as_peer(peer("a", None));
    h.w().be_host("a");
    h.w().key_unlisted(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.sub(one));
    let results = h.results();
    assert!(!results.is_empty());
    assert!(results.iter().all(|r| r.signer.is_none()), "{results:?}");
}

/// signer-trust's "A drive with no account": a branch with signers, a remote
/// and a pool on GitHub takes pull requests, and a host starts its jobs, with
/// the pool's registry named by the policy and no account to give one.
#[test]
fn pull_requests_and_a_pool_need_no_account() {
    let runs = "registry = \"ghcr.io\"\nrunners = { linux-x64 = \"ubuntu-24.04\" }\n";
    let more = format!(
        "{SIGNERS}{}\n[branches.\"bolt/*\".pull_requests]\n",
        pool("forge", runs)
    );
    let text = on_remote(BOTH, &more);
    let read = Policy::parse(&text).unwrap();
    let rules = read.rules_for(BRANCH).unwrap().expect("a gate");
    assert!(rules.signed && rules.pull_requests.is_some());
    assert_eq!(read.pools[0].registry(None).unwrap(), "ghcr.io");

    let h = Harness::new(&text);
    h.w().signs_as("box");
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.w().no_room();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    host(&h, "lead", Some("box")).step(BRANCH).unwrap();
    assert_eq!(pools(&h), ["forge"]);
}

/// pool-choice's "No signers, two hosts": the host that leads takes the
/// run, and the other, which has room, takes none even while the lead has
/// none.
#[test]
fn a_host_takes_only_a_run_that_its_gate_would_count() {
    let trust = "trust = [\"open\", \"sandbox\", \"container\"]\n";
    let h = Harness::new(&on_remote(trust, ""));
    h.w().on_remote(BRANCH);
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.w().no_room();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    host(&h, "lead", None).step(BRANCH).unwrap();
    for _ in 0..3 {
        assert_eq!(host(&h, "other", None).step(BRANCH).unwrap(), Step::Led);
    }
    assert!(claims(&h).is_empty(), "{:?}", claims(&h));
    h.w().be_host("lead");
    h.w().has_room();
    host(&h, "lead", None).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["lead"]);
    let doc = h.doc();
    assert_eq!(doc.candidates[0].runs[0].state, RunState::Running);
}

/// pool-choice's "A host declined": `studio` has room, so the run waits for
/// it. Once it has turned the run down for what it lacks, its room counts
/// for nothing, and the pool takes the run.
#[test]
fn a_host_that_declined_counts_for_nothing() {
    let runners = "runners = { linux-x64 = \"ubuntu-24.04\" }\n";
    let more = format!(
        "{SIGNERS}\n[executor]\ndocker = true\n{}",
        pool("forge", runners)
    );
    let h = Harness::new(&on_remote(BOTH, &more));
    h.w().signs_as("box");
    h.w().hold_runs(true);
    h.w().be_host("studio");
    h.w().engine_unmet(Some("no container engine answers"));
    h.w().be_host("lead");
    h.w().no_room();
    let lead = || host(&h, "lead", Some("box")).step(BRANCH).unwrap();
    let studio = || host(&h, "studio", Some("box")).step(BRANCH).unwrap();
    lead();
    studio();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead();
    assert!(pools(&h).is_empty(), "studio has room for it");
    studio();
    let declined = h.doc().candidates[0].runs[0].declined.clone();
    assert!(declined.contains_key("studio"), "{declined:?}");
    lead();
    assert_eq!(pools(&h), ["forge"], "studio counts for nothing");
}

/// pool-choice's "The second pool": of the pools in the policy's order, the
/// run goes to the first that has a runner of its system.
#[test]
fn the_first_pool_that_can_take_the_run_takes_it() {
    let linux = "runners = { linux-x64 = \"ubuntu-24.04\" }\n";
    let macos = "runners = { macos-arm64 = \"macos-15\" }\n";
    for (first, taker) in [(macos, "second"), (linux, "first")] {
        let pools_of = [("first", first), ("second", linux), ("third", linux)];
        let tables: String = pools_of.iter().map(|(n, runs)| pool(n, runs)).collect();
        let h = Harness::new(&on_remote(BOTH, &format!("{SIGNERS}{tables}")));
        h.w().signs_as("box");
        h.w().hold_runs(true);
        h.w().be_host("lead");
        h.w().no_room();
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.submit("unit/a");
        host(&h, "lead", Some("box")).step(BRANCH).unwrap();
        assert_eq!(pools(&h), [taker]);
    }
}
